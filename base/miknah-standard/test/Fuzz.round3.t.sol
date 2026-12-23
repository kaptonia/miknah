// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw, ProgRouter} from "./Fuzz.Support.sol";

/// The FUZZ seat's round-3 tests on the code that round changed, one or more for each of its mutants: the judge's
/// leaving by the seats in flight (`_leaveSeat`), the seat budget of the router track, the sender's side in a
/// release by both, the dues a claim collects in full counted as paid (`_paidBy`), the two values status() gained.
contract FuzzRound3 is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _file(uint8 t, uint8 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (t, r);
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(t);
        vm.prank(claimant == 0 ? SERVING : PAYING);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// The claim's dispute: the respondent contests, the claimant follows up.
    function _dispute(uint64 c) internal {
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(vw(address(inst)).claimOf(c).ctype);
        vm.prank(claimant == 0 ? PAYING : SERVING);
        term(inst).contest(c, "");
        vm.prank(claimant == 0 ? SERVING : PAYING);
        term(inst).followUp(c, "");
    }

    function _named() internal {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
    }

    function _namedWith(ClaimType[] memory cts, uint32 depositPeriods) internal {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = cts;
        t.offer.depositPeriods = depositPeriods;
        (inst, id) = open(t, quote);
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return vw(address(inst)).status();
    }

    // ------------------------------------------------------------------ the judge's leaving (_leaveSeat)

    /// Two disputes whose ruling windows end an hour apart; the first lapses under advance. Past both windows the
    /// other seat lapses too; at the other window's last second it closes; the standing seat closes either way.
    function test_r3_lapseUnderAdvanceLapsesEveryWindowItsJudgeLetRunOut() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        _file(1, 1);
        _dispute(0);
        vm.warp(vm.getBlockTimestamp() + 1 hours);
        _dispute(1);
        uint64 s0 = vw(address(inst)).claimOf(0).seat - 1;
        uint64 s1 = vw(address(inst)).claimOf(1).seat - 1;
        uint64 e1 = inst.seatOf(id, s1).windowEnd;
        assertEq(inst.seatOf(id, s0).windowEnd + 1 hours, e1);
        uint256 snap = vm.snapshotState();
        vm.warp(e1);
        inst.advance(id, s0);
        assertEq(inst.seatOf(id, s0).state, 4, "the seat advanced: lapsed");
        assertEq(inst.seatOf(id, s1).state, 5, "the other at its window's last second: closed");
        assertEq(inst.seatOf(id, 0).state, 5, "the standing seat: closed");
        vm.revertToState(snap);
        vm.warp(uint256(e1) + 1);
        inst.advance(id, s0);
        assertEq(inst.seatOf(id, s0).state, 4);
        assertEq(inst.seatOf(id, s1).state, 4, "the other window run out too: lapsed");
        assertEq(inst.seatOf(id, 0).state, 5);
        MiknahStore.Status memory s = _st();
        assertTrue(s.noJudge);
        assertEq(s.standing, 0);
        assertEq(vw(address(inst)).claimOf(0).seat, 0, "the claims keep no seat");
        assertEq(vw(address(inst)).claimOf(1).seat, 0);
    }

    /// Claim 0 ruled, claim 1 disputed inside its window, claim 2 seated in its response window: the judge resigns
    /// on claim 1's seat. Every seat of the judge in flight closes, the standing seat first among them, and the
    /// claims after an ended one are walked.
    function test_r3_leavingFromAClaimSeatClosesEveryOtherSeat() public {
        ClaimType[] memory cts = new ClaimType[](3);
        Rung[] memory a = new Rung[](2);
        a[1] = rung(0, 0, 0, 0, 0, 1 ether, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("a"), 0, a);
        cts[1] = ClaimType(1, 30 days, keccak256("b"), 0, a);
        cts[2] = ClaimType(0, 30 days, keccak256("c"), 0, a);
        _namedWith(cts, 3);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(0, 1);
        _file(1, 1);
        _file(2, 1);
        _dispute(0);
        _dispute(1);
        uint64 seat0 = vw(address(inst)).claimOf(0).seat - 1;
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, seat0, HE, 1, ENTRY, "");
        assertEq(_st().openClaims, 2);
        uint64 s1 = vw(address(inst)).claimOf(1).seat - 1;
        uint64 s2 = vw(address(inst)).claimOf(2).seat - 1;
        assertEq(inst.seatOf(id, s1).state, 1);
        assertEq(inst.seatOf(id, s2).state, 0);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, s1, HR, RESIGNATION);
        assertEq(inst.seatOf(id, s1).state, 3, "resigned on the seat named");
        assertEq(inst.seatOf(id, s2).state, 5, "the claim seat after it: closed");
        assertEq(inst.seatOf(id, 0).state, 5, "the standing seat: closed");
        assertEq(inst.seatOf(id, 1).state, 2, "the ruled seat keeps its ruling");
        assertEq(vw(address(inst)).claimOf(1).seat, 0);
        assertEq(vw(address(inst)).claimOf(2).seat, 0);
        assertEq(_st().standing, 0);
        assertTrue(_st().noJudge);
    }

    // ------------------------------------------------------------------ the seat budget of the router track

    function _types(uint256 n) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            Rung[] memory l = new Rung[](2);
            l[1] = Rung(0, 0, 0, 0, 0, 1 ether, 1);
            cts[i] = ClaimType(uint8(i % 2), 30 days, keccak256(abi.encode("budget", i)), 0, l);
        }
    }

    /// A guild's live contract with `claims` claims open and disputed, every judge resigning on its standing seat
    /// as soon as it is seated and the next drawn while a draw is armed; the router, where there is one, names
    /// the next member. Returns the seats open when the last draw was made.
    function _departures(uint256 members, uint256 claims, bool router) internal returns (uint256 lastDraw, uint256 drawsPastBudget) {
        address[] memory ms = new address[](members);
        bytes32[] memory ws = new bytes32[](members);
        for (uint256 i = 0; i < members; i++) {
            ms[i] = address(uint160(0xC30000 + i));
            ws[i] = WORD;
        }
        ProgRouter r;
        if (router) r = new ProgRouter();
        address g = address(0x6000000000000000000000000000000000000033);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(g, g);
        pbook.engage(T, ms, ws, keccak256("roster"), exp, address(r));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(g, WORD, quote);
        t.offer.claimTypes = _types(claims);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, ws);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, ws);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        uint8[] memory ty = new uint8[](claims);
        uint8[] memory rg = new uint8[](claims);
        bytes[] memory sg = new bytes[](claims);
        for (uint256 i = 0; i < claims; i++) {
            (ty[i], rg[i]) = (uint8(i), 1);
            sg[i] = sign(i % 2 == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), fileHash(uint8(i), 1)));
        }
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        for (uint64 c = 0; c < claims; c++) _dispute(c);
        uint256 next;
        bytes32 armed = keccak256("DrawArmed(uint64,uint64)");
        for (uint256 guard = 0;; guard++) {
            // each member is drawn once: no more departures than members
            assertLe(guard, members, "more judges seated than members");
            MiknahStore.Status memory s = _st();
            if (s.noJudge || s.standing == 0) break;
            address j = inst.seatOf(id, s.standing - 1).judge;
            vm.recordLogs();
            vm.prank(j, j);
            inst.resign(id, s.standing - 1, HR, RESIGNATION);
            Vm.Log[] memory logs = vm.getRecordedLogs();
            bool drew;
            for (uint256 i = 0; i < logs.length; i++) {
                if (logs[i].emitter == address(inst) && logs[i].topics.length != 0 && logs[i].topics[0] == armed) drew = true;
            }
            assertEq(drew, _st().pendingDraw, "DrawArmed with the draw armed");
            if (drew && s.seats >= 2048) drawsPastBudget++;
            if (!_st().pendingDraw) break;
            vm.roll(vm.getBlockNumber() + 1);
            if (router) r.set(0, ++next);
            lastDraw = _st().seats;
            inst.redraw(ms, ws);
        }
    }

    /// Fifteen claims: every judge takes sixteen seats, and the 128th leaves with exactly 2,048 open. That leaving
    /// arms no draw: the contract has no judge. The last draw was made at 2,032 seats.
    function test_r3_routerBudgetPointIsExactly2048Seats() public {
        (uint256 lastDraw, uint256 past) = _departures(140, 15, true);
        MiknahStore.Status memory s = _st();
        assertEq(s.seats, 2048);
        assertEq(lastDraw, 2032);
        assertEq(past, 0, "no draw armed at or past the budget");
        assertTrue(s.noJudge);
        assertFalse(s.pendingDraw);
        assertEq(s.phase, 2);
        // the claims end by default and the contract releases
        for (uint64 c = 0; c < 15; c++) term(inst).advanceClaim(c);
        assertEq(_st().openClaims, 0);
    }

    /// Without a router the seat budget does not apply: the draws go on past 2,048 seats until the pool is spent.
    function test_r3_noRouterTrackDrawsPastTheBudget() public {
        (uint256 lastDraw,) = _departures(130, 16, false);
        MiknahStore.Status memory s = _st();
        assertEq(s.seats, 130 * 17, "every member drawn, seventeen seats each");
        assertEq(lastDraw, 130 * 17, "the last draw, armed past the budget, found the pool empty");
        assertTrue(s.noJudge);
    }

    // ------------------------------------------------------------------ release by both: the sender's side

    function _releaseSigs() internal view returns (bytes memory ss, bytes memory ps) {
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        (ss, ps) = (sign(SERVING_PK, d), sign(PAYING_PK, d));
    }

    /// The serving side's claim open: the paying side's release by both is refused, the serving side's ends the
    /// claim at nothing and releases.
    function test_r3_releaseByBothEndsOnlyTheSendersClaims() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        (bytes memory ss, bytes memory ps) = _releaseSigs();
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release(ss, ps);
        vm.prank(SERVING);
        term(inst).release(ss, ps);
        MiknahStore.Claim memory c = vw(address(inst)).claimOf(0);
        assertEq(c.outcome, 4);
        assertEq(c.executed, 0);
        assertEq(_st().phase, 3);
    }

    /// The paying side's claim open: the serving side's release is refused, the paying side's goes through.
    function test_r3_releaseByThePayingSideEndsItsOwnClaim() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(1, 1);
        (bytes memory ss, bytes memory ps) = _releaseSigs();
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release(ss, ps);
        vm.prank(PAYING);
        term(inst).release(ss, ps);
        assertEq(vw(address(inst)).claimOf(0).outcome, 4);
        assertEq(_st().phase, 3);
    }

    /// The serving side's record moved to a new key: the sender's side is read by the current key, so the new key
    /// ends its own side's claim, and the old key is no party.
    function test_r3_releaseSideReadByTheCurrentKey() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        uint256 pk2 = 0x5E5;
        address S2 = vm.addr(pk2);
        vm.prank(SERVING);
        sbook.declare(S2);
        vm.prank(S2);
        sbook.accede(SERVING);
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory ss = sign(pk2, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release(ss, ps);
        vm.prank(S2);
        term(inst).release(ss, ps);
        assertEq(vw(address(inst)).claimOf(0).outcome, 4);
        assertEq(_st().phase, 3);
    }

    // ------------------------------------------------------------------ the dues a claim collects in full (_paidBy)

    function _oneType(Rung memory r1, Rung memory r2) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](r2.unpaidBps == 0 && r2.fixed_ == 0 ? 2 : 3);
        a[1] = r1;
        if (a.length == 3) a[2] = r2;
        cts[0] = ClaimType(0, 30 days, keccak256("dues"), 0, a);
        Rung[] memory b = new Rung[](2);
        b[1] = Rung(10000, 0, 0, 0, 0, 10 ether, 1);
        cts[1] = ClaimType(0, 30 days, keccak256("dues and ten"), 0, b);
    }

    /// Periods 0 to 2 unpaid, 300 in all: the serving side files for them and the respondent stays silent; the
    /// response window's end executes the rung. Returns the amount executed.
    function _executeDues() internal returns (uint256) {
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        assertEq(_st().lastPeriod, 2);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        return vw(address(inst)).claimOf(0).executed;
    }

    /// The rung of the dues alone, executed for exactly the dues unsettled: paid through the last period.
    function test_r3_paidByExactlyTheDues() public {
        _namedWith(_oneType(Rung(10000, 0, 0, 0, 0, 0, 1), Rung(0, 0, 0, 0, 0, 0, 0)), 3);
        assertEq(_executeDues(), 300 ether);
        assertEq(_st().paidThrough, 3, "every period through the last paid");
        assertEq(_st().settled, 3);
    }

    /// A deposit of two periods executes 200 of the 300: settled, not paid.
    function test_r3_notPaidByLessThanTheDues() public {
        _namedWith(_oneType(Rung(10000, 0, 0, 0, 0, 0, 1), Rung(0, 0, 0, 0, 0, 0, 0)), 2);
        assertEq(_executeDues(), 200 ether);
        assertEq(_st().paidThrough, 0, "settled, not paid");
        assertEq(_st().settled, 3);
    }

    /// Half the dues and a fixed 200: the 300 the deposit holds is executed, the dues' half among it; the dues
    /// are not collected in full.
    function test_r3_notPaidByAPartOfTheDuesPaddedWithAFixedSum() public {
        _namedWith(_oneType(Rung(5000, 0, 0, 0, 0, 200 ether, 1), Rung(0, 0, 0, 0, 0, 0, 0)), 3);
        assertEq(_executeDues(), 300 ether);
        assertEq(_st().paidThrough, 0);
    }

    /// The dues written off by a ruling at rung 0; then a second claim for the dues and ten more executes ten: the
    /// dues it finds are none, and the periods written off stay unpaid.
    function test_r3_notPaidAfterTheDuesWereWrittenOff() public {
        _namedWith(_oneType(Rung(10000, 0, 0, 0, 0, 0, 1), Rung(0, 0, 0, 0, 0, 0, 0)), 3);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        _dispute(0);
        uint64 seat0 = vw(address(inst)).claimOf(0).seat - 1;
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, seat0, HE, 0, ENTRY, "");
        assertEq(_st().settled, 3, "written off");
        assertEq(_st().paidThrough, 0);
        _file(1, 1);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(1);
        assertEq(vw(address(inst)).claimOf(1).executed, 10 ether);
        assertEq(_st().paidThrough, 0, "nothing paid the periods written off");
    }

    /// The respondent pays the dues itself: paid through the last period.
    function test_r3_paidByTheRespondentsPayment() public {
        _namedWith(_oneType(Rung(10000, 0, 0, 0, 0, 0, 1), Rung(0, 0, 0, 0, 0, 0, 0)), 3);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(_st().paidThrough, 3);
        assertEq(vw(address(inst)).claimOf(0).outcome, 1);
    }

    /// Filed at the rung of the dues, ruled at the rung of half the dues and a fixed 200, which reaches the demand
    /// (the dues): the rung ruled decides, and it is not the dues in full.
    function test_r3_theRungRuledDecides() public {
        _namedWith(_oneType(Rung(5000, 0, 0, 0, 0, 200 ether, 1), Rung(10000, 0, 0, 0, 0, 0, 1)), 3);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2);
        assertEq(vw(address(inst)).claimOf(0).demand, 300 ether);
        _dispute(0);
        uint64 seat0 = vw(address(inst)).claimOf(0).seat - 1;
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, seat0, HE, 1, ENTRY, "");
        assertEq(vw(address(inst)).claimOf(0).executed, 300 ether);
        assertEq(_st().paidThrough, 0, "the rung ruled holds half the dues");
        assertEq(_st().settled, 3);
    }

    /// Ruled at the rung filed, the dues alone: paid.
    function test_r3_ruledAtTheDuesInFullIsPaid() public {
        _namedWith(_oneType(Rung(5000, 0, 0, 0, 0, 200 ether, 1), Rung(10000, 0, 0, 0, 0, 0, 1)), 3);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2);
        _dispute(0);
        uint64 seat0 = vw(address(inst)).claimOf(0).seat - 1;
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, seat0, HE, 2, ENTRY, "");
        assertEq(_st().paidThrough, 3);
    }

    // ------------------------------------------------------------------ a settlement past the ruling window

    /// The parties settle a disputed claim after its ruling window ran out and before anyone advanced its seat:
    /// the seat closes (standard s3: a claim ended by settlement), no lapse is recorded and the judge stays on the
    /// contract; advanceOf had reported the lapse a moment before. (The parties' own order of acts; reported to
    /// the judge, not a finding.)
    function test_r3_settlementPastTheRulingWindowClosesTheSeat() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        _dispute(0);
        uint64 s0 = vw(address(inst)).claimOf(0).seat - 1;
        vm.warp(uint256(inst.seatOf(id, s0).windowEnd) + 1);
        assertEq(inst.advanceOf(id, s0).state, 4, "advanceOf: the seat would lapse");
        // in the other order the lapse is on the record and the named judge leaves
        uint256 snap = vm.snapshotState();
        inst.advance(id, s0);
        assertEq(inst.seatOf(id, s0).state, 4);
        assertTrue(_st().noJudge);
        vm.revertToState(snap);
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(0, 0, expiry));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.prank(SERVING);
        term(inst).settle(0, 0, expiry, ss, ps);
        assertEq(inst.seatOf(id, s0).state, 5, "closed, not lapsed");
        assertEq(inst.seatOf(id, 0).state, 0, "the judge still stands");
        assertEq(_st().standing, 1);
        assertFalse(_st().noJudge);
    }

    // ------------------------------------------------------------------ status()

    /// Periods 0 and 1 paid after their end, period 2 inside itself: paid through 3, the held fee period 2's.
    function test_r3_statusCarriesPaidThroughAndHeldPeriod() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        vm.startPrank(PAYING);
        term(inst).pay(0);
        term(inst).pay(1);
        term(inst).pay(2);
        vm.stopPrank();
        MiknahStore.Status memory s = _st();
        assertEq(s.paidThrough, 3);
        assertEq(s.heldPeriod, 2);
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether);
    }
}
