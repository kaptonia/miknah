// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A5: a settlement both sides signed, landed after the dues it was priced on were collected some
/// other way, where the rung filed carries more than the unpaid dues. The bound `settle` puts on the signed sum is
/// what the rung filed still comes to, so that the parts of the rung nobody has granted (the notice, periods, a
/// fixed sum) make room for the whole of it, and the dues inside it are collected a second time.
contract AdvA5Settle is AdvA4Kit {
    uint256 internal agreed;
    uint256 internal exp;
    uint256 internal paidIn;
    bytes internal payingWord;

    function setUp() public {
        setUpBase();
    }

    /// Dues of 100 a period of thirty days in arrears, a deposit of six, notice three periods; the serving side's
    /// type is the fixture's own ladder: rung 1 the dues unpaid (its default rung too), rung 2 those and the notice.
    /// Two periods are owed. The serving side files rung 2 (500), the paying side contests the notice, the claim is
    /// followed up and waits for the ruling. The two agree on `sum` for all of it.
    function _dispute(uint256 sum, uint256 life) internal {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.depositPeriods, t.offer.notice) = (6, 3);
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days); // inside period 1: periods 0 and 1 are owed
        _must(_s(), _fileData(0, 2), "file");
        assertEq(bn.claimOf(0).demand, 500 ether, "200 of dues and 300 of notice");
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        paidIn = tok.balanceOf(SERVING_PAYOUT);
        agreed = sum;
        exp = vm.getBlockTimestamp() + life;
        payingWord = sign(pk[1], actionDigest(address(inst), settleHash(0, sum, exp)));
    }

    function _land() internal {
        _must(_s(), abi.encodeCall(MiknahTerm.settle, (0, agreed, exp, "", payingWord)), "settle");
    }

    function _got() internal view returns (uint256) {
        return tok.balanceOf(SERVING_PAYOUT) - paidIn;
    }

    /// Landed on the state it was signed on: the 200 the two agreed, the dues and nothing for the notice.
    function test_A5_settle_asAgreed() public {
        _dispute(200 ether, 20 days);
        _land();
        assertEq(_got(), 200 ether);
    }

    /// The serving side alone: it sits on the signature until the ruling window has run out, lapses the seat, and
    /// lands it in the same block. The overdue dues are paid out of the deposit first, the settlement on top.
    function test_A5_settle_afterTheWindowRanOut() public {
        _dispute(200 ether, 20 days);
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _must(_s(), abi.encodeCall(Miknah.advance, (id, 1)), "the seat lapses");
        uint256 snap = vm.snapshotState();
        _must(_s(), abi.encodeCall(MiknahTerm.advanceClaim, (0)), "without the settlement: the default rung");
        assertEq(_got(), 200 ether, "the dues, once");
        vm.revertToState(snap);
        _land();
        console2.log("agreed 200 for all of it, collected", _got() / 1 ether);
        assertEq(_got(), 400 ether);
    }

    /// The paying side, seeing nothing land, pays the two periods as it owes them.
    function test_A5_settle_afterThePeriodsWerePaid() public {
        _dispute(200 ether, 20 days);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (1)), "pay 1");
        _land();
        assertEq(_got(), 400 ether);
    }

    /// The paying side lands it itself, good for this very second, and the named judge's resignation is put before it.
    function test_A5_settle_theJudgeLeavesInFrontOfIt() public {
        _dispute(200 ether, 0);
        vm.warp(vm.getBlockTimestamp() + 7 days); // the second period's dues have fallen due as well
        exp = vm.getBlockTimestamp();
        bytes memory sg = sign(pk[0], actionDigest(address(inst), settleHash(0, agreed, exp)));
        (bool ok,) = _resign(JUDGE_A, 1);
        assertTrue(ok);
        _must(_p(), abi.encodeCall(MiknahTerm.settle, (0, agreed, exp, sg, "")), "the paying side's own call");
        assertEq(_got(), 400 ether);
    }
}
