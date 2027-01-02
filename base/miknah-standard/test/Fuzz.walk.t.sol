// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2, Vm} from "forge-std/Test.sol";
import {FuzzHandler} from "./Fuzz.Handler.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";

/// Takes down a prank a reverted step left standing. A step that reverts between `startPrank` and `stopPrank` leaves
/// the prank set at the handler's call depth, where every later step that pranks would revert on it; the walk calls
/// this through an external call of its own, so that it runs at that same depth.
contract Unprank {
    function stop() external {
        Vm(address(uint160(uint256(keccak256("hevm cheat code"))))).stopPrank();
    }
}

/// The FUZZ seat's weighted random walks over the deep handler: WALK_RUNS walks of WALK_DEPTH acts each, from
/// WALK_SEED on, each walk from a fresh world (a snapshot reverted after it). The weights favour the acts that
/// reach deep states (claims contested and followed up, rulings, departures, redraws). A walk that records a
/// violation fails with the walk's seed and the act's number, so that it replays alone.
contract FuzzWalk is Test {
    string[30] internal NAMES = [
        "init", "pay", "credit", "register", "claimOnce", "fileClaim", "respondPay", "contest", "followUp", "settle",
        "advanceClaim", "accept", "resign", "rule", "probeEarly", "advance", "redraw", "terminate", "releaseBoth",
        "releaseDue", "sweep", "withdraw", "initRefused", "commit", "tagged", "modules", "stranger", "rotate", "open", "warp"
    ];

    string[9] internal FN2 = ["pay", "fileClaim", "respondPay", "contest", "followUp", "settle", "releaseBoth", "register", "terminate"];

    string[9] internal GN = ["pay", "register", "fileClaim", "accept", "resign", "rule", "advance", "redraw", "init"];

    function _w(uint256 r) internal pure virtual returns (uint256) {
        // cumulative weights out of 1000
        uint16[30] memory cum = [
            uint16(130), 220, 230, 265, 275, 355, 370, 430, 490, 505, 530, 590, 597, 690, 715, 750, 795, 810, 812, 818,
            843, 858, 868, 873, 883, 893, 908, 913, 933, 1000
        ];
        uint256 x = r % 1000;
        for (uint256 i = 0; i < 30; i++) if (x < cum[i]) return i;
        return 29;
    }

    function _step(FuzzHandler h, uint256 r) internal virtual {
        _do(h, _w(r), r);
    }

    function _do(FuzzHandler h, uint256 a, uint256 r) internal {
        uint256 w = r >> 16;
        uint8 b1 = uint8(r >> 40);
        uint8 b2 = uint8(r >> 48);
        uint8 b3 = uint8(r >> 56);
        uint256 big = uint256(keccak256(abi.encode(r)));
        if (a == 0) h.warp(big, b1);
        else if (a == 1) {
            if (b1 % 9 == 0) h.pay(w, true);
            else h.payRun(w, b2);
        }
        else if (a == 2) h.credit(w, uint96(big));
        else if (a == 3) h.register(w, big, b1);
        else if (a == 4) h.claimOnce(w, b1);
        else if (a == 5) {
            if (b3 % 2 == 0) h.dispute(w, uint16(big), big >> 32, b1);
            else h.fileClaim(w, uint16(big), big >> 32, b1);
        }
        else if (a == 6) h.respondPay(w, b1, b2);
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
            if (b3 % 3 == 0) h.tokenMode(w, b1, b2);
            else if (b3 % 3 == 1) h.engageAgain(w);
            else h.open(big, b1 % 2 == 0);
        } else h.warp(big, b1 % 4 == 3 ? 1 : b1);
    }

    function test_walk() public {
        uint256 seed0 = vm.envOr("WALK_SEED", _seed0());
        uint256 runs = vm.envOr("WALK_RUNS", uint256(4));
        uint256 depth = vm.envOr("WALK_DEPTH", uint256(300));
        uint256[30] memory tally;
        uint256 calls;
        uint256 judged;
        uint256 taken2;
        uint256 silent;
        uint256 judgedRouter;
        uint256[9] memory gmax;
        uint256 wrapped;
        uint256 contracts;
        uint256[6] memory r3; // judges' leavings, lapses, closed past a window by the parties, releases by side, refused, budget
        uint256[6] memory r4; // shared, priced, priced refused, acts under a failing balanceOf, hook calls, landed
        uint256[10] memory k1; // rotations, to a pool place, blocked, unfunded, rotate-then, old pushed, old checks, root terms, sig refused, opened out of office
        uint256[6] memory ek; // ends written by kind
        uint256 reverted;
        uint256[10] memory k2; // former acts, used, held, records, judge tries, pending acts, used, moved before init, opened so
        uint256[10] memory fh; // by act: tries that put a stand-in to use
        uint256[10] memory fl; // by act: of them landed on a record made in office
        for (uint256 run = 0; run < runs; run++) {
            uint256 seed = uint256(keccak256(abi.encode(seed0, run)));
            uint256 snap = vm.snapshotState();
            FuzzHandler h = new FuzzHandler(seed);
            for (uint256 d = 0; d < depth; d++) {
                uint256 r = uint256(keccak256(abi.encode(seed, d)));
                try this.stepExt(h, r) {} catch {
                    reverted++;
                    try this.unprankExt() {} catch {}
                }
                calls++;
                if (h.violationCount() != 0) {
                    console2.log("walk seed", seed0, "run", run);
                    console2.log("act", d);
                    for (uint256 i = 0; i < h.violationCount(); i++) console2.log(h.violation(i));
                    fail();
                    return;
                }
            }
            for (uint256 i = 0; i < 30; i++) tally[i] += h.landedOf(NAMES[i]);
            if (vm.envOr("WALK_FAILS", false)) {
                string[8] memory fn = ["register", "fileClaim", "accept", "rule", "pay", "contest", "followUp", "redraw"];
                for (uint256 q = 0; q < 8; q++) {
                    (bytes4[] memory sels, uint256[] memory n) = h.failsOf(fn[q]);
                    for (uint256 z = 0; z < sels.length; z++) {
                        console2.log(fn[q], vm.toString(bytes32(sels[z])), n[z]);
                    }
                }
            }
            if (vm.envOr("WALK_PHASES", false)) {
                for (uint256 i = 0; i < h.count(); i++) {
                    (bool ok, bytes memory ret) = h.instAt(i).staticcall(abi.encodeWithSignature("status()"));
                    if (ok) console2.log("run", run, "phase", uint256(uint8(ret[31])));
                }
            }
            judged += h.partyJudged();
            taken2 += h.takeRefused();
            silent += h.standbySilent();
            judgedRouter += h.partyJudgedRouter();
            for (uint256 i = 0; i < 9; i++) {
                uint256 gx = h.maxGas(keccak256(bytes(GN[i])));
                if (gx > gmax[i]) gmax[i] = gx;
            }
            wrapped += h.tStopWrapped();
            contracts += h.count();
            r3[0] += h.judgeLeftSeen();
            r3[1] += h.lapsedSeen();
            r3[2] += h.closedPastWindow();
            r3[3] += h.releaseSideSeen();
            r3[4] += h.releaseSideRefused();
            r3[5] += h.budgetSeen();
            r4[0] += h.sharedOpened();
            r4[1] += h.pricedOpened();
            r4[2] += h.pricedRefused();
            r4[3] += h.balFailActs();
            (uint256 ht, uint256 hl) = h.hookStats();
            r4[4] += ht;
            r4[5] += hl;
            k1[0] += h.keyRotations();
            k1[1] += h.keyToPool();
            k1[2] += h.keyBlocked();
            k1[3] += h.keyUnfunded();
            k1[4] += h.rotateThenActs();
            k1[5] += h.oldPushed();
            k1[6] += h.oldChecks();
            k1[7] += h.rootTerms();
            k1[8] += h.sigRefused();
            k1[9] += h.sigOpened();
            for (uint256 q = 0; q < 6; q++) ek[q] += h.endKinds(q);
            k2[0] += h.formerActs();
            k2[1] += h.formerUsed();
            k2[2] += h.formerHeld();
            k2[3] += h.formerRecords();
            k2[4] += h.formerJudge();
            k2[5] += h.pendingActs();
            k2[6] += h.pendingUsed();
            k2[7] += h.movedBeforeInit();
            k2[8] += h.heldOpened();
            k2[9] += h.heldTries();
            for (uint256 q = 0; q < 9; q++) {
                fh[q] += h.formerHit(keccak256(bytes(FN2[q])));
                fl[q] += h.formerLanded(keccak256(bytes(FN2[q])));
            }
            vm.revertToStateAndDelete(snap);
        }
        console2.log("calls", calls, "contracts", contracts);
        console2.log("partyJudged", judged, "tStopWrapped", wrapped);
        console2.log("partyJudged by a router", judgedRouter);
        console2.log("second contracts refused OfferTaken", taken2, "advance moved a held fee", silent);
        console2.log("judges left (checked)", r3[0], "seats lapsed past their window", r3[1]);
        console2.log("closed past a window by settle or release", r3[2]);
        console2.log("releases by both ending the sender's claims", r3[3], "refused for the other side's", r3[4]);
        console2.log("router contracts at the seat budget", r3[5]);
        console2.log("contracts on another's token and funds", r4[0], "under a quote by reference", r4[1]);
        console2.log("inits refused RateStale", r4[2], "acts under a failing balanceOf", r4[3]);
        console2.log("hook calls from inside transfers", r4[4], "landed (on other contracts, or commit)", r4[5]);
        console2.log("steps reverted", reverted);
        console2.log("party rotations", k1[0], "to a pool place", k1[1]);
        console2.log("  to a blocked address", k1[2], "to an unfunded one", k1[3]);
        console2.log("  rotation and act in one step", k1[4]);
        console2.log("sent to an address no end is at, out of its owed", k1[5], "checks of such addresses", k1[6]);
        console2.log("terms with a key out of office", k1[7], "contracts so opened", k1[9]);
        console2.log("init slots refused for a key out of office", k1[8]);
        console2.log("ends: own key", ek[0], "place", ek[1]);
        console2.log("  pool place", ek[2], "other side's key", ek[3]);
        console2.log("  own former key", ek[4], "payout as own key beside a place fund", ek[5]);
        console2.log("K2 acts with a handed-on key", k2[0], "the key put to use", k2[1]);
        console2.log("  landed on a record made in office", k2[2]);
        console2.log("  records tried by keys out of office", k2[3], "judge entries by handed-on judge keys", k2[4]);
        console2.log("  acts with a declared key not yet acceded", k2[5], "the key put to use", k2[6]);
        console2.log("  moves between the consent and the init", k2[7], "contracts so opened", k2[8]);
        console2.log("  releases and notices sent on a record made in office, after the move", k2[9]);
        for (uint256 q = 0; q < 9; q++) console2.log("  stand-in", FN2[q], fh[q], fl[q]);
        for (uint256 i = 0; i < 9; i++) console2.log("max gas", GN[i], gmax[i]);
        for (uint256 i = 0; i < 30; i++) if (tally[i] != 0) console2.log(NAMES[i], tally[i]);
    }

    /// After a step that reverted: no act leaves a prank to the step after it.
    function unprankExt() external {
        new Unprank().stop();
    }

    function stepExt(FuzzHandler h, uint256 r) external {
        _step(h, r);
    }

    function _seed0() internal pure virtual returns (uint256) {
        return 1;
    }
}

