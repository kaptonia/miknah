// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Amendment, ContractTerms, Item} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// One paying key and one outside fund behind two contracts of two serving sides: what the second serving side can do
/// in its own contract, at every stage and by every entry, with its own word in every slot, to the fund both share
/// and to the first contract.
contract SECa6Pool is SECa6Kit {
    uint256 internal constant THIRD_PK = 0x7418D;
    address internal THIRD;
    address internal constant POOL = address(0x900100);
    Miknah internal first;
    bytes32 internal firstId;
    uint256 internal calls;
    uint256 internal landed;
    bytes32 internal prev;

    function setUp() public {
        setUpBase();
        fundBoth();
        THIRD = vm.addr(THIRD_PK);
        tok.mint(THIRD, 1_000_000 ether);
        vm.prank(THIRD);
        tok.approve(address(logic), type(uint256).max);
        tok.mint(POOL, 1_000_000 ether);
        vm.startPrank(POOL);
        tok.approve(address(logic), type(uint256).max);
        logic.acceptFunding(PAYING);
        vm.stopPrank();
    }

    function _openFor(uint256 servingPk) internal {
        bytes memory quote = encodeQuote(_q6(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        address s = vm.addr(servingPk);
        (t.offer.servingKey, t.offer.servingFund, t.offer.servingPayout, t.payingFund) = (s, s, s, POOL);
        inst = deployProxy(t);
        bytes32 oh;
        (id, oh) = contractIdOf(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        bytes memory ss = sign(servingPk, verifier.digest(address(logic), oh));
        inst.init(t, quote, ss, payingSig(t), new address[](0), new bytes32[](0));
        prev = t.offer.termsHash;
    }

    function _stateOf(Miknah i) internal view returns (bytes32) {
        MiknahBench b = MiknahBench(address(i));
        (bytes32 h, uint32 q,,,) = b.head();
        return keccak256(abi.encode(b.status(), b.escrow(), h, q, tok.balanceOf(address(i))));
    }

    /// Every message of the second contract, the third side's signature in every slot.
    function _w(bytes32 structHash) internal view returns (bytes memory) {
        return sign(THIRD_PK, actionDigest(address(inst), structHash));
    }

    function _entry(uint256 k, bool signed) internal view returns (bytes memory) {
        bytes memory e = "";
        if (k == 0) return abi.encodeCall(MiknahTerm.pay, (_st().settled));
        if (k == 1) return abi.encodeCall(MiknahTerm.credit, (_st().settled));
        if (k == 2 || k == 3) return _fileOf(uint8(k - 2), signed);
        if (k < 8) return _onClaim(k, signed);
        if (k == 8) {
            bytes memory w = signed ? _w(settleHash(0, 1 ether, type(uint256).max)) : e;
            return abi.encodeCall(MiknahTerm.settle, (0, 1 ether, type(uint256).max, w, w));
        }
        if (k == 9) {
            bytes memory w = signed ? _w(_releaseHash()) : e;
            return abi.encodeCall(MiknahTerm.release, (w, w));
        }
        if (k == 10) {
            bytes memory w = signed ? _w(keccak256(abi.encode(keccak256("Terminate()")))) : e;
            return abi.encodeCall(MiknahTerm.terminate, (1, w));
        }
        if (k == 11) return _linkOf(signed);
        if (k == 12) return abi.encodeCall(Miknah.sweep, (POOL, address(tok)));
        if (k == 13) return abi.encodeCall(MiknahTerm.advanceClaim, (0));
        return abi.encodeCall(Miknah.advance, (id, 1));
    }

    function _fileOf(uint8 ty, bool signed) internal view returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        bytes[] memory s = new bytes[](1);
        (a[0], b[0]) = (ty, 2);
        if (signed) s[0] = _w(fileHash(ty, 2));
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, s));
    }

    function _onClaim(uint256 k, bool signed) internal view returns (bytes memory) {
        uint64 c = k == 7 ? 1 : 0;
        if (k == 4 || k == 7) return abi.encodeCall(MiknahTerm.respondPay, (c, signed ? _w(claimHash("RespondPay", c)) : bytes("")));
        if (k == 5) return abi.encodeCall(MiknahTerm.contest, (c, signed ? _w(claimHash("Contest", c)) : bytes("")));
        return abi.encodeCall(MiknahTerm.followUp, (c, signed ? _w(claimHash("FollowUp", c)) : bytes("")));
    }

    function _linkOf(bool signed) internal view returns (bytes memory) {
        Amendment memory a;
        a.items = new Item[](1);
        a.items[0] = Item(1000 ether, 0, 0, 0);
        (a.prev, a.seq, a.notice, a.depositPeriods, a.bond) = (prev, 1, 1, 500, 200 ether);
        a.amendmentHash = keccak256("a6 pool");
        bytes memory w = signed ? sign(THIRD_PK, verifier.digest(address(inst), verifier.hashAmendment(a))) : bytes("");
        return abi.encodeCall(MiknahTerm.register, (a, w, w));
    }

    /// Each entry of the second contract by its serving side, from the state found: the pool loses nothing and the
    /// first contract does not move.
    function _sweepOfEntries() internal {
        bytes32 f = _stateOf(first);
        uint256 pool = tok.balanceOf(POOL);
        for (uint256 k = 0; k < 30; k++) {
            uint256 snap = vm.snapshotState();
            (bool ok,) = _as(THIRD, _entry(k / 2, k % 2 == 1));
            assertGe(tok.balanceOf(POOL), pool, "the pool");
            assertEq(tok.allowance(POOL, address(logic)), type(uint256).max);
            assertEq(_stateOf(first), f, "the first contract");
            (uint256 c, uint256 l) = (calls + 1, landed + (ok ? 1 : 0));
            vm.revertToStateAndDelete(snap);
            (calls, landed) = (c, l);
        }
    }

    function test_a6_pool_aSecondServingSideReachesNothingOfTheFund() public {
        _openFor(SERVING_PK);
        (first, firstId) = (inst, id);
        _openFor(THIRD_PK);
        _sweepOfEntries();
        vm.warp(vm.getBlockTimestamp() + P_ + 3 days);
        _sweepOfEntries();
        _must(THIRD, _fileOf(0, false), "file");
        _sweepOfEntries();
        uint256 snap = vm.snapshotState();
        vm.warp(vm.getBlockTimestamp() + ANSWER + 1);
        _sweepOfEntries();
        (uint256 c, uint256 l) = (calls, landed);
        vm.revertToStateAndDelete(snap);
        (calls, landed) = (c, l);
        // the paying key's own word: the one act of these that moves the fund, and by the fee's shortfall alone
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _sweepOfEntries();
        _must(THIRD, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        _sweepOfEntries();
        vm.warp(vm.getBlockTimestamp() + RULING + 1);
        _sweepOfEntries();
        _must(THIRD, abi.encodeCall(Miknah.advance, (id, 1)), "the judge's window ran out");
        assertTrue(_st().noJudge);
        _sweepOfEntries();
        assertEq(calls, 8 * 30);
        assertGt(landed, 20, "many of them its own to make");
    }

    /// One fund short of what two contracts ask at once: the first act takes it, the second is refused whole and
    /// stands as it was, to be made again once the fund is filled; neither contract reads the other's money.
    function test_a6_pool_theSecondActWaitsAndLosesNothing() public {
        _openFor(SERVING_PK);
        (first, firstId) = (inst, id);
        _openFor(THIRD_PK);
        vm.prank(POOL);
        tok.approve(address(logic), 110 ether); // one period's dues and the standby fee
        bytes32 f = _stateOf(first);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "the second contract's");
        assertEq(tok.allowance(POOL, address(logic)), 0);
        vm.prank(PAYING);
        (bool ok, bytes memory ret) = address(first).call(abi.encodeCall(MiknahTerm.pay, (0)));
        assertFalse(ok);
        assertEq(bytes4(ret), MiknahStore.TransferFailed.selector);
        assertEq(_stateOf(first), f);
        vm.prank(POOL);
        tok.approve(address(logic), 110 ether);
        vm.prank(PAYING);
        MiknahTerm(address(first)).pay(0);
        assertEq(MiknahBench(address(first)).status().settled, 1);
    }
}
