// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {FuzzToken} from "./Fuzz.Support.sol";

/// s2a, which key signs: after a side has moved its key on the succession book, each of the seven action
/// messages is admitted under the signature of the key in office and refused under the signature of the key
/// that handed on, with no transaction sent to the contract for the move. What the venue reports of the record
/// (`parties`) reads the same before and after.
contract MiknahOffice is MiknahBase {
    uint256 internal constant SERVING2_PK = 0xA11CE2;
    uint256 internal constant PAYING2_PK = 0xB0B2;
    address internal SERVING2;
    address internal PAYING2;

    Miknah internal inst;
    bytes32 internal id;
    bytes internal quote;

    function setUp() public {
        setUpBase();
        SERVING2 = vm.addr(SERVING2_PK);
        PAYING2 = vm.addr(PAYING2_PK);
        fundBoth();
        quote = encodeQuote(defaultQuote(true));
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.offer.servingPayout = SERVING;
        (inst, id) = open(tt, quote);
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        tok.mint(to, 1_000_000 ether);
        vm.prank(to);
        tok.approve(address(logic), type(uint256).max);
    }

    function _d(bytes32 structHash) internal view returns (bytes32) {
        return actionDigest(address(inst), structHash);
    }

    function _one(uint8 t, uint8 r, bytes memory sig) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        (ty, rg, sg) = (new uint8[](1), new uint8[](1), new bytes[](1));
        (ty[0], rg[0], sg[0]) = (t, r, sig);
    }

    function test_parties_readTheSameBeforeAndAfterAMove() public {
        IGaleedVenue.Seat memory a = inst.seatOf(id, 0);
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        IGaleedVenue.Seat memory b = inst.seatOf(id, 0);
        assertEq(a.parties.length, 5);
        assertEq(keccak256(abi.encode(a.parties)), keccak256(abi.encode(b.parties)), "the record is reported as recorded");
        assertEq(b.parties[0], SERVING);
        assertEq(b.parties[1], PAYING);
    }

    /// FileClaim, Contest, FollowUp, Settle: each relayed by the other side's key in office.
    function test_actionMessages_file_contest_followUp_settle() public {
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        // FileClaim: the serving side's type, sent by the paying side
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, sign(SERVING_PK, _d(fileHash(0, 1))));
        vm.prank(PAYING2);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).fileClaim(ty, rg, sg);
        sg[0] = sign(SERVING2_PK, _d(fileHash(0, 1)));
        vm.prank(PAYING2);
        term(inst).fileClaim(ty, rg, sg);
        // Contest: the respondent's, sent by the claimant
        bytes32 c = _d(claimHash("Contest", 0));
        vm.prank(SERVING2);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).contest(0, sign(PAYING_PK, c));
        vm.prank(SERVING2);
        term(inst).contest(0, sign(PAYING2_PK, c));
        // FollowUp: the claimant's, sent by the respondent
        bytes32 f = _d(claimHash("FollowUp", 0));
        vm.prank(PAYING2);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).followUp(0, sign(SERVING_PK, f));
        vm.prank(PAYING2);
        term(inst).followUp(0, sign(SERVING2_PK, f));
        // Settle: both slots, each under its side's key in office
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = _d(settleHash(0, 120 ether, expiry));
        vm.prank(PAYING2);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).settle(0, 120 ether, expiry, sign(SERVING_PK, d), sign(PAYING2_PK, d));
        vm.prank(SERVING2);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).settle(0, 120 ether, expiry, sign(SERVING2_PK, d), sign(PAYING_PK, d));
        uint256 oldS = tok.balanceOf(SERVING);
        vm.prank(PAYING2);
        term(inst).settle(0, 120 ether, expiry, sign(SERVING2_PK, d), "");
        assertEq(MiknahBench(address(inst)).claimOf(0).outcome, 4);
        assertEq(tok.balanceOf(SERVING), oldS, "nothing to the key that handed on");
        assertEq(tok.balanceOf(SERVING2), 1_000_000 ether + 120 ether, "the settlement at the key in office");
    }

    /// RespondPay: the respondent's, sent by the claimant; the demand leaves the respondent's key in office.
    function test_actionMessages_respondPay() public {
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, "");
        vm.prank(SERVING2);
        term(inst).fileClaim(ty, rg, sg);
        uint256 oldP = tok.balanceOf(PAYING);
        bytes32 d = _d(claimHash("RespondPay", 0));
        vm.prank(SERVING2);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).respondPay(0, sign(PAYING_PK, d));
        vm.prank(SERVING2);
        term(inst).respondPay(0, sign(PAYING2_PK, d));
        assertEq(MiknahBench(address(inst)).claimOf(0).outcome, 1);
        assertEq(tok.balanceOf(PAYING), oldP, "nothing leaves the key that handed on");
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether - 300 ether);
        assertEq(tok.balanceOf(SERVING2), 1_000_000 ether + 300 ether);
    }

    /// Terminate and Release.
    function test_actionMessages_terminate_release() public {
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        bytes32 t = _d(keccak256(abi.encode(keccak256("Terminate()"))));
        vm.prank(PAYING2);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).terminate(0, sign(SERVING_PK, t));
        vm.prank(PAYING2);
        term(inst).terminate(0, sign(SERVING2_PK, t));
        bytes32 r = _d(keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(SERVING2);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).release("", sign(PAYING_PK, r));
        vm.prank(PAYING2);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).release(sign(SERVING_PK, r), "");
        uint256 oldS = tok.balanceOf(SERVING);
        uint256 oldP = tok.balanceOf(PAYING);
        vm.prank(SERVING2);
        term(inst).release("", sign(PAYING2_PK, r));
        assertEq(MiknahBench(address(inst)).status().phase, 3);
        assertEq(tok.balanceOf(SERVING), oldS);
        assertEq(tok.balanceOf(PAYING), oldP);
        assertEq(tok.balanceOf(address(inst)), 0);
    }

    /// The key that handed on can send nothing either: every entry that takes a party's call refuses it.
    function test_theKeyThatHandedOn_sendsNothing() public {
        _move(PAYING, PAYING2);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        term(inst).pay(0);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).terminate(1, "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        // and can record no consent for the party
        vm.prank(PAYING);
        vm.expectRevert();
        logic.consent(PAYING, bytes32(uint256(1)));
    }

    /// A token that is not the contract's goes to the paying side's key in office where its fund is its own key.
    function test_foreignToken_goesToThePayingSidesKeyInOffice() public {
        _move(PAYING, PAYING2);
        FuzzToken f = new FuzzToken();
        f.mint(address(inst), 7 ether);
        inst.sweep(address(0xD00D), address(f));
        assertEq(f.realBalance(PAYING2), 7 ether);
        assertEq(f.realBalance(PAYING), 0);
    }
}
