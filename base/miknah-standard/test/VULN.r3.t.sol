// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {VToken} from "./VULN.r1port.t.sol";

/// Seats the member whose place is the number of judges the case has seated: with sixteen claims open every
/// judge who accepts takes seventeen seats.
contract BySeventeenRouter is IGaleedRouter {
    function route(RouteView calldata v) external pure returns (uint256) {
        return v.seated.length / 17;
    }
}

// =====================================================================================================
// VULN seat, audit round 3: the round-2 findings on the new bytes, and the seven changes by class.
// =====================================================================================================

contract VULN3Named is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    Q internal q;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000077);

    function setUp() public {
        setUpBase();
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    function _one(uint8 ty_, uint8 rg_) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
    }

    function _file(uint8 ty_, uint8 rg_, address by) internal {
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(ty_, rg_);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    function _live() internal {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
    }

    function _resign(uint64 seat) internal {
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, seat, h, RESIGNATION);
    }

    function _releaseSig(uint256 pk) internal view returns (bytes memory) {
        return sign(pk, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
    }

    /// Every seat in flight is the standing seat or the seat of an open claim (standard s3, s4).
    function _inFlightIsStandingAndOpenClaims() internal view {
        MiknahStore.Status memory s = _b().status();
        for (uint64 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory x = inst.seatOf(id, i);
            if (x.state > 1) continue;
            bool ok = s.standing != 0 && i == s.standing - 1;
            for (uint64 k = 0; !ok && k < s.claims; k++) {
                MiknahStore.Claim memory c = _b().claimOf(k);
                if (c.step != 0 && c.step < 4 && c.seat == i + 1) ok = true;
            }
            assertTrue(ok, "a seat in flight that is neither the standing seat nor an open claim's");
        }
    }

    // ================================================================== round-2 findings, new behaviour

    /// I2-1: the two counts of a seating saturate. The cycle of round 2, the held fee now settled by `sweep`:
    /// the fifth fee puts `standbyCredited` at 2^256 - 1 and every call goes on.
    function test_r2I1_seatCountersSaturateAndNothingStops() public {
        uint256 fee = (uint256(1) << 254) - 1;
        VToken v = new VToken();
        tok = MockERC20(address(v));
        q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (10000, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (tt.offer.fee, tt.offer.depositPeriods, tt.offer.bond) = (fee, 1, 0);
        v.mint(PAYING, 4 * fee);
        vm.prank(PAYING);
        v.approve(address(logic), type(uint256).max);
        (inst, id) = open(tt, quote);
        for (uint64 k = 0; k < 5; k++) {
            vm.prank(PAYING);
            term(inst).pay(k);
            vm.prank(SERVING_PAYOUT);
            v.transfer(PAYING, fee);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
            inst.sweep(STRANGER, address(v));
            vm.prank(JUDGE_A);
            inst.withdraw(address(v), JUDGE_A, JUDGE_A);
            vm.prank(JUDGE_A);
            v.transfer(PAYING, fee);
        }
        assertEq(inst.seatOf(id, 0).standbyCredited, type(uint256).max, "stopped at 2^256 - 1");
        // the parties' side runs on: the next period is paid, a claim is filed, both sides release
        vm.prank(PAYING);
        term(inst).pay(5);
        vm.prank(SERVING_PAYOUT);
        v.transfer(PAYING, fee);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(1, 1, PAYING);
        bytes memory ss = _releaseSig(SERVING_PK);
        vm.prank(PAYING);
        term(inst).release(ss, "");
        assertEq(_b().status().phase, 3);
    }

    /// Round-2 advice to the judge, now changed: the respondent cannot use the claimant's earlier Release() to
    /// end the claimant's open claim (NotOpen); the claimant itself may give its own claim up.
    function test_r2J1_oldReleaseReachesNoLaterClaim_theClaimantItselfMay() public {
        _live();
        bytes memory servingsOld = _releaseSig(SERVING_PK);
        bytes memory payingsOld = _releaseSig(PAYING_PK);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release(servingsOld, "");
        // a stranger is no party
        vm.prank(STRANGER);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release(servingsOld, payingsOld);
        // the claimant's own call, joined by the paying side's earlier consent
        vm.prank(SERVING);
        term(inst).release("", payingsOld);
        assertEq(_b().claimOf(0).outcome, 4);
        assertEq(_b().claimOf(0).executed, 0);
        assertEq(_b().status().phase, 3);
        _solvent();
    }

    /// With both sides' claims open, neither side's call releases.
    function test_r2J1_claimsOfBothSidesOpen_neitherReleases() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        _file(1, 1, PAYING);
        bytes memory ps = _releaseSig(PAYING_PK);
        bytes memory ss = _releaseSig(SERVING_PK);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", ps);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release(ss, "");
    }

    /// Round-1 I-6 and round 2: a resignation on the standing seat is now taken while a claim seat's ruling
    /// window has run out, and that seat takes `lapsed`.
    function test_r2I6_resignTaken_theExpiredSeatLapses() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _resign(0);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned");
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed: the judge's silence on the record");
        _inFlightIsStandingAndOpenClaims();
    }

    // ================================================================== change 1 and 5: the judge's leaving

    /// The judge leaves by a claim seat still in its response window while another claim seat is disputed past
    /// its window and a third inside it: the named seat resigned, the expired one lapsed, the rest closed, and no
    /// seat stays in flight.
    function test_leave_byAClaimSeat_marksEachOfTheJudgesSeats() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING); // claim 0, seat 1
        _file(1, 1, PAYING); // claim 1, seat 2
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, ""); // seat 1 disputed for 14 days
        vm.warp(vm.getBlockTimestamp() + 6 days);
        vm.prank(SERVING);
        term(inst).contest(1, "");
        vm.prank(PAYING);
        term(inst).followUp(1, ""); // seat 2 disputed until day 6 + 14
        vm.warp(vm.getBlockTimestamp() + 8 days + 1); // seat 1's window has run out, seat 2's runs
        _resign(2);
        assertEq(inst.seatOf(id, 2).state, 3);
        assertEq(inst.seatOf(id, 1).state, 4);
        assertEq(inst.seatOf(id, 0).state, 5);
        _inFlightIsStandingAndOpenClaims();
        assertTrue(_b().status().noJudge);
    }

    // ================================================================== change 4: `_paidBy`

    /// The paying side's silence on the serving side's full unpaid-dues claim: the deposit pays every unsettled
    /// period and they count as paid; `paidThrough` equals `settled` and never passes `lastPeriod + 1`.
    function test_paidBy_aClaimThatCollectsEveryPeriodCountsThemPaid() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING); // unpaid 100%: periods 0..2, 300
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        MiknahStore.Status memory s = _b().status();
        assertEq(_b().claimOf(0).executed, 300 ether);
        assertEq(s.paidThrough, s.lastPeriod + 1);
        assertEq(s.paidThrough, s.settled);
    }

    /// Bounded by the deposit, the claim collects less than the unsettled dues: nothing counts as paid, though
    /// the periods are settled.
    function test_paidBy_aClaimBoundedByTheDepositPaysNothingAhead() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 4 * PERIOD + 1);
        _file(0, 1, SERVING); // periods 0..4: 500 against a deposit of 300
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        MiknahStore.Status memory s = _b().status();
        assertEq(_b().claimOf(0).executed, 300 ether);
        assertEq(s.settled, s.lastPeriod + 1);
        assertEq(s.paidThrough, 0, "no period counts as paid");
    }

    /// Ruled at rung 0, whose unpaid share is nothing: the periods are settled and none counts as paid.
    function test_paidBy_aRulingAtAnEmptyRungPaysNothing() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 0, ENTRY, "");
        MiknahStore.Status memory s = _b().status();
        assertEq(s.settled, s.lastPeriod + 1);
        assertEq(s.paidThrough, 0);
    }

    /// I: `_paidBy` runs at every end that moves money, a settlement and the default rung included; s8 names
    /// `respondPay`, "an execution or a ruling". A settlement for the whole of the unsettled dues counts them paid.
    function test_I_paidBy_aSettlementForTheWholeDuesCountsThemPaid() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING); // 300 unsettled
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes memory ss = sign(SERVING_PK, actionDigest(address(inst), settleHash(0, 300 ether, expiry)));
        vm.prank(PAYING);
        term(inst).settle(0, 300 ether, expiry, ss, "");
        MiknahStore.Status memory s = _b().status();
        assertEq(_b().claimOf(0).outcome, 4);
        assertEq(s.paidThrough, s.lastPeriod + 1, "counted paid by a settlement");
    }

    /// I: a held one-time claim (`claimOnce`) is a term-module call that settles no held standby fee; s7 says
    /// every call of the term module on a live contract does.
    function test_I_claimOnceSettlesNoHeldFee() public {
        _live();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        // no one-time sum exists: claimOnce reverts, and in any case it carries no settlement
        vm.expectRevert();
        term(inst).claimOnce(0);
        assertEq(_b().escrow().standbyHeld, 1 ether, "still held after the period ran out");
    }

    // ================================================================== change 2: the held standby fee

    /// `sweep` settles a held fee at every phase without harm: before activation and after the end it finds
    /// nothing; on a live contract it credits the standing judge once the period has run out, and only once.
    function test_sweep_settlesTheHeldFeeOnceAndIsHarmlessElsewhere() public {
        _live();
        vm.prank(PAYING);
        term(inst).pay(0);
        inst.sweep(STRANGER, address(tok));
        assertEq(_b().escrow().standbyHeld, 1 ether, "the period still runs");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        inst.advance(id, 0);
        assertEq(_b().escrow().standbyHeld, 1 ether, "the standing seat has no clock of its own");
        assertEq(inst.advanceOf(id, 0).standbyFee, 0);
        inst.sweep(STRANGER, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether);
        inst.sweep(STRANGER, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "settled once");
        _solvent();
    }

    /// A claim stops the term while a period's fee is held: the fee falls due at the stop, to the judge standing
    /// then, whatever happens to that judge's seats afterwards, so that no later lapse or resignation, recorded
    /// early or late, moves it.
    function test_safe_aClaimStopsTheTermAndTheHeldFeeIsTheStandingJudges() public {
        _live();
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1); // period 0's fee credited, period 1's held
        assertEq(_b().escrow().standbyHeld, 1 ether);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(0, 1, SERVING); // the filing's own settlement ran before the stop
        assertEq(_b().escrow().standbyHeld, 1 ether);
        uint256 snap = vm.snapshotState();
        // the judge resigns at once: the fee was due at the stop, and its leaving settles it to the judge
        _resign(0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 2 ether);
        vm.revertToState(snap);
        // anyone's sweep settles it the same way
        inst.sweep(STRANGER, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 2 ether);
        assertEq(_b().escrow().standbyHeld, 0);
        _solvent();
    }

    // ================================================================== change 3: release, the sender's side

    /// The sender's side is read from the succession book: a serving side whose key moved sends from its new key
    /// and gives up its own claim; its old key is no party.
    function test_release_senderSideByTheCurrentKey() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        address s2 = vm.addr(0x5E2);
        vm.prank(SERVING);
        sbook.declare(s2);
        vm.prank(s2);
        sbook.accede(SERVING);
        bytes memory payingConsent = _releaseSig(PAYING_PK);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", payingConsent);
        vm.prank(s2);
        term(inst).release("", payingConsent);
        assertEq(_b().claimOf(0).outcome, 4);
        assertEq(_b().status().phase, 3);
    }
}

