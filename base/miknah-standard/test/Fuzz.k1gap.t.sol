// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {FuzzStandby} from "./Fuzz.standby.t.sol";
import {vw} from "./Fuzz.Support.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahEnds} from "./Miknah.ends.t.sol";

/// K1 mutation gaps: the held standby fee that goes back to the paying side where nobody stands (s7) goes to the
/// paying side's key in office when its fund is written as its own key (s2a); the overdue dues paid out of the
/// deposit on a contract with no judge (s6) go to the serving side's key in office when its payout is written as its
/// own key. Written for FUZZ-mut/mutants_k1.py K15 and K19.
contract FuzzK1Gap is FuzzStandby {
    uint256 internal constant PAYING2_PK = 0xB0B2;
    uint256 internal constant SERVING2_PK = 0xA11CE2;

    function _movePaying() internal returns (address p2) {
        p2 = vm.addr(PAYING2_PK);
        vm.prank(PAYING);
        sbook.declare(p2);
        vm.prank(p2);
        sbook.accede(PAYING);
    }

    /// K15: the paying side moved its key while the fee was held; the period runs out with nobody standing; the
    /// fee is credited to the key in office and the key that handed on is credited nothing.
    function test_k_standbyBackToThePayingSidesKeyInOffice() public {
        address a = _guild(false);
        _payInside();
        vm.prank(a, a);
        inst.resign(id, 0, HR, RESIGNATION);
        address p2 = _movePaying();
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address b = inst.seatOf(id, 1).judge;
        vm.warp(vm.getBlockTimestamp() + 1 days + 1 hours);
        uint256 o2 = inst.owed(p2, address(tok));
        uint256 o1 = inst.owed(PAYING, address(tok));
        vm.prank(b, b);
        inst.accept(id, 1);
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
        assertEq(inst.owed(p2, address(tok)) - o2, 1 ether, "back to the paying side's key in office");
        assertEq(inst.owed(PAYING, address(tok)), o1, "nothing to the key that handed on");
    }

    /// K19: the serving side's payout is its own key; the named judge resigned and nobody replaced it; the serving
    /// side moved its key; the overdue dues paid out of the deposit reach the key in office, and the key that
    /// handed on receives nothing.
    function test_k_overdueWithNoJudgePaysTheServingSidesKeyInOffice() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = SERVING;
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        address s2 = vm.addr(SERVING2_PK);
        vm.prank(SERVING);
        sbook.declare(s2);
        vm.prank(s2);
        sbook.accede(SERVING);
        vm.warp(vm.getBlockTimestamp() + 6 days);
        uint256 b1 = tok.balanceOf(SERVING);
        uint256 b2 = tok.balanceOf(s2);
        inst.sweep(s2, address(tok));
        assertGt(vw(address(inst)).status().settled, 0, "overdue periods settled out of the deposit");
        assertGt(tok.balanceOf(s2) - b2, 0, "paid to the serving side's key in office");
        assertEq(tok.balanceOf(SERVING), b1, "nothing to the key that handed on");
        assertEq(inst.owed(SERVING, address(tok)), 0);
    }
}

