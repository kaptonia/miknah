// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

// =====================================================================================================
// VULN seat, audit round 4: directions not walked before. A store's value falling as well as rising
// (`lastPeriod` overtaken by a filing), the clock member that must never revert, and the succession book
// as a failing outside call.
// =====================================================================================================

contract VULN4Named is MiknahBase {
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

    function _file(uint8 ty_, uint8 rg_, address by) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    function _live(ContractTerms memory tt, bytes memory quote) internal {
        (inst, id) = open(tt, quote);
    }

    /// `lastPeriod` is the one stored period that can fall: a notice sets it ahead, a filing overtakes the
    /// notice and sets it back to the period running. `paidThrough` never passes `lastPeriod + 1` through it,
    /// and the prepaid component reads the period paid and cut short.
    function test_r4_noticeThenFiling_lastPeriodFalls_paidThroughStaysBounded() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.offer.inAdvance = true;
        tt.offer.notice = 3;
        // the paying side's type: rung 1 takes back the prepaid period whole
        Rung[] memory l = new Rung[](2);
        l[0] = rung(0, 0, 0, 0, 0, 0, 0);
        l[1] = rung(0, 0, 0, 0, 10000, 0, 1);
        tt.offer.claimTypes[1] = ClaimType(1, 30 days, keccak256("class: prepaid back"), 0, l);
        _live(tt, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        MiknahStore.Status memory s = _b().status();
        assertEq(s.lastPeriod, 3, "the notice: period 0 and three more");
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(1, 1, PAYING);
        s = _b().status();
        assertEq(s.lastPeriod, 0, "the filing overtakes the notice and sets the last period back");
        assertEq(s.paidThrough, 1);
        assertLe(s.paidThrough, s.lastPeriod + 1);
        assertEq(_b().claimOf(0).demand, 100 ether, "period 0 paid ahead and cut short at the filing");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(_b().claimOf(0).executed, 50 ether, "bounded by the bond");
        s = _b().status();
        assertLe(s.paidThrough, s.settled);
        assertLe(s.settled, s.lastPeriod + 1);
    }

    /// venue/1 s7 item 13: `advance` is callable by anyone and never reverts, for any seat number, on any
    /// state the contract passes through here: an offer, a live standing seat, claim seats in each step, a
    /// lapse, the contract with no judge, and the end.
    function test_r4_advanceNeverRevertsAcrossTheLife() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        _live(tt, quote);
        _sweepAdvance();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        _file(1, 1, PAYING);
        _sweepAdvance();
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        _sweepAdvance();
        vm.warp(vm.getBlockTimestamp() + 14 days + 1); // claim 1's response window and claim 0's ruling window ran out
        _sweepAdvance(); // the first advance on a ripe seat moves it; the rest find nothing
        assertTrue(_b().status().noJudge);
        term(inst).advanceClaim(0);
        if (_b().claimOf(1).step < 4) term(inst).advanceClaim(1);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        term(inst).release("", "");
        _sweepAdvance();
        // a pair never seated, and another case's id
        inst.advance(keccak256("another case"), 0);
        inst.advance(id, type(uint64).max);
    }

    function _sweepAdvance() internal {
        uint256 n = _b().status().seats + 3;
        for (uint64 i = 0; i < n; i++) {
            vm.prank(STRANGER);
            inst.advance(id, i);
        }
    }

    /// The succession book is an outside call every act that reads a key makes, and a transfer to or from an end
    /// the terms write as a side's own key reads that side's key (s2a). Where the book is gone every such act
    /// reverts, and the acts that read no key go on: `sweep`, `advanceClaim` and `advance` where the money they
    /// move goes to a written place. This contract's payout is a place and its two funds are the two keys.
    function test_r4_withoutTheSuccessionBookOnlyKeyReadingActsStop() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        _live(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        bytes memory book = SUCCESSION.code;
        vm.etch(SUCCESSION, "");
        vm.prank(PAYING);
        vm.expectRevert();
        term(inst).pay(0);
        vm.prank(PAYING);
        vm.expectRevert();
        term(inst).contest(0, "");
        vm.prank(JUDGE_A);
        vm.expectRevert();
        inst.withdraw(address(tok), JUDGE_A, JUDGE_A);
        // no key read: the clocks run, and the claim's money moves to the payout, a written place
        inst.sweep(SERVING_PAYOUT, address(tok));
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(_b().claimOf(0).outcome, 2);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        // the due release returns each side's part to its fund, here the side's own key: a key read
        vm.expectRevert();
        term(inst).release("", "");
        vm.etch(SUCCESSION, book);
        term(inst).release("", "");
        assertEq(_b().status().phase, 3);
    }
}