contract FuzzWalk1 is FuzzWalk {
    function _seed0() internal pure override returns (uint256) {
        return 11;
    }
}

contract FuzzWalk2 is FuzzWalk {
    function _seed0() internal pure override returns (uint256) {
        return 22;
    }
}

contract FuzzWalk3 is FuzzWalk {
    function _seed0() internal pure override returns (uint256) {
        return 33;
    }
}

contract FuzzWalk4 is FuzzWalk {
    function _seed0() internal pure override returns (uint256) {
        return 44;
    }
}

/// One walk replayed to one act, with the state of every contract printed before the last act.
contract FuzzWalkReplay is FuzzWalk {
    function test_replayOne() public {
        uint256 seed0 = vm.envOr("WALK_SEED", uint256(1));
        uint256 run = vm.envOr("WALK_RUN", uint256(0));
        uint256 last = vm.envOr("WALK_ACT", uint256(0));
        uint256 seed = uint256(keccak256(abi.encode(seed0, run)));
        FuzzHandler h = new FuzzHandler(seed);
        for (uint256 d = 0; d <= last; d++) {
            uint256 r = uint256(keccak256(abi.encode(seed, d)));
            if (d == last) console2.log("last act kind", _kind(r));
            try this.stepExt(h, r) {} catch {
                try this.unprankExt() {} catch {}
            }
        }
        for (uint256 i = 0; i < h.violationCount(); i++) console2.log(h.violation(i));
        for (uint256 i = 0; i < h.count(); i++) {
            MiknahBench tm = MiknahBench(h.instAt(i));
            MiknahStore.Status memory st = tm.status();
            console2.log("instance", i, "phase", st.phase);
            if (st.phase < 2) continue;
            (,,,, uint32 nt) = tm.head();
            (,, uint256 d0) = tm.dueOf(0);
            (,, uint256 d1) = tm.dueOf(1);
            console2.log("  period", d1 - d0, "notice", nt);
            console2.log("  t0", st.t0, "lastPeriod", st.lastPeriod);
            console2.log("  tStop", st.tStop, "now", vm.getBlockTimestamp());
        }
    }

    function _kind(uint256 r) internal pure returns (uint256) {
        return _w(r);
    }
}

