// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// VULN seat, round A6: the guild, its members and its panels; one contract at hand; each act as one call.
abstract contract V6Kit is MiknahBase {
    uint256 internal constant MAX = type(uint256).max;
    address internal constant STRANGER = address(0x6000000000000000000000000000000000000006);
    uint256 internal constant GUILD_PK = 0x6111D;
    uint256 internal constant MEMBER_PK = 0x6E3B0000;

    Miknah internal inst;
    bytes32 internal id;
    address[] internal mem;
    bytes32[] internal words;

    function _guild() internal pure returns (address) {
        return vm.addr(GUILD_PK);
    }

    function _member(uint256 i) internal pure returns (address) {
        return vm.addr(MEMBER_PK + i);
    }

    function _bn() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return _bn().status();
    }

    function _send(address who, bytes memory data) internal returns (bool ok, bytes memory r) {
        vm.prank(who, who);
        (ok, r) = address(inst).call(data);
    }

    function _must(address who, bytes memory data, string memory why) internal {
        (bool ok, bytes memory r) = _send(who, data);
        if (!ok) emit log_named_bytes(why, r);
        assertTrue(ok, why);
    }

    function _not(address who, bytes memory data, bytes4 want, string memory why) internal {
        uint256 snap = vm.snapshotState();
        (bool ok, bytes memory r) = _send(who, data);
        vm.revertToStateAndDelete(snap);
        assertFalse(ok, why);
        assertEq(bytes4(r), want, why);
    }

    function _next(uint256 blocks_, uint256 secs) internal {
        vm.roll(vm.getBlockNumber() + blocks_);
        vm.warp(vm.getBlockTimestamp() + secs);
    }

    // ---- the guild's panel

    function _fill(uint256 n) internal {
        delete mem;
        delete words;
        for (uint256 i = 0; i < n; i++) {
            mem.push(_member(i));
            words.push(WORD);
        }
    }

    function _engage(address router) internal {
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(_guild());
        pbook.engage(key, mem, words, bytes32(uint256(1)), uint64(vm.getBlockTimestamp() + 3650 days), router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    /// Opens `t` under both sides' signatures with the panel at hand (none where a judge is named).
    function _begin(ContractTerms memory t, bytes memory quote, bool guild) internal {
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        if (guild) inst.init(t, quote, a, b, mem, words);
        else inst.init(t, quote, a, b, new address[](0), new bytes32[](0));
    }

    // ---- the acts

    function _redraw() internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.redraw, (mem, words));
    }

    function _accept(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.accept, (id, seat));
    }

    function _advance(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.advance, (id, seat));
    }

    function _rule(uint64 seat, uint64 r) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.rule, (id, seat, sha256(ENTRY), r, ENTRY, ""));
    }

    function _resign(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.resign, (id, seat, sha256(RESIGNATION), RESIGNATION));
    }

    function _file(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _word(uint256 pk, bytes32 structHash) internal view returns (bytes memory) {
        return sign(pk, verifier.digest(address(inst), structHash));
    }

    /// The whole of what the instance answers about itself, in one word.
    function _digestOf(Miknah x, bytes32 case_) internal view returns (bytes32 h) {
        MiknahBench b = MiknahBench(address(x));
        MiknahStore.Status memory s = b.status();
        h = keccak256(abi.encode(s, b.escrow()));
        (bytes32 hh, uint32 q, uint256 d, uint256 c, uint32 n) = b.head();
        (uint256 p0, uint256 p1, uint256 p2) = b.paidOut();
        h = keccak256(abi.encode(h, hh, q, d, c, n, p0, p1, p2));
        for (uint64 i = 0; i < s.seats; i++) {
            h = keccak256(abi.encode(h, x.seatOf(case_, i)));
        }
        for (uint64 i = 0; i < s.claims; i++) {
            h = keccak256(abi.encode(h, b.claimOf(i)));
        }
    }
}
