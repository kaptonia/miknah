// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {SECa4Kit} from "./SEC.a4.kit.sol";

/// SEC, round A4: every sum of money the standard reads from a run of periods' dues, on a contract whose dues
/// changed seven times, against figures worked out by hand from the standard's s7 and s8.
///
/// The dues, thirty days a period, in arrears, a fee of 100 at `init`:
///   period 0: links +7 and -3 (the second changes the step the first made)   from period 1: 104
///   period 2: +50                                                            from period 3: 154
///   period 3: an item of 20 every ten days                                   from period 4: 60 more a period
///   period 4: -154                                                           from period 5: 0
///   period 5: +33                                                            from period 6: 33
///   period 6: +10 and -10 (a step that changes nothing)                      from period 7: 33
///   period 7: +100                                                           from period 8: 133
/// so that periods 0 to 9 cost 100, 104, 104, 154, 214, 60, 93, 93, 193, 193.
contract SECa4Paths is SECa4Kit {
    uint256[10] internal HAND = [uint256(100), 104, 104, 154, 214, 60, 93, 93, 193, 193];

    function setUp() public {
        _kit();
    }

    function _seven() internal {
        _open();
        _changes();
    }

    function _changes() internal {
        _at(0, 1 days);
        _link(7 ether);
        _link(-3 ether);
        _at(2, 3 days);
        _link(50 ether);
        _at(3, 3 days);
        _own(20 ether, 10 days);
        _at(4, 29 days);
        _link(-154 ether);
        _at(5, 0);
        _link(33 ether);
        _at(6, 1 days);
        _link(10 ether);
        _link(-10 ether);
        _at(7, 1 days);
        _link(100 ether);
        _at(9, 2 days);
    }

    function _hand(uint256 a, uint256 b) internal view returns (uint256 v) {
        for (uint256 n = a; n <= b; n++) v += HAND[n] * 1 ether;
    }

    /// The test's own count, the figures by hand and `dueOf` say one thing of every period; the steps and the
    /// sums in the instance's storage are the ones the list above gives.
    function test_a4_thePeriodsAreAsWorkedByHand() public {
        _seven();
        for (uint64 n = 0; n < 10; n++) {
            (uint256 d, uint256 sb, uint256 at) = MiknahBench(address(inst)).dueOf(n);
            assertEq(d, HAND[n] * 1 ether, "by hand");
            assertEq(d, _cost(n), "the count");
            assertEq(sb, d / 100, "one per cent");
            assertEq(at, t0 + (uint256(n) + 1) * 30 days + 5 days, "the due second");
        }
        (uint256 last,,) = MiknahBench(address(inst)).dueOf(type(uint64).max);
        assertEq(last, 193 ether, "the last period 64 bits name");
        uint64[7] memory from = [uint64(0), 1, 3, 5, 6, 7, 8];
        uint8[7] memory dues = [100, 104, 154, 0, 33, 33, 133];
        uint16[6] memory sums = [uint16(100), 100 + 208, 308 + 308, 616, 616 + 33, 649 + 33];
        assertEq(_w(STEPS), 7, "seven steps");
        assertEq(_w(SUMS), 6, "six sums");
        for (uint256 i = 0; i < 7; i++) {
            (uint256 f, uint256 v) = _step(i);
            assertEq(f, from[i]);
            assertEq(v, uint256(dues[i]) * 1 ether);
            if (i == 0) continue;
            (uint256 lo, uint256 hi) = _sum(i - 1);
            assertEq(lo, uint256(sums[i - 1]) * 1 ether, "the sum before the step");
            assertEq(hi, 0);
        }
    }

    /// `pay` in order, then `credit`: each pull is the period's dues and one per cent, each payout the dues, and
    /// the judge has one per cent of the whole.
    function test_a4_payAndCredit() public {
        _seven();
        for (uint64 n = 0; n < 8; n++) {
            uint256 p0 = tok.balanceOf(PAYING);
            uint256 s0 = tok.balanceOf(SERVING_PAYOUT);
            _pay(n);
            assertEq(p0 - tok.balanceOf(PAYING), HAND[n] * 1.01 ether, "pulled");
            assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, HAND[n] * 1 ether, "paid out");
        }
        tok.mint(address(inst), 193 * 1.01 ether - 1);
        vm.expectRevert(MiknahStore.Underfunded.selector);
        term(inst).credit(8);
        tok.mint(address(inst), 1);
        term(inst).credit(8);
        assertEq(tok.balanceOf(SERVING_PAYOUT), _hand(0, 8));
        assertEq(_hand(0, 8), 1115 ether);
        assertEq(_claimable(), 11.15 ether, "the standby fees of nine periods");
        // the period running: its fee is held until it has run out
        _pay(9);
        assertEq(_es().standbyHeld, 1.93 ether);
        _solvent();
    }

    /// Two periods paid, then a claim for the unpaid dues filed in period 9: 104 + 154 + 214 + 60 + 93 + 93 +
    /// 193 + 193 = 1,104, the last period counting whole.
    function _claimed() internal {
        _seven();
        _pay(0);
        _pay(1);
        _file(0, 1);
        assertEq(_cl(0).demand, 1104 ether, "the demand");
        assertEq(_hand(2, 9), 1104 ether);
    }

    /// The reserve is three periods' standby fee over 133 + 60 = 193 counted dues: 5.79, less than one per cent
    /// of 1,104.
    uint256 internal constant RESERVE = 5.79 ether;

    /// Paid by the respondent: the demand on the state found, less what was paid in between.
    function test_a4_respondPay() public {
        _claimed();
        uint256 snap = vm.snapshotState();
        _respond(1104 ether, 2.04 ether + RESERVE);
        vm.revertToState(snap);
        _pay(2);
        _respond(1000 ether, 2.04 ether + 1.04 ether + RESERVE);
        vm.revertToStateAndDelete(snap);
        for (uint64 n = 2; n < 10; n++) _pay(n);
        // everything paid while the claim stood: nothing is left to pay, and no fee to take from the reserve
        _respond(0, 13.08 ether);
    }

    function _respond(uint256 pulled, uint256 judge) internal {
        uint256 p0 = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(p0 - tok.balanceOf(PAYING), pulled, "pulled from the paying side");
        assertEq(_cl(0).step, 4);
        assertEq(_cl(0).outcome, 1);
        assertEq(_st().settled, 10, "the periods are settled");
        assertEq(_st().paidThrough, 10, "and were paid");
        assertEq(_claimable(), judge, "the judge's fees");
        _solvent();
    }

    /// Silence: anyone's `advanceClaim` executes the 1,104 out of the deposit of 3 x 193 + 5,000 = 5,579.
    function test_a4_silence() public {
        _claimed();
        assertEq(_es().deposit, 5579 ether);
        _at(9, 10 days);
        term(inst).advanceClaim(0);
        assertEq(_es().deposit, 4475 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 204 ether + 1104 ether);
        assertEq(_claimable(), 2.04 ether + RESERVE);
        _solvent();
    }

    /// The ruling, at both rungs, does what `outcomeOf` said it would: 1,104 or nothing, the periods written off
    /// either way, the litigation fee (a tenth of the demand) with the respondent at rung 1 and with the
    /// claimant at rung 0.
    function test_a4_rule() public {
        _claimed();
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(_cl(0).lfRespondent, 110.4 ether, "the fee follows the demand");
        assertEq(_cl(0).lfClaimant, 110.4 ether);
        uint256 snap = vm.snapshotState();
        this.ruleXt(1, 1104 ether);
        vm.revertToStateAndDelete(snap);
        this.ruleXt(0, 0);
    }

    function ruleXt(uint64 r, uint256 moved) external {
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, 1, r, "");
        assertEq(o.shares[0], moved);
        assertEq(o.rulingFee, 110.4 ether);
        judgeCall();
        inst.rule(id, 1, EH, r, ENTRY, "");
        assertEq(_es().deposit, 5579 ether - moved, "executed");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 204 ether + moved);
        assertEq(_claimable(), 2.04 ether + RESERVE + 110.4 ether, "the same standby fee at every rung");
        assertEq(_st().settled, 10);
        assertEq(_st().paidThrough, r == 1 ? 10 : 2, "paid only where the whole was collected");
        _solvent();
    }

    /// Settled: the sum agreed, the periods written off, the same standby fee.
    function test_a4_settle() public {
        _claimed();
        bytes32 dg = actionDigest(address(inst), settleHash(0, 500 ether, _now()));
        bytes memory sig = sign(PAYING_PK, dg);
        vm.prank(SERVING);
        term(inst).settle(0, 500 ether, _now(), "", sig);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 704 ether);
        assertEq(_claimable(), 2.04 ether + RESERVE);
        assertEq(_st().paidThrough, 2);
        _solvent();
    }

    /// Rung 2 of the type: the unpaid dues and one notice period of the dues counted at the chain's head, 133 and
    /// the item's 60. The filing's demand, the rung `advanceOf` announces and `advance` executes, one figure.
    function test_a4_theNoticePart() public {
        _seven();
        _pay(0);
        _pay(1);
        _file(0, 2);
        assertEq(_cl(0).demand, 1104 ether + 193 ether, "the unpaid dues and a period of notice");
        _at(9, 10 days);
        assertEq(inst.advanceOf(id, 1).shares[0], 1297 ether);
        inst.advance(id, 1);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 204 ether + 1297 ether);
        assertEq(_es().deposit, 5579 ether - 1297 ether);
        assertEq(_claimable(), 2.04 ether + RESERVE);
        _solvent();
    }

    /// A claim nobody followed up, and a claim given up by its claimant with a release both consented to: nothing
    /// is executed, the periods are written off, and the standby fee over them is what it is at every other end.
    function test_a4_lapsedAndGivenUp() public {
        _claimed();
        vm.prank(PAYING);
        term(inst).contest(0, "");
        uint256 snap = vm.snapshotState();
        _at(9, 10 days);
        assertEq(inst.advanceOf(id, 1).shares[0], 0);
        inst.advance(id, 1);
        assertEq(_cl(0).outcome, 5);
        assertEq(_es().deposit, 5579 ether);
        assertEq(_claimable(), 2.04 ether + RESERVE);
        assertEq(_st().settled, 10);
        assertEq(_st().paidThrough, 2, "written off, not paid");
        _solvent();
        vm.revertToStateAndDelete(snap);
        bytes memory sig = sign(PAYING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
        uint256 row = _es().rowServing;
        vm.prank(SERVING);
        term(inst).release("", sig);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 204 ether + row, "the row the paying side funded, and no dues");
        assertEq(_claimable(), 2.04 ether + RESERVE);
        assertEq(tok.balanceOf(address(inst)), _claimable(), "the judge's, and nothing else is left");
    }

    /// The judge gone in period 9: at two days in, period 7 is the last whose due second (its end and five days)
    /// has passed, so that anyone's `sweep` pays 104 + 154 + 214 + 60 + 93 + 93 = 718 out of the deposit; the
    /// claim that follows is for the two periods left, 386, and ends at the default rung.
    function test_a4_theJudgeGone() public {
        _seven();
        _pay(0);
        _pay(1);
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        vm.recordLogs();
        vm.prank(STRANGER);
        inst.sweep(STRANGER, address(tok));
        (uint64 through, uint256 amount) = abi.decode(_last(MiknahStore.OverduePaid.selector), (uint64, uint256));
        assertEq(through, 7);
        assertEq(amount, 718 ether);
        assertEq(_hand(2, 7), 718 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 922 ether);
        uint256 snap = vm.snapshotState();
        _file(0, 1);
        assertEq(_cl(0).demand, 386 ether, "the two periods left");
        vm.prank(PAYING);
        term(inst).contest(0, "");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 1308 ether, "the default rung");
        assertEq(_es().deposit, 5579 ether - 718 ether - 386 ether);
        _solvent();
        vm.revertToStateAndDelete(snap);
        // or nobody files: the release pays what is overdue by then first
        _at(12, 0);
        vm.recordLogs();
        vm.prank(STRANGER);
        term(inst).release("", "");
        (through, amount) = abi.decode(_last(MiknahStore.OverduePaid.selector), (uint64, uint256));
        assertEq(through, 9);
        assertEq(amount, 386 ether);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, JUDGE_A);
        assertEq(tok.balanceOf(JUDGE_A), 2.04 ether, "the judge: two periods' standby fee");
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit comes out");
    }

    /// The deposit short of what is overdue: the 718 stop at the deposit and the periods count as settled and not
    /// as paid.
    function test_a4_theJudgeGone_theDepositShort() public {
        cfg.depositPeriods = 1;
        cfg.depositExtra = 200 ether;
        _seven();
        _pay(0);
        _pay(1);
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        assertEq(_es().deposit, 393 ether);
        inst.sweep(STRANGER, address(tok));
        assertEq(_es().deposit, 0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 204 ether + 393 ether);
        assertEq(_st().settled, 8);
        assertEq(_st().paidThrough, 2);
        _solvent();
    }

    /// Payment in advance, the same seven changes: a unit of the item is due at the start of each of its ten days
    /// from the start of period 4, three in each period, so that the periods cost the same. All ten are paid; the
    /// paying side then files for the prepaid part of period 9 (193), in whose third day the term stops.
    function test_a4_thePrepaidPart() public {
        cfg.adv = true;
        _seven();
        for (uint64 n = 0; n < 10; n++) {
            (uint256 d,, uint256 at) = MiknahBench(address(inst)).dueOf(n);
            assertEq(d, HAND[n] * 1 ether);
            assertEq(d, _cost(n));
            assertEq(at, t0 + uint256(n) * 30 days + 5 days);
            _pay(n);
        }
        _file(1, 1);
        assertEq(_cl(0).demand, 193 ether, "the last period's dues, whole");
        uint256 p0 = tok.balanceOf(PAYING);
        _at(9, 10 days);
        term(inst).advanceClaim(0);
        assertEq(tok.balanceOf(PAYING) - p0, 193 ether);
        assertEq(_es().bond, 5000 ether - 193 ether);
        _solvent();
    }

    // ---- the same, by the seed ----

    struct Run {
        uint256 last; // the period the term stops at
        uint256 paid; // the periods paid before
    }

    Run internal run;

    /// A random chain on a real instance (dues that rise, fall and stand at nothing, two and three links in one
    /// period, periods without one, own-period items shorter and longer than the period, both ways of paying),
    /// some periods paid, and then one of the ways a run of periods is read; each sum against the count.
    function testFuzz_a4_everySumIsTheCount(uint256 seed) public {
        cfg.adv = seed & 1 == 1;
        cfg.period = uint32(1 days + (seed >> 8) % 60 days);
        cfg.dueOffset = uint32((seed >> 40) % 40 days);
        cfg.premium = uint16((seed >> 72) % 10001);
        cfg.fee = 1 + (seed >> 96) % 100 ether;
        cfg.depositPeriods = uint32((seed >> 200) % 4);
        // the deposit rule holds for whatever the chain comes to, and the deposit covers some runs and not others
        cfg.depositExtra = (seed >> 208) % 3 == 0 ? int256(400 ether) : int256(20000 ether);
        _open();
        this.growXt(uint256(keccak256(abi.encode(seed, "grow"))));
        this.keptXt();
        for (uint64 n = 0; n < run.paid; n++) this.payXt(n);
        uint256 path = (seed >> 220) % 5;
        if (path == 0) this.silentXt();
        else if (path == 1) this.respondXt();
        else if (path == 2) this.ruledXt((seed >> 230) % 2);
        else this.overdueXt((seed >> 230) % 100 days, path == 3);
        _solvent();
    }

    function growXt(uint256 h) external {
        uint256 m = 1 + h % 9;
        uint256 n = 0;
        for (uint256 i = 0; i < m; i++) {
            h = uint256(keccak256(abi.encode(h, i)));
            n += h % 3; // the same period again, the next, or one left out
            if (n < _running()) n = _running();
            _at(n, _off(h));
            int256 delta = int256((h >> 60) % 60 ether) - int256((h >> 120) % 60 ether);
            uint256 v = cDues[cDues.length - 1];
            if (delta < 0 && uint256(-delta) > v) delta = -int256(v);
            bool own_ = (h >> 180) % 5 == 0;
            uint256 amount = own_ ? 1 + (h >> 184) % 9 ether : 0;
            uint32 per = own_ ? uint32(1 days + (h >> 220) % 90 days) : 0;
            // a link past the deposit rule is none
            if ((delta == 0 && !own_) || !_depositHolds(uint256(int256(v) + delta), amount, per)) continue;
            _register(_linkOf(delta, amount, per, 0, 0));
        }
        run.last = n + (h >> 8) % 3;
        _at(run.last, _off(h >> 11));
        run.paid = (h >> 16) % (run.last + 1);
    }

    /// The deposit rule on the dues counted for a period: each item at its amount for one period, rounded up.
    function _depositHolds(uint256 v, uint256 amount, uint32 per) internal view returns (bool) {
        if (per != 0) v += (amount * cfg.period + per - 1) / per;
        for (uint256 j = 0; j < oAmount.length; j++) v += (oAmount[j] * cfg.period + oPeriod[j] - 1) / oPeriod[j];
        return cfg.depositPeriods != 0 || uint256(cfg.depositExtra) >= v;
    }

    function _off(uint256 h) internal view returns (uint256 off) {
        off = (h >> 30) % cfg.period;
        // never back in the period the clock already stands in
        uint256 in_ = (_now() - t0) % cfg.period;
        if (off < in_) off = in_;
    }

    /// The steps rise strictly from period 0, and each kept sum is the base dues of the periods before its step.
    function keptXt() external view {
        uint256 len = _w(STEPS);
        assertEq(_w(SUMS), len - 1, "a sum for each step but the first");
        uint256 acc = 0;
        for (uint256 i = 0; i < len; i++) {
            (uint256 f, uint256 v) = _step(i);
            if (i == 0) {
                assertEq(f, 0);
            } else {
                (uint256 g, uint256 u) = _step(i - 1);
                assertGt(f, g, "strictly rising");
                acc += (f - g) * u;
                (uint256 lo, uint256 hi) = _sum(i - 1);
                assertEq(lo, acc);
                assertEq(hi, 0);
            }
            v;
        }
        // and what the count says of the base dues
        uint256 base = 0;
        for (uint256 n = 0; n <= run.last; n++) {
            uint256 v;
            for (uint256 i = 0; i < cFrom.length; i++) if (cFrom[i] <= n) v = cDues[i];
            base += v;
        }
        (uint256 f2, uint256 v2) = _step(len - 1);
        if (f2 <= run.last) assertEq(acc + (run.last + 1 - f2) * v2, base, "the whole run");
    }

    function payXt(uint64 n) external {
        uint256 c = _cost(n);
        uint256 p0 = tok.balanceOf(PAYING);
        _pay(n);
        uint256 fee = c * cfg.premium / 10000;
        assertEq(p0 - tok.balanceOf(PAYING), c + fee, "a period and its standby fee");
    }

    function _demanded() internal returns (uint256 want) {
        want = _cost(run.paid, run.last);
        _file(0, 1);
        assertEq(_cl(0).demand, want, "the demand is the unpaid periods");
    }

    function _standby(uint256 dues_) internal view returns (uint256 s) {
        s = dues_ * cfg.premium / 10000;
        if (s > _es().reserve) s = _es().reserve;
    }

    function silentXt() external {
        uint256 want = _demanded();
        MiknahStore.Escrow memory e = _es();
        uint256 sb = _standby(want);
        vm.warp(_now() + 7 days + 1);
        term(inst).advanceClaim(0);
        uint256 moved = want > e.deposit ? e.deposit : want;
        assertEq(_es().deposit, e.deposit - moved, "executed");
        assertEq(e.reserve - _es().reserve, sb, "the standby fee over the periods written off");
        assertEq(_st().settled, run.last + 1);
    }

    function respondXt() external {
        uint256 want = _demanded();
        uint256 r0 = _es().reserve;
        uint256 sb = _standby(want);
        uint256 p0 = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(p0 - tok.balanceOf(PAYING), want, "bounded by no part of the escrow");
        assertEq(r0 - _es().reserve, sb);
    }

    function ruledXt(uint256 r) external {
        uint256 want = _demanded();
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        MiknahStore.Escrow memory e = _es();
        uint256 sb = _standby(want);
        judgeCall();
        inst.rule(id, 1, EH, uint64(r), ENTRY, "");
        uint256 moved = r == 0 ? 0 : want > e.deposit ? e.deposit : want;
        assertEq(_es().deposit, e.deposit - moved, "executed");
        assertEq(e.reserve - _es().reserve, sb, "the same at both rungs");
    }

    /// The judge gone, `later` seconds on: what has fallen due by then, counted period by period, is paid first.
    function overdueXt(uint256 later, bool release_) external {
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        vm.warp(_now() + later);
        uint256 want = 0;
        uint256 through = run.paid;
        for (uint256 n = run.paid; n <= run.last; n++) {
            uint256 due = t0 + (cfg.adv ? n : n + 1) * cfg.period + cfg.dueOffset;
            if (due >= _now()) break;
            want += _cost(n);
            through = n + 1;
        }
        uint256 dep = _es().deposit;
        if (want > dep) want = dep;
        uint256 s0 = tok.balanceOf(SERVING_PAYOUT);
        if (release_) {
            vm.warp(_now() + 200 days);
            this.lastXt(dep, s0);
            return;
        }
        inst.sweep(STRANGER, address(tok));
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, want, "what has fallen due and nothing else");
        assertEq(_st().settled, through);
    }

    /// The release of a contract whose judge left and whose windows have run out: every period falls due by then.
    function lastXt(uint256 dep, uint256 s0) external {
        uint256 want = _cost(run.paid, run.last);
        if (want > dep) want = dep;
        uint256 row = _es().rowServing;
        vm.prank(STRANGER);
        term(inst).release("", "");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, want + row, "every unpaid period, and the row the paying side funded");
        assertEq(tok.balanceOf(address(inst)), _claimable(), "nothing left but the judge's");
    }
}
