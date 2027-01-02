// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {A3World} from "./FUZZ.a3.world.t.sol";

/// Keys handed on between any two acts: a side declares, acts, and the new key accedes; or moves twice running; or tries
/// the other side's address. `A3World` holds every `Pulled` to the key the terms record and to the fund they record or
/// that key's key in office, every address's outflow to the acts of its own time in office, and every try of a key out
/// of office, or not yet in it, to nothing at all.
contract FuzzA3Keys is Test {
    A3World internal w;

    function setUp() public {
        w = new A3World(0);
    }

    /// forge-config: default.fuzz.runs = 40
    function testFuzz_a3_keysHandedOnBetweenActs(uint256 seed) public {
        w.run(seed, 40);
    }

    function test_a3_keysCampaign() public {
        w.campaign(vm.envOr("A3_SEED", uint256(1)), vm.envOr("A3_RUNS", uint256(10)), vm.envOr("A3_DEPTH", uint256(80)));
        assertGt(w.pulledAfterAMove(), 0);
        assertGt(w.tallyOf("a key out of office tried"), 0);
        assertGt(w.tallyOf("a key not yet in office tried"), 0);
    }
}
