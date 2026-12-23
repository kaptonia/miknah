// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Seats the first member at seat 0 and the second at every later seat.
contract SecondAfterFirstRouter is IGaleedRouter {
    function route(RouteView calldata v) external pure returns (uint256) {
        return v.seat == 0 ? 0 : 1;
    }
}

/// SEC seat, audit round 3: the round-2 information items on the new bytes and the seven changes as new
/// surfaces. Every test passes on the audited bytes.
contract SecRound3 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;

    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    address internal constant J3 = address(uint160(0x001000000000000000000000000000000000000A03));
    address internal constant J4 = address(uint160(0x001000000000000000000000000000000000000A04));
    uint256 internal constant SEATS_SLOT = 45; // `_seats` in MiknahStore's layout (forge inspect)

    address[] internal members;
    bytes32[] internal words;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    // ------------------------------------------------------------------ helpers

    function bench(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function _now() internal view returns (uint256) {
        return vm.getBlockTimestamp();
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return bench(inst).status();
    }

    function _file(address sender, uint8 ty, uint8 rg) internal {
        uint8[] memory tys = new uint8[](1);
        uint8[] memory rgs = new uint8[](1);
        bytes[] memory sgs = new bytes[](1);
        (tys[0], rgs[0]) = (ty, rg);
        vm.prank(sender);
        term(inst).fileClaim(tys, rgs, sgs);
    }

    function _resign(address j, uint64 seat) internal {
        bytes32 h = sha256(RESIGNATION);
        vm.prank(j, j);
        inst.resign(id, seat, h, RESIGNATION);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = bench(inst).escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "the instance holds what its ledger accounts for");
    }

    /// The seats in flight are exactly the standing seat and the seat of each open claim.
    function _inFlightExact() internal view {
        MiknahStore.Status memory s = _st();
        uint256 n = s.seats;
        bool[] memory named = new bool[](n);
        if (s.standing != 0) {
            named[s.standing - 1] = true;
            assertLe(inst.seatOf(id, s.standing - 1).state, 1, "the standing seat is in flight");
        }
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = bench(inst).claimOf(i);
            if (c.seat != 0) {
                assertTrue(c.step != 0 && c.step < 4, "only an open claim holds a seat");
                assertFalse(named[c.seat - 1], "no seat named twice");
                named[c.seat - 1] = true;
                assertLe(inst.seatOf(id, c.seat - 1).state, 1, "a claim's seat is in flight");
            }
        }
        for (uint64 i = 0; i < n; i++) {
            if (!named[i]) assertGt(inst.seatOf(id, i).state, 1, "every other seat is out of flight");
        }
    }

    function _guild(address[] memory ms, address router, bool auto_) internal returns (ContractTerms memory t, bytes memory quote) {
        delete members;
        delete words;
        for (uint256 i = 0; i < ms.length; i++) {
            members.push(ms[i]);
            words.push(WORD);
        }
        quote = encodeQuote(defaultQuote(auto_));
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 exp = uint64(_now() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, keccak256("roster"), exp, router);
        vm.roll(vm.getBlockNumber() + 1);
        t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
    }

    function _draw() internal {
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
    }

    function _named(bool auto_) internal returns (ContractTerms memory t, bytes memory quote) {
        quote = encodeQuote(defaultQuote(auto_));
        t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
    }

    // ================================================================== round-2 items on the new bytes

    /// SEC2-I5: the other side's earlier `Release()` reaches no open claim of the side that gave it.
    function test_R2I5_staleReleaseConsent_cannotEndTheGiversClaim() public {
        _named(true);
        bytes32 r = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        vm.warp(_now() + 2 * PERIOD);
        _file(PAYING, 1, 2);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        // the claimant itself may give its claim up, on the other side's consent
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        vm.prank(PAYING);
        term(inst).release("", "");
        assertEq(bench(inst).claimOf(0).outcome, 4);
        assertEq(_st().phase, 3);
    }

    /// SEC2-I3: a last period the paying side paid by `respondPay` now counts as paid ahead.
    function test_R2I3_lastPeriodPaidByRespondPay_isPaidAhead() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _advanceTerms(quote, 3);
        (inst, id) = open(t, quote);
        uint256 t0 = _now();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(t0 + PERIOD + 1 days);
        _file(SERVING, 0, 1);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        MiknahStore.Status memory s = _st();
        assertEq(s.paidThrough, 2);
        assertEq(s.settled, 2);
        _file(PAYING, 1, 1);
        assertEq(bench(inst).claimOf(1).demand, 100 ether);
    }

    function _advanceTerms(bytes memory quote, uint32 dp) internal returns (ContractTerms memory t) {
        t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.depositPeriods = dp;
        t.offer.bond = 150 ether;
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(5000, 0, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 1, a);
        Rung[] memory b = new Rung[](2);
        b[0] = rung(0, 0, 0, 0, 0, 0, 0);
        b[1] = rung(0, 0, 0, 0, 10000, 0, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("class: dues paid ahead"), 0, b);
        t.offer.claimTypes = cts;
    }

    /// SEC2-I1 and I2: after the judge left inside a period paid ahead, anyone's `sweep` settles the held fee
    /// back to the paying side's fund, credited there; a `sweep` naming that fund pushes it.
    function test_R2I1I2_sweepSettlesTheHeldFee_returnWaitsForAPush() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(_now() + 1 days);
        _resign(JUDGE_A, 0);
        uint256 pb = tok.balanceOf(PAYING);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(bench(inst).escrow().standbyHeld, 0, "settled by the sweep");
        assertEq(inst.owed(PAYING, address(tok)), 1 ether);
        assertEq(tok.balanceOf(PAYING), pb);
        inst.sweep(PAYING, address(tok));
        assertEq(tok.balanceOf(PAYING) - pb, 1 ether);
        // again: nothing more, nothing twice
        inst.sweep(PAYING, address(tok));
        assertEq(tok.balanceOf(PAYING) - pb, 1 ether);
        _solvent();
    }

    /// The held fee still goes to whoever stands by when it falls due; `advance` on the standing seat moves
    /// nothing now, and a `sweep` settles it.
    function test_R2_heldFee_judgeAcceptingAtTheLastSecond_settledBySweep() public {
        address[] memory ms = new address[](3);
        (ms[0], ms[1], ms[2]) = (J1, J2, J3);
        ContractTerms memory t;
        bytes memory quote;
        delete members;
        delete words;
        for (uint256 i = 0; i < 3; i++) {
            members.push(ms[i]);
            words.push(WORD);
        }
        quote = encodeQuote(defaultQuote(false));
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 exp = uint64(_now() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        t = guildTerms(GUILD, WORD, quote);
        t.offer.inAdvance = true;
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        _draw();
        address first = inst.seatOf(id, 0).judge;
        vm.prank(first, first);
        inst.accept(id, 0);
        uint256 t0 = _now();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(t0 + PERIOD - 2 days);
        _resign(first, 0);
        _draw();
        address second = inst.seatOf(id, 1).judge;
        vm.warp(t0 + PERIOD - 1);
        vm.prank(second, second);
        inst.accept(id, 1);
        vm.warp(t0 + PERIOD);
        assertEq(inst.advanceOf(id, 1).standbyFee, 0, "the standing seat runs no clock");
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0, "advance moves nothing");
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(inst.seatOf(id, 1).standbyCredited, 1 ether, "the judge standing at the period's end");
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        _inFlightExact();
        _solvent();
    }

    // ================================================================== change 1 and 5: the judge leaves

    /// A judge who resigns on the standing seat while one ruling window it let run out stands: that seat lapses,
    /// a claim seat still inside its window closes, and the resignation is taken.
    function test_leave_resignOnStanding_lapsesTheRunOutSeat_closesTheOther() public {
        _named(true);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 2); // seat 1
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(_now() + 10 days);
        _file(PAYING, 1, 1); // seat 2, inside its response window when the judge leaves
        vm.warp(_now() + 5 days); // seat 1's ruling window (14 days) has run out
        _inFlightExact();
        _resign(JUDGE_A, 0);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned");
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed: the ruling window ran out");
        assertEq(inst.seatOf(id, 2).state, 5, "closed");
        assertTrue(_st().noJudge);
        _inFlightExact();
        _solvent();
    }

    /// The same judge resigning on a claim seat inside its window, with another seat's ruling window run out.
    function test_leave_resignOnAClaimSeat_lapsesTheOther() public {
        _named(true);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 2); // seat 1
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(_now() + 10 days);
        _file(PAYING, 1, 1); // seat 2
        vm.prank(SERVING);
        term(inst).contest(1, "");
        vm.prank(PAYING);
        term(inst).followUp(1, "");
        vm.warp(_now() + 5 days); // seat 1 past its window, seat 2 inside
        _resign(JUDGE_A, 2);
        assertEq(inst.seatOf(id, 1).state, 4);
        assertEq(inst.seatOf(id, 2).state, 3);
        assertEq(inst.seatOf(id, 0).state, 5);
        _inFlightExact();
    }

    /// The seats in flight are the standing seat and the open claims' seats along a guild track that passes
    /// through every seat-making path: an offer while activating, a decline and redraw, an acceptance, claims
    /// filed while the judge stands, a judge's leaving, an unaccepted offer with claims open, the acceptance
    /// that seats the open claims, a ruling, a settlement and the release.
    function test_inFlight_isStandingAndOpenClaims_alongTheGuildTrack() public {
        address[] memory ms = new address[](4);
        (ms[0], ms[1], ms[2], ms[3]) = (J1, J2, J3, J4);
        _guild(ms, address(0), false);
        _draw();
        _inFlightExact();
        address j0 = inst.seatOf(id, 0).judge;
        _resign(j0, 0); // a decline while activating
        _draw();
        _inFlightExact();
        address j1 = inst.seatOf(id, 1).judge;
        vm.prank(j1, j1);
        inst.accept(id, 1);
        _inFlightExact();
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 2);
        _file(PAYING, 1, 1);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        _inFlightExact();
        _resign(j1, 1);
        _inFlightExact();
        _draw();
        _inFlightExact(); // an offer; the claims hold no seat
        uint64 sNew = _st().standing - 1;
        address j2 = inst.seatOf(id, sNew).judge;
        vm.prank(j2, j2);
        inst.accept(id, sNew);
        _inFlightExact(); // the open claims are seated
        MiknahStore.Claim memory c0 = bench(inst).claimOf(0);
        bytes32 eh = sha256(ENTRY);
        vm.prank(j2, j2);
        inst.rule(id, c0.seat - 1, eh, 1, ENTRY, "");
        _inFlightExact();
        uint256 expiry = _now() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(1, 0, expiry));
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        vm.prank(PAYING);
        term(inst).settle(1, 0, expiry, "", "");
        _inFlightExact();
        vm.warp(_now() + 31 days);
        term(inst).release("", "");
        _inFlightExact();
        assertEq(_st().phase, 3);
        _solvent();
    }

    // ================================================================== change 3: release by the claimant

    /// With claims of both sides open neither side's call releases; a side with no claim open releases on the
    /// other's consent only where no claim is open.
    function test_release_bothSidesClaimsOpen_refusedToEither() public {
        _named(true);
        bytes32 r = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1);
        _file(PAYING, 1, 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
    }

    // ================================================================== change 4: paid in full by a claim

    /// A ruling at a lower rung that carries half the unpaid dues pays nothing in full: `paidThrough` stays.
    function test_paidBy_rulingAtALowerRungWithHalfTheDues_doesNotCount() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _advanceTerms(quote, 3);
        // the serving type's ladder: rung 1 half the unpaid dues, rung 2 all of them
        ClaimType[] memory cts = t.offer.claimTypes;
        Rung[] memory a = new Rung[](3);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(5000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 0, 0, 0, 0, 0, 1);
        cts[0].ladder = a;
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        uint256 t0 = _now();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(t0 + 2 * PERIOD + 10 days);
        _file(SERVING, 0, 2); // periods 1 and 2 unpaid: demand 200
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        MiknahStore.Status memory s = _st();
        assertEq(bench(inst).claimOf(0).executed, 100 ether, "half of the unpaid dues");
        assertEq(s.paidThrough, 1, "not paid in full");
        assertEq(s.settled, 3);
        _file(PAYING, 1, 1);
        assertEq(bench(inst).claimOf(1).demand, 0, "period 2 was not paid ahead");
    }

    /// An execution that takes the whole unpaid dues out of the deposit counts them paid, and `paidThrough`
    /// never passes `settled` nor the term's last period plus one.
    function test_paidBy_wholeExecution_counts_andStaysBelowSettled() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _advanceTerms(quote, 3);
        (inst, id) = open(t, quote);
        uint256 t0 = _now();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(t0 + 2 * PERIOD + 10 days);
        _file(SERVING, 0, 1);
        vm.warp(_now() + 7 days + 1);
        term(inst).advanceClaim(0);
        MiknahStore.Status memory s = _st();
        assertEq(bench(inst).claimOf(0).executed, 200 ether);
        assertEq(s.paidThrough, s.lastPeriod + 1);
        assertEq(s.paidThrough, s.settled);
        _file(PAYING, 1, 1);
        assertEq(bench(inst).claimOf(1).demand, 100 ether, "period 2, collected in full, is paid ahead");
        _solvent();
    }

    // ================================================================== change 6: the seat budget

    /// A router's panel: with 2,047 seats opened (the slots written in, every seat reading as its first slot), a
    /// judge's leaving still arms a draw, the draw that reads all 2,047 seats fits one transaction, and the next
    /// leaving, at 2,048 seats, is followed by no draw: the contract has no judge, and its claim and its release
    /// both go through.
    function test_budget_lastDrawFits_thenNoJudge() public {
        address[] memory ms = new address[](3);
        (ms[0], ms[1], ms[2]) = (J1, J2, J3);
        _guild(ms, address(new SecondAfterFirstRouter()), true);
        _draw();
        assertEq(inst.seatOf(id, 0).judge, J1);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1); // seat 1
        // the case has opened 2,047 seats
        vm.store(address(inst), bytes32(SEATS_SLOT), bytes32(uint256(2047)));
        _resign(J1, 0);
        MiknahStore.Status memory s = _st();
        assertTrue(s.pendingDraw, "inside the budget a draw follows");
        vm.roll(vm.getBlockNumber() + 1);
        uint256 g = gasleft();
        inst.redraw(members, words);
        g -= gasleft();
        emit log_named_uint("redraw reading 2,047 seats", g);
        assertLt(g, 1 << 24, "the largest draw the budget admits fits a transaction");
        s = _st();
        assertEq(inst.seatOf(id, s.standing - 1).judge, J2);
        assertEq(s.seats, 2049, "the drawn seat and the open claim's seat");
        _resign(J2, s.standing - 1);
        s = _st();
        assertTrue(s.noJudge, "past the budget the contract has no judge");
        assertFalse(s.pendingDraw);
        vm.warp(_now() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(bench(inst).claimOf(0).outcome, 2, "executed on silence");
        vm.warp(_now() + 31 days);
        term(inst).release("", "");
        assertEq(_st().terminal, 1, "NoJudge");
        _solvent();
    }

    /// The budget reads no seats on a panel with no router: past 2,048 seats a judge's leaving still arms a draw.
    function test_budget_noRouter_unaffected() public {
        address[] memory ms = new address[](3);
        (ms[0], ms[1], ms[2]) = (J1, J2, J3);
        _guild(ms, address(0), true);
        _draw();
        address j = inst.seatOf(id, 0).judge;
        vm.store(address(inst), bytes32(SEATS_SLOT), bytes32(uint256(3000)));
        _resign(j, 0);
        assertTrue(_st().pendingDraw);
        assertFalse(_st().noJudge);
        uint256 g = gasleft();
        _draw();
        g -= gasleft();
        emit log_named_uint("no-router redraw with 3,000 seats opened", g);
        assertLt(g, 2_000_000);
    }

    // ================================================================== change 2: sweep in every phase

    /// `sweep` is harmless in every phase: before activation, live with nothing held, after the end.
    function test_sweep_harmlessInEveryPhase() public {
        address[] memory ms = new address[](3);
        (ms[0], ms[1], ms[2]) = (J1, J2, J3);
        _guild(ms, address(0), false);
        inst.sweep(SERVING, address(tok)); // activating
        assertEq(_st().phase, 1);
        _draw();
        address j = inst.seatOf(id, 0).judge;
        vm.prank(j, j);
        inst.accept(id, 0);
        inst.sweep(SERVING, address(tok));
        inst.sweep(j, address(tok));
        vm.warp(_now() + PERIOD + 1);
        vm.prank(PAYING);
        term(inst).pay(0);
        bytes32 r = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        vm.prank(SERVING);
        term(inst).release("", "");
        inst.sweep(PAYING, address(tok));
        inst.sweep(SERVING, address(tok));
        assertEq(_st().phase, 3);
        _solvent();
    }

    // ================================================================== `paidThrough` as status() reports it

    /// Step 3 with a deposit too small for the overdue periods settles them without paying them in full; a later
    /// `pay` of the term's last period then moves `paidThrough` past them, so that the periods below it were not
    /// all paid in full (§12). The prepaid part reads the last period only and is not misled.
    function test_paidThrough_passesPeriodsStepThreeCouldNotPay() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = 1; // a deposit of one period
        (inst, id) = open(t, quote);
        uint256 t0 = _now();
        vm.warp(t0 + 3 * PERIOD + 6 days); // periods 0, 1 and 2 overdue; period 3 runs
        _resign(JUDGE_A, 0);
        vm.prank(PAYING);
        term(inst).pay(3);
        MiknahStore.Status memory s = _st();
        assertEq(s.lastPeriod, 3);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether, "the deposit for periods 0 to 2, then period 3 by pay");
        assertEq(s.paidThrough, 4, "every period below 4 reads as paid in full");
        _solvent();
    }
}
