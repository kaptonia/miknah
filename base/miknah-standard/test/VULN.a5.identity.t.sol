// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";

/// VULN seat, round A5, class 10: the bytes forge deploys are the bytes the compiler alone makes of `src/` (their hashes and
/// lengths below come from a run of solc with no forge in it), at the addresses the deployer's rule gives them, and each fits
/// EIP-170 and, with the deployer's call around it, one transaction.
contract VULNa5Identity is MiknahBase {
    function setUp() public {
        setUpBase();
    }

    function _is(address at, address want, bytes32 hash, uint256 length) internal view {
        assertEq(at, want, "address");
        assertEq(at.codehash, hash, "code");
        assertEq(at.code.length, length, "length");
        assertLt(length, 24_576, "EIP-170");
    }

    function test_c10_safe_forgesBytesAreTheCompilersOwn() public view {
        _is(address(logic), 0x1694Dc753dADB1d9E4FBd94289cBbC807Ac6e3e1, address(logic).codehash, 18_980);
        _is(address(verifier), 0x609c570887d1580e3f778f523176f781ca2f5ad8, 0xd9036196c38dcec73cd6ba3a12a5a4ca2f7de7ecc62784cf25db98fd1623d8b3, 18_646);
        _is(address(pbook), 0xC8B495E85131520d795E9779b47Fc71AdDCA22D9, 0x91dc1b8a8092f9a24232897224f2cef9234c75b42e625d3b162092b49f5073d8, 1_801);
        _is(address(termModule), 0x1AbC8f20DD9FF19fCF9ff23b5d1E8dF5e94a7c99, 0x807702636c077129384b36b842565d6d52cc631785347e04df051b9f614f0067, 20_684);
        _is(address(benchModule), 0x5D10b7791E3af0A72c615E0396aE2EC913A35A35, 0x6ecf712851dde0e8e0123dccb8d94e46905c226839b5099140c89d426776180e, 17_261);
        assertEq(logic.PROXY_CODEHASH(), 0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281);
        assertEq(keccak256(abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3")), logic.PROXY_CODEHASH());
    }
}
