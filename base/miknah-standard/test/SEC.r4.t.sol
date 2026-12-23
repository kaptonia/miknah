// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// SEC seat, audit round 4: the directions not walked before (same-block order, a seat opened after its
/// claim's window, odd tokens handed to `sweep`) and the reading of §12's `paidThrough`. Every test passes on
/// the audited bytes.
contract SecRound4 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;

    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    address internal constant J3 = address(uint160(0x001000000000000000000000000000000000000A03));

    address[] internal members;
    bytes32[] internal words;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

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

    function _named(uint32 depositPeriods) internal {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = depositPeriods;
        (inst, id) = open(t, quote);
    }

    // ------------------------------------------------------------------ §12: `paidThrough`

    /// An execution of the whole unpaid dues that the deposit cuts short leaves `paidThrough` at or below the
    /// term's last period; one that takes them all moves it past.
    function test_r4_paidThrough_pastTheLastPeriodExactlyWhereItWasPaid() public {
        uint256 snap = vm.snapshotState();
        _named(1);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1); // the dues of periods 0 to 2: 300 against a deposit of 100
        vm.warp(_now() + 7 days + 1);
        term(inst).advanceClaim(0);
        MiknahStore.Status memory s = _st();
        assertEq(bench(inst).claimOf(0).executed, 100 ether);
        assertLe(s.paidThrough, s.lastPeriod, "the last period was not paid in full");
        vm.revertToState(snap);
        _named(3);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1);
        vm.warp(_now() + 7 days + 1);
        term(inst).advanceClaim(0);
        s = _st();
        assertEq(bench(inst).claimOf(0).executed, 300 ether);
        assertEq(s.paidThrough, s.lastPeriod + 1, "the last period was paid in full");
    }

    // ------------------------------------------------------------------ a seat opened after its claim's window

    /// A claim filed while the draw is armed, whose response window runs out before the next judge takes the
    /// seat: the seat opens with its window's start after its end, and `advance` executes it at once, as
    /// `advanceOf` reports.
    function test_r4_seatOpenedAfterItsWindow_advanceActsAtOnce() public {
        members.push(J1);
        members.push(J2);
        members.push(J3);
        for (uint256 i = 0; i < 3; i++) words.push(WORD);
        bytes memory quote = encodeQuote(defaultQuote(true));
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 exp = uint64(_now() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        address first = inst.seatOf(id, 0).judge;
        vm.warp(_now() + 2 * PERIOD + 1);
        _resign(first, 0);
        _file(SERVING, 0, 1); // no judge stands: no seat
        assertEq(bench(inst).claimOf(0).seat, 0);
        vm.warp(_now() + 8 days); // its response window has run out
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        uint64 cs = bench(inst).claimOf(0).seat - 1;
        IGaleedVenue.Seat memory seat = inst.seatOf(id, cs);
        assertGt(seat.windowStart, seat.windowEnd, "the seat opens after its clock ran out");
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, cs);
        assertEq(o.state, 5);
        assertEq(o.shares[0], 300 ether);
        inst.advance(id, cs);
        assertEq(bench(inst).claimOf(0).outcome, 2);
        assertEq(bench(inst).claimOf(0).executed, 300 ether);
        assertEq(inst.seatOf(id, cs).state, 5);
    }

    // ------------------------------------------------------------------ same block

    /// A settlement and a ruling in one block: whichever lands first ends the claim, the other is refused.
    function test_r4_sameBlock_settleAndRule_oneEnd() public {
        _named(3);
        vm.warp(_now() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        uint256 expiry = _now() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(0, 50 ether, expiry));
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        bytes32 eh = sha256(ENTRY);
        uint256 snap = vm.snapshotState();
        vm.prank(PAYING);
        term(inst).settle(0, 50 ether, expiry, "", "");
        judgeCall();
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(bench(inst).claimOf(0).outcome, 4);
        vm.revertToState(snap);
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).settle(0, 50 ether, expiry, "", "");
        assertEq(bench(inst).claimOf(0).outcome, 3);
    }

    // ------------------------------------------------------------------ odd tokens handed to `sweep`

    /// The instance itself, the logic, and the zero address handed to `sweep` as a foreign token: each answers
    /// no balance, nothing moves, nothing reverts.
    function test_r4_sweepOddForeignTokens_harmless() public {
        _named(3);
        MiknahStore.Escrow memory e0 = bench(inst).escrow();
        uint256 bal = tok.balanceOf(address(inst));
        inst.sweep(SERVING, address(inst));
        inst.sweep(SERVING, address(logic));
        inst.sweep(SERVING, address(0));
        MiknahStore.Escrow memory e1 = bench(inst).escrow();
        assertEq(keccak256(abi.encode(e0)), keccak256(abi.encode(e1)));
        assertEq(tok.balanceOf(address(inst)), bal);
    }

    /// While the term runs no last period is fixed and `status().lastPeriod` reads 0: a period paid ahead puts
    /// `paidThrough` past it, so that §12's sentence holds of the last period once fixed and of nothing before.
    function test_r4_paidThrough_whileTheTermRuns_passesTheUnfixedLastPeriod() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        MiknahStore.Status memory s = _st();
        assertFalse(s.lastSet);
        assertEq(s.lastPeriod, 0);
        assertEq(s.paidThrough, 1);
    }
}
