// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// The judge's three calls are direct (s9): from an address with no code, which is the transaction's origin too. An origin
/// with code is what an EIP-7702 delegation leaves at a key; whatever the code, the call is refused, and the key without it
/// is heard again.
contract FuzzA3Direct is MiknahBase {
    Miknah internal m;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (m, id) = open(t, quote);
    }

    /// One of the judge's calls, refused with code at its address and with another origin, and taken without either.
    function _once(bytes memory data, bytes memory code, address origin) internal {
        vm.etch(JUDGE_A, code);
        vm.prank(JUDGE_A, JUDGE_A);
        (bool ok, bytes memory why) = address(m).call(data);
        assertTrue(!ok && bytes4(why) == MiknahStore.NotDirect.selector, "an origin with code");
        vm.etch(JUDGE_A, "");
        vm.prank(JUDGE_A, origin);
        (ok, why) = address(m).call(data);
        assertTrue(!ok && bytes4(why) == MiknahStore.NotDirect.selector, "another origin");
        vm.prank(origin, origin);
        (ok, why) = address(m).call(data);
        assertTrue(!ok && bytes4(why) == MiknahStore.NotDirect.selector, "another sender");
        vm.prank(JUDGE_A, JUDGE_A);
        (ok,) = address(m).call(data);
        assertTrue(ok, "the key itself");
    }

    function testFuzz_a3_aJudgesCallIsDirect(bytes memory code, address target, address origin, bool resigns) public {
        // no account's code begins 0xef but a delegation's marker, which is half of the draws
        vm.assume(code.length != 0 && code[0] != 0xef && origin != JUDGE_A);
        if (uint160(target) % 2 == 0) code = abi.encodePacked(hex"ef0100", target);
        _once(abi.encodeCall(Miknah.accept, (id, 0)), code, origin);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = (new uint8[](1), new uint8[](1), new bytes[](1));
        rg[0] = 1;
        vm.prank(SERVING);
        term(m).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(m).contest(0, "");
        vm.prank(SERVING);
        term(m).followUp(0, "");
        if (resigns) _once(abi.encodeCall(Miknah.resign, (id, 1, sha256(RESIGNATION), RESIGNATION)), code, origin);
        else _once(abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), code, origin);
    }
}
