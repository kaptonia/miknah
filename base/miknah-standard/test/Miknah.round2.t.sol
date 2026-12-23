// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";

/// A router that seats the members in order, three seats to a judge: the standing seat and two claims' seats.
contract ByThreesRouter is IGaleedRouter {
    function route(RouteView calldata v) external pure returns (uint256) {
        return v.seat / 3;
    }
}

/// What the second audit round asked of the contract: a resignation on the standing seat taken at every moment
/// (venue/1 s2.10), the judge's silence on another seat on the record as `lapsed`; the standing seat without a
/// clock of its own (venue/1 s2.12), a held standby fee settled by `sweep`; and a consent to Release() given at
/// some earlier time reaching no claim of the side that gave it.
contract MiknahRound2 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    Q internal q;

    function setUp() public {
        setUpBase();
        (inst, id,, q) = openLive();
    }

    function _status() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(inst)).status();
    }

    function _file(uint8 ctype, uint8 rung_, address by) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ctype, rung_);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// The serving side's claim for unpaid dues, contested and followed up: seat 1 is `disputed`.
    function _disputed() internal {
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(inst.seatOf(id, 1).state, 1);
    }

    function _releaseDigest() internal view returns (bytes32) {
        return verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
    }

    // ------------------------------------------------------------------ resignation (venue/1 s2.10, standard s9)

    function test_resign_onTheStandingSeatIsTakenWhileAnotherSeatsWindowHasRunOut() public {
        _disputed();
        IGaleedVenue.Seat memory claimSeat = inst.seatOf(id, 1);
        vm.warp(uint256(claimSeat.windowEnd) + 1);
        // the standing seat runs no window: its resignation is taken at every moment
        bytes32 h = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned");
        // and the ruling the judge let run out stands on the record as its silence, whichever seat it left by
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed");
        assertEq(inst.seatOf(id, 1).rulingCredited, 0);
        assertTrue(_status().noJudge);
    }

    function test_resign_insideTheRulingWindowClosesTheOtherSeat() public {
        _disputed();
        bytes32 h = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3);
        assertEq(inst.seatOf(id, 1).state, 5, "closed: no ruling was overdue");
    }

    function test_lapse_ofOneSeatLapsesEverySeatWhoseWindowHasRunOut() public {
        // two claims in dispute under one judge; both ruling windows run out; `advance` on one
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        _file(1, 1, PAYING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.prank(SERVING);
        term(inst).contest(1, "");
        vm.prank(PAYING);
        term(inst).followUp(1, "");
        assertEq(inst.seatOf(id, 1).state, 1);
        assertEq(inst.seatOf(id, 2).state, 1);
        vm.warp(uint256(inst.seatOf(id, 2).windowEnd) + 1);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 4);
        assertEq(inst.seatOf(id, 2).state, 4, "the same silence, the same record");
        assertEq(inst.seatOf(id, 0).state, 5, "the standing seat closes");
    }

    // ------------------------------------------------------------------ the standing seat's clock (venue/1 s2.12)

    function test_advance_onTheStandingSeatMovesNothing() public {
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, 0);
        assertEq(o.state, 0);
        assertEq(o.standbyFee + o.rulingFee + o.shares[0] + o.shares[1], 0, "nothing is due on a seat with no window");
        inst.advance(id, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        assertEq(MiknahBench(address(inst)).escrow().standbyHeld, 1 ether);
        MiknahStore.Status memory s = _status();
        assertEq(s.heldPeriod, 0, "the period the held fee belongs to");
        assertEq(s.paidThrough, 1);
        // `sweep`, by anyone and for any address, settles the fee that has fallen due
        vm.prank(address(0xBEEF));
        inst.sweep(address(0xBEEF), address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether);
        assertEq(MiknahBench(address(inst)).escrow().standbyHeld, 0);
    }

    function test_sweep_returnsAHeldFeeToThePayingFundWhereNobodyStands() public {
        vm.prank(PAYING);
        term(inst).pay(0);
        bytes32 h = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, h, RESIGNATION);
        // the judge left inside the period and the term stopped: the fee goes back, pushed by the sweep that names the fund
        uint256 before = tok.balanceOf(PAYING);
        inst.sweep(PAYING, address(tok));
        assertEq(MiknahBench(address(inst)).escrow().standbyHeld, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        assertGe(tok.balanceOf(PAYING) - before, 1 ether);
    }

    // ------------------------------------------------------------------ the seat budget of a router's panel (s4)

    /// A router is handed one entry for every seat the case has opened, so its draw costs more with every seat.
    /// Past the budget a judge's leaving is followed by no draw: the contract has no judge and its claims end
    /// at their default rungs, where it would otherwise wait on a draw too large for one transaction.
    function test_router_pastTheSeatBudgetAJudgesLeavingIsFollowedByNoDraw() public {
        address guild = address(0x6000000000000000000000000000000000000055);
        uint256 n = 700;
        address[] memory members = new address[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) {
            members[i] = address(uint160(0x00200000000000000000000000000000000B0000) + uint160(i));
            words[i] = WORD;
        }
        ByThreesRouter router = new ByThreesRouter();
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(guild, guild);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(router));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(guild, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        assertEq(inst.seatOf(id, 0).judge, members[0]);
        // one claim of each side, both in dispute: every judge who accepts takes three seats
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        _file(1, 1, PAYING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.prank(SERVING);
        term(inst).contest(1, "");
        vm.prank(PAYING);
        term(inst).followUp(1, "");
        bytes32 h = sha256(RESIGNATION);
        uint256 worst;
        uint64 k;
        for (k = 0;; k++) {
            uint64 standing = uint64(_status().standing - 1);
            address j = inst.seatOf(id, standing).judge;
            assertEq(j, members[k], "the router seats the members in order");
            vm.prank(j, j);
            inst.resign(id, standing, h, RESIGNATION);
            if (_status().noJudge) break;
            assertTrue(_status().pendingDraw, "inside the budget a draw follows");
            vm.roll(vm.getBlockNumber() + 1);
            uint256 g = gasleft();
            inst.redraw(members, words);
            g -= gasleft();
            if (g > worst) worst = g;
        }
        MiknahStore.Status memory s = _status();
        assertGe(s.seats, 2048, "the budget is reached");
        assertLt(s.seats, 2048 + 3);
        assertLt(uint256(k), n - 1, "members were left in the pool");
        assertFalse(s.pendingDraw, "no draw is armed");
        assertLt(worst, 12_000_000, "the largest draw the budget admits fits a transaction with room to spare");
        // the claims do not wait: each ends at its default rung
        term(inst).advanceClaim(0);
        term(inst).advanceClaim(1);
        assertEq(MiknahBench(address(inst)).claimOf(0).outcome, 6);
        assertEq(MiknahBench(address(inst)).claimOf(1).outcome, 6);
        assertEq(_status().openClaims, 0);
    }

    // ------------------------------------------------------------------ release with claims open (standard s10)

    function test_release_anEarlierConsentReachesNoLaterClaimOfTheSideThatGaveIt() public {
        // the paying side records its consent to Release() early; nothing comes of it
        bytes32 r = _releaseDigest();
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        // later it claims on the bond
        vm.warp(vm.getBlockTimestamp() + 40 days);
        _file(1, 1, PAYING);
        assertEq(_status().openClaims, 1);
        // the serving side cannot use the old consent to end that claim at nothing
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        assertEq(_status().openClaims, 1);
        assertEq(_status().phase, 2);
    }

    function test_release_theClaimantItselfMayGiveItsClaimUp() public {
        bytes32 r = _releaseDigest();
        vm.warp(vm.getBlockTimestamp() + 40 days);
        _file(1, 1, PAYING);
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        vm.prank(PAYING);
        term(inst).release("", "");
        MiknahStore.Claim memory c = MiknahBench(address(inst)).claimOf(0);
        assertEq(c.outcome, 4);
        assertEq(c.executed, 0);
        assertEq(_status().phase, 3);
    }

    function test_release_withClaimsOfBothSidesOpenIsRefusedToEither() public {
        bytes32 r = _releaseDigest();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        _file(1, 1, PAYING);
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
    }
}
