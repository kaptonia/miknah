// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {A3World} from "./FUZZ.a3.world.t.sol";

/// Every word the logic's storage is written, whoever's act wrote it: the guard, and the four books, whose entries are
/// written `true` and never anything else. The two books of openings gain an entry each at an opening that lands, the
/// instance's and its offer's, and at no other act.
contract FuzzA3Registry is Test {
    A3World internal w;

    function setUp() public {
        w = new A3World(3);
    }

    /// forge-config: default.fuzz.runs = 40
    function testFuzz_a3_theBooksOnlyGrow(uint256 seed) public {
        w.run(seed, 40);
    }

    function test_a3_registryCampaign() public {
        w.campaign(vm.envOr("A3_SEED", uint256(1)), vm.envOr("A3_RUNS", uint256(10)), vm.envOr("A3_DEPTH", uint256(80)));
        assertGt(w.tallyOf("open refused"), 0, "openings undone after their record were among them");
    }
}
