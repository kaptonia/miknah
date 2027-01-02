// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ClaimType, Rung} from "../src/interfaces.sol";

/// SEC, round A5. A settlement's figure is what two sides agreed for the whole of a claim. `settle` bounds it by
/// what the rung filed still comes to when it lands, which keeps it off money already collected only where the
/// rung holds nothing else: where the rung carries a second part beside the unpaid dues (a notice, a sum of
/// damages), the dues are collected by another way, the second part alone still covers the figure agreed, and the
/// figure is executed whole. The dues are then collected twice, once as dues and once inside the figure.
///
/// Dues of 100 a period of thirty days in arrears; a deposit of 1,500; two periods run and nothing is paid. The
/// serving side's claim: the 200 owed, and 1,000 of damages (rung 2, a demand of 1,200). The two agree on 300 for
/// all of it. The default rung without a judge is the dues alone.
contract SECa5Settlement is SECa5Kit {
    uint256 internal constant AGREED = 300 ether;
    uint256 internal had;

    function setUp() public {
        _kit();
        (cfg.depositPeriods, cfg.depositExtra) = (5, 1000 ether);
    }

    function _claims() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung memory unpaid = rung(10000, 0, 0, 0, 0, 0, 1);
        cts[0] = _type(0, "class: the dues, and the damage", 1, _three(unpaid, rung(10000, 0, 0, 0, 0, 1000 ether, 1)));
        cts[1] = _type(0, "class: the dues", 1, _two(unpaid));
    }

    /// Filed inside period 1, contested, followed up: the claim waits for the ruling.
    function _dispute() internal {
        _open(_claims());
        _wait(2 * uint256(PERIOD) - 1 days);
        _file(0, 0, 2);
        assertEq(bn.claimOf(0).demand, 1200 ether);
        _joined(0, 0);
        had = _servingHas();
    }

    function _got() internal view returns (uint256) {
        return _servingHas() - had;
    }

    function _land(uint8 lander) internal {
        _must(_side(lander), _settleData(lander, 0, AGREED, FOREVER), "settle");
        _solvent();
    }

    /// Landed on the state it was signed on, the settlement is what the two agreed.
    function test_a5_asAgreed() public {
        _dispute();
        _land(0);
        assertEq(_got(), 300 ether);
    }

    /// What the serving side can bring about without the settlement when nobody rules: the 200 owed.
    function test_a5_withoutTheSettlement() public {
        _dispute();
        _wait(14 days + 1);
        _must(SERVING, abi.encodeCall(Miknah.advance, (id, 1)), "the seat lapses");
        _must(SERVING, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the default rung");
        assertEq(_got(), 200 ether);
    }

    /// The serving side alone. It keeps the paying side's word until the ruling window has run out (a judge told of
    /// the settlement has no reason to rule), lapses the seat itself and lands the settlement in the same block:
    /// the overdue dues are paid out of the deposit first, and the whole 300 comes on top.
    function test_a5_afterTheWindowRanOut() public {
        _dispute();
        _wait(14 days + 1);
        _must(SERVING, abi.encodeCall(Miknah.advance, (id, 1)), "the seat lapses");
        assertEq(_got(), 0);
        _land(0);
        console2.log("agreed 300 for all of it, collected", _got() / 1 ether);
        assertEq(_got(), 500 ether, "the 200 of dues, and the 300 that held them");
    }

    /// The paying side lands it itself, good for this very second, and the named judge's resignation is put in
    /// front of it.
    function test_a5_theJudgeLeavesInFrontOfIt() public {
        _dispute();
        _wait(7 days);
        _resign(1);
        bytes memory data = _settleData(1, 0, AGREED, vm.getBlockTimestamp());
        _must(PAYING, data, "the paying side's own call");
        assertEq(_got(), 500 ether);
    }

    /// No judge leaves: the settlement does not land, the paying side pays the two periods by its own hand, and
    /// the settlement still takes its whole figure.
    function test_a5_afterThePeriodsWerePaid() public {
        _dispute();
        _pay(0);
        _pay(1);
        _land(0);
        assertEq(_got(), 500 ether);
    }

    /// Another claim on the same dues is ruled first.
    function test_a5_afterAnotherClaimTookTheDues() public {
        _dispute();
        _file(0, 1, 1);
        _joined(0, 1);
        _rule(2, 1);
        assertEq(_got(), 200 ether);
        _land(0);
        assertEq(_got(), 500 ether);
    }

    /// Two sides who mean well, on a contract that has lost its judge, both periods fallen due. They agree on 300
    /// for the 1,200 claimed, and the call that lands it pays 500: no figure they could have read tells them.
    function test_a5_onAContractWithNoJudge() public {
        _dispute();
        _wait(7 days);
        _resign(1);
        had = _servingHas();
        _land(1);
        assertEq(_got(), 500 ether);
    }

    /// The default fixture's own ladder (rung 2: the dues and one period of notice), agreed at 150 of 300.
    function test_a5_theOrdinaryLadder() public {
        _open(defaultClaimTypes());
        _wait(2 * uint256(PERIOD) - 1 days);
        _file(0, 0, 2);
        assertEq(bn.claimOf(0).demand, 300 ether);
        _joined(0, 0);
        had = _servingHas();
        _wait(14 days + 1);
        _must(SERVING, abi.encodeCall(Miknah.advance, (id, 1)), "the seat lapses");
        _must(SERVING, _settleData(0, 0, 150 ether, FOREVER), "settle");
        console2.log("agreed 150 for all of it, collected", _got() / 1 ether);
        assertEq(_got(), 300 ether, "all that was claimed: the settlement took nothing off");
    }

    /// The dues alone, one period of the two paid in between: agreed 150, collected 200.
    function test_a5_theDuesAlone_onePeriodPaid() public {
        _dispute();
        _file(0, 1, 1);
        _joined(0, 1);
        _pay(0);
        _must(SERVING, _settleData(0, 1, 150 ether, FOREVER), "settle");
        assertEq(_got(), 200 ether);
    }

    /// The other way round, the serving side paying: under payment in advance the paying side holds a claim for the
    /// last period's dues back and one for those and 1,000 of damages, settled at 300. The first is executed on
    /// silence, then the settlement of the second lands whole.
    function test_a5_thePayingSideCollects() public {
        (cfg.adv, cfg.bond) = (true, 2000 ether);
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _type(1, "class: the service stopped", 0, _two(rung(0, 0, 0, 0, 10000, 0, 1)));
        cts[1] = _type(1, "class: it stopped, and the damage", 0, _two(rung(0, 0, 0, 0, 10000, 1000 ether, 1)));
        _open(cts);
        _pay(0);
        _wait(1 days);
        _file(1, 0, 1);
        _file(1, 1, 1);
        assertEq(bn.claimOf(1).demand, 1100 ether);
        _joined(1, 1);
        uint256 b = _payingHas();
        _wait(7 days + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first, by silence");
        assertEq(_payingHas() - b, 100 ether, "the dues paid ahead");
        _must(PAYING, _settleData(1, 1, AGREED, FOREVER), "settle");
        assertEq(_payingHas() - b, 400 ether, "agreed 300 for all of it");
    }

    /// The two claims on the same dues, one settled and one answered: the total turns on which of the two calls is
    /// landed first, and either side's word lets the other choose.
    function test_a5_theOrderOfTheTwo() public {
        _dispute();
        _file(0, 1, 1);
        uint256 snap = vm.snapshotState();
        _land(0);
        _must(PAYING, abi.encodeCall(MiknahTerm.respondPay, (1, "")), "the other, after");
        assertEq(_got(), 300 ether);
        vm.revertToState(snap);
        _must(PAYING, abi.encodeCall(MiknahTerm.respondPay, (1, "")), "the other, before");
        _land(0);
        assertEq(_got(), 500 ether);
    }

    /// The widest figures a rung and a settlement can carry: nothing wraps, and the escrow is the end of it.
    function test_a5_theWidestFigures() public {
        ClaimType[] memory cts = new ClaimType[](1);
        cts[0] = _type(0, "class: past every word", 0, _two(rung(10000, 10000, type(uint32).max, 10000, 0, type(uint256).max, 1)));
        _open(cts);
        _wait(2 * uint256(PERIOD) - 1 days);
        _file(0, 0, 1);
        assertEq(bn.claimOf(0).demand, type(uint256).max);
        had = _servingHas();
        uint256 snap = vm.snapshotState();
        _must(SERVING, _settleData(0, 0, type(uint256).max, FOREVER), "settle");
        assertEq(_got(), 1500 ether, "the deposit");
        _solvent();
        vm.revertToState(snap);
        _pay(0);
        _must(SERVING, _settleData(0, 0, 1, FOREVER), "settle at one unit");
        assertEq(_got(), 100 ether + 1);
        _solvent();
    }
}
