// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";

// =====================================================================================================
// VULN seat, audit round A4, class 10: the five contracts of this build are the ones CODEHASH.md lists, each inside
// the limits of one deployment.
// =====================================================================================================

contract VULNa4Identity is MiknahBase {
    function setUp() public {
        setUpBase();
    }

    function _listed(string memory table, string memory key, bytes32 v) internal pure {
        assertTrue(vm.contains(table, string.concat("| 1 | `", key, "` | `", vm.toString(v), "` |")), key);
    }

    function _one(string memory table, string memory key, string memory path, address at) internal view {
        bytes memory init = vm.getCode(path);
        _listed(table, string.concat(key, "InitcodeHash"), keccak256(init));
        assertLe(init.length, 49_152, "EIP-3860");
        assertLe(at.code.length, 24_576, "EIP-170");
        assertTrue(vm.contains(vm.toLowercase(table), string.concat("| 1 | `", key, "` | `", vm.toLowercase(vm.toString(at)), "` |")), "address");
        if (at != address(logic)) _listed(table, string.concat(key, "CodeHash"), at.codehash);
    }

    function test_c10_safe_theCodeInUseIsTheCodeListed() public view {
        string memory table = vm.readFile("CODEHASH.md");
        _one(table, "logic", "Miknah.sol:Miknah", address(logic));
        _one(table, "verifier", "MiknahVerifier.sol:MiknahVerifier", address(verifier));
        _one(table, "panel", "MiknahPanelBook.sol:MiknahPanelBook", address(pbook));
        _one(table, "term", "MiknahTerm.sol:MiknahTerm", address(termModule));
        _one(table, "bench", "MiknahBench.sol:MiknahBench", address(benchModule));
        _listed(table, "proxyCodeHash", logic.PROXY_CODEHASH());
        assertEq(logic.PROXY_CODEHASH(), 0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281);
    }
}
