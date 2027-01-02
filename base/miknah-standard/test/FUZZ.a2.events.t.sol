// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// What the logic writes down of a pull (standard s2, s11): one `Pulled` on the logic for each sum that came in,
/// naming the side's recorded key, the fund it came from, the token, the instance that called and the sum; and
/// nothing where nothing came in.
contract FuzzA2Events is MiknahBase {
    address internal constant SFUND = address(0x5F0D);
    address internal constant PFUND = address(0xBF0D);
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");

    function setUp() public {
        setUpBase();
        fundBoth();
        address[2] memory fs = [SFUND, PFUND];
        for (uint256 i = 0; i < 2; i++) {
            tok.mint(fs[i], 1_000_000 ether);
            vm.startPrank(fs[i]);
            tok.approve(address(logic), type(uint256).max);
            logic.acceptFunding(i == 0 ? SERVING : PAYING);
            vm.stopPrank();
        }
    }

    function _pulled() internal returns (Vm.Log[] memory out) {
        Vm.Log[] memory all = vm.getRecordedLogs();
        uint256 n;
        for (uint256 i = 0; i < all.length; i++) if (all[i].topics[0] == PULLED) n++;
        out = new Vm.Log[](n);
        n = 0;
        for (uint256 i = 0; i < all.length; i++) if (all[i].topics[0] == PULLED) out[n++] = all[i];
    }

    function _is(Vm.Log memory l, address key, address fund, address inst, uint256 amount) internal view {
        assertEq(l.emitter, address(logic), "the logic's event");
        assertEq(address(uint160(uint256(l.topics[1]))), key, "key");
        assertEq(address(uint160(uint256(l.topics[2]))), fund, "fund");
        (address token, address at, uint256 v) = abi.decode(l.data, (address, address, uint256));
        assertEq(token, address(tok), "token");
        assertEq(at, inst, "instance");
        assertEq(v, amount, "amount");
    }

    function testFuzz_a2_pulledNamesWhatCameIn(uint256 bond, uint256 fee_, bool ownKeys, uint8 rowBy) public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.fee = bound(fee_, 1, 1000 ether);
        t.offer.bond = bound(bond, 0, 1000 ether);
        t.offer.servingRowBy = rowBy % 2;
        (address sf, address pf) = ownKeys ? (SERVING, PAYING) : (SFUND, PFUND);
        (t.offer.servingFund, t.payingFund) = (sf, pf);
        uint256 part = 3 * t.offer.fee;
        uint256 lf = lfOf(defaultQuote(true), part > t.offer.bond ? part : t.offer.bond);
        uint256 paying = part + part / 100 + (rowBy % 2 == 0 ? 2 : 1) * lf;
        uint256 serving = t.offer.bond + (rowBy % 2 == 1 ? lf : 0);
        vm.recordLogs();
        (Miknah inst,) = open(t, quote);
        Vm.Log[] memory p = _pulled();
        assertEq(p.length, serving == 0 ? 1 : 2, "one for each side that brought something");
        _is(p[0], PAYING, pf, address(inst), paying);
        if (serving != 0) _is(p[1], SERVING, sf, address(inst), serving);
        vm.prank(PAYING);
        term(inst).pay(0);
        p = _pulled();
        assertEq(p.length, 1);
        _is(p[0], PAYING, pf, address(inst), t.offer.fee + t.offer.fee / 100);
        // an act that brings nothing in writes none
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        assertEq(_pulled().length, 0);
    }
}
