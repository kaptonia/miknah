// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A6, script 4: the end of a term. The release that is due is anybody's, and so is its second: what
/// each second gives each side, over every way the term can stop, both ways of payment, three due offsets, a judge or
/// none, and none, one or two periods left unpaid. Then the one-time sums, and what the longest wait comes to.
contract AdvA6Ends is AdvA6Kit {
    uint256 internal constant W = 30 days; // every claim window
    uint256 internal constant DUES = 100 ether;
    uint256 internal constant STOPS = 5;
    uint256 internal constant SECONDS_ = 7;

    struct Cell {
        bool adv;
        uint256 stop; // 0 the paying side's notice, 1 the serving side's, 2 its claim, 3 the paying side's, 4 the judge leaves
        uint256 offset;
        uint256 unpaid; // of the last periods, how many stand unpaid
        bool judge; // a judge stands at the release
    }

    Cell internal c;
    uint256 internal i_;
    uint256 internal s0;
    uint256 internal p0;
    uint256 internal cells;
    uint256 internal moved; // cells where the second of the release changes what a side gets

    function setUp() public {
        _setUpKit(address(0));
    }

    /// A type for each side that no dues enter, and one for the serving side's dues.
    function _claimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        for (uint256 k = 0; k < 3; k++) {
            Rung[] memory l = new Rung[](2);
            l[1] = k == 0 ? rung(10000, 0, 0, 0, 0, 0, 1) : rung(0, 0, 0, 0, 0, 40 ether, 1);
            cts[k] = ClaimType(k == 2 ? 1 : 0, uint32(W), keccak256(abi.encode("type", k)), k == 0 ? 1 : 0, l);
        }
    }

    function _opened(bool adv, uint256 offset) internal {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.inAdvance, t.offer.dueOffset, t.offer.claimTypes) = (adv, uint32(offset), _claimTypes());
        s0 = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT);
        p0 = tok.balanceOf(PAYING);
        i_ = _openCase(t, quote, SERVING_PK, PAYING_PK);
    }

    function _pay() internal {
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.pay, (_st(i_).settled)), "pay");
    }

    /// Three periods run, the last `unpaid` of them unpaid; then the stop in the fourth day of the third, or at its
    /// end where notice stops it (given in the second).
    function _stopIt() internal {
        uint256 t0 = _st(i_).t0;
        for (uint256 n = 0; n < 3; n++) {
            vm.warp(t0 + n * PERIOD + (n == 2 ? 4 days : 0));
            if (n == 1 && c.stop < 2) {
                _must(i_, c.stop == 0 ? PAYING : SERVING, abi.encodeCall(MiknahTerm.terminate, (c.stop == 0 ? 1 : 0, "")), "notice");
            }
            if (n + c.unpaid < 3) _pay();
        }
        if (c.stop < 2) vm.warp(_st(i_).tStop);
        else if (c.stop == 4) assertTrue(_resign(i_, 0));
        else {
            _must(i_, c.stop == 2 ? SERVING : PAYING, _file(c.stop == 2 ? 1 : 2, 1), "file");
            _must(i_, c.stop == 2 ? PAYING : SERVING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        }
        assertEq(_st(i_).lastPeriod, 2);
        if (!c.judge && c.stop != 4) assertTrue(_resign(i_, 0));
    }

    function _due(uint256 n) internal view returns (uint256) {
        return uint256(_st(i_).t0) + (c.adv ? n : n + 1) * PERIOD + c.offset;
    }

    /// The release at `at`, sent by a stranger, against the paper: with a judge the unpaid periods are the serving
    /// side's to claim and nobody pays them for it; with none, each whose due second has passed is paid.
    function _releaseAt(uint256 at) internal returns (uint256 got) {
        vm.warp(at);
        _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        _drain(i_);
        uint256 owed;
        for (uint256 n = 3 - c.unpaid; n < 3; n++) if (!c.judge && _due(n) < at) owed += DUES;
        uint256 paid = (3 - c.unpaid) * DUES + owed;
        got = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) - s0;
        assertEq(got, paid + 30 ether, "the dues paid, and the row the paying side gave");
        assertEq(p0 - tok.balanceOf(PAYING), paid + 30 ether + _standby(), "the paying side is out by the same and the standby fee");
        assertEq(tok.balanceOf(address(cases[i_].inst)), 0);
    }

    /// One in a hundred of what was paid while a judge stood, but for the period in whose course he left.
    function _standby() internal view returns (uint256 f) {
        f = (3 - c.unpaid) * 1 ether;
        // the claim or the notice had stopped the term before he left; where his leaving stops it the running period's
        // fee was still held, and nobody stood by when it fell due
        if (c.stop == 4 && c.unpaid == 0) f -= 1 ether;
    }

    function cellX() external returns (bool turns) {
        _opened(c.adv, c.offset);
        _stopIt();
        uint256 r0 = uint256(_st(i_).tStop) + W + 1;
        uint256 snap = vm.snapshotState();
        vm.warp(r0 - 1);
        _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        (bool ok,) = _as(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        assertFalse(ok, "no release while a window runs");
        vm.revertToState(snap);
        uint256 first = this.releaseX(r0);
        vm.revertToState(snap);
        uint256[SECONDS_] memory at =
            [r0 + 1, _due(0), _due(1), _due(2), _due(2) + 1, _due(1) + 1, r0 + 400 days];
        for (uint256 k = 0; k < SECONDS_; k++) {
            if (at[k] < r0) continue;
            if (this.releaseX(at[k]) != first) turns = true;
            vm.revertToState(snap);
        }
    }

    function releaseX(uint256 at) external returns (uint256) {
        return _releaseAt(at);
    }

    function test_A6_ends_theSecondOfTheRelease() public {
        for (uint256 k = 0; k < 2 * STOPS * 3 * 3 * 2; k++) {
            c.adv = k & 1 != 0;
            c.judge = k & 2 != 0;
            c.stop = (k / 4) % STOPS;
            c.offset = [uint256(0), 5 days, 40 days][(k / 4 / STOPS) % 3];
            c.unpaid = k / 4 / STOPS / 3;
            if (c.judge && c.stop == 4) continue;
            uint256 snap = vm.snapshotState();
            bool turns = this.cellX();
            vm.revertToStateAndDelete(snap);
            cells++;
            if (turns) moved++;
            // the second turns the money only with no judge, and only where a period falls due after every window
            uint256 last = _paperDue();
            assertEq(turns, !c.judge && c.unpaid != 0 && last > _paperStop() + W, "where the second matters");
        }
        emit log_named_uint("cells", cells);
        emit log_named_uint("cells where the second of the release turns the money", moved);
        assertEq(cells, 162);
    }

    /// The last period's due second and the stop, counted from t0.
    function _paperDue() internal view returns (uint256) {
        return (c.adv ? 2 : 3) * PERIOD + c.offset;
    }

    function _paperStop() internal view returns (uint256) {
        return c.stop < 2 ? 3 * PERIOD : 2 * PERIOD + 4 days;
    }

    /// While the term runs, and while a notice does, a release needs both words, whoever sends it and however long
    /// the contract has stood; from the stop on it waits for the windows.
    function test_A6_ends_noReleaseWhileTheTermRuns() public {
        _opened(false, 0);
        uint256 t0 = _st(i_).t0;
        uint256[4] memory at = [t0, t0 + 1 days, t0 + W + 1, t0 + 500 days];
        for (uint256 k = 0; k < 4; k++) {
            vm.warp(at[k]);
            _refused();
        }
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
        uint256 stop = _st(i_).tStop;
        at = [vm.getBlockTimestamp(), stop - 1, stop, stop + W];
        for (uint256 k = 0; k < 4; k++) {
            vm.warp(at[k]);
            _refused();
        }
        vm.warp(stop + W + 1);
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
    }

    function _refused() internal {
        address[3] memory who = [STRANGER, SERVING, PAYING];
        for (uint256 k = 0; k < 3; k++) {
            (bool ok,) = _as(i_, who[k], abi.encodeCall(MiknahTerm.release, ("", "")));
            assertFalse(ok, "not yet, and not by one word");
        }
        assertEq(_st(i_).phase, 2);
    }

    // ---- a last period not yet due, on a contract that has its judge ----

    /// Payment in arrears with forty days to pay and windows of thirty. The serving side waits for the due second,
    /// as the terms bid it; the windows close before, a stranger releases, and the period is never paid. Filed inside
    /// the window, on a period not yet due, the claim is answered and the period paid.
    function test_A6_note_withAJudgeTooTheLastPeriodIsReleasedBeforeItIsDue() public {
        (c.adv, c.stop, c.offset, c.unpaid, c.judge) = (false, 0, 40 days, 1, true);
        _opened(false, 40 days);
        _stopIt();
        uint256 snap = vm.snapshotState();
        uint256 r0 = uint256(_st(i_).tStop) + W + 1;
        assertLt(r0, _due(2), "the release is due and the period is not");
        assertEq(_releaseAt(r0), 230 ether, "two periods and the row");
        vm.revertToState(snap);
        vm.warp(r0 - 1);
        _must(i_, SERVING, _file(0, 1), "filed in the last second, before the period is due");
        assertEq(_bn(i_).claimOf(0).demand, DUES);
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")), "and paid");
        vm.warp(r0 + 400 days);
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        _drain(i_);
        assertEq(tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) - s0, 330 ether);
    }

    /// The paying side withheld the last periods and gave notice; the serving side let its window for them close, so
    /// that no claim and no ruling can touch them any more. The named judge leaves between the window's end and the
    /// release: the contract has no judge, and the next call pays every one of those periods out of the deposit. Sent
    /// in the first second it is due, the release brings the deposit home whole and the leaving finds nothing.
    function test_A6_note_theJudgeLeavesAfterTheWindowsAndDuesNobodyClaimedArePaid() public {
        for (uint256 u = 1; u < 4; u++) {
            uint256 snap = vm.snapshotState();
            this.lateX(u);
            vm.revertToStateAndDelete(snap);
        }
    }

    function lateX(uint256 unpaid) external {
        (c.adv, c.stop, c.offset, c.unpaid, c.judge) = (false, 0, 5 days, unpaid, true);
        _opened(false, 5 days);
        _stopIt();
        uint256 r0 = uint256(_st(i_).tStop) + W + 1;
        vm.warp(r0);
        (bool ok, bytes memory ret) = _as(i_, SERVING, _file(0, 1));
        assertTrue(!ok && _err(ret) == MiknahStore.WindowClosed.selector, "no claim any more");
        uint256 snap = vm.snapshotState();
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.release, ("", "")), "the release first");
        assertFalse(_resign(i_, 0), "the seat closed with it");
        _drain(i_);
        uint256 first = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) - s0;
        assertEq(first, (3 - unpaid) * DUES + 30 ether);
        vm.revertToState(snap);
        assertTrue(_resign(i_, 0), "the judge first");
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.release, ("", "")), "the same release after it");
        _drain(i_);
        uint256 second = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) - s0;
        assertEq(second - first, unpaid * DUES, "every period withheld, up to the deposit");
    }

    // ---- one-time sums ----

    uint256 internal onceAt;

    /// A link with one one-time item of `v`, held `wait` seconds.
    function _once(int256 v, uint256 wait) internal returns (bytes memory) {
        _newLink(i_, 3, 0, 50 ether, 1);
        onceAt = vm.getBlockTimestamp() + wait;
        delete lk.items;
        lk.items.push();
        (lk.items[0].amount, lk.items[0].at) = (v, wait == 0 ? 0 : uint64(onceAt));
        return _linkData(i_);
    }

    /// A sum held for later is whose the link says, once, at its second and not before, whatever stops the contract
    /// and whenever it is released, and with the record moved in between it goes to the key in office.
    function test_A6_ends_aHeldSumIsPaidOnceAndToItsSide() public {
        for (uint256 k = 0; k < 48; k++) {
            uint256 snap = vm.snapshotState();
            this.onceX(k & 1 != 0, k & 2 != 0, (k / 4) % 3, k / 12);
            vm.revertToStateAndDelete(snap);
        }
    }

    function onceX(bool toServing, bool moves, uint256 stop, uint256 when) external {
        _opened(false, 0);
        _pay();
        _must(i_, STRANGER, _once(toServing ? int256(60 ether) : -int256(60 ether), when == 0 ? 0 : (when == 1 ? 10 days : 300 days)), "link");
        uint256 held = _es(i_).onceHeld;
        assertEq(held, when == 0 ? 0 : 60 ether);
        // the paying side's fund is a key; the serving side's payout is a place and stays where it is
        address to = toServing ? SERVING_PAYOUT : PAYING;
        if (moves) {
            _handOn(PAYING_PK, 0xC0DE00A7);
            cases[i_].ppk = 0xC0DE00A7;
            if (!toServing) to = vm.addr(0xC0DE00A7);
        }
        bytes memory take_ = abi.encodeCall(MiknahTerm.claimOnce, (0));
        if (when != 0) {
            vm.warp(onceAt - 1);
            (bool early,) = _as(i_, _S(i_), take_);
            assertFalse(early, "not before its second");
        }
        if (when == 3) _takeOnce(to, take_); // taken while the contract runs
        if (stop == 0) _must(i_, _P(i_), _releaseBoth(i_), "both release");
        else if (stop == 1) assertTrue(_resign(i_, 0));
        else _must(i_, _S(i_), _file(1, 1), "the serving side's own claim");
        if (stop != 0) {
            vm.warp(vm.getBlockTimestamp() + 90 days);
            _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
            _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        }
        if (when == 1 || when == 2) {
            // the end's stray balance is the paying side's; a sum that waits for its second is no stray
            _must(i_, STRANGER, abi.encodeCall(Miknah.sweep, (_P(i_), address(tok))), "sweep");
            assertEq(tok.balanceOf(address(cases[i_].inst)) - _claimableAll(), 60 ether, "it waits where it is");
            _takeOnce(to, take_); // after the end
        }
        if (when != 0) {
            (bool again,) = _as(i_, _S(i_), take_);
            assertFalse(again, "once");
        }
        _drain(i_);
        assertEq(tok.balanceOf(address(cases[i_].inst)), 0, "nothing is left behind");
    }

    /// What the judge has not drawn yet.
    function _claimableAll() internal view returns (uint256 c) {
        (, c) = cases[i_].inst.accountOf(JUDGE_A, address(tok));
    }

    function _takeOnce(address to, bytes memory data) internal {
        if (vm.getBlockTimestamp() < onceAt) vm.warp(onceAt);
        uint256 b = tok.balanceOf(to);
        _must(i_, STRANGER, data, "claimOnce");
        assertEq(tok.balanceOf(to) - b, 60 ether, "to the end as it reads now");
    }

    /// A bonus of 600 the sides mean for the half-year. The serving side has it the day after it signed: it stops the
    /// term by a claim of its own, lets the claim lapse, and the sum waits for its second and is paid.
    function test_A6_note_aHeldBonusOutlivesTheTerm() public {
        _opened(false, 0);
        _pay();
        _must(i_, STRANGER, _once(int256(600 ether), 180 days), "link");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _must(i_, SERVING, _file(1, 1), "file");
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        vm.warp(vm.getBlockTimestamp() + 31 days);
        _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        vm.warp(onceAt);
        uint256 b = tok.balanceOf(SERVING_PAYOUT);
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), "claimOnce");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - b, 600 ether, "for one day of service");
        assertEq(_bn(i_).claimOf(0).executed, 0, "and a claim that came to nothing");
    }

    // ---- the longest a side can hold the other's escrow alone ----

    /// The serving side lets its window run to the last second and files its two types then; the paying side answers at
    /// once; the claims run their course and lapse. The escrow is home after the window, one response and one
    /// follow-up window, and not a second later, whatever the serving side does after the stop.
    function test_A6_ends_theLongestWait() public {
        _opened(false, 0);
        _pay();
        _must(i_, PAYING, _file(2, 1), "the paying side stops the term");
        uint256 stop = vm.getBlockTimestamp();
        vm.warp(stop + W);
        _must(i_, SERVING, _file(0, 1), "file");
        _must(i_, SERVING, _file(1, 1), "file");
        _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        vm.warp(stop + W + 7 days); // the response window's last second
        for (uint64 k = 1; k < 3; k++) _must(i_, PAYING, abi.encodeCall(MiknahTerm.contest, (k, "")), "contest");
        vm.warp(stop + W + 14 days + 1);
        for (uint64 k = 1; k < 3; k++) _must(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (k)), "lapse");
        _must(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        assertEq(_st(i_).phase, 3);
    }
}
