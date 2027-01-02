// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

import {IGaleedVenue} from "./IGaleedVenue.sol";
import {MiknahStore} from "./MiknahStore.sol";
import {Rung} from "./interfaces.sol";

/// The bench module of the MIKNAH standard (docs/miknah-standard-v1.md, s1):
/// the members of galeed.venue/1 by which a seat ends or is measured (`rule`,
/// `resign`, `advance`, `outcomeOf`, `advanceOf`), `sweep`, and the read-only
/// views of the contract's state (s12), run by
/// `delegatecall` from the logic on the instance's own storage. Deployed once
/// per chain through the public CREATE2 deployer under the salt
/// keccak256("miknah/1/bench") and designated by code. It holds no storage
/// and no money of its own; the signatures are the interface's, so the logic
/// hands each call's calldata on unchanged.
contract MiknahBench is MiknahStore {
    /// venue/1 s2.12: the ruling at `rung` on a claim's seat in flight, the contest and the follow-up taken as
    /// made and each side's fee locked at the claim's price; and on a ruled seat the ruling it took. The standby
    /// fee an end pays over the periods it writes off is credited on the standing seat (s9) and is no part of
    /// this seat's report.
    function outcomeOf(bytes32 id, uint64 seat, uint64 rung, bytes calldata extra) external view returns (IGaleedVenue.Outcome memory o) {
        SeatRec storage s = _seatChecked(id, seat);
        if (s.claim == 0) revert NotOpen();
        Claim storage c = _claims[s.claim - 1];
        if (rung > c.rung) revert RungOutOfRange();
        if (extra.length != 0) revert ExtraNotEmpty();
        TypeRec storage t = _types[c.ctype];
        uint256 amount;
        uint256 ruling;
        if (s.state <= 1) {
            (amount,) = _endAmounts(c, rung);
            // the bearer's fee as locked, or, where its contest or follow-up is still to come, at the claim's price
            bool fromClaimant = t.ladder[rung].feeBearer == 0;
            if (fromClaimant ? c.step < 3 : c.step < 2) ruling = _fee(c.demand);
            else ruling = fromClaimant ? c.lfClaimant : c.lfRespondent;
        } else if (s.state == 2 && rung == c.ruledRung) {
            (amount, ruling) = (c.executed, c.ruling);
        } else {
            revert NotOpen();
        }
        o.state = 2;
        o.shares = new uint256[](2);
        o.rulingFeeFrom = new uint256[](2);
        o.shares[t.claimant] = amount;
        o.rulingFee = ruling;
        // the role that bears the fee: the claimant's where the rung says 0, the respondent's where it says 1
        o.rulingFeeFrom[t.ladder[rung].feeBearer == 0 ? t.claimant : 1 - t.claimant] = ruling;
    }

    /// venue/1 s2.12: what `advance` does by the named seat's own clock, on the state the call finds.
    function advanceOf(bytes32 id, uint64 seat) external view returns (IGaleedVenue.Outcome memory o) {
        SeatRec storage s = _seatChecked(id, seat);
        uint8 k = _due(seat);
        o.shares = new uint256[](2);
        o.rulingFeeFrom = new uint256[](2);
        o.state = k == 0 ? s.state : (k == 4 ? 4 : 5);
        if (k == 2 || k == 3) {
            Claim storage c = _claims[s.claim - 1];
            (uint256 amount,) = _endAmounts(c, k == 2 ? c.rung : 0);
            o.shares[_types[c.ctype].claimant] = amount;
        }
    }

    /// What `advance` does by the named seat's own clock (s3): 0 nothing; 1 an offer that expired; 2 a response
    /// window that ran out (the rung filed is executed); 3 a follow-up window that ran out (the claim ends with
    /// nothing); 4 a ruling window that ran out (the seat lapses and its judge leaves the contract).
    function _due(uint64 seat) internal view returns (uint8) {
        SeatRec storage s = _seats[seat];
        if (s.state > 1 || s.windowEnd == 0 || block.timestamp <= s.windowEnd) return 0;
        if (s.claim == 0) return 1;
        if (s.state == 1) return 4;
        return _claims[s.claim - 1].step == 1 ? 2 : 3;
    }

    /// venue/1 s2.9: the ruling on a claim's seat, with the judgment entry's bytes; a rung up to the one filed.
    function rule(bytes32 id, uint64 seat, bytes32 entryId, uint64 rung, bytes calldata entry, bytes calldata extra)
        external
        nonReentrant
    {
        SeatRec storage s = _seatChecked(id, seat);
        _direct(s);
        if (s.state != 1) revert NotOpen();
        if (block.timestamp > s.windowEnd) revert WindowClosed();
        uint32 i = s.claim - 1;
        Claim storage c = _claims[i];
        if (rung > c.rung) revert RungOutOfRange();
        if (extra.length != 0) revert ExtraNotEmpty();
        if (sha256(entry) != entryId) revert EntryMismatch();
        s.state = 2;
        emit IGaleedVenue.Anchored(msg.sender, entryId, entry);
        (uint256 amount, uint256 standby) = _endAmounts(c, rung);
        _endClaim(i, 3, uint8(rung), amount, standby, _types[c.ctype].ladder[rung].feeBearer == 0 ? 1 : 2);
    }

    /// venue/1 s2.10: the one exit, with the resignation entry's bytes. While activating, a decline of the
    /// standing seat voids the contract or leads to the next draw (s5); after activation the judge leaves the
    /// whole contract (s3) and a draw is armed or the contract has no judge (s4, s6). No party's money moves.
    function resign(bytes32 id, uint64 seat, bytes32 entryId, bytes calldata entry) external nonReentrant {
        SeatRec storage s = _seatChecked(id, seat);
        _direct(s);
        if (s.state > 1) revert NotOpen();
        // an accepted seat past its window has only the clock's outcome (advance); declining a stale offer stays open
        if (s.accepted != 0 && s.windowEnd != 0 && block.timestamp > s.windowEnd) revert WindowClosed();
        if (sha256(entry) != entryId) revert EntryMismatch();
        s.state = 3;
        emit IGaleedVenue.Anchored(msg.sender, entryId, entry);
        _seatEnded(seat);
    }

    /// venue/1 s2.11: the clocks of one seat, by anyone; nothing due, nothing changed. The ruling window's lapse
    /// moves no party's money (s6).
    function advance(bytes32 id, uint64 seat) external nonReentrant {
        if (_phase == 0 || id != caseId || !_isInstance(id)) return;
        if (seat < _seats.length) {
            uint8 k = _due(seat);
            if (k == 1) {
                _seats[seat].state = 5;
                _seatEnded(seat);
            } else if (k == 2 || k == 3) {
                _stepClaim(_seats[seat].claim - 1);
            } else if (k == 4) {
                _seats[seat].state = 4;
                _seatEnded(seat);
            }
        }
        // the venue's other clock: while activating, a draw nobody made, by its deadline (the block after the
        // arming excepted) or by the loss of its seed
        if (pendingDraw && _phase == 1 && block.number > drawBlock + 1
                && (block.timestamp > drawDeadline || block.number > drawBlock + 256)) {
            _void();
        }
    }

    /// A seat left flight by its judge's act or silence: while activating, the standing seat's end voids the
    /// contract or leads to the next draw; after activation the judge has left the contract.
    function _seatEnded(uint64 seat) internal {
        if (_phase == 1) {
            standing = 0;
            if (guild == address(0)) _void();
            else _afterOfferEnded();
        } else {
            _judgeLeft(seat);
        }
    }

    /// While activating, after an unaccepted standing seat ended on the guild track: a draw is armed, or the
    /// contract is void (three seats opened, or, where the frozen record names no router, the pool exhausted).
    function _afterOfferEnded() internal {
        if (_seats.length >= 3 || (_router == address(0) && _seats.length >= panelSize)) _void();
        else _armDraw();
    }

    /// Anyone (s9): pushes what `who` is owed (a party's fund or payout, or a seat with a registered payout); a
    /// token that is not the contract's, and after the end a stray of the contract's token, go to the paying
    /// side's fund. On a contract with no judge the dues that have fallen due are paid first (s6).
    function sweep(address who, address token_) external nonReentrant {
        if (_phase == 0) revert WrongPhase();
        _payOverdue();
        _settleStandby();
        if (token_ != _token) {
            uint256 foreign = _balance(token_);
            if (foreign != 0) {
                uint256 keep = _balance(_token);
                address pf = _fund(1);
                uint256 d = _transfer(token_, pf, foreign, 0);
                if (_balance(_token) < keep) revert NotForeign();
                if (d != 0) emit Swept(pf, token_, d);
            }
            return;
        }
        if (_phase == 3) {
            uint256 stray = _stray();
            if (stray != 0) _credit(1, _fund(1), stray);
        }
        uint256 o = _owed[who][token_];
        if (o != 0) {
            _owed[who][token_] = 0;
            uint256 sent = _transfer(token_, who, o, 0);
            uint256 d = sent < o ? sent : o;
            _owed[who][token_] = o - d;
            if (d != 0) {
                unpaid -= d;
                emit Swept(who, token_, d);
            }
        }
        uint256 c = _claimable[who][token_];
        address p = _payoutOf[who];
        if (c != 0 && p != address(0)) {
            _claimable[who][token_] = 0;
            uint256 sent = _transfer(token_, p, c, 0);
            uint256 d = sent < c ? sent : c;
            _claimable[who][token_] = c - d;
            if (d != 0) {
                unpaid -= d;
                emit Swept(who, token_, d);
            }
        }
    }

    /// What period `n` costs and when: its dues, the standby fee over them, and the second they fall due.
    function dueOf(uint64 n) external view returns (uint256 d, uint256 standby, uint256 dueAt) {
        if (_phase < 2) revert WrongPhase();
        d = _duesOf(n, n);
        return (d, _mulDiv(d, premiumBps), _dueTime(n));
    }

    // ------------------------------------------------------------------
    // views beyond the interface (s12)
    // ------------------------------------------------------------------

    function status() external view returns (Status memory) {
        return Status(
            _phase, _terminal, _noJudge, t0, lastSet, lastPeriod, tStop, settled, openClaims, standing, _seats.length,
            _claims.length, pendingDraw, drawBlock, drawDeadline, paidThrough, heldPeriod
        );
    }

    function escrow() external view returns (Escrow memory) {
        return Escrow(
            deposit, reserve, bond, rowPaying, rowServing, _lf, depositTarget, bondTarget, locked, onceHeld, standbyHeld, unpaid
        );
    }

    /// The chain's end: the last link's hash (the terms' hash before any), its number, the base dues, the dues
    /// counted with own-period items, and the notice.
    function head() external view returns (bytes32 hash, uint32 seq, uint256 dues_, uint256 counted, uint32 notice_) {
        return (headHash, headSeq, dues, dues + ownSum, notice);
    }

    function claimOf(uint64 claim) external view returns (Claim memory) {
        return _claims[claim];
    }

    function typeOf(uint8 i)
        external
        view
        returns (uint8 claimant, uint32 claimWindow, uint8 noJudgeRung, bool filed, bytes32 classHash, Rung[] memory ladder)
    {
        TypeRec storage t = _types[i];
        return (t.claimant, t.claimWindow, t.noJudgeRung, t.filed, t.classHash, t.ladder);
    }

    /// The own-period items, the steps of the base dues, and the one-time sums held.
    function items() external view returns (Own[] memory own, Step[] memory steps, Once[] memory once) {
        return (_own, _steps, _once);
    }

    /// The panel frozen at activation (s4).
    function panel() external view returns (address root, uint256 index, bytes32 hash, uint256 size, address router) {
        return (_root, panelIndex, panelHash, panelSize, _router);
    }

    /// What the contract has credited over its life: to the serving side, to the paying side, to seats.
    function paidOut() external view returns (uint256, uint256, uint256) {
        return (_paidOut[0], _paidOut[1], _paidOut[2]);
    }
}
