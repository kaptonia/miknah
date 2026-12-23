// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Reader S, K1: the standard document against the bytes of the key and chain revision.
contract ReaderSK1 is MiknahBase {
    uint256 internal constant SERVING2_PK = 0xA11CE2;
    address internal SERVING2;

    function setUp() public {
        setUpBase();
        SERVING2 = vm.addr(SERVING2_PK);
        fundBoth();
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    /// Standard s2a: "From the accession on, a key that handed its record on is paid nothing and pays nothing as
    /// the side". Terms written after the move record the new key and name the former key as the payout: that
    /// end is a place (it is not the recorded key), and the former key is paid the dues there.
    function test_formerKeyWrittenAsAPlaceIsStillPaid() public {
        _move(SERVING, SERVING2);
        tok.mint(SERVING2, 1_000_000 ether);
        vm.prank(SERVING2);
        tok.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingKey = SERVING2;
        t.offer.servingFund = SERVING2;
        t.offer.servingPayout = SERVING; // the key the record left, written as a place
        Miknah inst = deployProxy(t);
        bytes memory ps = payingSig(t);
        vm.prank(SERVING2); // the serving side opens by its own call, its slot empty
        inst.init(t, quote, "", ps, new address[](0), new bytes32[](0));
        assertEq(MiknahBench(address(inst)).status().phase, 2);
        uint256 before = tok.balanceOf(SERVING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING) - before, 100 ether, "the former key is paid as the side's payout");
    }
}
