// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {A3World} from "./FUZZ.a3.world.t.sol";

/// Any run of acts, and then every contract brought to its end and everybody paid: what went in is what came out, address
/// by address; what is left before the last sweep is what was sent past the ledger, and after it nothing.
contract FuzzA3Conserve is Test {
    A3World internal w;

    function setUp() public {
        w = new A3World(2);
    }

    /// forge-config: default.fuzz.runs = 40
    function testFuzz_a3_whatGoesInComesOut(uint256 seed) public {
        w.run(seed, 40);
    }

    function test_a3_conserveCampaign() public {
        w.campaign(vm.envOr("A3_SEED", uint256(1)), vm.envOr("A3_RUNS", uint256(10)), vm.envOr("A3_DEPTH", uint256(80)));
        assertGt(w.tallyOf("release"), 0);
        assertGt(w.tallyOf("release by both"), 0);
    }
}
