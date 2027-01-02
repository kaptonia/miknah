// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, Rung} from "../src/interfaces.sol";

/// SEC, round A5: every end a claim can come to, on every state the money can have been brought to since the
/// filing, against the figure worked out from the views by the table of s8. The claim under test is claim 0.
contract SECa5Ends is SECa5Kit {
    // the ends
    uint256 internal constant PAID = 0;
    uint256 internal constant SILENCE = 1;
    uint256 internal constant SILENCE_BY_SEAT = 2;
    uint256 internal constant LAPSE = 3;
    uint256 internal constant RULED_0 = 4; // and the rungs after it up to RULED_0 + 3
    uint256 internal constant SETTLED = 8;
    uint256 internal constant DEFAULT = 9; // by advanceClaim, once the judge has gone
    uint256 internal constant DEFAULT_BY_CONTEST = 10;
    uint256 internal constant DEFAULT_BY_FOLLOWUP = 11;
    uint256 internal constant GIVEN_UP = 12;
    uint256 internal constant ENDS = 13;

    uint256 internal agreed;
    uint8 internal claimant;
    uint256 internal want;
    uint256 internal wantPulled;
    uint8 internal wantOutcome;
    uint8 internal wantRung;
    uint256 internal before;
    uint256 internal wantJudge; // the standby fee over the periods written off, and the ruling fee
    uint256 internal judgeBefore;
    uint256 internal reached; // how many pairs of a state and an end were run

    function setUp() public {
        _kit();
        (cfg.depositPeriods, cfg.depositExtra) = (5, 1000 ether);
    }

    // ---- the claim types ----

    function _serving() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        Rung[] memory l = new Rung[](4);
        l[1] = rung(5000, 0, 0, 0, 0, 0, 0);
        l[2] = rung(10000, 0, 0, 0, 0, 0, 1);
        l[3] = rung(10000, 10000, 1, 1000, 0, 7 ether, 1);
        cts[0] = _type(0, "the claim under test", 2, l);
        cts[1] = _type(0, "the dues once more", 1, _two(rung(10000, 0, 0, 0, 0, 1 ether, 1)));
        cts[2] = _type(0, "the whole deposit", 1, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
        cts[3] = _type(1, "the whole bond", 0, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
    }

    function _paying() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        Rung[] memory l = new Rung[](4);
        l[1] = rung(0, 0, 0, 0, 5000, 0, 0);
        l[2] = rung(0, 0, 0, 0, 10000, 0, 1);
        l[3] = rung(0, 0, 1, 1000, 10000, 7 ether, 1);
        cts[0] = _type(1, "the claim under test", 2, l);
        cts[1] = _type(1, "the dues ahead once more", 1, _two(rung(0, 0, 0, 0, 10000, 1 ether, 1)));
        cts[2] = _type(1, "the whole bond", 1, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
        cts[3] = _type(0, "the dues", 1, _two(rung(10000, 0, 0, 0, 0, 0, 1)));
    }

    // ---- the states ----

    /// What has happened to the money since claim 0 was filed; claim 1 is the same side's on the same dues, claim 2
    /// its claim on the whole of the respondent's part of the escrow.
    function _state(uint256 s) internal {
        if (s == 1) _payNext();
        if (s == 2) while (bn.status().settled <= bn.status().lastPeriod) _payNext();
        if (s == 3) _byRespondent(1); // the other claim paid in full
        if (s == 4) _bySettlement(1, 60 ether); // the other settled for a part, the dues marked
        if (s == 5) _bySettlement(1, 0); // the other settled at nothing, the dues written off
        if (s == 6) _bySettlement(2, type(uint256).max); // the escrow taken whole by the third
        if (s == 7) _bySettlement(2, bn.claimOf(2).demand - 3 ether); // all but three of it
    }

    function _payNext() internal {
        _pay(bn.status().settled);
    }

    function _byRespondent(uint64 c) internal {
        _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.respondPay, (c, "")), "the other claim answered");
    }

    function _bySettlement(uint64 c, uint256 v) internal {
        uint256 d = bn.claimOf(c).demand;
        _must(_side(claimant), _settleData(claimant, c, v < d ? v : d, FOREVER), "the other claim settled");
    }

    // ---- the ends ----

    function _part() internal view returns (uint256) {
        MiknahStore.Escrow memory e = bn.escrow();
        return claimant == 0 ? e.deposit : e.bond;
    }

    function _min(uint256 a, uint256 b) internal pure returns (uint256) {
        return a < b ? a : b;
    }

    /// The figure of s8: the rung's measure on this state, by the demand, by the respondent's part of the escrow.
    function _figure(uint256 r) internal view returns (uint256) {
        return _min(_min(_measure(0, r), bn.claimOf(0).demand), _part());
    }

    /// Brings claim 0 to the last step before end `k`, the judge gone where the end needs it gone.
    function _approach(uint256 k) internal {
        if (k == LAPSE || (k >= RULED_0 && k <= DEFAULT) || k == DEFAULT_BY_FOLLOWUP) {
            _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        }
        if (k >= RULED_0 && k <= DEFAULT) _must(_side(claimant), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        if (k == DEFAULT || k == DEFAULT_BY_CONTEST || k == DEFAULT_BY_FOLLOWUP) {
            _resign(0);
            // what has fallen due is paid by the first call that comes, so that the views show the state found
            _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "sweep");
        }
    }

    function _expect(uint256 k) internal {
        (want, wantPulled, wantRung) = (0, 0, 3);
        if (k == PAID) (wantPulled, wantOutcome) = (_min(_measure(0, 3), bn.claimOf(0).demand), 1);
        if (k == SILENCE || k == SILENCE_BY_SEAT) (want, wantOutcome) = (_figure(3), 2);
        if (k == LAPSE) (wantOutcome, wantRung) = (5, 0);
        if (k >= RULED_0 && k < SETTLED) (want, wantOutcome, wantRung) = (_figure(k - RULED_0), 3, uint8(k - RULED_0));
        if (k == SETTLED) (want, wantOutcome) = (_min(agreed, _figure(3)), 4);
        if (k >= DEFAULT && k <= DEFAULT_BY_FOLLOWUP) (want, wantOutcome, wantRung) = (_figure(2), 6, 2);
        if (k == GIVEN_UP) wantOutcome = 4;
        (judgeBefore, wantJudge) = (_judgeHas(), 0);
        if (bn.claimOf(0).seat == 0) return;
        // s8: one per cent of the unsettled dues out of the reserve, the same at every end; and the fee of the
        // demand from the side the rung ruled names, both sides having locked the same
        if (claimant == 0) wantJudge = _min(_left() / 100, bn.escrow().reserve);
        if (k >= RULED_0 && k < SETTLED) wantJudge += bn.claimOf(0).demand / 10;
    }

    function _run(uint256 k) internal {
        if (k == PAID) _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.respondPay, (0, "")), "respond");
        if (k == SILENCE) _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        if (k == SILENCE_BY_SEAT) _must(STRANGER, abi.encodeCall(Miknah.advance, (id, uint64(bn.claimOf(0).seat) - 1)), "silence");
        if (k == LAPSE) _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "lapse");
        if (k >= RULED_0 && k < SETTLED) _rule(uint64(bn.claimOf(0).seat) - 1, uint64(k - RULED_0));
        if (k == SETTLED) _must(_side(claimant), _settleData(claimant, 0, agreed, FOREVER), "settle");
        if (k == DEFAULT) _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "default");
        if (k == DEFAULT_BY_CONTEST) _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        if (k == DEFAULT_BY_FOLLOWUP) _must(_side(claimant), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        if (k == GIVEN_UP) _giveUp();
    }

    /// The claimant's own call, its own claims alone being open.
    function _giveUp() internal {
        bytes memory w = sign(claimant == 0 ? PAYING_PK : SERVING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
        _must(_side(claimant), abi.encodeCall(MiknahTerm.release, (claimant == 0 ? bytes("") : w, claimant == 0 ? w : bytes(""))), "release");
    }

    function _has() internal view returns (uint256) {
        return claimant == 0 ? _servingHas() : _payingHas();
    }

    function _ended(uint256 k) internal {
        reached++;
        MiknahStore.Claim memory c = bn.claimOf(0);
        assertEq(c.step, 4);
        assertEq(c.outcome, wantOutcome, "the outcome");
        assertEq(c.ruledRung, wantRung, "the rung");
        assertEq(c.executed, want, "executed out of the escrow");
        assertEq(c.lfClaimant + c.lfRespondent + c.seat, 0, "nothing left on the claim");
        assertEq(_judgeHas() - judgeBefore, wantJudge, "what the judge has of it");
        if (k != GIVEN_UP) {
            assertEq(_has() - before, want + wantPulled, "what the claimant has of it");
            // the dues the rung filed counts are marked, whatever was moved
            MiknahStore.Status memory s = bn.status();
            if (claimant == 0) assertEq(s.settled, s.lastPeriod + 1, "the dues are done with");
            else assertTrue(_countedOnce(), "the dues ahead are counted");
            _again(s.settled);
        }
        _solvent();
    }

    /// None of the ways the dues are collected takes them a second time.
    function _again(uint64 n) internal {
        // the last period not paid yet: it is owed still, and once paid it is counted ahead by no claim
        if (n <= bn.status().lastPeriod) _pay(n);
        else _refused(PAYING, abi.encodeCall(MiknahTerm.pay, (n)), MiknahStore.BadPeriod.selector, "pay");
        assertEq(_measure(0, 2), 0, "the dues count no more in any rung");
        uint256 b = _has();
        MiknahStore.Claim memory o = bn.claimOf(1);
        if (o.step < 4) {
            _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.respondPay, (1, "")), "the other claim on the same dues");
            assertEq(_has() - b, 1 ether, "its fixed part alone");
        }
    }

    // ---- the table ----

    function _setServing() internal {
        claimant = 0;
        _open(_serving());
        _wait(3 * uint256(PERIOD) - 1 days);
        for (uint8 i = 0; i < 3; i++) _file(0, i, i == 0 ? 3 : 1);
        // 300 owed, 100 of notice, 100 for one period, 150 of the deposit's target of 1,500, 7
        assertEq(bn.claimOf(0).demand, 657 ether, "the demand, by hand");
    }

    function _setPaying(bool paidFirst) internal {
        (claimant, cfg.adv, cfg.bond) = (1, true, 600 ether);
        _open(_paying());
        if (paidFirst) _pay(0);
        _wait(1 days);
        for (uint8 i = 0; i < 3; i++) _file(1, i, i == 0 ? 3 : 1);
        // 100 for one period, 60 of the bond's target of 600, 100 paid ahead, 7
        assertEq(bn.claimOf(0).demand, paidFirst ? 267 ether : 167 ether, "the demand, by hand");
    }

    function _pair(uint256 s, uint256 k) internal {
        uint256 snap = vm.snapshotState();
        // the other claims move first where the end needs no answer inside the response window
        _state(s);
        _approach(k);
        if (k == SILENCE || k == SILENCE_BY_SEAT || k == LAPSE) {
            // the claims still waiting run out in the same second; claim 0 is ended first
            _wait(7 days + 1);
        }
        before = _has();
        _expect(k);
        if (k == GIVEN_UP) want = 0;
        _runExt(k);
        // on silence the other claims' windows have run out as well, and nobody can answer them any more
        if (k == SILENCE || k == SILENCE_BY_SEAT || k == LAPSE) _endedLate();
        else _ended(k);
        uint256 r = reached;
        vm.revertToStateAndDelete(snap);
        reached = r;
    }

    function _runExt(uint256 k) internal {
        _run(k);
    }

    function _endedLate() internal {
        reached++;
        MiknahStore.Claim memory c = bn.claimOf(0);
        assertEq(c.outcome, wantOutcome, "the outcome");
        assertEq(c.ruledRung, wantRung, "the rung");
        assertEq(c.executed, want, "executed out of the escrow");
        assertEq(_has() - before, want, "what the claimant has of it");
        assertEq(_judgeHas() - judgeBefore, wantJudge, "what the judge has of it");
        assertEq(_measure(0, 2), 0, "the dues count no more in any rung");
        MiknahStore.Status memory s = bn.status();
        if (s.settled > s.lastPeriod) {
            _refused(PAYING, abi.encodeCall(MiknahTerm.pay, (s.settled)), MiknahStore.BadPeriod.selector, "pay");
        }
        if (bn.claimOf(1).step < 4) {
            uint256 b = _has();
            uint256 left = _min(1 ether, _part());
            _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "the other, by silence");
            assertEq(_has() - b, left, "its fixed part alone");
        }
        _solvent();
    }

    function test_a5_everyEnd_onEveryState_theServingSidesClaim() public {
        _setServing();
        for (uint256 s = 0; s < 8; s++) {
            for (uint256 k = 0; k < ENDS; k++) {
                agreed = 400 ether;
                _pair(s, k);
                if (k == SETTLED) {
                    agreed = 657 ether; // the whole demand
                    _pair(s, k);
                    agreed = 1;
                    _pair(s, k);
                    agreed = 0;
                    _pair(s, k);
                }
            }
        }
        assertEq(reached, 8 * (ENDS + 3));
    }

    function test_a5_everyEnd_onEveryState_thePayingSidesClaim() public {
        _setPaying(true);
        for (uint256 s = 0; s < 8; s++) {
            if (s == 1 || s == 2) continue; // the one period begun is paid already
            for (uint256 k = 0; k < ENDS; k++) {
                agreed = 150 ether;
                _pair(s, k);
            }
        }
        assertEq(reached, 6 * ENDS);
    }

    /// The dues ahead paid after the filing: the demand was taken without them, and no end moves more than it.
    function test_a5_everyEnd_theDuesAheadPaidAfterTheFiling() public {
        _setPaying(false);
        for (uint256 k = 0; k < ENDS; k++) {
            agreed = 167 ether;
            _pair(0, k);
            _pair(1, k);
        }
        assertEq(reached, 2 * ENDS);
    }

    /// The judge gone and the overdue dues paid out of the deposit by the call itself, each end that can still be
    /// reached: what the call finds is the state after that payment.
    function test_a5_everyEnd_theOverdueDuesPaidByTheCallItself() public {
        _setServing();
        _wait(5 days); // a day into period 3: periods 0 and 1 have fallen due, the last one has not
        uint256[6] memory ks = [PAID, SILENCE, SETTLED, DEFAULT_BY_CONTEST, GIVEN_UP, LAPSE];
        for (uint256 j = 0; j < 6; j++) {
            uint256 k = ks[j];
            uint256 snap = vm.snapshotState();
            if (k == LAPSE) _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
            _resign(0);
            if (k == SILENCE || k == LAPSE) _wait(7 days + 1);
            agreed = 400 ether;
            uint256 s1 = vm.snapshotState();
            // the state found, shown by a call that does nothing else
            _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "sweep");
            _expect(k);
            uint256 overdue = 1 ether;
            (uint256 w, uint256 p) = (want, wantPulled);
            overdue = tok.balanceOf(SERVING_PAYOUT);
            vm.revertToState(s1);
            before = _has();
            _run(k);
            if (k != GIVEN_UP) assertEq(_has() - before, w + p + overdue, "the overdue dues, then the figure");
            assertEq(bn.claimOf(0).executed, w);
            _solvent();
            vm.revertToState(snap);
        }
    }
}
