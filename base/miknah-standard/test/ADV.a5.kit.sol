// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Item} from "../src/interfaces.sol";

/// ADV seat, round A5: the papers of one contract kept beside it (the dues of each period by the text of s7, each
/// unit of an own-period item placed by its own second; the ladders; the quote), and, once the contract has ended,
/// what those papers allow each side and the judges to have come out with. Nothing here reads a sum of the contract.
abstract contract AdvA5Kit is AdvA4Kit {
    struct Unit {
        uint256 amount;
        uint256 per;
        uint256 start;
    }

    uint256 internal constant NEW_S = 0xC0DE0001;
    uint256 internal constant NEW_P = 0xC0DE0002;

    // the papers
    uint256[] internal stepAt;
    uint256[] internal stepDues;
    Unit[] internal units;
    ClaimType[] internal ladders;
    Q internal qt;
    uint256 internal P_;
    bool internal adv_;
    uint256 internal rowBy;
    uint256 internal noticeNow;
    uint256 internal depNow;
    uint256 internal bondNow;
    int256 internal onceNet; // to the serving side, over the links registered
    uint256[] internal settledFor; // by claim: the sum a landed settlement carried
    uint256 internal given; // tokens strangers brought for `credit`

    // the wealth of everyone at the start
    uint256 internal s0;
    uint256 internal p0;
    uint256 internal j0;

    function _papers(ContractTerms memory t, Q memory q) internal {
        delete stepAt;
        delete stepDues;
        delete units;
        delete ladders;
        delete settledFor;
        qt = q;
        stepAt.push(0);
        stepDues.push(t.offer.fee);
        for (uint256 i = 0; i < t.offer.claimTypes.length; i++) ladders.push(t.offer.claimTypes[i]);
        (P_, adv_, rowBy, noticeNow) = (t.offer.period, t.offer.inAdvance, t.offer.servingRowBy, t.offer.notice);
        depNow = uint256(int256(uint256(t.offer.depositPeriods) * t.offer.fee) + t.offer.depositExtra);
        (bondNow, onceNet, given) = (t.offer.bond, 0, 0);
        for (uint256 i = 0; i < 16; i++) settledFor.push(0);
    }

    /// `lk` was registered now: its items by the text of s7.
    function _linkLanded() internal {
        uint256 from = (vm.getBlockTimestamp() - bn.status().t0) / P_ + 1;
        int256 d = int256(stepDues[stepDues.length - 1]);
        for (uint256 i = 0; i < lk.items.length; i++) {
            Item memory it = lk.items[i];
            if (it.form == 1) d += it.amount;
            else if (it.form == 0) onceNet += it.amount;
            else units.push(Unit(uint256(it.amount), it.period, uint256(bn.status().t0) + from * P_));
        }
        stepAt.push(from);
        stepDues.push(uint256(d));
        (noticeNow, bondNow) = (lk.notice, lk.bond);
        depNow = uint256(int256(uint256(lk.depositPeriods) * _countedNow()) + lk.depositExtra);
    }

    function _countedNow() internal view returns (uint256 c) {
        c = stepDues[stepDues.length - 1];
        for (uint256 i = 0; i < units.length; i++) c += (units[i].amount * P_ + units[i].per - 1) / units[i].per;
    }

    /// What period `n` costs: the last base dues set for it or before it, and every unit whose own second falls in it.
    function _paperDues(uint256 n) internal view returns (uint256 d) {
        for (uint256 i = 0; i < stepAt.length; i++) if (stepAt[i] <= n) d = stepDues[i];
        uint256 a = uint256(bn.status().t0) + n * P_;
        for (uint256 i = 0; i < units.length; i++) {
            Unit memory u = units[i];
            // in advance a unit falls due at the start of each own period, seconds a to a + P - 1; in arrears at its
            // end, seconds a + 1 to a + P
            for (uint256 at = adv_ ? u.start : u.start + u.per; at < a + P_ + (adv_ ? 0 : 1); at += u.per) {
                if (adv_ ? at >= a : at > a) d += u.amount;
            }
        }
    }

    /// The dues of the term's periods; on a contract released with no last period fixed, of the periods settled.
    function _paperTerm() internal view returns (uint256 sum) {
        MiknahStore.Status memory s = bn.status();
        uint256 end = s.lastSet ? uint256(s.lastPeriod) + 1 : s.settled;
        for (uint256 n = 0; n < end; n++) sum += _paperDues(n);
    }

    function _paperFee(uint256 amount) internal view returns (uint256) {
        return lfOf(qt, amount);
    }

    /// Everything of rung `r` of type `t` that is no part of the period dues.
    function _penalty(uint256 t, uint256 r) internal view returns (uint256 v) {
        Rung memory g = ladders[t].ladder[r];
        uint256 c = _countedNow();
        v = noticeNow * c * g.noticeBps / 10000 + uint256(g.periods) * c + g.fixed_;
        v += (ladders[t].claimant == 0 ? depNow : bondNow) * g.escrowBps / 10000;
    }

    function _wealthS() internal view returns (uint256) {
        return tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) + tok.balanceOf(vm.addr(NEW_S));
    }

    function _wealthP() internal view returns (uint256) {
        return tok.balanceOf(PAYING) + tok.balanceOf(vm.addr(NEW_P));
    }

    function _wealthJ() internal view virtual returns (uint256) {
        return tok.balanceOf(JUDGE_A);
    }

    function _count0() internal {
        (s0, p0, j0) = (_wealthS(), _wealthP(), _wealthJ());
    }

    // ---- the reckoning, on an ended and swept contract ----

    struct Sum {
        uint256 dues; // the dues of the term's periods
        uint256 toS; // the most the serving side's claims bring beyond dues
        uint256 toP; // the most the paying side's claims bring
        uint256 feeS; // the ruling fees each side bears
        uint256 feeP;
        uint256 row; // the serving side's row the paying side gave
        uint256 paidS; // the most the serving side pays by its own answers
    }

    function _reckon() internal view returns (Sum memory m) {
        MiknahStore.Status memory s = bn.status();
        m.dues = _paperTerm();
        for (uint64 i = 0; i < s.claims; i++) _reckonClaim(m, i);
        if (adv_) {
            bool any;
            for (uint64 i = 0; i < s.claims; i++) any = any || ladders[bn.claimOf(i).ctype].claimant == 1;
            if (any && s.lastSet) m.toP += _paperDues(s.lastPeriod); // the last period's dues given back, once
        }
        if (rowBy == 0) m.row = bn.escrow().lf;
    }

    function _reckonClaim(Sum memory m, uint64 i) internal view {
        MiknahStore.Claim memory c = bn.claimOf(i);
        uint256 side = ladders[c.ctype].claimant;
        // `ruledRung` is the rung the end took: the one filed for paid, executed and settled, 0 for lapsed
        uint256 v = c.outcome == 4 ? settledFor[i] : _penalty(c.ctype, c.ruledRung);
        if (side == 0) m.toS += v;
        else m.toP += v;
        if (c.outcome != 3) return;
        uint256 fee = _paperFee(c.demand);
        bool byS = (ladders[c.ctype].ladder[c.ruledRung].feeBearer == 0) == (side == 0);
        if (byS) m.feeS += fee;
        else m.feeP += fee;
    }

    /// No side and no judge has more than the papers allow, and no side is out by more than they ask of it.
    function _audit() internal view {
        Sum memory m = _reckon();
        assertEq(tok.balanceOf(address(inst)), 0, "nothing stays in the instance");
        int256 s = int256(_wealthS()) - int256(s0);
        int256 p = int256(_wealthP()) - int256(p0);
        uint256 j = _wealthJ() - j0;
        assertEq(s + p + int256(j), int256(given), "every unit is somebody's");
        uint256 prem = m.dues * qt.premiumBps / 10000;
        assertLe(s, int256(m.dues + m.toS + m.row) + onceNet, "the serving side has what the papers give it");
        assertGe(s, onceNet - int256(m.toP + m.feeS), "the serving side is out by what the papers ask of it");
        assertGe(p, -int256(m.dues + m.toS + m.row + m.feeP + prem) - onceNet, "the paying side likewise");
        assertLe(p, int256(m.toP + given) - onceNet, "the paying side has no more than its claims give it");
        assertLe(j, prem + m.feeS + m.feeP, "the judges have the quote's fees, each once");
    }

    // ---- the end, by strangers and the clock ----

    function _finish() internal virtual {
        for (uint256 i = 0; i < 16 && bn.status().phase == 2; i++) {
            _drawIfAny();
            if (!bn.status().lastSet) _must(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice at the end");
            vm.warp(vm.getBlockTimestamp() + 60 days);
            vm.roll(vm.getBlockNumber() + 2);
            MiknahStore.Status memory s = bn.status();
            for (uint64 j = 0; j < s.claims; j++) _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (j)));
            for (uint64 j = 0; j < s.seats; j++) _as(STRANGER, abi.encodeCall(Miknah.advance, (id, j)));
            _as(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        }
        assertEq(bn.status().phase, 3, "the contract ends by the clock");
        _drain();
    }

    function _drawIfAny() internal virtual {}

    function _drain() internal virtual {
        (,, MiknahStore.Once[] memory o) = bn.items();
        for (uint256 i = 0; i < o.length; i++) {
            if (o[i].amount == 0) continue;
            if (vm.getBlockTimestamp() < o[i].at) vm.warp(o[i].at);
            _must(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (i)), "a held one-time sum");
        }
        address[5] memory who = [STRANGER, SERVING, PAYING, vm.addr(NEW_S), vm.addr(NEW_P)];
        for (uint256 i = 0; i < 5; i++) _must(STRANGER, abi.encodeCall(Miknah.sweep, (who[i], address(tok))), "sweep");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(tok))), "sweep the payout");
        _draws();
    }

    function _draws() internal virtual {
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        if (c != 0) _must(JUDGE_A, abi.encodeCall(Miknah.withdraw, (address(tok), JUDGE_A, JUDGE_A)), "the judge draws");
    }

    // ---- moves shared by the plays ----

    function _word(uint8 side, bytes32 h) internal view returns (bytes memory) {
        return sign(pk[side], actionDigest(address(inst), h));
    }

    function _move(uint8 side) internal returns (bool) {
        uint256 to = side == 0 ? NEW_S : NEW_P;
        if (pk[side] == to) return false;
        address from = vm.addr(pk[side]);
        vm.prank(from);
        sbook.declare(vm.addr(to));
        uint256 b = tok.balanceOf(from);
        vm.prank(from);
        tok.transfer(vm.addr(to), b);
        vm.prank(vm.addr(to));
        tok.approve(address(logic), type(uint256).max);
        vm.prank(vm.addr(to));
        sbook.accede(from);
        pk[side] = to;
        return true;
    }

    /// A stranger brings a period's dues and the standby fee and credits them; what it brought for nothing it keeps.
    function _creditBy(address who) internal returns (bool ok) {
        uint64 n = bn.status().settled;
        (uint256 d, uint256 st,) = bn.dueOf(n);
        uint256 snap = vm.snapshotState();
        tok.mint(address(inst), d + st);
        (ok,) = _as(who, abi.encodeCall(MiknahTerm.credit, (n)));
        if (ok) given += d + st;
        else vm.revertToState(snap);
    }

    /// The settlement of claim `c` at `v`, both words given, sent by `from`.
    function _settleAt(uint64 c, uint256 v, address from) internal returns (bool ok) {
        bytes32 h = settleHash(c, v, type(uint256).max);
        bytes memory data = abi.encodeCall(MiknahTerm.settle, (c, v, type(uint256).max, _word(0, h), _word(1, h)));
        (ok,) = _as(from, data);
        if (ok) settledFor[c] = v;
    }

    function _ruleOn(address j, uint64 seat, uint64 r) internal returns (bool ok) {
        (ok,) = _as(j, abi.encodeCall(Miknah.rule, (id, seat, sha256(ENTRY), r, ENTRY, "")));
    }
}
