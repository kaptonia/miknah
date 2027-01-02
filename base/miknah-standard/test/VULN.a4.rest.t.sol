// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V4Base} from "./VULN.a4.t.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A4, the code this round did not touch, on this round's bytes: who is an instance (class 5),
// whose word is whose (class 8), and the same money once (class 2).
// =====================================================================================================

contract VULNa4Rest is V4Base {
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal kept;
    bytes internal quote_;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _open() internal {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = 1;
        (inst, id) = open(t, quote);
        sFrom.push(0);
        sDues.push(100 ether);
    }

    // ---- 5. every word of an instance's storage, on another account

    function _refused(Miknah f, address who, bytes memory data, bytes4 want, string memory why) internal {
        uint256 snap = vm.snapshotState();
        (bool ok, bytes memory r) = _send(who, address(f), data);
        vm.revertToStateAndDelete(snap);
        assertFalse(ok, why);
        assertEq(bytes4(r), want, why);
    }

    /// An account of the proxy's code over a copy of a true instance's whole storage, the sums among it: it answers
    /// every reading of the contract's as the instance does, moves nobody's money and seats no judge.
    function test_c5_safe_aCopyOfEveryWordIsNoInstance() public {
        _open();
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD));
        Amendment memory a = _link(TERMS, 1, 100 ether, 60 ether);
        _must(STRANGER, inst, _registerData(inst, a), "a link");
        _must(SERVING, inst, _fileData(0, 1), "a claim");
        Miknah f = Miknah(address(0xF0));
        vm.etch(address(f), address(inst).code);
        vm.copyStorage(address(inst), address(f));
        assertEq(address(f).codehash, logic.PROXY_CODEHASH());
        assertEq(keccak256(abi.encode(_bench(f).status(), _bench(f).escrow())), keccak256(abi.encode(_bench(inst).status(), _bench(inst).escrow())));
        for (uint64 n = 0; n < 6; n++) {
            (uint256 d,,) = _bench(f).dueOf(n);
            (uint256 e,,) = _bench(inst).dueOf(n);
            assertEq(d, e);
        }
        assertFalse(logic.opened(address(f)));
        // the money
        _refused(f, PAYING, abi.encodeCall(MiknahTerm.pay, (0)), MiknahStore.NotInstance.selector, "pay");
        _refused(f, PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")), MiknahStore.NotInstance.selector, "respondPay");
        _must(PAYING, inst, abi.encodeCall(MiknahTerm.pay, (0)), "the instance's own is served");
        // the judge's face
        _refused(f, STRANGER, abi.encodeCall(IGaleedVenue.seatOf, (id, 1)), MiknahStore.UnknownSeat.selector, "seatOf");
        _refused(f, STRANGER, abi.encodeCall(IGaleedVenue.outcomeOf, (id, 1, 1, "")), MiknahStore.UnknownSeat.selector, "outcomeOf");
        _refused(f, STRANGER, abi.encodeCall(IGaleedVenue.advanceOf, (id, 1)), MiknahStore.UnknownSeat.selector, "advanceOf");
        _refused(f, JUDGE_A, abi.encodeCall(IGaleedVenue.accept, (id, 0)), MiknahStore.UnknownSeat.selector, "accept");
        _refused(f, JUDGE_A, abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), MiknahStore.UnknownSeat.selector, "resign");
        _refused(f, JUDGE_A, abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 0, ENTRY, "")), MiknahStore.UnknownSeat.selector, "rule");
        vm.warp(vm.getBlockTimestamp() + 8 days);
        bytes32 h = keccak256(abi.encode(_bench(f).status(), _bench(f).claimOf(0)));
        f.advance(id, 1);
        assertEq(keccak256(abi.encode(_bench(f).status(), _bench(f).claimOf(0))), h, "advance");
        inst.advance(id, 1);
        assertEq(_bench(inst).claimOf(0).step, 4, "the instance's clock runs");
    }

    // ---- 8. words given under the logics that came before

    /// The gated logic of 2026-12-02, the step before round A1 and the bytes of rounds A2 and A3: an offer, a receipt
    /// and a link signed for a contract under any of them is a word of nobody's here.
    function test_c8_safe_wordsUnderTheFormerLogics() public {
        address[3] memory former = [
            0x70Db9b682e79b1A68C88599E02fc8bf68E9E0387,
            0x41C6E5177515628CBAe7DA9Cc86a6952b5E07264,
            0x0Db9605E7680a730C392137fC9e2Bebb85e86296
        ];
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = 1;
        inst = deployProxy(t);
        bytes32 oh;
        (id, oh) = contractIdOf(t);
        for (uint256 k = 0; k < 3; k++) {
            assertTrue(former[k] != address(logic));
            address there = _instanceUnder(former[k], id);
            assertTrue(there != address(inst));
            bytes memory s = sign(SERVING_PK, verifier.digest(former[k], oh));
            bytes memory p = sign(PAYING_PK, verifier.digest(there, id));
            _no(abi.encodeCall(Miknah.init, (t, quote, s, payingSig(t), new address[](0), new bytes32[](0))), MiknahVerifier.BadServingSig.selector);
            _no(abi.encodeCall(Miknah.init, (t, quote, servingSig(t), p, new address[](0), new bytes32[](0))), MiknahVerifier.BadPayingSig.selector);
        }
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        Amendment memory a = _link(TERMS, 1, 100 ether, 60 ether);
        for (uint256 k = 0; k < 3; k++) {
            bytes32 d = verifier.digest(_instanceUnder(former[k], id), verifier.hashAmendment(a));
            (bytes memory s, bytes memory p) = (sign(SERVING_PK, d), sign(PAYING_PK, d));
            d = verifier.digest(address(inst), verifier.hashAmendment(a));
            _no(abi.encodeCall(MiknahTerm.register, (a, s, sign(PAYING_PK, d))), MiknahVerifier.BadServingSig.selector);
            _no(abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), p)), MiknahVerifier.BadPayingSig.selector);
        }
        _must(STRANGER, inst, _registerData(inst, a), "the same link, signed for this contract");
    }

    function _instanceUnder(address lg, bytes32 salt) internal pure returns (address) {
        bytes memory code = abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", lg, hex"5af43d82803e903d91602b57fd5bf3");
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(code))))));
    }

    function _no(bytes memory data, bytes4 want) internal {
        (bool ok, bytes memory r) = _send(STRANGER, address(inst), data);
        assertFalse(ok);
        assertEq(bytes4(r), want);
    }

    // ---- 2. the same money once

    /// Dues an executed claim collected are dues no more, for the paying side, for a stranger's credit and for the
    /// release, across a change of the dues inside the periods claimed.
    function test_c2_safe_theSameMoneyOnce() public {
        _open();
        uint256 t0 = vm.getBlockTimestamp();
        vm.warp(t0 + PERIOD);
        Amendment memory a = _link(TERMS, 1, 100 ether, 30 ether);
        a.depositPeriods = 20;
        _must(STRANGER, inst, _registerData(inst, a), "a link");
        vm.warp(t0 + 4 * uint256(PERIOD));
        _must(SERVING, inst, _fileData(0, 1), "file");
        assertEq(_bench(inst).claimOf(0).demand, 290 ether, "100, 100, 30, 30, 30");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _must(STRANGER, inst, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence executes");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 290 ether);
        assertEq(_bench(inst).status().settled, 5);
        _refused(inst, PAYING, abi.encodeCall(MiknahTerm.pay, (0)), MiknahStore.BadPeriod.selector, "paid already");
        _refused(inst, PAYING, abi.encodeCall(MiknahTerm.pay, (5)), MiknahStore.BadPeriod.selector, "past the last");
        tok.mint(address(inst), 1000 ether);
        _refused(inst, STRANGER, abi.encodeCall(MiknahTerm.credit, (0)), MiknahStore.BadPeriod.selector, "nor credited");
        uint256 was = tok.balanceOf(PAYING);
        MiknahStore.Escrow memory e = _bench(inst).escrow();
        assertEq(e.deposit, 310 ether, "600 less what was taken");
        vm.warp(vm.getBlockTimestamp() + 30 days);
        _must(STRANGER, inst, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        assertEq(tok.balanceOf(PAYING) - was, e.deposit + e.reserve + e.rowPaying, "the rest goes home");
    }
}
