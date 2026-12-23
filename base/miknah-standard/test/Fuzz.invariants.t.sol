// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {FuzzHandler} from "./Fuzz.Handler.sol";

/// The FUZZ seat's invariant campaigns: each contract below starts the deep handler from its own seed (overridden
/// by FUZZ_SEED), and the fuzzer then opens more contracts, moves the clock, the keys, the tokens' shapes and the
/// routers, and takes every act. After every act the handler checks every contract (solvency, the ledger's
/// balance against what came in, the reconciliation of every credit address by address, the parts of the escrow,
/// the clocks, the seats' table and the Seated events, the claims, outcomeOf and advanceOf against what the acts
/// did); the invariant asserts no check failed.
abstract contract FuzzInvBase is Test {
    FuzzHandler internal h;

    function _seed() internal view virtual returns (uint256);

    function setUp() public {
        h = new FuzzHandler(vm.envOr("FUZZ_SEED", _seed()));
        targetContract(address(h));
        // a failing balanceOf turns off the reconciliation of every contract on its token (the two sides' risk,
        // standard s2): the wide walk takes it now and then, the campaigns here keep the ledger's checks on
        bytes4[] memory off = new bytes4[](1);
        off[0] = FuzzHandler.balMode.selector;
        excludeSelector(FuzzSelector(address(h), off));
    }

    function invariant_noViolation() public view {
        uint256 n = h.violationCount();
        for (uint256 i = 0; i < n && i < 8; i++) {
            console2.log(h.violation(i));
        }
        assertEq(n, 0, n == 0 ? "" : h.violation(0));
    }

    function afterInvariant() public view {
        console2.log("contracts", h.count(), "partyJudged", h.partyJudged());
        console2.log("tStopWrapped", h.tStopWrapped());
        console2.log("judges left", h.judgeLeftSeen(), "lapsed", h.lapsedSeen());
        console2.log("closed past a window", h.closedPastWindow(), "releases by side", h.releaseSideSeen());
        console2.log("K2 handed-on acts", h.formerActs(), "key used", h.formerUsed());
        console2.log("  landed on an in-office record", h.formerHeld(), "records tried", h.formerRecords());
        console2.log("  judge entries tried", h.formerJudge(), "declared-key acts", h.pendingActs());
        console2.log("  moves before init", h.movedBeforeInit(), "opened so", h.heldOpened());
    }
}

contract FuzzInvA is FuzzInvBase {
    function _seed() internal pure override returns (uint256) {
        return 1;
    }
}

contract FuzzInvB is FuzzInvBase {
    function _seed() internal pure override returns (uint256) {
        return 0xB0B5;
    }
}

contract FuzzInvC is FuzzInvBase {
    function _seed() internal pure override returns (uint256) {
        return 31337;
    }
}

contract FuzzInvD is FuzzInvBase {
    function _seed() internal pure override returns (uint256) {
        return 2026_11_28;
    }
}
