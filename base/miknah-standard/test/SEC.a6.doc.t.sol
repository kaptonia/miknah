// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Amendment, ClaimType, ContractTerms, Item, Rung} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// Sentences of the standard's text read against the contract: s8 on a claim for the dues paid ahead, s10 on the three
/// sums of `Closed` and what is credited after it.
contract SECa6Doc is SECa6Kit {
    bytes32 internal prev;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _openAdvance(uint256 fixed_) internal {
        bytes memory quote = encodeQuote(_q6(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        t.offer.inAdvance = true;
        Rung[] memory l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, 10000, fixed_, 1);
        t.offer.claimTypes[1] = ClaimType(1, 30 days, keccak256("a6 paid ahead"), 0, l);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        prev = t.offer.termsHash;
    }

    /// s8: a claim filed on a last period not yet paid demands nothing for it; a rung's other parts stand.
    function test_a6_doc_aLastPeriodNotPaidCountsForNothing() public {
        _openAdvance(0);
        _must(PAYING, _fileData(1, 1), "file");
        assertEq(bn.claimOf(0).demand, 0, "the prepaid part alone");
        _openAdvance(7 ether);
        _must(PAYING, _fileData(1, 1), "file");
        assertEq(bn.claimOf(0).demand, 7 ether, "the fixed part beside it");
        _openAdvance(7 ether);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        _must(PAYING, _fileData(1, 1), "file");
        assertEq(bn.claimOf(0).demand, 107 ether, "paid first");
    }

    function _heldSum(int256 v, uint64 at) internal {
        Amendment memory a;
        a.items = new Item[](1);
        a.items[0] = Item(v, 0, 0, at);
        (a.prev, a.seq, a.notice, a.depositPeriods, a.bond) = (prev, 1, 1, 5, 200 ether);
        a.amendmentHash = keccak256("a6 held");
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        _must(STRANGER, abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d))), "register");
    }

    function _closed() internal returns (uint256 n, uint256[3] memory v) {
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] != MiknahStore.Closed.selector) continue;
            n++;
            uint8 terminal;
            (terminal, v[0], v[1], v[2]) = abi.decode(l[i].data, (uint8, uint256, uint256, uint256));
            assertEq(terminal, 0);
        }
    }

    /// s10: `Closed` carries what was credited up to the close, the release's own credits among them; a held one-time
    /// sum and a stray balance credited after it are in `paidOut()` alone.
    function test_a6_doc_whatClosedCountsAndWhatComesAfter() public {
        _openAdvance(0);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        _heldSum(30 ether, uint64(vm.getBlockTimestamp() + 90 days));
        tok.mint(address(inst), 5 ether);
        vm.warp(vm.getBlockTimestamp() + P_);
        vm.recordLogs();
        _must(SERVING, abi.encodeCall(MiknahTerm.release, ("", _word(1, _releaseHash()))), "release");
        (uint256 n, uint256[3] memory v) = _closed();
        assertEq(n, 1);
        _sums(v[0], v[1], v[2]);
        assertEq(v[0], 100 ether + 200 ether + 10 ether, "the dues, the bond, the row the paying side funded");
        assertEq(v[1], 500 ether + 50 ether + 10 ether, "the deposit, the reserve, its own row");
        assertEq(v[2], 10 ether, "the period's fee");
        assertEq(bn.escrow().onceHeld, 30 ether, "held past the end");
        // the stray, then the sum at its second, both by a stranger
        vm.recordLogs();
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (PAYING, address(tok))), "sweep");
        _sums(v[0], v[1] + 5 ether, v[2]);
        _refused(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), MiknahStore.NotYet.selector, "before its second");
        vm.warp(vm.getBlockTimestamp() + 80 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), "claimOnce");
        _refused(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), MiknahStore.NotYet.selector, "once");
        _sums(v[0] + 30 ether, v[1] + 5 ether, v[2]);
        (n,) = _closed();
        assertEq(n, 0);
        _solvent("solvent");
        assertEq(tok.balanceOf(address(inst)), 10 ether, "the judge's fee alone is left");
    }

    function _sums(uint256 s, uint256 p, uint256 j) internal view {
        (uint256 a, uint256 b, uint256 c) = bn.paidOut();
        assertEq(a, s, "serving");
        assertEq(b, p, "paying");
        assertEq(c, j, "judges");
    }
}
