// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahPanelBook} from "../src/MiknahPanelBook.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// The judge's ledger (galeed.venue/1 s3, standard s9), the panel book's six rejections and its record (s4), and what
/// the logic's two registries say (s1): every refusal by its name, every record and log field by field.
contract SECa6Face is SECa6Kit {
    address internal constant PURSE = address(0x9075E);
    address internal constant OTHER = address(0x07E4);
    uint256 internal earned;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    /// The first period paid and run out: the standing judge has earned its fee.
    function _earned() internal {
        _begin(false, true);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        vm.warp(vm.getBlockTimestamp() + P_);
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "settled");
        (address p, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(p, address(0));
        assertEq(c, 10 ether, "a tenth of the dues");
        earned = c;
    }

    function _withdraw(address judge, address payout) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.withdraw, (address(tok), judge, payout));
    }

    function test_a6_face_whatTheLedgerRefuses() public {
        _earned();
        _refused(JUDGE_A, _withdraw(JUDGE_A, address(0)), MiknahStore.NoPayout.selector, "no payout, none named");
        _refused(JUDGE_A, abi.encodeCall(Miknah.setPayout, (JUDGE_A, address(0))), MiknahStore.ZeroPayout.selector, "zero");
        _refused(STRANGER, abi.encodeCall(Miknah.setPayout, (JUDGE_A, PURSE)), MiknahStore.NotCurrent.selector, "a stranger");
        _refused(SERVING, _withdraw(JUDGE_A, SERVING), MiknahStore.NotCurrent.selector, "a party");
        // `sweep` registers nothing: with no payout the fee stays where it is
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (JUDGE_A, address(tok))), "sweep");
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(c, earned);
        // the first withdrawal names it, and nothing renames it
        _must(JUDGE_A, _withdraw(JUDGE_A, PURSE), "withdraw");
        assertEq(tok.balanceOf(PURSE), earned);
        _refused(JUDGE_A, _withdraw(JUDGE_A, OTHER), MiknahStore.PayoutSet.selector, "another");
        _refused(JUDGE_A, abi.encodeCall(Miknah.setPayout, (JUDGE_A, PURSE)), MiknahStore.PayoutSet.selector, "twice");
        _must(JUDGE_A, _withdraw(JUDGE_A, address(0)), "nothing claimable, nothing refused");
        _must(JUDGE_A, _withdraw(JUDGE_A, PURSE), "the same address again");
        assertEq(tok.balanceOf(PURSE), earned);
        _solvent("solvent");
        // on the logic there is no ledger
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.setPayout(JUDGE_A, PURSE);
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.withdraw(address(tok), JUDGE_A, PURSE);
    }

    /// The ledger is the address seated: after the judge hands its record on the new key alone names the payout and
    /// draws the fee, and a stranger's `sweep` pays it nowhere but there.
    function test_a6_face_theLedgerFollowsTheSeatAndNotTheKey() public {
        _earned();
        address next = address(0x4E77);
        vm.prank(JUDGE_A);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(JUDGE_A);
        _refused(JUDGE_A, _withdraw(JUDGE_A, PURSE), MiknahStore.NotCurrent.selector, "the former key");
        _refused(next, _withdraw(next, address(0)), MiknahStore.NoPayout.selector, "the new key has no ledger of its own");
        _must(next, abi.encodeCall(Miknah.setPayout, (JUDGE_A, PURSE)), "the new key names it");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (JUDGE_A, address(tok))), "a stranger pushes it");
        assertEq(tok.balanceOf(PURSE), earned);
        assertEq(tok.balanceOf(next) + tok.balanceOf(JUDGE_A), 0);
        _solvent("solvent");
    }

    // ------------------------------------------------------------------ the panel book

    function _engage(address who, uint256 m, uint256 w, uint256 zeroAt, uint256 otherAt, uint64 expires, address router, bytes4 want)
        internal
    {
        address[] memory ms = new address[](m);
        bytes32[] memory ws = new bytes32[](w);
        for (uint256 i = 0; i < m; i++) {
            ms[i] = address(uint160(0xE0 + i));
        }
        for (uint256 i = 0; i < w; i++) {
            ws[i] = i == zeroAt ? bytes32(0) : i == otherAt ? keccak256("another word") : WORD;
        }
        if (want != 0) vm.expectRevert(want);
        vm.prank(who, who);
        pbook.engage(keccak256("t"), ms, ws, keccak256("roster"), expires, router);
    }

    function test_a6_face_theSixRejectionsAndTheRecord() public {
        uint64 now_ = uint64(vm.getBlockTimestamp());
        uint256 no = type(uint256).max;
        _engage(GUILD, 2, 1, no, no, now_ + 1, address(0), MiknahPanelBook.LengthMismatch.selector);
        _engage(GUILD, 1, 2, no, no, now_ + 1, address(0), MiknahPanelBook.LengthMismatch.selector);
        _engage(GUILD, 0, 0, no, no, now_ + 1, address(0), MiknahPanelBook.EmptyMembers.selector);
        _engage(GUILD, 3, 3, 0, no, now_ + 1, address(0), MiknahPanelBook.ZeroWord.selector);
        _engage(GUILD, 3, 3, 2, no, now_ + 1, address(0), MiknahPanelBook.ZeroWord.selector);
        _engage(GUILD, 3, 3, no, 2, now_ + 1, address(0), MiknahPanelBook.WordsDiffer.selector);
        _engage(GUILD, 3, 3, no, no, now_, address(0), MiknahPanelBook.ExpiresNotInFuture.selector);
        _engage(GUILD, 3, 3, no, no, now_ + 1, address(0xDEAD0), MiknahPanelBook.RouterNoCode.selector);
        assertEq(pbook.count(GUILD, keccak256("t")), 0);
        vm.recordLogs();
        _engage(GUILD, 3, 3, no, no, now_ + 1, address(tok), 0);
        Vm.Log[] memory l = vm.getRecordedLogs();
        assertEq(l.length, 1);
        assertEq(l[0].topics[0], MiknahPanelBook.Engaged.selector);
        assertEq(l[0].topics[1], bytes32(uint256(uint160(GUILD))), "the root");
        assertEq(l[0].topics[2], keccak256("t"));
        _record(l[0].data, now_ + 1);
        vm.expectRevert(MiknahPanelBook.NoSuchIndex.selector);
        pbook.panelAt(GUILD, keccak256("t"), 1);
    }

    function _record(bytes memory data, uint64 expires) internal view {
        (uint256 index, address sender, address[] memory ms, bytes32[] memory ws, bytes32 roster, uint64 e, address r, bytes32 rh) =
            abi.decode(data, (uint256, address, address[], bytes32[], bytes32, uint64, address, bytes32));
        assertEq(index, 0);
        assertEq(sender, GUILD);
        assertEq(roster, keccak256("roster"));
        assertEq(e, expires);
        assertEq(r, address(tok));
        assertEq(rh, address(tok).codehash, "the router's code at the call");
        this.sameX(keccak256(abi.encode(ms, ws)), roster, e, r, rh);
    }

    function sameX(bytes32 h, bytes32 roster, uint64 e, address r, bytes32 rh) external view {
        (bytes32 h1, bytes32 ro1, uint64 e1, uint64 at, address r1, bytes32 rh1) = pbook.panelAt(GUILD, keccak256("t"), 0);
        assertEq(h1, h);
        assertEq(ro1, roster);
        assertEq(e1, e);
        assertEq(at, vm.getBlockNumber());
        assertEq(r1, r);
        assertEq(rh1, rh);
    }

    // ------------------------------------------------------------------ the logic's registries

    function test_a6_face_whatTheRegistriesSay() public {
        bytes32 d = keccak256("a digest");
        vm.recordLogs();
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        vm.prank(OTHER);
        logic.acceptFunding(PAYING);
        Vm.Log[] memory l = vm.getRecordedLogs();
        assertEq(l.length, 2);
        assertEq(l[0].emitter, address(logic));
        assertEq(l[0].topics[0], MiknahStore.Consented.selector);
        assertEq(l[0].topics[1], bytes32(uint256(uint160(SERVING))));
        assertEq(l[0].topics[2], d);
        assertEq(l[1].topics[0], MiknahStore.FundBound.selector);
        assertEq(l[1].topics[1], bytes32(uint256(uint160(PAYING))));
        assertEq(l[1].topics[2], bytes32(uint256(uint160(OTHER))));
        assertTrue(logic.consented(SERVING, d) && logic.funds(PAYING, OTHER));
        assertFalse(logic.consented(PAYING, d) || logic.funds(SERVING, OTHER) || logic.funds(OTHER, PAYING));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(SERVING, d);
        // an instance keeps neither
        _begin(false, true);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.consent(SERVING, d);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.acceptFunding(PAYING);
        assertFalse(inst.consented(SERVING, d) || inst.funds(PAYING, OTHER) || inst.opened(address(inst)) || logic.opened(OTHER));
        assertTrue(logic.opened(address(inst)));
    }
}
