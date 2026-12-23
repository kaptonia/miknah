// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Script, console} from "forge-std/Script.sol";

/// The standard's identity (standard s14), computed from the compiled
/// creation code alone: the logic address the public deployer yields under
/// the salt keccak256("miknah/1"), the proxy runtime code that embeds it,
/// and that code's keccak256, which is what a judge declares; beside them
/// the initcode hash, the address and the code hash of the verifier, the
/// chain's panel book, the term module and the bench module, fifteen values.
/// The artifacts are read from `out/` (the same bytes `type(C).creationCode`
/// would embed) so that this script embeds no contract. Prints the lines
/// CODEHASH.md carries; `identity.sh` compares them.
contract Identity is Script {
    address internal constant DEPLOYER = 0x4e59b44847b379578588920cA78FbF26c0B4956C;

    function _one(string memory name, string memory artifact, string memory salt) internal view {
        bytes32 initHash = keccak256(vm.getCode(artifact));
        address at = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, keccak256(bytes(salt)), initHash)))));
        console.log("%sInitcodeHash %s", name, vm.toString(initHash));
        console.log("%s %s", name, vm.toString(at));
        console.log("%sCodeHash %s", name, vm.toString(keccak256(vm.getDeployedCode(artifact))));
    }

    function run() external view {
        bytes32 initHash = keccak256(vm.getCode("Miknah.sol:Miknah"));
        address logic = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, keccak256("miknah/1"), initHash)))));
        bytes memory runtime = abi.encodePacked(hex"363d3d373d3d3d363d73", logic, hex"5af43d82803e903d91602b57fd5bf3");
        console.log("logicInitcodeHash %s", vm.toString(initHash));
        console.log("logic %s", vm.toString(logic));
        console.log("proxyCodeHash %s", vm.toString(keccak256(runtime)));
        _one("verifier", "MiknahVerifier.sol:MiknahVerifier", "miknah/1/verify");
        _one("panel", "MiknahPanelBook.sol:MiknahPanelBook", "miknah/1/panel");
        _one("term", "MiknahTerm.sol:MiknahTerm", "miknah/1/term");
        _one("bench", "MiknahBench.sol:MiknahBench", "miknah/1/bench");
    }
}
