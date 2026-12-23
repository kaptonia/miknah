// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue, IGaleedRouter, RouteView} from "../../src/IGaleedVenue.sol";
import {Miknah} from "../../src/Miknah.sol";
import {MiknahTerm} from "../../src/MiknahTerm.sol";
import {MiknahBench} from "../../src/MiknahBench.sol";
import {MiknahStore} from "../../src/MiknahStore.sol";
import {MiknahVerifier} from "../../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../../src/interfaces.sol";
import {MiknahBase} from "../MiknahBase.sol";
import {console} from "forge-std/console.sol";

/// Names the member whose index is the seat ordinal divided by `per` (see the round-2 file).
contract OrdinalRouterR3 is IGaleedRouter {
    uint256 internal immutable per;

    constructor(uint256 per_) {
        per = per_;
    }

    function route(RouteView calldata v) external view returns (uint256) {
        return uint256(v.seat) / per;
    }
}

/// ADV seat, audit round 3: attacks on the bytes of Court 4084a8e8.
contract MiknahAdvR3 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;

    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    bytes32 internal constant RELEASE_HASH = keccak256(abi.encode(keccak256("Release()")));
    uint256 internal constant TX_CAP = 16_777_216;

    function setUp() public {
        setUpBase();
    }

    function _t() internal view returns (MiknahTerm) {
        return MiknahTerm(address(inst));
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _empty() internal pure returns (Rung memory) {
        return rung(0, 0, 0, 0, 0, 0, 0);
    }

    function _file(address from, uint8 ty_, uint8 rg_, bytes memory sig) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0], sg[0]) = (ty_, rg_, sig);
        vm.prank(from);
        _t().fileClaim(ty, rg, sg);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    /// The seats in flight are exactly the standing seat and the seat of each open claim (the walk `_judgeLeft`
    /// now relies on).
    function _inFlightIsStandingAndOpenClaims() internal view {
        MiknahStore.Status memory s = _b().status();
        for (uint64 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, i);
            if (st.state > 1) continue;
            bool known = s.standing != 0 && i == s.standing - 1;
            for (uint64 c = 0; !known && c < s.claims; c++) {
                MiknahStore.Claim memory cl = _b().claimOf(c);
                if (cl.seat != 0 && cl.seat - 1 == i && cl.step != 0 && cl.step < 4) known = true;
            }
            assertTrue(known, "a seat in flight that is neither the standing seat nor an open claim's");
        }
    }

    function _paidThroughWithinSettled() internal view {
        MiknahStore.Status memory s = _b().status();
        assertLe(s.paidThrough, s.settled, "paidThrough never passes settled");
    }

    function _resignStanding(address judge) internal {
        bytes32 h = sha256(RESIGNATION);
        uint64 seat = _b().status().standing - 1;
        vm.prank(judge, judge);
        inst.resign(id, seat, h, RESIGNATION);
    }

    // ==================================================================
    // release under both consents, by the sender's own claims
    // ==================================================================

    function _liveWithBond(uint256 bond_) internal returns (ContractTerms memory t) {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        t = namedTerms(JUDGE_A, quote);
        t.offer.bond = bond_;
        (inst, id) = open(t, quote);
    }

    /// The round-2 attack (a stale Release() erasing a later claim) is refused; the claimant itself, sending,
    /// ends its own claims at nothing; with both sides' claims open neither side can.
    function test_R3_held_releaseEndsOnlyTheSendersOwnClaims() public {
        _liveWithBond(200 ether);
        bytes memory payingRelease = sign(PAYING_PK, actionDigest(address(inst), RELEASE_HASH));
        bytes memory servingRelease = sign(SERVING_PK, actionDigest(address(inst), RELEASE_HASH));
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(PAYING, 1, 2, ""); // claim 0, the paying side's, against the bond
        uint256 snap = vm.snapshotState();
        // the serving side with the paying side's old consent: refused
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        _t().release("", payingRelease);
        // the paying side itself, with the serving side's consent: its own claim ends at nothing
        vm.prank(PAYING);
        _t().release(servingRelease, "");
        assertEq(_b().claimOf(0).outcome, 4);
        assertEq(_b().status().phase, 3);
        vm.revertToState(snap);
        // the serving side files too: now neither side can release by consent
        _file(SERVING, 0, 1, "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        _t().release(servingRelease, "");
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        _t().release("", payingRelease);
        _inFlightIsStandingAndOpenClaims();
    }

    /// What remains of a stale Release(): it ends the contract at a second the holder chooses while no claim is
    /// open, so a filing in flight can be overtaken (standard s10 says a consent agrees to the release "its own
    /// unused claim windows included"). The filing then finds the contract ended.
    function test_R3_note_staleReleaseOvertakesAFilingInFlight() public {
        _liveWithBond(200 ether);
        bytes memory payingRelease = sign(PAYING_PK, actionDigest(address(inst), RELEASE_HASH));
        vm.warp(vm.getBlockTimestamp() + PERIOD + 10 days);
        // the paying side's fileClaim is in the mempool; the serving side lands its release first
        vm.prank(SERVING);
        _t().release("", payingRelease);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 2);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        _t().fileClaim(ty, rg, sg);
    }

    // ==================================================================
    // _paidBy
    // ==================================================================

    function _advanceTerms(Rung memory servingRung, uint32 depositPeriods_) internal returns (ContractTerms memory t) {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 500 ether;
        t.offer.depositPeriods = depositPeriods_;
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        (a[0], a[1]) = (_empty(), servingRung);
        cts[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 1, a);
        Rung[] memory b = new Rung[](2);
        (b[0], b[1]) = (_empty(), rung(0, 0, 0, 0, 10000, 0, 1));
        cts[1] = ClaimType(1, 30 days, keccak256("class: prepaid refund"), 1, b);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, encodeQuote(defaultQuote(true)));
    }

    /// The round-2 finding: a last period paid through `respondPay`, or out of the deposit by the claim, now
    /// counts as paid ahead.
    function test_R3_held_paidByRespondPayAndByExecutionCount() public {
        _advanceTerms(rung(10000, 0, 0, 0, 0, 0, 1), 3);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(SERVING, 0, 1, "");
        uint256 snap = vm.snapshotState();
        vm.prank(PAYING);
        _t().respondPay(0, "");
        _paidThroughWithinSettled();
        _file(PAYING, 1, 1, "");
        assertEq(_b().claimOf(1).demand, 100 ether, "paid through respondPay");
        vm.revertToState(snap);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _t().advanceClaim(0);
        _paidThroughWithinSettled();
        _file(PAYING, 1, 1, "");
        assertEq(_b().claimOf(1).demand, 100 ether, "paid out of the deposit by the claim");
    }

    /// Bounded by the deposit, the claim collects less than the dues: nothing counts as paid ahead.
    function test_R3_held_paidByAShortExecutionDoesNotCount() public {
        _advanceTerms(rung(10000, 0, 0, 0, 0, 0, 1), 1); // deposit one period
        vm.warp(vm.getBlockTimestamp() + PERIOD + 10 days); // periods 0 and 1 unpaid: 200, deposit 100
        _file(SERVING, 0, 1, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _t().advanceClaim(0);
        assertEq(_b().claimOf(0).executed, 100 ether);
        _paidThroughWithinSettled();
        _file(PAYING, 1, 1, "");
        assertEq(_b().claimOf(1).demand, 0, "period 1 was never paid");
    }

    /// A rung that carries only part of the unpaid dues never counts, even where the rest of the rung (here a
    /// fixed sum) makes what moved pass the dues: the money is not read as dues. The paying side that pays such
    /// a claim and wants its refund pays the period by `pay` first.
    function test_R3_note_paidByReadsTheWholeUnpaidShareOnly() public {
        _advanceTerms(rung(5000, 0, 0, 0, 0, 80 ether, 1), 3);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(SERVING, 0, 1, "");
        assertEq(_b().claimOf(0).demand, 130 ether);
        vm.prank(PAYING);
        _t().respondPay(0, "");
        _file(PAYING, 1, 1, "");
        assertEq(_b().claimOf(1).demand, 0, "130 moved, more than the 100 of dues, yet no refund");
    }

    /// Ruled at a lower rung that carries the whole unpaid share, under a filed rung that carries none: the
    /// execution collects the dues in full, and they count.
    function test_R3_held_paidByAtALowerRuledRung() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 500 ether;
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        (a[0], a[1], a[2]) = (_empty(), rung(10000, 0, 0, 0, 0, 0, 1), rung(0, 0, 2, 0, 0, 0, 1));
        cts[0] = ClaimType(0, 30 days, keccak256("class: dues or penalty"), 1, a);
        Rung[] memory b = new Rung[](2);
        (b[0], b[1]) = (_empty(), rung(0, 0, 0, 0, 10000, 0, 1));
        cts[1] = ClaimType(1, 30 days, keccak256("class: prepaid refund"), 1, b);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(SERVING, 0, 2, ""); // demand: two periods, 200
        vm.prank(PAYING);
        _t().contest(0, "");
        vm.prank(SERVING);
        _t().followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(_b().claimOf(0).executed, 100 ether);
        _paidThroughWithinSettled();
        _file(PAYING, 1, 1, "");
        assertEq(_b().claimOf(1).demand, 100 ether);
    }

    // ==================================================================
    // a judge's leaving: the walk over the standing seat and the open claims
    // ==================================================================

    /// The judge resigns on its standing seat after letting one ruling window run out and while another runs:
    /// the run-out seat is `lapsed`, the running one `closed`, and no seat stays in flight.
    function test_R3_held_leavingLapsesTheRunOutSeatWhicheverSeatItLeavesBy() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1, ""); // claim 0, seat 1
        vm.prank(PAYING);
        _t().contest(0, "");
        vm.prank(SERVING);
        _t().followUp(0, "");
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(PAYING, 1, 1, ""); // claim 1, seat 2
        vm.prank(SERVING);
        _t().contest(1, "");
        vm.prank(PAYING);
        _t().followUp(1, "");
        _inFlightIsStandingAndOpenClaims();
        vm.warp(vm.getBlockTimestamp() + 4 days + 1); // seat 1's window has run out, seat 2's runs
        _resignStanding(JUDGE_A);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned");
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed: its window had run out");
        assertEq(inst.seatOf(id, 2).state, 5, "closed");
        _inFlightIsStandingAndOpenClaims();
        // the claims run on with no judge: both followed up, both end at their default rungs
        _t().advanceClaim(0);
        _t().advanceClaim(1);
        assertEq(_b().claimOf(0).outcome, 6);
        assertEq(_b().claimOf(1).outcome, 6);
        assertEq(inst.seatOf(id, 1).rulingCredited, 0);
        _solvent();
    }

    // ==================================================================
    // the router track's seat budget
    // ==================================================================

    /// A router-track case with fifteen claims followed up and judges coming and going: once 2,048 seats have
    /// been opened, the next leaving is followed by no draw and the contract has no judge, with members left in
    /// the pool. The claims then end at their default rungs and the contract releases. Every entry on the way
    /// fits a transaction; the costliest draw is the last one before the budget.
    function test_R3_gas_seatBudget_router_m150_k15() public {
        fundBoth();
        uint256 m = 150;
        uint256 k = 15;
        bytes memory quote = encodeQuote(defaultQuote(true));
        address[] memory members = new address[](m);
        bytes32[] memory words = new bytes32[](m);
        for (uint256 i = 0; i < m; i++) {
            members[i] = address(uint160(0x100000 + i));
            words[i] = WORD;
        }
        bytes32 T = logic.PROXY_CODEHASH();
        address router = address(new OrdinalRouterR3(k + 1));
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), uint64(vm.getBlockTimestamp() + 3650 days), router);
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        ClaimType[] memory cts = new ClaimType[](k);
        for (uint256 c = 0; c < k; c++) {
            Rung[] memory a = new Rung[](2);
            (a[0], a[1]) = (_empty(), rung(10000, 0, 0, 0, 0, 0, 1));
            cts[c] = ClaimType(0, 30 days, keccak256(abi.encode("class", c)), 1, a);
        }
        t.offer.claimTypes = cts;
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        {
            bytes memory ss = servingSig(t);
            bytes memory ps = payingSig(t);
            inst.init(t, quote, ss, ps, members, words);
        }
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        {
            uint8[] memory ty = new uint8[](k);
            uint8[] memory rg = new uint8[](k);
            bytes[] memory sg = new bytes[](k);
            for (uint256 c = 0; c < k; c++) (ty[c], rg[c]) = (uint8(c), 1);
            vm.prank(SERVING);
            _t().fileClaim(ty, rg, sg);
        }
        for (uint256 c = 0; c < k; c++) {
            vm.prank(PAYING);
            _t().contest(uint64(c), "");
            vm.prank(SERVING);
            _t().followUp(uint64(c), "");
        }
        bytes32 h = sha256(RESIGNATION);
        uint256 worstDraw;
        uint256 worstResign;
        uint256 turns;
        while (true) {
            uint64 seat = _b().status().standing - 1;
            address j = inst.seatOf(id, seat).judge;
            uint256 g = gasleft();
            vm.prank(j, j);
            inst.resign(id, seat, h, RESIGNATION);
            g -= gasleft();
            if (g > worstResign) worstResign = g;
            turns++;
            if (_b().status().noJudge) break;
            vm.roll(vm.getBlockNumber() + 1);
            g = gasleft();
            inst.redraw(members, words);
            g -= gasleft();
            if (g > worstDraw) worstDraw = g;
            if (turns % 32 == 0) _inFlightIsStandingAndOpenClaims();
        }
        _inFlightIsStandingAndOpenClaims();
        MiknahStore.Status memory s = _b().status();
        console.log("judges that came and went", turns);
        console.log("seats opened", s.seats);
        console.log("worst redraw", worstDraw);
        console.log("worst resign", worstResign);
        assertGe(s.seats, 2048);
        assertLt(turns, m, "no judge with members still in the pool");
        assertLt(worstDraw, TX_CAP);
        assertLt(worstResign, TX_CAP);
        // with no judge the followed-up claims end at their default rungs, then the contract releases
        for (uint64 c = 0; c < k; c++) {
            _t().advanceClaim(c);
        }
        assertEq(_b().status().openClaims, 0);
        vm.warp(vm.getBlockTimestamp() + 30 days + 1);
        _t().release("", "");
        assertEq(_b().status().terminal, 1, "NoJudge");
        _solvent();
    }

    // ==================================================================
    // the held standby fee and sweep
    // ==================================================================

    /// The held fee falls due at the period's end; anyone's `sweep` credits it to the judge standing then, once;
    /// a second sweep, an `advance` on the standing seat and calls in other phases change nothing.
    function test_R3_held_sweepSettlesTheHeldFeeOnce() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        _t().pay(0);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        inst.sweep(address(0xBEEF), address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 0, "not due inside the period");
        vm.warp(vm.getBlockTimestamp() + 20 days);
        inst.advance(id, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0, "the standing seat has no clock of its own");
        assertEq(inst.advanceOf(id, 0).standbyFee, 0);
        vm.prank(address(0xBEEF));
        inst.sweep(address(0xBEEF), address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether);
        inst.sweep(JUDGE_A, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "once");
        assertEq(_b().escrow().standbyHeld, 0);
        _solvent();
    }
}
