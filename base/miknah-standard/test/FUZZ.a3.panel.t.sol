// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// The panel `init` freezes (s4): of a guild's records, in any number, order of expiry and spacing of blocks, the latest
/// made in an earlier block whose `expires` is not before the block's second, whatever stands after it or beside it; and
/// `NoPanel` where there is none. The last second of a record and the block it was made in are among the draws.
contract FuzzA3Panel is MiknahBase {
    address internal constant GUILD = address(0x6A3E);

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _panelOf(uint256 i) internal pure returns (address[] memory m, bytes32[] memory w) {
        (m, w) = (new address[](2), new bytes32[](2));
        (m[0], m[1]) = (address(uint160(0x7E0000 + 2 * i)), address(uint160(0x7E0001 + 2 * i)));
        (w[0], w[1]) = (WORD, WORD);
    }

    function testFuzz_a3_theLatestRecordStillStanding(uint256 seed) public {
        uint256 n = 1 + _r(seed, 1) % 5;
        uint64[] memory until = new uint64[](n);
        uint256[] memory made = new uint256[](n);
        bytes32 key = logic.PROXY_CODEHASH();
        for (uint256 i = 0; i < n; i++) {
            (address[] memory m, bytes32[] memory w) = _panelOf(i);
            until[i] = uint64(vm.getBlockTimestamp() + 1 + _r(seed, 10 + i) % 100);
            made[i] = vm.getBlockNumber();
            vm.prank(GUILD);
            pbook.engage(key, m, w, bytes32(0), until[i], address(0));
            vm.warp(vm.getBlockTimestamp() + _r(seed, 20 + i) % 20);
            vm.roll(vm.getBlockNumber() + _r(seed, 30 + i) % 3);
        }
        // to one record's last second, or one to either side of it, where that is ahead
        uint256 to = uint256(until[_r(seed, 2) % n]) + _r(seed, 3) % 3 - 1;
        if (to > vm.getBlockTimestamp()) vm.warp(to);
        uint256 want = n;
        for (uint256 i = 0; i < n; i++) if (made[i] < vm.getBlockNumber() && vm.getBlockTimestamp() <= until[i]) want = i;
        _opens(_r(seed, 4) % 4 == 0 ? _r(seed, 5) % n : want == n ? 0 : want, want, n);
    }

    /// Handed the panel of record `given`: frozen where that is the one the text names, and refused by its own word otherwise.
    function _opens(uint256 given, uint256 want, uint256 n) internal {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        Miknah inst = deployProxy(t);
        (bytes memory ss, bytes memory ps) = (servingSig(t), payingSig(t));
        (address[] memory m, bytes32[] memory w) = _panelOf(given);
        if (want == n) vm.expectRevert(MiknahVerifier.NoPanel.selector);
        else if (given != want) vm.expectRevert(MiknahVerifier.PanelMismatch.selector);
        inst.init(t, quote, ss, ps, m, w);
        if (given != want) return;
        (address root, uint256 index, bytes32 hash, uint256 size,) = MiknahBench(address(inst)).panel();
        assertEq(root, GUILD);
        assertEq(index, want, "the latest record still standing");
        assertEq(hash, keccak256(abi.encode(m, w)));
        assertEq(size, 2);
    }
}