/// The wide walk (round 4): the same handler under weights that favour the term's registrations, one-time sums,
/// notices and payments, interleaved with claims, releases and judges coming and going, and three more acts: the
/// token's hook from inside its transfers, a failing balanceOf, and the funds' allowances to the logic.
contract FuzzWalkWide is FuzzWalk {
    function _wWide(uint256 r) internal pure returns (uint256) {
        uint16[32] memory cum = [
            uint16(90), 200, 240, 360, 410, 490, 505, 535, 565, 590, 615, 650, 680, 720, 725, 755, 785, 825, 840, 850,
            875, 885, 890, 893, 895, 898, 903, 915, 945, 970, 976, 990
        ];
        uint256 x = r % 1000;
        for (uint256 i = 0; i < 32; i++) if (x < cum[i]) return i;
        return 0;
    }

    function _step(FuzzHandler h, uint256 r) internal override {
        uint256 a = _wWide(r);
        if (a < 29) return _do(h, a, r);
        uint256 w = r >> 16;
        uint8 b1 = uint8(r >> 40);
        uint8 b2 = uint8(r >> 48);
        uint256 big = uint256(keccak256(abi.encode(r)));
        if (a == 29) h.hook(w, b1, b2);
        else if (a == 30) h.balMode(w, b1 % 10 == 0 ? b1 : 0);
        else h.allowance(w, big, b1 % 2 == 0);
    }

    function _seed0() internal pure virtual override returns (uint256) {
        return 101;
    }
}