/// K1 mutation gaps on `register`: what an amendment sends back to the paying side reaches its key in office where
/// its fund is its own key, and a one-time sum to the serving side credited at once is pushed in the same
/// transaction to the payout as it is read then (s2), and so is a held one taken by `claimOnce`. A claim the
/// paying side filed and the serving side answers by paying reaches the paying side's key in office (s8). Written
/// for FUZZ-mut/mutants_k1.py K28, K30, K33 and K35.
contract FuzzK1GapRegister is MiknahEnds {
    function _amend(Item[] memory items) internal view returns (Amendment memory a, bytes32 d) {
        (a.prev, a.seq, a.items) = (keccak256("terms document"), 1, items);
        (a.depositPeriods, a.depositExtra, a.bond, a.notice) = (3, 0, 50 ether, 1);
        a.amendmentHash = keccak256("amendment 1");
        d = verifier.digest(address(inst), verifier.hashAmendment(a));
    }

    /// K28: a cut in the dues lowers the deposit, the reserve and the rows; what the paying side gets back goes to
    /// the key in office, and the key that handed on receives nothing.
    function test_k_registerReturnsToThePayingSidesKeyInOffice() public {
        (inst, id) = open(_ownEnds(), quote);
        _move(PAYING, PAYING2);
        _fund(PAYING2);
        uint256 oldP = tok.balanceOf(PAYING);
        uint256 newP = tok.balanceOf(PAYING2);
        Item[] memory items = new Item[](1);
        items[0] = Item(-50 ether, 1, 0, 0);
        (Amendment memory a, bytes32 d) = _amend(items);
        term(inst).register(a, sign(SERVING_PK, d), sign(PAYING2_PK, d));
        assertGt(tok.balanceOf(PAYING2), newP, "back to the paying side's key in office");
        assertEq(tok.balanceOf(PAYING), oldP, "nothing to the key that handed on");
        assertEq(inst.owed(PAYING, address(tok)), 0);
        assertEq(inst.owed(PAYING2, address(tok)), 0);
        _solvent();
    }

    /// K30: the serving side's payout is its own key and its fund a place; after the serving side moved, a
    /// one-time sum credited at once reaches the key in office in the same transaction.
    function test_k_registerPushesTheOnceToTheServingSidesKeyInOffice() public {
        ContractTerms memory tt = _ownEnds();
        tt.offer.servingFund = SERVING_WALLET;
        _fund(SERVING_WALLET);
        vm.prank(SERVING_WALLET);
        logic.acceptFunding(SERVING);
        (inst, id) = open(tt, quote);
        _move(SERVING, SERVING2);
        uint256 oldS = tok.balanceOf(SERVING);
        Item[] memory items = new Item[](1);
        items[0] = Item(20 ether, 0, 0, 0);
        (Amendment memory a, bytes32 d) = _amend(items);
        term(inst).register(a, sign(SERVING2_PK, d), sign(PAYING_PK, d));
        assertEq(tok.balanceOf(SERVING2), 20 ether, "pushed to the payout as it is read now");
        assertEq(inst.owed(SERVING2, address(tok)), 0, "nothing left waiting");
        assertEq(tok.balanceOf(SERVING), oldS, "nothing to the key that handed on");
        _solvent();
    }

    /// K33: a one-time sum to the serving side held until its second; the serving side moves; `claimOnce` credits
    /// it to the key in office and pushes it there in the same transaction.
    function test_k_claimOncePushesToTheServingSidesKeyInOffice() public {
        (inst, id) = open(_ownEnds(), quote);
        Item[] memory items = new Item[](1);
        items[0] = Item(20 ether, 0, 0, uint64(vm.getBlockTimestamp() + 10 days));
        (Amendment memory a, bytes32 d) = _amend(items);
        term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        _move(SERVING, SERVING2);
        uint256 oldS = tok.balanceOf(SERVING);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        term(inst).claimOnce(0);
        assertEq(tok.balanceOf(SERVING2), 20 ether, "pushed to the payout as it is read now");
        assertEq(inst.owed(SERVING2, address(tok)), 0, "nothing left waiting");
        assertEq(tok.balanceOf(SERVING), oldS, "nothing to the key that handed on");
        _solvent();
    }

    /// K35: the paying side files a service failure, then moves its key; the serving side pays the claim; what it
    /// pays is credited to the paying side's key in office and pushed there, and the key that handed on is
    /// credited nothing.
    function test_k_respondPayToThePayingSidesKeyInOffice() public {
        (inst, id) = open(_ownEnds(), quote);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 1);
        vm.prank(PAYING);
        term(inst).fileClaim(ty, rg, sg);
        _move(PAYING, PAYING2);
        uint256 oldP = tok.balanceOf(PAYING);
        vm.prank(SERVING);
        term(inst).respondPay(0, "");
        assertEq(_b().claimOf(0).outcome, 1, "paid");
        assertGt(tok.balanceOf(PAYING2), 0, "to the claimant's key in office");
        assertEq(tok.balanceOf(PAYING), oldP, "nothing to the key that handed on");
        assertEq(inst.owed(PAYING, address(tok)), 0);
        assertEq(inst.owed(PAYING2, address(tok)), 0);
        _solvent();
    }
}
