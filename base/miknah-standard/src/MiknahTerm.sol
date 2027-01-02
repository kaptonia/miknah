// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

import {Rung, Item, Amendment} from "./interfaces.sol";
import {MiknahVerifier} from "./MiknahVerifier.sol";
import {MiknahStore} from "./MiknahStore.sol";

/// The term module of the MIKNAH standard (docs/miknah-standard-v1.md, s1):
/// the parties' side of an instance, run by `delegatecall` from the logic's
/// fallback on the instance's own storage. Dues (s7), amendments (s7), the
/// claims machine (s8), notice (s7) and release (s10). Deployed once per chain through the public CREATE2 deployer under
/// the salt keccak256("miknah/1/term") and designated by code: the logic
/// derives this address and checks `extcodehash` before every call. It holds
/// no storage and no money of its own, and nothing in it runs at its own
/// address: every entry needs an instance, and every one but `claimOnce` a
/// live one.
contract MiknahTerm is MiknahStore {
    // terms/1 s4.4
    bytes32 internal constant TH_FILE = keccak256("FileClaim(uint8 claimType,uint8 rung)");
    bytes32 internal constant TH_PAY = keccak256("RespondPay(uint64 claim)");
    bytes32 internal constant TH_CONTEST = keccak256("Contest(uint64 claim)");
    bytes32 internal constant TH_FOLLOW = keccak256("FollowUp(uint64 claim)");
    bytes32 internal constant TH_SETTLE = keccak256("Settle(uint64 claim,uint256 amount,uint256 expiry)");
    bytes32 internal constant TH_TERMINATE = keccak256("Terminate()");
    bytes32 internal constant TH_RELEASE = keccak256("Release()");

    /// Every act of the parties' side needs a live contract, and on one with no judge pays the overdue dues
    /// first (s6).
    modifier live() {
        if (_entered != 0) revert Reentered();
        _entered = 1;
        if (_phase != 2) revert WrongPhase();
        _payOverdue();
        _settleStandby();
        _;
        _entered = 0;
    }

    // ------------------------------------------------------------------
    // s7: dues
    // ------------------------------------------------------------------

    /// The paying side's current key pays period `n` from its fund: the dues and, where a standing judge has
    /// taken the seat, the standby fee over them.
    function pay(uint64 n) external live {
        if (msg.sender != _cur(payingKey)) revert NotCurrent();
        _payPeriod(n, false);
    }

    /// Anyone: period `n` is paid out of tokens already sent to the instance, in the transaction that sent them.
    function credit(uint64 n) external live {
        _payPeriod(n, true);
    }

    function _payPeriod(uint64 n, bool byCredit) internal {
        // periods are settled in order; a period is payable once it has begun, and none past the last
        if (n != settled || block.timestamp < _periodStart(n) || (lastSet && n > lastPeriod)) revert BadPeriod();
        uint256 d = _duesOf(n, n);
        uint256 standby = _judgeStands() ? _mulDiv(d, premiumBps) : 0;
        if (d > MAX - standby) revert FeeOverflow();
        if (byCredit) {
            if (_stray() < d + standby) revert Underfunded();
        } else {
            _pullFrom(1, d + standby);
        }
        settled = n + 1;
        paidThrough = n + 1;
        address to = _payout();
        _credit(0, to, d);
        if (standby != 0) {
            // the fee is the judge's once the period has run out (s7): held until then where it still runs
            if (block.timestamp >= _periodStart(uint256(n) + 1) || _stopped()) {
                _creditSeat(_seats[standing - 1], standby, false);
            } else {
                (standbyHeld, heldPeriod) = (standby, n);
            }
        }
        emit PeriodPaid(n, d, standby, byCredit);
        _pushOwed(to);
    }

    // ------------------------------------------------------------------
    // s7: amendments
    // ------------------------------------------------------------------

    /// Registers the next link of the chain under both sides' consent to its digest: the refusals of
    /// amendment/1 s5 a contract can see, then each side's net pulled from its fund or sent back to it, the
    /// escrow settled to the new targets, and periodic items in force from the next period.
    function register(Amendment calldata a, bytes calldata sigServing, bytes calldata sigPaying) external live {
        if (_stopped()) revert WrongPhase();
        uint256 rows = servingRowBy == 0 ? 2 : 1;
        MiknahVerifier.Head memory h = MiknahVerifier.Head({
            hash: headHash,
            seq: headSeq,
            dues: dues,
            ownSum: ownSum,
            ownCount: _own.length,
            payingTotal: deposit + reserve + rows * _lf,
            servingTotal: bond + (servingRowBy == 1 ? _lf : 0),
            period: period,
            inAdvance: inAdvance,
            servingRowBy: servingRowBy,
            premiumBps: premiumBps,
            feeBps: feeBps,
            feeFixed: feeFixed,
            feeMin: feeMin,
            feeMax: feeMax,
            cap: _cap
        });
        MiknahVerifier.Link memory k =
            abi.decode(_verify(abi.encodeCall(MiknahVerifier.amend, (h, a))), (MiknahVerifier.Link));
        bytes32 d = _digest(k.structHash);
        _verify(
            abi.encodeWithSelector(
                MiknahVerifier.consents2.selector, _logic, msg.sender, servingKey, d, sigServing, payingKey, d, sigPaying
            )
        );
        // periodic items count from the period after this one
        uint64 from = _periodAt(block.timestamp) + 1;
        if (k.dues != dues) {
            Step storage last = _steps[_steps.length - 1];
            if (last.from == from) {
                last.dues = k.dues;
            } else {
                // the sum of the periods before the new step is kept with it (s7)
                (uint256 lo, uint256 hi) = _baseBefore(from);
                _sums.push(Sum({lo: lo, hi: uint64(hi)}));
                _steps.push(Step({from: from, dues: k.dues}));
            }
        }
        for (uint256 i = 0; i < a.items.length; i++) {
            Item calldata it = a.items[i];
            if (it.form == 2) _own.push(Own({amount: uint256(it.amount), period: it.period, start: _sat64(_periodStart(from))}));
        }
        // each side's net: what it brings from its fund, what goes back to it
        _pullFrom(1, k.payingIn);
        _pullFrom(0, k.servingIn);
        (deposit, depositTarget, reserve) = (k.deposit, k.deposit, k.reserve);
        (bond, bondTarget) = (a.bond, a.bond);
        (rowPaying, rowServing, _lf) = (k.lf, k.lf, k.lf);
        (headHash, headSeq, notice, dues, ownSum) = (a.amendmentHash, a.seq, a.notice, k.dues, k.ownSum);
        (address pf, address sf) = (_fund(1), _fund(0));
        _credit(1, pf, k.payingOut);
        _credit(0, sf, k.servingOut);
        // the link's one-time sum: credited now, or held until its second
        if (k.once != 0) {
            if (k.onceAt <= block.timestamp) {
                _creditOnce(k.once, k.onceToServing);
            } else {
                onceHeld += k.once;
                _once.push(Once({amount: k.once, at: k.onceAt, toServing: k.onceToServing}));
            }
        }
        emit Registered(a.seq, a.amendmentHash, k.dues, k.dues + k.ownSum);
        _pushOwed(pf);
        _pushOwed(sf);
        _pushOwed(_payout());
    }

    function _creditOnce(uint256 amount, bool toServing) internal {
        if (toServing) _credit(0, _payout(), amount);
        else _credit(1, _fund(1), amount);
    }

    /// Anyone, from its second on: a held one-time sum is credited to the side it is for. It needs no live
    /// contract: the sum was paid in when its link was registered.
    function claimOnce(uint256 i) external nonReentrant {
        Once storage o = _once[i];
        uint256 amount = o.amount;
        if (amount == 0 || block.timestamp < o.at) revert NotYet();
        o.amount = 0;
        onceHeld -= amount;
        _creditOnce(amount, o.toServing);
        emit OnceCredited(i, amount, o.toServing);
        _pushOwed(o.toServing ? _payout() : _fund(1));
    }

    // ------------------------------------------------------------------
    // s8: the claims machine
    // ------------------------------------------------------------------

    /// Files one claim for each (type, rung) pair, each under the consent of the side its type names; all of
    /// them or none. The first filing of a running term stops it at the period running.
    function fileClaim(uint8[] calldata types_, uint8[] calldata rungs, bytes[] calldata sigs) external live {
        _party();
        uint256 n = types_.length;
        if (n == 0 || rungs.length != n || sigs.length != n) revert BadClaim();
        for (uint256 k = 0; k < n; k++) {
            if (types_[k] >= _types.length) revert BadClaim();
            TypeRec storage t = _types[types_[k]];
            if (rungs[k] == 0 || rungs[k] >= t.ladder.length) revert RungOutOfRange();
            if (t.filed) revert TypeFiled();
            if (_stopped() && block.timestamp > uint256(tStop) + t.claimWindow) revert WindowClosed();
            _consent(_key(t.claimant), _digest(keccak256(abi.encode(TH_FILE, uint256(types_[k]), uint256(rungs[k])))), sigs[k]);
            _stopNow(1);
            t.filed = true;
            uint32 i = uint32(_claims.length);
            Claim storage c = _claims.push();
            (c.ctype, c.rung, c.step) = (types_[k], rungs[k], 1);
            c.respondBy = uint64(block.timestamp) + responseWindow;
            c.demand = _rungAmount(t, rungs[k]);
            openClaims++;
            emit ClaimFiled(i, types_[k], rungs[k], c.demand);
            if (_judgeStands()) _openClaimSeat(i);
        }
    }

    function _open(uint64 claim, uint8 step) internal view returns (Claim storage c, TypeRec storage t) {
        if (claim >= _claims.length) revert BadClaim();
        c = _claims[claim];
        if (c.step != step) revert NotOpen();
        t = _types[c.ctype];
    }

    /// The respondent pays what the rung filed comes to on the state found, at most the demand, from its fund to
    /// the claimant; the claim ends `paid`.
    function respondPay(uint64 claim, bytes calldata sig) external live {
        _party();
        (Claim storage c, TypeRec storage t) = _open(claim, 1);
        if (block.timestamp > c.respondBy) revert WindowClosed();
        uint8 respondent = 1 - t.claimant;
        _consent(_key(respondent), _digest(keccak256(abi.encode(TH_PAY, uint256(claim)))), sig);
        // the amount of the rung filed on the state the call finds, at most the demand: what was settled since
        // the filing is not paid again
        uint256 amount = _rungAmount(t, c.rung);
        if (amount > c.demand) amount = c.demand;
        _pullFrom(respondent, amount);
        if (t.claimant == 0) _credit(0, _payout(), amount);
        else _credit(1, _fund(1), amount);
        (, uint256 standby) = _endAmounts(c, c.rung);
        _paidBy(t.ladder[c.rung], amount);
        _endClaim(uint32(claim), 1, c.rung, 0, standby, 0);
    }

    /// The respondent contests: its litigation fee is locked from its row, and the claimant's follow-up window
    /// opens. On a contract with no judge the claim ends at once at its default rung (s6).
    function contest(uint64 claim, bytes calldata sig) external live {
        _party();
        (Claim storage c, TypeRec storage t) = _open(claim, 1);
        if (block.timestamp > c.respondBy) revert WindowClosed();
        uint8 respondent = 1 - t.claimant;
        _consent(_key(respondent), _digest(keccak256(abi.encode(TH_CONTEST, uint256(claim)))), sig);
        if (_noJudge) {
            _endByDefault(uint32(claim));
            return;
        }
        c.lfRespondent = _lock(respondent, c.demand);
        c.step = 2;
        c.followBy = uint64(block.timestamp) + followUpWindow;
        if (c.seat != 0) {
            SeatRec storage s = _seats[c.seat - 1];
            (s.windowStart, s.windowEnd) = (uint64(block.timestamp), c.followBy);
        }
        emit ClaimContested(claim, c.lfRespondent);
    }

    /// The claimant follows up: its litigation fee is locked from its row and the claim waits for the ruling;
    /// its seat, where it has one, turns `disputed` under the ruling window.
    function followUp(uint64 claim, bytes calldata sig) external live {
        _party();
        (Claim storage c, TypeRec storage t) = _open(claim, 2);
        if (block.timestamp > c.followBy) revert WindowClosed();
        _consent(_key(t.claimant), _digest(keccak256(abi.encode(TH_FOLLOW, uint256(claim)))), sig);
        if (_noJudge) {
            _endByDefault(uint32(claim));
            return;
        }
        c.lfClaimant = _lock(t.claimant, c.demand);
        c.step = 3;
        if (c.seat != 0) {
            SeatRec storage s = _seats[c.seat - 1];
            s.state = 1;
            (s.windowStart, s.windowEnd) = (uint64(block.timestamp), uint64(block.timestamp) + rulingWindow);
        }
        emit ClaimFollowedUp(claim, c.lfClaimant);
    }

    /// Locks a side's litigation fee for one claim, priced on the demand: from its row, and what the row lacks
    /// from its fund, under the consent the caller has just tested.
    function _lock(uint8 side, uint256 demand) internal returns (uint256 fee) {
        fee = _fee(demand);
        uint256 row = side == 0 ? rowServing : rowPaying;
        if (row < fee) {
            _pullFrom(side, fee - row);
            row = fee;
        }
        if (side == 0) rowServing = row - fee;
        else rowPaying = row - fee;
        locked += fee;
    }

    /// Both sides settle a claim at `amount`, no more than the demand and no more than the rung filed still comes
    /// to on the state the call finds: executed against the respondent's part of the escrow, as far as it reaches.
    function settle(uint64 claim, uint256 amount, uint256 expiry, bytes calldata sigServing, bytes calldata sigPaying)
        external
        live
    {
        _party();
        if (claim >= _claims.length) revert BadClaim();
        Claim storage c = _claims[claim];
        if (c.step == 0 || c.step > 3) revert NotOpen();
        if (block.timestamp > expiry) revert SettleExpired();
        if (amount > c.demand) revert BadClaim();
        bytes32 d = _digest(keccak256(abi.encode(TH_SETTLE, uint256(claim), amount, expiry)));
        _verify(
            abi.encodeWithSelector(
                MiknahVerifier.consents2.selector, _logic, msg.sender, servingKey, d, sigServing, payingKey, d, sigPaying
            )
        );
        // what was collected since the two sides signed is not collected again: the rung filed, on the state found,
        // bounds the sum as it bounds every other end of a claim (s8)
        (uint256 most, uint256 standby) = _endAmounts(c, c.rung);
        _endClaim(uint32(claim), 4, c.rung, amount < most ? amount : most, standby, 0);
    }

    /// Anyone: the clocks of one claim (s8), and on a contract with no judge the default rung of a contested one.
    function advanceClaim(uint64 claim) external live {
        if (claim >= _claims.length) revert BadClaim();
        if (!_stepClaim(uint32(claim))) revert NotYet();
    }

    // ------------------------------------------------------------------
    // s10: notice and release
    // ------------------------------------------------------------------

    /// Either side gives notice: the period running and `notice` more are the term's last.
    function terminate(uint8 by, bytes calldata sig) external live {
        _party();
        if (by > 1 || lastSet) revert WrongPhase();
        _consent(_key(by), _digest(keccak256(abi.encode(TH_TERMINATE))), sig);
        lastSet = true;
        lastPeriod = _periodAt(block.timestamp) + notice;
        tStop = _sat64(_periodStart(uint256(lastPeriod) + 1));
        emit Noticed(by, lastPeriod);
    }

    /// Releases the escrow and ends the contract. Anyone, once the term has stopped, no claim is open, and every
    /// claim type has been filed or its window has run out; before that, under both sides' consent to Release(),
    /// sent by a side whose own claims are the only ones open, each of them ending settled at nothing.
    function release(bytes calldata sigServing, bytes calldata sigPaying) external live {
        bool due = openClaims == 0 && _stopped();
        for (uint256 i = 0; due && i < _types.length; i++) {
            TypeRec storage t = _types[i];
            if (!t.filed && block.timestamp <= uint256(tStop) + t.claimWindow) due = false;
        }
        if (!due) {
            _party();
            bytes32 d = _digest(keccak256(abi.encode(TH_RELEASE)));
            _verify(
                abi.encodeWithSelector(
                    MiknahVerifier.consents2.selector, _logic, msg.sender, servingKey, d, sigServing, payingKey, d, sigPaying
                )
            );
            // a claim still open ends here, settled at nothing, only by its own claimant's call: a consent to
            // Release() given at some earlier time reaches no claim of the side that gave it
            uint8 side = msg.sender == _cur(servingKey) ? 0 : 1;
            for (uint256 i = 0; i < _claims.length; i++) {
                Claim storage c = _claims[i];
                if (c.step != 0 && c.step < 4) {
                    if (_types[c.ctype].claimant != side) revert NotOpen();
                    (, uint256 standby) = _endAmounts(c, c.rung);
                    _endClaim(uint32(i), 4, c.rung, 0, standby, 0);
                }
            }
        }
        _release();
    }
}
