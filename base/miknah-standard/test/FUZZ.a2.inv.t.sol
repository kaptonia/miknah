// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {FuzzHandler} from "./Fuzz.Handler.sol";
import {A2Handler} from "./FUZZ.a2.handler.t.sol";

/// The deep handler's campaigns with forged accounts among the participants (FUZZ.a2.handler.t.sol). Their
/// accounts are written in place and not created (A2Handler): the contracts are the ones the deep handler opens in its
/// constructor and, where all have ended, by itself. Opening with the logic's records read whole is covered by the
/// walks (FUZZ.a2.walk.t.sol) and by FUZZ.a2.opened.t.sol.
abstract contract A2InvBase is Test {
    A2Handler internal h;

    function _seed() internal view virtual returns (uint256);

    function setUp() public {
        h = new A2Handler(vm.envOr("FUZZ_SEED", _seed()), true);
        targetContract(address(h));
        bytes4[] memory off = new bytes4[](1);
        off[0] = FuzzHandler.balMode.selector;
        excludeSelector(FuzzSelector(address(h), off));
        // the forged accounts' acts are drawn as often as a third of all
        bytes4[] memory on = new bytes4[](31);
        on[0] = FuzzHandler.warp.selector;
        on[1] = FuzzHandler.payRun.selector;
        on[2] = FuzzHandler.credit.selector;
        on[3] = FuzzHandler.register.selector;
        on[4] = FuzzHandler.claimOnce.selector;
        on[5] = FuzzHandler.fileClaim.selector;
        on[6] = FuzzHandler.respondPay.selector;
        on[7] = FuzzHandler.contest.selector;
        on[8] = FuzzHandler.followUp.selector;
        on[9] = FuzzHandler.settle.selector;
        on[10] = FuzzHandler.advanceClaim.selector;
        on[11] = FuzzHandler.accept.selector;
        on[12] = FuzzHandler.resign.selector;
        on[13] = FuzzHandler.rule.selector;
        on[14] = FuzzHandler.advance.selector;
        on[15] = FuzzHandler.redraw.selector;
        on[16] = FuzzHandler.terminate.selector;
        on[17] = FuzzHandler.release.selector;
        on[18] = FuzzHandler.sweep.selector;
        on[19] = FuzzHandler.withdraw.selector;
        on[20] = FuzzHandler.rotateThen.selector;
        on[21] = FuzzHandler.tokenMode.selector;
        on[22] = FuzzHandler.hook.selector;
        on[23] = FuzzHandler.allowance.selector;
        on[24] = FuzzHandler.dispute.selector;
        on[25] = A2Handler.faceReal.selector;
        on[26] = A2Handler.forge.selector;
        on[27] = A2Handler.forgedAgain.selector;
        on[28] = A2Handler.rawEntries.selector;
        on[29] = FuzzHandler.modules.selector;
        on[30] = A2Handler.faceForged.selector;
        targetSelector(FuzzSelector(address(h), on));
    }

    function invariant_noViolation() public view {
        uint256 n = h.violationCount();
        for (uint256 i = 0; i < n && i < 8; i++) console2.log(h.violation(i));
        assertEq(n, 0, n == 0 ? "" : h.violation(0));
    }

    /// The logic's own balance is nothing, on every token, beyond what a forged account sent it of its own.
    function invariant_logicHoldsNothing() public view {
        assertTrue(h.logicEmpty());
    }

    /// An address that left the logic an allowance and is party to nothing holds what it held.
    function invariant_bystandersWhole() public view {
        assertTrue(h.whole());
    }

    /// Every contract holds what its ledger accounts for.
    function invariant_solvent() public view {
        assertTrue(h.solvent());
    }

    /// An offer is marked by a landed `init` and by nothing else.
    function invariant_takenByInitAlone() public view {
        assertTrue(h.pendingUntaken());
        assertEq(h.takenN(), h.openedN());
    }

    /// The record of instances is the contracts opened, and no forged account.
    function invariant_recordedByInitAlone() public view {
        assertTrue(h.recordTrue());
        assertEq(h.recordedN(), h.openedN());
    }

    function afterInvariant() public view {
        console2.log("contracts", h.count(), "forged accounts", h.forgedMade());
        console2.log("calls to them", h.forgedCalls(), "landed", h.forgedLanded());
        console2.log("refused at the logic as no instance", h.forgedRefused(), "raw tries", h.rawTries());
    }
}

contract A2InvA is A2InvBase {
    function _seed() internal pure override returns (uint256) {
        return 0xA201;
    }
}

contract A2InvB is A2InvBase {
    function _seed() internal pure override returns (uint256) {
        return 0xA202;
    }
}

contract A2InvC is A2InvBase {
    function _seed() internal pure override returns (uint256) {
        return 0xA203;
    }
}
