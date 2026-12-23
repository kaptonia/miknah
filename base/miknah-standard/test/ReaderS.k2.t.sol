// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Reader S, key-move revision, round K2: the new sentences of s2a read against the code.
contract ReaderSK2 is MiknahBase {
    event Consented(address indexed who, bytes32 indexed digest);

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

    /// s2a: "The instance reads the registry under the recorded key and under no other address: a record a later
    /// key makes under its own address consents for no contract that names the earlier one." The later key's
    /// record under the recorded key opens it, and the money comes from the key then current. `Consented` carries
    /// the address the record is made under.
    function test_laterKeysOwnRecordOpensNothingUnderTheEarlier() public {
        _move(SERVING, SERVING2);
        tok.mint(SERVING2, 1_000_000 ether);
        vm.prank(SERVING2);
        tok.approve(address(logic), type(uint256).max);

        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote); // records SERVING, fund written as SERVING
        (, bytes32 oh) = contractIdOf(t);
        bytes32 od = verifier.digest(address(logic), oh);
        Miknah inst = deployProxy(t);
        bytes memory ps = payingSig(t);

        vm.expectEmit(true, true, false, false, address(logic));
        emit Consented(SERVING2, od);
        vm.prank(SERVING2);
        logic.consent(SERVING2, od);

        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, "", ps, new address[](0), new bytes32[](0));

        vm.expectEmit(true, true, false, false, address(logic));
        emit Consented(SERVING, od);
        vm.prank(SERVING2);
        logic.consent(SERVING, od);

        uint256 before = tok.balanceOf(SERVING2);
        vm.prank(PAYING);
        inst.init(t, quote, "", ps, new address[](0), new bytes32[](0));
        assertEq(MiknahBench(address(inst)).status().phase, 2);
        assertEq(before - tok.balanceOf(SERVING2), 50 ether, "the bond comes from the key then current");
    }

    /// s2a, the move: "Between the declare and the accede the former key is still the current key, and a sum that
    /// falls due in between is credited at its address." What decides the address is the credit, not the due
    /// second: dues paid in between go to the former key; dues that fell due in between and are paid after the
    /// accession go to the new key.
    function test_betweenDeclareAndAccede_theCreditDecidesNotTheDueSecond() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = SERVING; // the payout written as the side's own key
        (Miknah inst,) = open(t, quote);
        uint64 t0 = MiknahBench(address(inst)).status().t0;

        vm.prank(SERVING);
        sbook.declare(SERVING2);

        uint256 a0 = tok.balanceOf(SERVING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING) - a0, 100 ether, "credited in between: the former key");

        // period 1 falls due (its end plus dueOffset) while the declaration is pending
        vm.warp(uint256(t0) + 2 * PERIOD + 5 days + 1);
        vm.prank(SERVING2);
        sbook.accede(SERVING);

        uint256 a1 = tok.balanceOf(SERVING);
        uint256 b1 = tok.balanceOf(SERVING2);
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(tok.balanceOf(SERVING), a1, "fell due in between, credited after: nothing to the former key");
        assertEq(tok.balanceOf(SERVING2) - b1, 100 ether, "fell due in between, credited after: the new key");
    }
}
