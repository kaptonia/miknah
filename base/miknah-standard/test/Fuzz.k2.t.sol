// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahStore} from "../src/MiknahStore.sol";
import {FuzzStandby} from "./Fuzz.standby.t.sol";

/// K2, the boundary at the judge's seat (venue/1 s2.9): from its accession on, a judge key that handed the judge's
/// record on accepts, resigns and rules nothing; the key in office does. Written for FUZZ-mut/mutants_k2.py T5.
contract FuzzK2Judge is FuzzStandby {
    function _move(address from, string memory tag) internal returns (address to) {
        to = address(uint160(uint256(keccak256(bytes(tag)))));
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function test_k2_formerJudgeKeyActsNothing() public {
        // the standing judge moves its key: the key that handed on resigns nothing, the key in office resigns
        address a = _guild(false);
        address a2 = _move(a, "judge a, key 2");
        vm.prank(a, a);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.prank(a2, a2);
        inst.resign(id, 0, HR, RESIGNATION);
        // the next judge drawn moves its key before it answers: the key that handed on accepts nothing
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address b = inst.seatOf(id, 1).judge;
        address b2 = _move(b, "judge b, key 2");
        vm.prank(b, b);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.accept(id, 1);
        vm.prank(b2, b2);
        inst.accept(id, 1);
        assertGt(inst.seatOf(id, 1).accepted, 0, "accepted by the key in office");
    }
}
