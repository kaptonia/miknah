// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// The same acts on the snapshot and on the fold, for their gas alone.
contract MiknahAdv2GasA1 is MiknahBase {
    function setUp() public {
        setUpBase();
    }

    function test_gas_acts() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah i = deployProxy(t);
        (bytes32 id,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        address[] memory m;
        bytes32[] memory w;
        uint256 g = gasleft();
        i.init(t, quote, ss, ps, m, w);
        emit log_named_uint("init", g - gasleft());
        judgeCall();
        g = gasleft();
        i.accept(id, 0);
        emit log_named_uint("accept", g - gasleft());
        vm.prank(PAYING);
        g = gasleft();
        term(i).pay(0);
        emit log_named_uint("pay", g - gasleft());
        g = gasleft();
        i.seatOf(id, 0);
        emit log_named_uint("seatOf", g - gasleft());
        g = gasleft();
        i.advance(id, 0);
        emit log_named_uint("advance, nothing due", g - gasleft());
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = 2;
        vm.prank(SERVING);
        term(i).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(i).contest(0, "");
        vm.prank(SERVING);
        term(i).followUp(0, "");
        bytes32 e = sha256(ENTRY);
        judgeCall();
        g = gasleft();
        i.rule(id, 1, e, 1, ENTRY, "");
        emit log_named_uint("rule", g - gasleft());
    }
}