/// One wide walk replayed to the act named, with the violations it records.
contract FuzzWalkWideReplay is FuzzWalkWide {
    function test_replayWide() public {
        uint256 seed0 = vm.envOr("WALK_SEED", uint256(101));
        uint256 run = vm.envOr("WALK_RUN", uint256(0));
        uint256 last = vm.envOr("WALK_ACT", uint256(0));
        uint256 seed = uint256(keccak256(abi.encode(seed0, run)));
        FuzzHandler h = new FuzzHandler(seed);
        for (uint256 d = 0; d <= last; d++) {
            uint256 r = uint256(keccak256(abi.encode(seed, d)));
            if (d + 3 >= last) console2.log("act", d, "kind", _wWide(r));
            try this.stepExt(h, r) {} catch {
                try this.unprankExt() {} catch {}
            }
            if (d + 3 >= last) {
                for (uint256 i = 0; i < h.violationCount(); i++) console2.log(h.violation(i));
            }
        }
        for (uint256 i = 0; i < h.count(); i++) {
            (address t, bytes4 sel, bool sh) = h.hookOf(i);
            console2.log("instance", i, h.instAt(i));
            console2.log("  hook target", t, "shared token", sh);
            console2.logBytes4(sel);
        }
    }
}

/// The re-keying walk (K1): the wide walk's acts under weights dense in rotations of either party's record (to a
/// fresh key, to a place already an end of some contract, to an address the token refuses to pay, to one with no
/// money), and in a rotation and an act on one contract in the same step.
contract FuzzWalkKeys is FuzzWalk {
    function _wKeys(uint256 r) internal pure returns (uint256) {
        uint16[33] memory cum = [
            uint16(70), 170, 200, 290, 330, 400, 415, 445, 475, 500, 520, 550, 575, 610, 615, 640, 665, 695, 715, 725,
            745, 755, 760, 763, 765, 768, 773, 853, 873, 893, 896, 906, 1000
        ];
        uint256 x = r % 1000;
        for (uint256 i = 0; i < 33; i++) if (x < cum[i]) return i;
        return 0;
    }

    function _step(FuzzHandler h, uint256 r) internal virtual override {
        uint256 a = _wKeys(r);
        uint256 w = r >> 16;
        uint8 b1 = uint8(r >> 40);
        uint8 b2 = uint8(r >> 48);
        uint8 b3 = uint8(r >> 56);
        uint256 big = uint256(keccak256(abi.encode(r)));
        if (a < 29) return _do(h, a, r);
        if (a == 29) h.hook(w, b1, b2);
        else if (a == 30) h.balMode(w, b1 % 20 == 0 ? b1 : 0);
        else if (a == 31) h.allowance(w, big, b1 % 2 == 0);
        else h.rotateThen(w, b1, big, b2, b3, uint8(big >> 8));
    }

    function _seed0() internal pure virtual override returns (uint256) {
        return 5005;
    }
}

/// The K2 walk: the re-keying walk's acts with, at one act in six, a key out of office in a side's place (a key
/// that handed the record on, or one declared and not yet acceded) at every party's entry, at the logic's
/// registry and at the judge's entries.
contract FuzzWalkFormer is FuzzWalkKeys {
    function _step(FuzzHandler h, uint256 r) internal override {
        if ((r >> 200) % 6 != 0) return super._step(h, r);
        uint256 big = uint256(keccak256(abi.encode(r, "former")));
        h.formerTries(r >> 16, uint8(r >> 40), big, big >> 64, uint8(r >> 48), uint8(r >> 56));
    }

    function _seed0() internal pure override returns (uint256) {
        return 7007;
    }
}
