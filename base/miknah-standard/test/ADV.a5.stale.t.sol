// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA5Kit} from "./ADV.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A5, script 2: a word given at one moment, the world changed, the word landed. Settlements on
/// ladders of every shape; two settlements at once; a word that names a claim by a number not yet taken; a filing
/// signed and kept; a ruling on its way.
contract AdvA5Stale is AdvA5Kit {
    uint256 internal rnd;
    uint256 internal lastC;
    uint256 internal lastV;
    uint256 internal lastE;
    /// Whether `settle` reads the signed sum as the whole from the filing on (the change this seat tried).
    bool internal constant WHOLE = false;

    function setUp() public {
        setUpBase();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "stale")));
        return n == 0 ? 0 : rnd % n;
    }

    function _openWith(ClaimType[] memory cts, bool inAdv, uint256 bond_, uint32 notice_) internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (0, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.depositPeriods, t.offer.notice, t.offer.bond, t.offer.inAdvance) = (12, notice_, bond_, inAdv);
        t.offer.claimTypes = cts;
        _papers(t, q);
        _begin(t, quote);
        _count0();
    }

    function _one(uint8 side, bytes32 class, Rung memory g) internal pure returns (ClaimType memory) {
        Rung[] memory l = new Rung[](2);
        l[1] = g;
        return ClaimType(side, 30 days, class, 1, l);
    }

    function _answered(uint64 c, uint8 side) internal {
        _must(side == 0 ? _p() : _s(), abi.encodeCall(MiknahTerm.contest, (c, "")), "contest");
        _must(side == 0 ? _s() : _p(), abi.encodeCall(MiknahTerm.followUp, (c, "")), "follow up");
    }

    // ---- the paying side's mirror ----

    /// Under payment in advance the serving side agrees to give the month back, 100, for a claim to the month and one
    /// period more; the paying side has the month back by another claim first and lands the paper after.
    function test_A5_stale_theMonthGivenBackTwice() public {
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _one(1, keccak256("the month back"), rung(0, 0, 0, 0, 10000, 0, 1));
        cts[1] = _one(1, keccak256("the month back and one more"), rung(0, 0, 1, 0, 10000, 0, 1));
        _openWith(cts, true, 500 ether, 1);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _must(_p(), _fileData(0, 1), "file");
        _must(_p(), _fileData(1, 1), "file the second");
        assertEq(bn.claimOf(1).demand, 200 ether);
        _answered(1, 1);
        uint256 b = _wealthP();
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first, by silence");
        assertEq(_wealthP() - b, 100 ether, "the month");
        assertTrue(_settleAt(1, 100 ether, _p()));
        assertEq(_wealthP() - b, WHOLE ? 100 ether : 200 ether, "agreed 100 for the month");
    }

    // ---- every shape of a ladder ----

    /// One claim on a random rung over unpaid dues, the paying side's word to a random sum of it given once it is
    /// followed up, and the two periods then paid, credited, or paid out of the deposit after the judge has gone:
    /// what came in after the word, and what the word then brought.
    function _shape(uint256 seed) internal returns (bool over) {
        rnd = seed;
        Rung memory g = rung(_r(2) == 0 ? 10000 : uint16(1 + _r(9999)), 0, 0, 0, 0, 0, 1);
        if (_r(2) == 0) g.noticeBps = uint16(1 + _r(10000));
        if (_r(3) == 0) g.periods = uint32(1 + _r(3));
        if (_r(3) == 0) g.escrowBps = uint16(1 + _r(3000));
        if (_r(3) == 0) g.fixed_ = 1 + _r(200 ether);
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(0, keccak256("dues"), g);
        _openWith(cts, _r(2) == 0, 50 ether, uint32(1 + _r(4)));
        vm.warp(vm.getBlockTimestamp() + (1 + _r(3)) * uint256(PERIOD) + _r(25 days));
        _must(_s(), _fileData(0, 1), "file");
        _answered(0, 0);
        lastV = 1 + _r(bn.claimOf(0).demand);
        uint256 b = _wealthS();
        uint256 way = _r(4);
        if (way == 0) for (uint256 i = _r(4); i > 0; i--) _as(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        if (way == 1) for (uint256 i = _r(4); i > 0; i--) _creditBy(STRANGER);
        if (way == 2) _resign(JUDGE_A, 0);
        vm.warp(vm.getBlockTimestamp() + _r(30 days));
        if (way == 3) _as(STRANGER, abi.encodeCall(Miknah.advance, (id, 1)));
        _as(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok)))); // what has fallen due is paid
        lastC = _wealthS() - b;
        bool ok = _settleAt(0, lastV, _s());
        assertTrue(ok);
        lastE = _wealthS() - b - lastC;
        assertLe(lastC + lastE, bn.claimOf(0).demand + lastC * (10000 - g.unpaidBps) / 10000 + 1, "never past the rung filed");
        // the word is to `lastV` for all of the claim: past that, and past what came in without it, is too much
        over = lastC + lastE > (lastC > lastV ? lastC : lastV);
    }

    function testFuzz_A5_shapes(uint256 seed) public {
        bool over = _shape(seed);
        if (WHOLE) assertFalse(over);
    }

    function test_A5_shapesReach() public {
        uint256 n;
        uint256 none;
        uint256 most;
        for (uint256 i = 0; i < 200; i++) {
            uint256 snap = vm.snapshotState();
            bool over = _shape(uint256(keccak256(abi.encode("shape", i))));
            (uint256 c, uint256 v, uint256 e) = (lastC, lastV, lastE);
            vm.revertToStateAndDelete(snap);
            if (c == 0) none++;
            if (!over) continue;
            n++;
            uint256 x = c + e - (c > v ? c : v);
            if (x > most) most = x;
        }
        console2.log("of 200 papers landed", 200 - none, "after some of the dues had come in; collected past the sum agreed", n);
        console2.log("the most past it, in thousandths", most / 1e15);
        if (WHOLE) assertEq(n, 0);
        else assertGt(n, 20);
    }

    // ---- two papers at once ----

    /// The serving side agrees 250 in two papers over the same dues, 150 for the first claim (the 200 of dues) and
    /// 100 for the second (the same dues and 100 of notice), and hands both words over. The paying side lands them.
    function _twoPapers(bool smallFirst) internal returns (uint256 got) {
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _one(0, keccak256("the dues"), rung(10000, 0, 0, 0, 0, 0, 1));
        cts[1] = _one(0, keccak256("the dues and the notice"), rung(10000, 10000, 0, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 1);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(_s(), _fileData(0, 1), "file");
        _must(_s(), _fileData(1, 1), "file the second");
        uint256 b = _wealthS();
        if (smallFirst) assertTrue(_settleAt(1, 100 ether, _p()));
        assertTrue(_settleAt(0, 150 ether, _p()));
        if (!smallFirst) assertTrue(_settleAt(1, 100 ether, _p()));
        got = _wealthS() - b;
    }

    function test_A5_stale_twoPapersTheOrderIsTheLandersOwn() public {
        uint256 snap = vm.snapshotState();
        uint256 a = _twoPapers(false);
        vm.revertToState(snap);
        uint256 b = _twoPapers(true);
        console2.log("agreed 250 in two papers; the first landed first", a / 1 ether, "the second landed first", b / 1 ether);
        assertEq(a, WHOLE ? 150 ether : 250 ether);
        assertEq(b, 100 ether);
    }

    // ---- a paper stops no clock ----

    /// The paying side gives its word to 200 inside the response window and, taking the matter for settled, does not
    /// contest. The serving side lets the window run out and takes the rung filed.
    function test_A5_stale_aPaperStopsNoClock() public {
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(0, keccak256("the dues and the notice"), rung(10000, 10000, 0, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 3);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(_s(), _fileData(0, 1), "file");
        uint256 b = _wealthS();
        vm.warp(uint256(bn.claimOf(0).respondBy) + 1);
        _must(_s(), abi.encodeCall(MiknahTerm.advanceClaim, (0)), "by silence");
        assertEq(_wealthS() - b, 500 ether);
    }

    // ---- a claim named by a number nobody has taken ----

    /// The paying side agrees 100 for the claim it has been told is coming (the dues and the notice, 500) and names
    /// it by the number it will take, 0. The serving side files another first, worth 100, and lands the paper on it.
    function test_A5_stale_aNumberNotYetTaken() public {
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _one(0, keccak256("the dues and the notice"), rung(10000, 10000, 0, 0, 0, 0, 1));
        cts[1] = _one(0, keccak256("a period"), rung(0, 0, 1, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 3);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        uint256 e = vm.getBlockTimestamp() + 1 days;
        bytes memory w = _word(1, settleHash(0, 100 ether, e));
        _must(_s(), _fileData(1, 1), "another first");
        _must(_s(), abi.encodeCall(MiknahTerm.settle, (0, 100 ether, e, "", w)), "the paper lands on it");
        _must(_s(), _fileData(0, 1), "and the one it was meant for");
        assertEq(bn.claimOf(0).executed, 100 ether);
        assertEq(bn.claimOf(1).demand, 500 ether, "whole");
    }

    // ---- a filing signed and kept ----

    /// The serving side signs its filing for two unpaid periods and lets the paying side have it; the paying side
    /// pays up, and months later files the serving side's claim for it: the term stops that second with no notice,
    /// and the one type that carries the notice is spent at nothing.
    function test_A5_stale_theFilingInTheOthersHand() public {
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory l = new Rung[](3);
        (l[1], l[2]) = (rung(10000, 0, 0, 0, 0, 0, 1), rung(10000, 10000, 0, 0, 0, 0, 1));
        cts[0] = ClaimType(0, 30 days, keccak256("dues"), 1, l);
        _openWith(cts, false, 50 ether, 3);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        bytes[] memory w = new bytes[](1);
        w[0] = _word(0, fileHash(0, 1));
        for (uint64 n = 0; n < 5; n++) {
            _must(_p(), abi.encodeCall(MiknahTerm.pay, (n)), "pay");
            vm.warp(vm.getBlockTimestamp() + (n == 0 ? 0 : uint256(PERIOD)));
        }
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (5)), "the period running");
        (uint8[] memory a, uint8[] memory b) = (new uint8[](1), new uint8[](1));
        b[0] = 1;
        _must(_p(), abi.encodeCall(MiknahTerm.fileClaim, (a, b, w)), "the serving side's own claim");
        assertEq(bn.claimOf(0).demand, 0);
        assertTrue(bn.status().lastSet && bn.status().tStop == vm.getBlockTimestamp(), "stopped, with no notice");
        (bool ok,) = _as(_s(), _fileData(0, 2));
        assertFalse(ok, "the type is spent");
    }

    // ---- a month paid ahead after the window to ask it back has closed ----

    /// Under payment in advance a judge leaves on the first day of an unpaid month whose due second lies past the
    /// paying side's claim window. Whatever the paying side files inside the window counts nothing paid ahead; once
    /// the window has closed anyone's call pays the month whole out of the deposit. Paying the month by its own hand
    /// first, and filing then, brings it back.
    function test_A5_stale_theMonthPaidAfterTheWindow() public {
        uint256 snap = vm.snapshotState();
        assertEq(_monthAhead(false), 100 ether, "a month for one day, and nothing asks it back");
        vm.revertToState(snap);
        assertEq(_monthAhead(true), 0, "paid first, then filed for");
    }

    function _monthAhead(bool paysFirst) internal returns (uint256 out) {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (0, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.dueOffset, t.offer.bond, t.offer.inAdvance) = (10 days, 500 ether, true);
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(1, keccak256("the month back"), rung(0, 0, 0, 0, 10000, 0, 1));
        cts[0].claimWindow = 7 days;
        t.offer.claimTypes = cts;
        _papers(t, q);
        _begin(t, quote);
        uint256 b = _wealthP() + 300 ether + 2 * bn.escrow().lf; // what the paying side holds, its escrow included
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _resign(JUDGE_A, 0);
        if (paysFirst) _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        _must(_p(), _fileData(0, 1), "file");
        assertEq(bn.claimOf(0).demand, paysFirst ? 100 ether : 0);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "by silence");
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        out = b - _wealthP();
    }

    // ---- the last period, released before it falls due ----

    /// In arrears a judge leaves on the second day of period 1: the term stops there, that period falls due 33 days
    /// later, and every claim window (30 days) closes first. Step 3 of s6 pays what has fallen due; a release in
    /// between, which is anyone's, gives the deposit back with the period unpaid. Filing for it keeps it.
    function test_A5_stale_theLastPeriodReleasedBeforeItFellDue() public {
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(0, keccak256("the dues"), rung(10000, 0, 0, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 1);
        vm.warp(vm.getBlockTimestamp() + uint256(PERIOD) + 2 days);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        uint256 b = _wealthS();
        _resign(JUDGE_A, 0);
        vm.warp(vm.getBlockTimestamp() + 30 days + 1);
        (,, uint256 due) = bn.dueOf(1);
        assertGt(due, vm.getBlockTimestamp(), "not yet due");
        uint256 snap = vm.snapshotState();
        _must(_p(), abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        assertEq(_wealthS() - b, 50 ether, "the bond, and nothing for period 1");
        vm.revertToState(snap);
        vm.warp(due + 1);
        _must(_p(), abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        assertEq(_wealthS() - b, 150 ether, "three days on: the bond and the period");
    }

    // ---- words that name no figure, and a ruling on its way ----

    /// The paying side's word to pay what the claim comes to, kept until the judge has gone and the dues have been
    /// paid out of the deposit: the rung filed, once.
    function test_A5_stale_theWordToPay() public {
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(0, keccak256("the dues and the notice"), rung(10000, 10000, 0, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 3);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(_s(), _fileData(0, 1), "file");
        bytes memory w = _word(1, claimHash("RespondPay", 0));
        uint256 b = _wealthS();
        _resign(JUDGE_A, 0);
        vm.warp(vm.getBlockTimestamp() + 6 days + 1);
        _must(_s(), abi.encodeCall(MiknahTerm.respondPay, (0, w)), "respondPay");
        assertEq(_wealthS() - b, 500 ether, "the rung filed and no more");
    }

    /// A ruling for the whole rung is on its way; the dues are paid in front of it: the rung, once, whoever pays.
    function test_A5_stale_theRulingOnItsWay() public {
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _one(0, keccak256("the dues and the notice"), rung(10000, 10000, 0, 0, 0, 0, 1));
        _openWith(cts, false, 50 ether, 3);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(_s(), _fileData(0, 1), "file");
        _answered(0, 0);
        uint256 b = _wealthS();
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        assertTrue(_creditBy(STRANGER));
        assertTrue(_ruleOn(JUDGE_A, 1, 1));
        assertEq(_wealthS() - b, 500 ether);
    }
}
