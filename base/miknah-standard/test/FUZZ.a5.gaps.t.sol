// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {A5Coin} from "./FUZZ.a5.books.t.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, ContractTerms} from "../src/interfaces.sol";

/// Four sentences of the standard's section 8, each by itself: a claim that ended takes no settlement, whichever way it
/// ended and whatever both sides had signed; a claim on the prepaid period that ends with nothing counts the period all
/// the same; and no standby fee is paid, nor written on the claim, while nobody stands by.
contract FuzzA5Gaps is MiknahBase {
    A5Coin internal coin;
    Miknah internal inst;
    MiknahBench internal bn;
    bytes32 internal id;
    bool internal half; // type 0 carries half the unpaid dues and a fixed 200

    function setUp() public {
        setUpBase();
        coin = new A5Coin();
        address[2] memory f = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            coin.mint(f[i], 1e9);
            vm.prank(f[i]);
            coin.approve(address(logic), type(uint256).max);
        }
    }

    /// Dues 100 every ten days. Types 0 and 1 are the serving side's: the unpaid dues, and a fixed 90. Types 2 and 3 are
    /// the paying side's: the prepaid period, twice over (in arrears a fixed 70).
    function _begin(bool adv, uint32 offset) internal {
        Q memory q = defaultQuote(true);
        (q.token, q.premiumBps, q.feeMin, q.feeMax) = (address(coin), 1000, 5, 50);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.token, t.offer.fee, t.offer.bond, t.offer.inAdvance) = (address(coin), 100, 1000, adv);
        (t.offer.period, t.offer.dueOffset, t.offer.depositPeriods) = (10 days, offset, 12);
        ClaimType[] memory c = new ClaimType[](4);
        for (uint8 i = 0; i < 4; i++) {
            Rung[] memory l = new Rung[](2);
            l[1] = rung(i == 0 ? 10000 : 0, 0, 0, 0, i > 1 && adv ? 10000 : 0, i == 1 ? 90 : i > 1 && !adv ? 70 : 0, 1);
            c[i] = ClaimType(i < 2 ? 0 : 1, 60 days, keccak256(abi.encode("gap", i)), 1, l);
        }
        if (half) c[0].ladder[1] = rung(5000, 0, 0, 0, 0, 200, 1);
        t.offer.claimTypes = c;
        (inst, id) = open(t, quote);
        bn = MiknahBench(address(inst));
        vm.warp(vm.getBlockTimestamp() + 14 days);
    }

    function _as(address who, bytes memory data) internal returns (bool ok, bytes memory ret) {
        vm.prank(who, who);
        (ok, ret) = address(inst).call(data);
    }

    function _must(address who, bytes memory data) internal {
        (bool ok,) = _as(who, data);
        assertTrue(ok);
    }

    function _file(uint8 ty) internal {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, 1);
        _must(ty < 2 ? SERVING : PAYING, abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1))));
    }

    function _paper(uint256 v) internal view returns (bytes memory) {
        bytes32 d = actionDigest(address(inst), settleHash(0, v, type(uint256).max));
        return abi.encodeCall(MiknahTerm.settle, (0, v, type(uint256).max, sign(SERVING_PK, d), sign(PAYING_PK, d)));
    }

    /// `how`: 1 paid, 2 executed, 3 ruled, 4 settled, 5 lapsed, 6 at the default rung.
    function _end(uint256 how) internal {
        if (how == 1) _must(PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        if (how == 2) vm.warp(vm.getBlockTimestamp() + 8 days);
        if (how == 2) _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        if (how == 4) _must(SERVING, _paper(60));
        if (how == 3 || how > 4) _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")));
        if (how == 3) _must(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")));
        if (how == 3) _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, uint64(1), sha256(ENTRY), 1, ENTRY, "")));
        if (how == 5) vm.warp(vm.getBlockTimestamp() + 8 days);
        if (how == 6) _must(JUDGE_A, abi.encodeCall(Miknah.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)));
        if (how > 4) _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        assertEq(bn.claimOf(0).step, 4);
        assertEq(bn.claimOf(0).outcome, how);
    }

    /// The fixed part of a rung is on no list of what was collected before: only the claim's own end keeps it from being
    /// collected again by a second paper.
    function test_a5_anEndedClaimTakesNoSettlement() public {
        for (uint256 how = 1; how < 7; how++) {
            uint256 snap = vm.snapshotState();
            _begin(false, 30 days);
            _file(1);
            bytes memory second = _paper(50);
            _end(how);
            uint256 has = coin.moved(address(inst), SERVING_PAYOUT);
            MiknahStore.Escrow memory e = bn.escrow();
            for (uint256 k = 0; k < 2; k++) {
                (bool ok, bytes memory why) = _as(k == 0 ? SERVING : PAYING, second);
                assertFalse(ok, "a settlement of a claim that ended");
                assertEq(bytes4(why), MiknahStore.NotOpen.selector);
            }
            assertEq(coin.moved(address(inst), SERVING_PAYOUT), has);
            assertEq(keccak256(abi.encode(bn.escrow())), keccak256(abi.encode(e)));
            vm.revertToStateAndDelete(snap);
        }
    }

    /// Two claims on one prepaid period: the first is ruled at rung 0, lapses, or is given up; the second collects nothing.
    function test_a5_aPrepaidClaimEndedAtNothingCountsThePeriod() public {
        for (uint256 how = 0; how < 2; how++) {
            uint256 snap = vm.snapshotState();
            _begin(true, 1 days);
            for (uint64 n = 0; n < 2; n++) _must(PAYING, abi.encodeCall(MiknahTerm.pay, (n)));
            (uint256 had, uint256 bond) = (coin.moved(address(inst), PAYING), bn.escrow().bond);
            _file(2);
            _file(3);
            assertEq(bn.claimOf(1).demand, 100);
            _must(SERVING, abi.encodeCall(MiknahTerm.contest, (0, "")));
            if (how == 0) {
                _must(PAYING, abi.encodeCall(MiknahTerm.followUp, (0, "")));
                _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, uint64(1), sha256(ENTRY), 0, ENTRY, "")));
            } else {
                vm.warp(vm.getBlockTimestamp() + 8 days);
                _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
            }
            vm.warp(vm.getBlockTimestamp() + 8 days);
            _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (1)));
            assertEq(bn.claimOf(1).executed, 0, "the period was counted when the first claim ended");
            assertEq(coin.moved(address(inst), PAYING), had);
            assertEq(bn.escrow().bond, bond);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// Half of two periods' dues and a fixed 200: 300 moved where 200 stood unpaid, and the last period was still not paid
    /// ahead, so that there is nothing to give back.
    function test_a5_aRungOfHalfTheDuesPaysNoPeriodAhead() public {
        half = true;
        _begin(true, 1 days);
        _file(0);
        assertEq(bn.claimOf(0).demand, 300);
        _must(PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        assertEq(coin.moved(address(inst), SERVING_PAYOUT), 300);
        assertEq(bn.status().settled, 2);
        assertEq(bn.status().paidThrough, 0, "a period paid ahead by half its dues");
        _file(2);
        assertEq(bn.claimOf(1).demand, 0, "a prepayment to give back that was never paid");
    }

    /// The judge gone, the dues not yet fallen due: a settlement writes two periods off, and nothing of the reserve moves.
    function test_a5_noStandbyWhileNobodyStands() public {
        _begin(false, 30 days);
        _file(0);
        uint256 reserve = bn.escrow().reserve;
        _must(JUDGE_A, abi.encodeCall(Miknah.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)));
        _must(SERVING, _paper(60));
        assertEq(bn.claimOf(0).executed, 60);
        assertEq(bn.status().settled, 2);
        assertEq(bn.claimOf(0).standby, 0, "a standby fee with nobody standing by");
        assertEq(bn.escrow().reserve, reserve);
        (, uint256 v) = inst.accountOf(JUDGE_A, address(coin));
        assertEq(v, 0);
    }
}
