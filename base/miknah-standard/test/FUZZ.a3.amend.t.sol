// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {A3World} from "./FUZZ.a3.world.t.sol";

/// Links registered between any two acts, with items of all three forms, the own-period ones on, under and over the base
/// period: every sum pulled afterwards is the one the terms then in force come to, counted by `A3Model` period by period;
/// and no link moves a key, a fund, the payout, the token or any other word the terms froze.
contract FuzzA3Amend is Test {
    A3World internal w;

    function setUp() public {
        w = new A3World(1);
    }

    /// forge-config: default.fuzz.runs = 40
    function testFuzz_a3_linksBetweenActs(uint256 seed) public {
        w.run(seed, 40);
    }

    function test_a3_amendCampaign() public {
        w.campaign(vm.envOr("A3_SEED", uint256(1)), vm.envOr("A3_RUNS", uint256(10)), vm.envOr("A3_DEPTH", uint256(80)));
        assertGt(w.tallyOf("register"), 0);
        assertGt(w.tallyOf("register refused"), 0);
        assertGt(w.tallyOf("claimOnce"), 0);
    }
}
