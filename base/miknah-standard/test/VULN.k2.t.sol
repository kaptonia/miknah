// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

// =====================================================================================================
// VULN seat, key-move revision, round K2: what a key can still do once it has left office, what a third
// party can do around a move, and the window between `declare` and `accede`.
// =====================================================================================================

contract VULNK2 is MiknahBase {
    uint256 internal constant NEW_PK = 0xA11CE2;
    address internal NEWK;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000077);

    function setUp() public {
        setUpBase();
        NEWK = vm.addr(NEW_PK);
        fundBoth();
    }

    function _b(Miknah inst) internal pure returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _live() internal returns (Miknah inst, bytes32 id) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    // ------------------------------------------------------------------ the window between declare and accede

    /// The serving side's release has been due for days. The side `declare`s its move; before the new key
    /// `accede`s, a stranger sends the due `release`: the bond goes to the former key, still the current one.
    /// The sum fell due long before the `declare`: what decides is the second it is credited, by anyone's call.
    function test_K2_window_aThirdPartyCreditsAnOldDueSumToTheFormerKey() public {
        (Miknah inst,) = _live();
        vm.prank(SERVING);
        term(inst).terminate(0, "");
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 30 days + 1 days); // due a day ago
        uint256 snap = vm.snapshotState();

        // the move made whole first: the bond goes to the new key
        _move(SERVING, NEWK);
        vm.prank(STRANGER);
        term(inst).release("", "");
        uint256 toNewWhenWhole = tok.balanceOf(NEWK);

        vm.revertToState(snap);
        uint256 oldBefore = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        sbook.declare(NEWK);
        vm.prank(STRANGER);
        term(inst).release("", "");
        vm.prank(NEWK);
        sbook.accede(SERVING);
        assertEq(toNewWhenWhole, 50 ether, "after the accede the bond goes to the new key");
        assertEq(tok.balanceOf(SERVING) - oldBefore, 50 ether, "inside the window it went to the former key");
        assertEq(tok.balanceOf(NEWK), 0);
    }

    // ------------------------------------------------------------------ what the former key gave out, delivered late

    /// An amendment's envelope both sides signed while the serving side's former key was in office, delivered after
    /// the move: refused (`BadServingSig`); signed again by the new key, it registers.
    function test_K2_envelopeSignedBeforeTheMove_registerRefusesIt() public {
        (Miknah inst,) = _live();
        Amendment memory a;
        a.prev = keccak256("terms document");
        a.seq = 1;
        a.items = new Item[](0);
        (a.depositPeriods, a.depositExtra, a.bond, a.notice) = (3, 0, 50 ether, 1);
        a.amendmentHash = keccak256("amendment 1");
        bytes32 d = actionDigest(address(inst), verifier.hashAmendment(a));
        bytes memory sOld = sign(SERVING_PK, d);
        bytes memory p = sign(PAYING_PK, d);
        _move(SERVING, NEWK);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).register(a, sOld, p);
        term(inst).register(a, sign(NEW_PK, d), p);
        (, uint32 seq,,,) = _b(inst).head();
        assertEq(seq, 1);
    }

    // ------------------------------------------------------------------ the new key's signatures go nowhere else

    /// A `FileClaim` the new key signs for one contract is no consent in another contract of the same two sides,
    /// and a `Settle` it signs for one claim settles no other claim.
    function test_K2_newKeysSignature_onlyWhereItWasSigned() public {
        (Miknah a,) = _live();
        (Miknah b,) = _live();
        _move(SERVING, NEWK);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        sg[0] = sign(NEW_PK, actionDigest(address(a), fileHash(0, 1)));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(b).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(a).fileClaim(ty, rg, sg);
        // a second claim in contract a, by the paying side
        (ty[0], rg[0], sg[0]) = (1, 1, "");
        vm.prank(PAYING);
        term(a).fileClaim(ty, rg, sg);
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes memory s0 = sign(NEW_PK, actionDigest(address(a), settleHash(0, 0, expiry)));
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(a).settle(1, 0, expiry, s0, "");
        vm.prank(PAYING);
        term(a).settle(0, 0, expiry, s0, "");
        assertEq(_b(a).claimOf(0).outcome, 4);
    }
}
