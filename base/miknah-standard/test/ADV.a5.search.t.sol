// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA5Kit} from "./ADV.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A5, scripts 1, 3 and 4: every line of play of one side (alone, or with the named judge) up to a
/// depth, against another side that does what a careful party does after each move. The search keeps the best the
/// attacker comes out with over what is true: the dues of the term's periods and nothing else, every penalty and
/// every claim of a failure in these ladders being false.
contract AdvA5Search is AdvA5Kit {
    // who attacks, and what is in the drawer
    bool internal byServing;
    bool internal withJudge;
    bool internal paper; // the respondent signs a settlement of the first type's claim once it is followed up
    bool internal pays; // the paying side goes on paying what falls due after a claim stopped the term
    uint256 internal agreed; // the paper's sum: the dues unpaid when the claim was filed, and nothing for the notice
    /// What the paper brings over the truth, found by the search: the two periods' dues a second time.
    int256 internal constant TWICE = 200 ether;
    int256 internal best;
    uint256 internal bestLine;
    uint256 internal nodes;
    uint256 internal line;

    function setUp() public {
        setUpBase();
    }

    function _claimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        Rung[] memory a = new Rung[](3);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("unpaid"), 1, a);
        Rung[] memory b = new Rung[](2);
        b[1] = rung(5000, 0, 1, 0, 0, 0, 1);
        cts[1] = ClaimType(0, 30 days, keccak256("late"), 0, b);
        Rung[] memory c = new Rung[](2);
        c[1] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[2] = ClaimType(1, 30 days, keccak256("failure"), 0, c);
    }

    /// Dues of 100 every thirty days in arrears, due five days after; a deposit of six, a bond of 50, notice three.
    /// No premium and no fee, so that the figures are the claims' own. Two periods stand unpaid (a quarrel) and the
    /// third runs.
    function _open() internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (0, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.depositPeriods, t.offer.notice) = (6, 3);
        t.offer.claimTypes = _claimTypes();
        _papers(t, q);
        _count0();
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
    }

    // ---- the careful parties ----

    function _claimIx(uint8 ty) internal view returns (bool found, uint64 c) {
        uint256 n = bn.status().claims;
        for (uint64 i = 0; i < n; i++) if (bn.claimOf(i).ctype == ty) return (true, i);
    }

    function _reply() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.phase != 2) return;
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            uint8 side = ladders[c.ctype].claimant;
            bool theirs = (side == 0) == byServing;
            // the careful side contests every claim of the attacker's at once and follows its own up at once
            if (theirs && c.step == 1) _as(side == 0 ? _p() : _s(), abi.encodeCall(MiknahTerm.contest, (i, "")));
            if (!theirs && c.step == 2) _as(side == 0 ? _s() : _p(), abi.encodeCall(MiknahTerm.followUp, (i, "")));
        }
        if (!byServing) _servingFiles(s);
        if (byServing && pays && s.settled <= _cur() && !bn.status().noJudge) {
            (,, uint256 due) = bn.dueOf(s.settled);
            if (vm.getBlockTimestamp() + 2 days > due) _as(_p(), abi.encodeCall(MiknahTerm.pay, (s.settled)));
        }
        // a judge told of a settlement does not rule; an honest one otherwise gives the dues and refuses the rest
        if (!withJudge && !paper) _judges();
    }

    function _cur() internal view returns (uint64 n) {
        MiknahStore.Status memory s = bn.status();
        n = uint64((vm.getBlockTimestamp() - s.t0) / PERIOD);
        if (s.lastSet && s.lastPeriod < n) n = s.lastPeriod;
    }

    function _servingFiles(MiknahStore.Status memory s) internal {
        (bool found,) = _claimIx(0);
        if (!found && s.settled <= _cur()) {
            (,, uint256 due) = bn.dueOf(s.settled);
            if (s.lastSet || vm.getBlockTimestamp() > due) _as(_s(), _fileData(0, 1));
        }
    }

    function _judges() internal {
        MiknahStore.Status memory s = bn.status();
        for (uint64 i = 0; i < s.seats && bn.status().phase == 2; i++) {
            if (inst.seatOf(id, i).state != 1) continue;
            uint8 ty;
            for (uint64 k = 0; k < s.claims; k++) if (bn.claimOf(k).seat == i + 1) ty = bn.claimOf(k).ctype;
            _ruleOn(JUDGE_A, i, ty == 0 ? 1 : 0);
        }
    }

    // ---- the attacker's moves ----

    function _attack(uint256 a) internal returns (bool ok) {
        address me = byServing ? _s() : _p();
        if (a < 4) {
            // the three filings: rung 1 and rung 2 of the first type, the second type, or the paying side's
            if (byServing && a < 3) (ok,) = _as(me, _fileData(a == 2 ? 1 : 0, a == 1 ? 2 : 1));
            if (byServing && a < 2 && ok) agreed = _unpaid();
            if (byServing && a == 3) ok = _clocks(false, true);
            if (!byServing && a == 0) (ok,) = _as(me, _fileData(2, 1));
            if (!byServing && a == 1) (ok,) = _as(me, abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
            if (!byServing && a == 2) (ok,) = _as(me, abi.encodeCall(MiknahTerm.contest, (0, "")));
            if (!byServing && a == 3) (ok,) = _as(me, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        } else if (a == 4) {
            (ok,) = _as(me, abi.encodeCall(MiknahTerm.followUp, (0, "")));
            if (!ok) (ok,) = _as(me, abi.encodeCall(MiknahTerm.followUp, (1, "")));
        } else if (a == 5) {
            (bool f, uint64 c) = _claimIx(0);
            if (paper && f && agreed != 0 && bn.claimOf(c).step == 3) ok = _settleAt(c, agreed, me);
        } else if (a == 6) {
            ok = _toNextClock();
        } else if (a == 7) {
            (ok,) = _as(me, abi.encodeCall(MiknahTerm.terminate, (byServing ? 0 : 1, "")));
        } else if (a == 8) {
            ok = _clocks(true, !byServing);
        } else if (withJudge) {
            ok = _judgeMove(a - 9);
        }
    }

    function _unpaid() internal view returns (uint256 v) {
        MiknahStore.Status memory s = bn.status();
        for (uint256 n = s.settled; n <= s.lastPeriod; n++) v += _paperDues(n);
    }

    function _judgeMove(uint256 a) internal returns (bool ok) {
        if (a == 0) (ok,) = _resign(JUDGE_A, 0);
        else for (uint64 i = 0; i < bn.status().seats && !ok; i++) ok = _ruleOn(JUDGE_A, i, uint64(3 - a));
    }

    /// The first second after the nearest of the clocks that run.
    function _toNextClock() internal returns (bool) {
        MiknahStore.Status memory s = bn.status();
        uint256 t = vm.getBlockTimestamp();
        uint256 next = uint256(s.t0) + ((t - s.t0) / PERIOD + 1) * PERIOD;
        if (s.lastSet && t >= s.tStop) next = type(uint256).max;
        if (s.lastSet && s.tStop > t && s.tStop < next) next = s.tStop;
        for (uint64 i = 0; i < s.seats; i++) {
            Miknah.Seat memory x = inst.seatOf(id, i);
            if (x.state <= 1 && x.windowEnd >= t && x.windowEnd + 1 < next) next = x.windowEnd + 1;
        }
        if (!s.lastSet || s.settled <= s.lastPeriod) {
            (,, uint256 due) = bn.dueOf(s.settled);
            if (due >= t && due + 1 < next) next = due + 1;
        }
        if (next == type(uint256).max || next <= t) return false;
        vm.warp(next);
        return true;
    }

    function _clocks(bool seats, bool claims) internal returns (bool ok) {
        MiknahStore.Status memory s = bn.status();
        uint256 h = _hash();
        for (uint64 i = 0; seats && i < s.seats; i++) _as(STRANGER, abi.encodeCall(Miknah.advance, (id, i)));
        for (uint64 i = 0; claims && i < s.claims; i++) _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)));
        ok = _hash() != h;
    }

    function _hash() internal view returns (uint256) {
        return uint256(keccak256(abi.encode(bn.status(), bn.escrow())));
    }

    // ---- the search ----

    /// What the attacker has at the end over the truth, which is the dues of the term's periods, once.
    function valueX() external returns (int256 v) {
        for (uint256 i = 0; i < 8 && bn.status().phase == 2; i++) {
            _reply();
            _toNextClock();
        }
        paper = false; // nobody waits for a paper any more
        if (bn.status().phase == 2) _finish();
        else _drain();
        int256 s = int256(_wealthS()) - int256(s0) - int256(_paperTerm());
        v = byServing ? s : -s;
    }

    function _dfs(uint256 depth) internal {
        nodes++;
        uint256 snap = vm.snapshotState();
        int256 v = this.valueX();
        vm.revertToState(snap);
        if (v > best) (best, bestLine) = (v, line);
        if (depth == 0) {
            vm.deleteStateSnapshot(snap);
            return;
        }
        uint256 n = withJudge ? 12 : 9;
        for (uint256 a = 0; a < n; a++) {
            (int256 b0, uint256 l0, uint256 n0, uint256 li) = (best, bestLine, nodes, line);
            if (this.moveX(a)) {
                (best, bestLine, nodes, line) = (b0, l0, n0, li * 16 + a + 1);
                _dfs(depth - 1);
                (b0, l0, n0) = (best, bestLine, nodes);
            }
            vm.revertToState(snap);
            (best, bestLine, nodes, line) = (b0, l0, n0, li);
        }
        vm.deleteStateSnapshot(snap);
    }

    function moveX(uint256 a) external returns (bool ok) {
        if (bn.status().phase != 2) return false;
        ok = _attack(a);
        if (ok) _reply();
    }

    function _search(bool srv, bool judge, bool pap, bool pay_, uint256 depth) internal returns (int256) {
        (byServing, withJudge, paper, pays) = (srv, judge, pap, pay_);
        _open();
        (best, bestLine, nodes, line) = (type(int256).min, 0, 0, 0);
        _reply();
        _dfs(depth);
        console2.log(string.concat(srv ? "serving" : "paying", judge ? "+judge" : "", pap ? ", paper" : "", pay_ ? ", pays on" : ""));
        console2.log("  nodes", nodes, "best over the truth, in thousandths", vm.toString(best / 1e15));
        console2.log("  line", vm.toString(bytes32(bestLine)));
        return best;
    }

    function _depth() internal view returns (uint256) {
        return vm.envOr("DEPTH", uint256(5));
    }

    /// The serving side alone, an honest judge: nothing over the dues.
    function test_A5_search_servingAlone() public {
        assertEq(_search(true, false, false, false, _depth()), 0);
    }

    function test_A5_search_servingAlone_payingPaysOn() public {
        assertEq(_search(true, false, false, true, _depth()), 0);
    }

    /// The same with the paying side's word to the dues unpaid at the filing for all of the claim (two periods, 200, and
    /// nothing for the 300 of notice).
    function test_A5_search_servingWithThePaper() public {
        assertEq(_search(true, false, true, false, _depth()), TWICE);
    }

    function test_A5_search_servingWithThePaper_payingPaysOn() public {
        // one period's dues at the default depth; the second as well once the search is deep enough to wait for it
        int256 v = _search(true, false, true, true, _depth());
        assertGe(v, TWICE / 2);
        assertLe(v, TWICE);
    }

    /// With the judge: a bought ruling gives the tops of the two ladders (the notice, 300, and a period, 100), and the
    /// paper adds nothing to that.
    function test_A5_search_servingAndTheJudge() public {
        assertLe(_search(true, true, false, false, _depth()), 400 ether);
    }

    function test_A5_search_servingAndTheJudgeWithThePaper() public {
        assertLe(_search(true, true, true, false, _depth()), 400 ether);
    }

    /// The paying side alone against a serving side that files and follows up, and with the judge.
    function test_A5_search_payingAlone() public {
        assertEq(_search(false, false, false, false, _depth()), 0);
    }

    function test_A5_search_payingAndTheJudge() public {
        assertEq(_search(false, true, false, false, _depth()), 50 ether, "the bond, by a bought ruling");
    }
}
