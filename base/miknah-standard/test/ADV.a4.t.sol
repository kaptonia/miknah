// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4: a settlement both sides signed is landed on another state than the one it was signed on.
/// Of the six ends of a claim it is the only one that moves a figure fixed beforehand and does not read again what
/// the rung filed still amounts to, so that dues the serving side has meanwhile collected are collected once more.
contract AdvA4Settle is AdvA4Kit {
    uint256 internal constant AGREED = 150 ether;
    uint256 internal paidIn; // what the serving side has been paid when the claim is filed
    uint256 internal exp;
    bytes internal payingWord; // the paying side's signature under Settle(0, 150, exp)

    function setUp() public {
        setUpBase();
    }

    /// Dues of 100 a period of thirty days in arrears, a deposit of five. Two periods run and nothing is paid. The
    /// serving side files for the unpaid dues in the first second of the third period but one (so 200 are owed and
    /// 100 more run), the paying side contests, the claim is followed up and waits for the ruling. The two agree on
    /// 150 for all of it, and the paying side hands its signature over, good for `life` seconds.
    function _dispute(uint256 life, bool two) internal {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = 5;
        if (two) {
            ClaimType[] memory cts = new ClaimType[](2);
            Rung[] memory a = new Rung[](2);
            a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
            cts[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 1, a);
            Rung[] memory b = new Rung[](2);
            b[1] = rung(10000, 0, 0, 0, 0, 1 ether, 1);
            cts[1] = ClaimType(0, 30 days, keccak256("class: unpaid dues and the reminder"), 1, b);
            t.offer.claimTypes = cts;
        }
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days); // inside period 1: periods 0 and 1 are owed
        _must(_s(), _fileData(0, 1), "file");
        if (two) _must(_s(), _fileData(1, 1), "file the second");
        assertEq(bn.claimOf(0).demand, 200 ether, "all that can ever be owed");
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        paidIn = tok.balanceOf(SERVING_PAYOUT);
        exp = vm.getBlockTimestamp() + life;
        payingWord = sign(pk[1], actionDigest(address(inst), settleHash(0, AGREED, exp)));
    }

    function _land() internal returns (bool ok) {
        (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.settle, (0, AGREED, exp, "", payingWord)));
    }

    function _got() internal view returns (uint256) {
        return tok.balanceOf(SERVING_PAYOUT) - paidIn;
    }

    /// Landed on the state it was signed on, the settlement is what the two agreed.
    function test_A4_settle_asAgreed() public {
        _dispute(20 days, false);
        assertTrue(_land());
        assertEq(_got(), 150 ether);
    }

    /// The most any ruling could give, and what the judge's leaving gives without a settlement: the 200 owed.
    function test_A4_settle_theMostWithoutIt() public {
        _dispute(20 days, false);
        uint256 snap = vm.snapshotState();
        _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), "rule");
        assertEq(_got(), 200 ether, "the rung filed");
        vm.revertToState(snap);
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, 1)), "the window ran out");
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the default rung");
        assertEq(_got(), 200 ether, "the overdue dues, and nothing left for the default rung");
    }

    /// The serving side sits on the signature until the ruling window has run out (a judge told of the settlement
    /// has no reason to rule), lapses the seat itself, and lands it in the same block: the overdue dues are paid
    /// first, and the settlement comes on top.
    function test_A4_settle_afterTheWindowRanOut() public {
        _dispute(20 days, false);
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _must(_s(), abi.encodeCall(Miknah.advance, (id, 1)), "the seat lapses");
        assertEq(_got(), 0, "no money moved with it");
        assertTrue(_land());
        console2.log("owed 200, agreed 150, collected", _got() / 1 ether);
        assertEq(_got(), 200 ether);
        assertEq(bn.escrow().deposit, 300 ether);
    }

    /// The same with the named judge's help, and no word of the paying side's can be short-lived enough: here the
    /// paying side lands the settlement itself, good for this very second, and the resignation is put before it.
    function test_A4_settle_theJudgeLeavesInFrontOfIt() public {
        _dispute(0, false);
        vm.warp(vm.getBlockTimestamp() + 7 days); // the second period's dues fall due as the first's have
        exp = vm.getBlockTimestamp();
        bytes memory sg = sign(pk[0], actionDigest(address(inst), settleHash(0, AGREED, exp)));
        (bool ok,) = _resign(JUDGE_A, 1);
        assertTrue(ok);
        _must(_p(), abi.encodeCall(MiknahTerm.settle, (0, AGREED, exp, sg, "")), "the paying side's own call");
        assertEq(_got(), 200 ether);
    }

    /// No judge leaves at all: the paying side pays the two periods by its own hand, after which every other end of
    /// the claim is worth nothing, and the settlement it signed still takes its figure.
    function test_A4_settle_afterThePeriodsWerePaid() public {
        _dispute(20 days, false);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (1)), "pay 1");
        assertEq(_got(), 200 ether);
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], 0, "a ruling moves nothing any more");
        assertTrue(_land());
        assertEq(_got(), 200 ether);
    }

    /// Two claim types that count the same dues: the second is ruled in full, and the settlement signed for the
    /// first is landed after it.
    function test_A4_settle_afterAnotherClaimTookTheDues() public {
        _dispute(20 days, true);
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (1, "")), "contest");
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (1, "")), "follow up");
        _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 2, sha256(ENTRY), 1, ENTRY, "")), "rule");
        assertEq(_got(), 201 ether);
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], 0);
        assertTrue(_land());
        assertEq(_got(), 201 ether);
    }

    /// On a contract that has lost its judge the same waits only for the last period's due second.
    function test_A4_settle_onAContractWithNoJudge() public {
        _dispute(40 days, false);
        (bool ok,) = _resign(JUDGE_A, 1);
        assertTrue(ok);
        uint256 snap = vm.snapshotState();
        // at once: period 0 has fallen due, period 1 has not
        assertTrue(_land());
        uint256 now_ = _got();
        vm.revertToState(snap);
        (,, uint256 due) = bn.dueOf(1);
        vm.warp(due + 1);
        assertTrue(_land());
        console2.log("landed at once, landed after the last due second", now_ / 1 ether, _got() / 1 ether);
        assertEq(_got() - now_, 0);
    }

    /// The other way round, the serving side paying twice: under payment in advance two claim types of the paying
    /// side count the last period's dues back. The first is executed in full; the settlement the serving side signed
    /// for the second is landed after it.
    function test_A4_settle_thePrepaidDuesGivenBackTwice() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.inAdvance, t.offer.bond) = (true, 500 ether);
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        a[1] = rung(0, 0, 0, 0, 10000, 0, 1);
        cts[0] = ClaimType(1, 30 days, keccak256("class: the service stopped"), 0, a);
        cts[1] = ClaimType(1, 30 days, keccak256("class: the service was not what it was to be"), 0, a);
        t.offer.claimTypes = cts;
        _begin(t, quote);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _must(_p(), _fileData(0, 1), "file");
        _must(_p(), _fileData(1, 1), "file the second");
        assertEq(bn.claimOf(1).demand, 100 ether);
        exp = vm.getBlockTimestamp() + 20 days;
        bytes memory servingWord = sign(pk[0], actionDigest(address(inst), settleHash(1, 80 ether, exp)));
        _must(_s(), abi.encodeCall(MiknahTerm.contest, (1, "")), "contest");
        uint256 b = tok.balanceOf(PAYING);
        vm.warp(vm.getBlockTimestamp() + 7 days);
        _must(_p(), abi.encodeCall(MiknahTerm.followUp, (1, "")), "follow up");
        vm.warp(vm.getBlockTimestamp() + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first, by silence");
        assertEq(tok.balanceOf(PAYING) - b, 100 ether, "all that was paid ahead");
        assertEq(inst.outcomeOf(id, 2, 1, "").shares[1], 0, "a ruling on the second moves nothing any more");
        _must(_p(), abi.encodeCall(MiknahTerm.settle, (1, 80 ether, exp, servingWord, "")), "settle");
        assertEq(tok.balanceOf(PAYING) - b, 100 ether);
    }
}
