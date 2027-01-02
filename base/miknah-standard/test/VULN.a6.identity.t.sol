// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";

/// VULN seat, round A6, class 10: the fifteen values of CODEHASH.md, each worked out here from the bytes in use (the creation code,
/// the rule of the deployer's addresses, the code that stands there after a real deployment) and looked up in the file's own table.
contract VulnA6Identity is MiknahBase {
    string internal table;

    function setUp() public {
        setUpBase();
        table = vm.toLowercase(vm.readFile("CODEHASH.md"));
    }

    function _listed(string memory key, string memory value) internal view {
        assertTrue(vm.contains(table, vm.toLowercase(string.concat("| `", key, "` | `", value, "` |"))), key);
    }

    function _one(string memory key, string memory salt, string memory artifact, address at, bool runtime) internal view {
        bytes32 h = keccak256(vm.getCode(artifact));
        address want = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, keccak256(bytes(salt)), h)))));
        assertEq(at, want, "the deployer's rule");
        _listed(string.concat(key, "InitcodeHash"), vm.toString(h));
        _listed(key, vm.toString(want));
        if (runtime) _listed(string.concat(key, "CodeHash"), vm.toString(at.codehash));
        assertLt(at.code.length, 24_576, "EIP-170");
        assertLt(vm.getCode(artifact).length, 49_152, "EIP-3860");
    }

    function test_c10_safe_theFifteenValuesOfTheBytesInUse() public view {
        _one("logic", "miknah/1", "Miknah.sol:Miknah", address(logic), false);
        _one("verifier", "miknah/1/verify", "MiknahVerifier.sol:MiknahVerifier", address(verifier), true);
        _one("panel", "miknah/1/panel", "MiknahPanelBook.sol:MiknahPanelBook", address(pbook), true);
        _one("term", "miknah/1/term", "MiknahTerm.sol:MiknahTerm", address(termModule), true);
        _one("bench", "miknah/1/bench", "MiknahBench.sol:MiknahBench", address(benchModule), true);
        bytes32 p = keccak256(abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"));
        assertEq(p, logic.PROXY_CODEHASH(), "the proxy's code");
        _listed("proxyCodeHash", vm.toString(p));
    }
}