// =====================================================================================================
// change 6: the seat budget, with sixteen claims open
// =====================================================================================================

contract VULN3Budget is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000066);
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    /// Sixteen claim types, eight a side, each with one rung of a fixed 1.
    function _sixteen() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](16);
        for (uint256 i = 0; i < 16; i++) {
            Rung[] memory l = new Rung[](2);
            l[0] = rung(0, 0, 0, 0, 0, 0, 0);
            l[1] = rung(0, 0, 0, 0, 0, 1 ether, 0);
            cts[i] = ClaimType(uint8(i % 2), 30 days, keccak256(abi.encode("class", i)), 1, l);
        }
    }

    /// Every judge takes seventeen seats; the 121st leaves past the budget and no draw follows. The leaving costs
    /// the same at every count of seats; the largest draw is measured; afterwards every claim ends and the escrow
    /// is released.
    function test_budget_sixteenClaimsOpen_lastLeavingHasNoDraw_andEverythingEnds() public {
        uint256 n = 130;
        address[] memory members = new address[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) {
            members[i] = address(uint160(0x00300000000000000000000000000000000c0000) + uint160(i));
            words[i] = WORD;
        }
        BySeventeenRouter router = new BySeventeenRouter();
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(router));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        t.offer.claimTypes = _sixteen();
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        // all sixteen filed at once by the serving side, the paying side's eight by its signatures
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint8[] memory ty = new uint8[](16);
        uint8[] memory rg = new uint8[](16);
        bytes[] memory sg = new bytes[](16);
        for (uint8 i = 0; i < 16; i++) {
            (ty[i], rg[i]) = (i, 1);
            if (i % 2 == 1) sg[i] = sign(PAYING_PK, actionDigest(address(inst), fileHash(i, 1)));
        }
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        assertEq(_b().status().seats, 17);
        bytes32 h = sha256(RESIGNATION);
        uint256 worstDraw;
        uint256 worstLeave;
        uint256 k;
        for (k = 0;; k++) {
            uint64 st = uint64(_b().status().standing - 1);
            address j = inst.seatOf(id, st).judge;
            assertEq(j, members[k]);
            vm.prank(j, j);
            uint256 g = gasleft();
            inst.resign(id, st, h, RESIGNATION);
            g -= gasleft();
            if (g > worstLeave) worstLeave = g;
            if (_b().status().noJudge) break;
            vm.roll(vm.getBlockNumber() + 1);
            g = gasleft();
            inst.redraw(members, words);
            g -= gasleft();
            if (g > worstDraw) worstDraw = g;
        }
        MiknahStore.Status memory s = _b().status();
        emit log_named_uint("judges seated", k + 1);
        emit log_named_uint("seats at the end", s.seats);
        emit log_named_uint("largest draw (gas)", worstDraw);
        emit log_named_uint("largest leaving (gas)", worstLeave);
        assertEq(k, 120, "the 121st judge's leaving is past the budget");
        assertEq(s.seats, 17 * 121);
        assertFalse(s.pendingDraw);
        assertLt(worstLeave, 1_000_000, "a leaving walks seventeen seats, however many the case has opened");
        // every seat out of flight
        for (uint64 i = 0; i < s.seats; i++) {
            assertGt(inst.seatOf(id, i).state, 1);
        }
        // the claims end by their clocks and the escrow is released
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        for (uint64 c = 0; c < 16; c++) {
            term(inst).advanceClaim(c);
        }
        assertEq(_b().status().openClaims, 0);
        vm.warp(vm.getBlockTimestamp() + 30 days);
        term(inst).release("", "");
        assertEq(_b().status().phase, 3);
        assertEq(_b().status().terminal, 1, "NoJudge");
    }
}
