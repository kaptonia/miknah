// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Reader S, round 4: the standard document against the bytes to be frozen.
contract ReaderSRound4 is MiknahBase {
    function setUp() public {
        setUpBase();
    }

    /// Standard s12: "`paidThrough`, which lies past the term's last period exactly where that period was paid in
    /// full". While the term runs no last period is fixed: `status()` reads `lastPeriod` 0, and `paidThrough`
    /// lies past it as soon as period 0 is paid.
    function test_paidThroughBeforeTheLastPeriodIsFixed() public {
        (Miknah inst,,,) = openLive();
        vm.prank(PAYING);
        term(inst).pay(0);
        MiknahStore.Status memory s = MiknahBench(address(inst)).status();
        assertFalse(s.lastSet, "no last period yet");
        assertEq(s.lastPeriod, 0);
        assertEq(s.paidThrough, 1, "past the lastPeriod the view reads, with no last period fixed");
    }
}
