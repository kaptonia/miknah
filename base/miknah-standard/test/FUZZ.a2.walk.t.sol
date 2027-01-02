// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {FuzzHandler} from "./Fuzz.Handler.sol";
import {A2Handler} from "./FUZZ.a2.handler.t.sol";

/// The deep handler's acts by number, as the walks of `Fuzz.walk.t.sol` weigh them.
library A2Acts {
    /// Weights out of 1000 over the 33 acts below: the re-keying walk's (`FuzzWalkKeys`).
    function kind(uint256 r) internal pure returns (uint256) {
        uint16[33] memory cum = [
            uint16(80), 200, 235, 320, 360, 435, 450, 485, 520, 545, 565, 595, 615, 650, 655, 685, 715, 745, 760, 775,
            795, 805, 810, 813, 815, 818, 823, 853, 883, 903, 906, 916, 1000
        ];
        uint256 x = r % 1000;
        for (uint256 i = 0; i < 33; i++) if (x < cum[i]) return i;
        return 0;
    }

    function act(FuzzHandler h, uint256 r) internal {
        uint256 a = kind(r);
        uint256 w = r >> 16;
        uint8 b1 = uint8(r >> 40);
        uint8 b2 = uint8(r >> 48);
        uint8 b3 = uint8(r >> 56);
        uint256 big = uint256(keccak256(abi.encode(r)));
        if (a == 0) h.warp(big, b1);
        else if (a == 1) h.payRun(w, b2);
        else if (a == 2) h.credit(w, uint96(big));
        else if (a == 3) h.register(w, big, b1);
        else if (a == 4) h.claimOnce(w, b1);
        else if (a == 5) {
            if (b3 % 2 == 0) h.dispute(w, uint16(big), big >> 32, b1);
            else h.fileClaim(w, uint16(big), big >> 32, b1);
        } else if (a == 6) h.respondPay(w, b1, b2);
        else if (a == 7) h.contest(w, b1, b2);
        else if (a == 8) h.followUp(w, b1, b2);
        else if (a == 9) h.settle(w, b1, big, b2);
        else if (a == 10) h.advanceClaim(w, b1);
        else if (a == 11) h.accept(w, b1);
        else if (a == 12) h.resign(w, b1);
        else if (a == 13) h.rule(w, b1, b2);
        else if (a == 14) h.probeEarly(w, b1, b2);
        else if (a == 15) h.advance(w, b1);
        else if (a == 16) h.redraw(w, uint16(big));
        else if (a == 17) h.terminate(w, b1, b2);
        else if (a == 18) h.release(w, true, b1);
        else if (a == 19) h.release(w, false, b1);
        else if (a == 20) h.sweep(w, b1, b2 % 7 == 0);
        else if (a == 21) h.withdraw(w, b1);
        else if (a == 22) h.routerMode(w, b1, big);
        else if (a == 23) h.commit(w, bytes32(big));
        else if (a == 24) h.tagged(w, b1);
        else if (a == 25) h.modules(w, b1);
        else if (a == 26) h.stranger(w, b1);
        else if (a == 27) h.rotate(b1, big);
        else if (a == 28) {
            if (b3 % 2 == 0) h.tokenMode(w, b1, b2);
            else h.engageAgain(w);
        } else if (a == 29) h.hook(w, b1, b2);
        else if (a == 30) h.balMode(w, b1 % 20 == 0 ? b1 : 0);
        else if (a == 31) h.allowance(w, big, b1 % 2 == 0);
        else h.rotateThen(w, b1, big, b2, b3, uint8(big >> 8));
    }
}

/// Weighted walks over the deep handler with forged accounts among the participants: one act in five is theirs, and one
/// in eight asks a real contract or a forged account for its seats. The checks run in the walk itself, after every act.
contract A2Walk is Test {
    function step(A2Handler h, uint256 r) external {
        uint256 z = (r >> 200) % 16;
        uint256 big = uint256(keccak256(abi.encode(r, "a2")));
        if (z == 0) h.forge(r >> 16, big);
        else if (z == 1) h.forgedAgain(r >> 24, r >> 16, big);
        else if (z == 2) h.rawEntries(r >> 16, big);
        else if (z == 3 && (r >> 210) % 3 == 0) h.openCounted(big, big % 3 == 0);
        else if (z == 4) h.faceReal(r >> 16, big);
        else if (z == 5) h.faceForged(r >> 16, big);
        else A2Acts.act(h, r);
    }

    /// A step that reverted inside a prank leaves it standing at its own call depth, where every later act of the run
    /// would revert on it: taken down from the same depth.
    function clean(A2Handler h) external {
        h.unprank();
    }

    function test_a2_walk() public {
        uint256 seed0 = vm.envOr("WALK_SEED", uint256(12_25));
        uint256 runs = vm.envOr("WALK_RUNS", uint256(4));
        uint256 depth = vm.envOr("WALK_DEPTH", uint256(200));
        uint256[19] memory n;
        for (uint256 run = 0; run < runs; run++) {
            uint256 seed = uint256(keccak256(abi.encode(seed0, run)));
            uint256 snap = vm.snapshotState();
            A2Handler h = new A2Handler(seed, false);
            for (uint256 d = 0; d < depth; d++) {
                try this.step(h, uint256(keccak256(abi.encode(seed, d)))) {}
                catch {
                    n[0]++;
                    this.clean(h);
                }
                if (h.violationCount() != 0 || !h.whole() || !h.logicEmpty() || !h.solvent() || !h.recordTrue()) {
                    console2.log("walk seed", seed0, "run", run);
                    console2.log("act", d);
                    for (uint256 i = 0; i < h.violationCount(); i++) console2.log(h.violation(i));
                    fail();
                    return;
                }
            }
            assertTrue(h.pendingUntaken());
            assertEq(h.takenN(), h.openedN());
            assertEq(h.recordedN(), h.openedN());
            n[1] += h.count();
            n[2] += h.forgedMade();
            n[3] += h.forgedCalls();
            n[4] += h.forgedLanded();
            n[5] += h.forgedRefused();
            n[6] += h.rawTries();
            n[7] += h.hookedActs();
            n[8] += h.landedOf("pay") + h.landedOf("register") + h.landedOf("respondPay") + h.landedOf("contest") + h.landedOf("followUp");
            n[9] += h.landedOf("init");
            for (uint256 p = 0; p < 4; p++) {
                n[10 + p] += h.realKnown(p);
                n[14 + p] += h.realUnknown(p);
            }
            n[18] += h.forgedAimed();
            vm.revertToStateAndDelete(snap);
        }
        console2.log("acts", runs * depth, "steps reverted", n[0]);
        console2.log("contracts", n[1], "inits landed", n[9]);
        console2.log("forged accounts", n[2], "calls to them", n[3]);
        console2.log("  landed (their own state alone)", n[4], "refused at the logic as no instance", n[5]);
        console2.log("calls straight to the logic, all refused", n[6]);
        console2.log("forged acts with a token's hook run", n[7], "real acts that pull, landed", n[8]);
        console2.log("seats asked of real contracts, known, by phase 1 2 3", n[11], n[12], n[13]);
        console2.log("  not known, by phase 1 2 3", n[15], n[16], n[17]);
        console2.log("seats asked of forged accounts that wrote them", n[18]);
        assertGt(n[5], 0);
        assertGt(n[18], 0);
    }
}
