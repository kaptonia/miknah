// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";

/// ADV seat, round A3, script 2 (the two sides together, against their judge) and script 7: the steps of the base
/// dues, which two sides can grow without bound, one a period. On the bytes that seat audited (`proxyCodeHash`
/// 0x6593...fcee) the dues of a range were walked step by step: past some sixteen hundred steps in the unsettled
/// periods no ruling of the rung filed fitted one transaction, and past twenty-seven hundred, with the judge gone,
/// no act of the parties' side did. The dues are now read from the sums kept with the steps, and these are the
/// regressions. Gas is read cold (`vm.cool`) with the transaction's own cost added, against EIP-7825's 2^24.
contract AdvA3Steps is MiknahBase {
    uint256 internal constant TX_CAP = 16_777_216;
    bytes32 internal HR;

    function setUp() public {
        setUpBase();
        HR = sha256(RESIGNATION);
    }

    function _cool(address inst) internal {
        vm.cool(inst);
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(tok));
        vm.cool(SUCCESSION);
    }

    /// 21,000 and the calldata at 4 and 16 a byte.
    function _tx(bytes memory data) internal pure returns (uint256 g) {
        g = 21_000;
        for (uint256 i = 0; i < data.length; i++) g += data[i] == 0 ? 4 : 16;
    }

    function _call(address who, address to, bytes memory data, uint256 cap) internal returns (bool ok, uint256 used) {
        _cool(to);
        uint256 g = _tx(data);
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (ok,) = to.call{gas: cap - g}(data);
        used = g0 - gasleft() + g;
    }

    /// A live contract of a period of one block, `n` links registered, one a block, each moving the dues by one unit.
    function _grown(uint256 n) internal returns (Miknah inst, bytes32 id, uint256 perLink) {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = 12;
        t.offer.dueOffset = 0;
        t.offer.fee = 1000;
        t.offer.depositPeriods = 0;
        t.offer.depositExtra = 300 ether;
        (inst, id) = open(t, quote);
        bytes32 h = t.offer.termsHash;
        for (uint32 s = 1; s <= n; s++) {
            vm.warp(vm.getBlockTimestamp() + 12);
            vm.roll(vm.getBlockNumber() + 1);
            Amendment memory a;
            a.prev = h;
            a.seq = s;
            a.items = new Item[](1);
            a.items[0] = Item(s % 2 == 0 ? int256(1) : -int256(1), 1, 0, 0);
            a.depositExtra = 300 ether;
            a.bond = 50 ether;
            a.notice = 1;
            a.amendmentHash = keccak256(abi.encode("g", s));
            bytes memory sp = sign(PAYING_PK, verifier.digest(address(inst), verifier.hashAmendment(a)));
            bytes memory data = abi.encodeCall(MiknahTerm.register, (a, "", sp));
            if (s == n) {
                bool ok;
                (ok, perLink) = _call(SERVING, address(inst), data, 30_000_000);
                require(ok, "link");
            } else {
                vm.prank(SERVING);
                (bool ok,) = address(inst).call(data);
                require(ok, "link");
            }
            h = a.amendmentHash;
        }
        vm.warp(vm.getBlockTimestamp() + 12);
    }

    function _file(Miknah inst, uint8 r) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = r;
        inst;
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg));
    }

    function _measure(uint256 n) internal {
        (Miknah inst, bytes32 id, uint256 link) = _grown(n);
        console2.log("links", n);
        console2.log("  one register, whole transaction", link);
        (bool ok, uint256 g) = _call(SERVING, address(inst), _file(inst, 1), 200_000_000);
        require(ok, "file");
        console2.log("  fileClaim (rung 1, the unpaid dues)", g);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes memory entry = new bytes(2000);
        for (uint256 i = 0; i < 2000; i++) entry[i] = bytes1(uint8(33 + i % 90));
        uint256 snap = vm.snapshotState();
        for (uint64 r = 0; r < 2; r++) {
            (ok, g) = _call(JUDGE_A, address(inst), abi.encodeCall(Miknah.rule, (id, 1, sha256(entry), r, entry, "")), 200_000_000);
            require(ok, "rule");
            console2.log(r == 0 ? "  rule rung 0" : "  rule rung 1", g);
            vm.revertToState(snap);
        }
        (ok, g) = _call(JUDGE_A, address(inst), abi.encodeCall(Miknah.resign, (id, 1, sha256(entry), entry)), TX_CAP);
        require(ok, "resign");
        console2.log("  resign", g);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        (ok, g) = _call(PAYING, address(inst), abi.encodeCall(Miknah.sweep, (PAYING, address(tok))), 200_000_000);
        require(ok, "sweep");
        console2.log("  the judge gone: any call of the parties' side (sweep)", g);
    }

    function _rulesAtCap(Miknah inst, bytes32 id, uint64 r, uint256 len) internal returns (bool ok, uint256 g) {
        bytes memory entry = new bytes(len);
        for (uint256 i = 0; i < len; i++) entry[i] = bytes1(uint8(33 + i % 90));
        uint256 snap = vm.snapshotState();
        (ok, g) = _call(JUDGE_A, address(inst), abi.encodeCall(Miknah.rule, (id, 1, sha256(entry), r, entry, "")), TX_CAP);
        vm.revertToStateAndDelete(snap);
    }

    /// A claim for the unpaid dues on a chain of `n` links, contested and followed up: the gas of the filing and of
    /// the ruling at each of the two rungs, each inside one transaction.
    function _ruled(uint256 n) internal returns (uint256 filed, uint256 rung0, uint256 rung1) {
        (Miknah inst, bytes32 id,) = _grown(n);
        bool ok;
        (ok, filed) = _call(SERVING, address(inst), _file(inst, 1), TX_CAP);
        assertTrue(ok, "the claim is filed");
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(inst.seatOf(id, 1).state, 1, "a ruling is due");
        (ok, rung0) = _rulesAtCap(inst, id, 0, 2000);
        assertTrue(ok, "nothing, the dues written off");
        (ok, rung1) = _rulesAtCap(inst, id, 1, 2000);
        assertTrue(ok, "the rung filed");
    }

    /// The two sides of a contract, together, against the judge who stands by on it under its own quote: a period of
    /// one block and a link a block, each moving the dues by one unit, nothing else moved and no dues paid. The
    /// claim and the ruling of either rung fit one transaction on a chain of two thousand links, and cost there what
    /// they cost on a chain of a hundred, the few more reads of a longer search apart.
    function test_L1_theRulingFitsHoweverLongTheChain() public {
        uint256 snap = vm.snapshotState();
        (uint256 f1, uint256 a1, uint256 b1) = _ruled(100);
        vm.revertToStateAndDelete(snap);
        (uint256 f2, uint256 a2, uint256 b2) = _ruled(2000);
        console2.log("links 100: fileClaim, rule rung 0, rule rung 1", f1, a1, b1);
        console2.log("links 2000: fileClaim, rule rung 0, rule rung 1", f2, a2, b2);
        assertLt(f2, f1 + 150_000, "the filing");
        assertLt(a2, a1 + 150_000, "the ruling of nothing");
        assertLt(b2, b1 + 150_000, "the ruling of the rung filed");
        assertLt(b2, 1_500_000);
    }

    /// The judge gone and every period overdue on a chain of two thousand links: every act of the parties' side pays
    /// the overdue dues first, and each has the contract's own answer inside one transaction; the sweep and the
    /// release go through, and what both sides put in comes out.
    function test_L1c_theJudgeGoneTheEscrowStillOpens() public {
        (Miknah inst, bytes32 id,) = _grown(2000);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.warp(vm.getBlockTimestamp() + 60 days);
        bytes[6] memory acts = [
            abi.encodeCall(Miknah.sweep, (PAYING, address(tok))),
            abi.encodeCall(MiknahTerm.release, ("", "")),
            abi.encodeCall(MiknahTerm.pay, (0)),
            abi.encodeCall(MiknahTerm.credit, (0)),
            _file(inst, 1),
            abi.encodeCall(MiknahTerm.advanceClaim, (0))
        ];
        for (uint256 i = 0; i < 6; i++) {
            uint256 snap = vm.snapshotState();
            _cool(address(inst));
            vm.prank(i == 4 ? SERVING : PAYING);
            (bool ok, bytes memory why) = address(inst).call{gas: TX_CAP - _tx(acts[i])}(acts[i]);
            assertTrue(ok || why.length >= 4, "the contract's own answer, inside one transaction");
            assertEq(ok, i < 2, "the sweep and the release go through");
            vm.revertToStateAndDelete(snap);
        }
        (bool due, uint256 g) = _call(PAYING, address(inst), acts[1], TX_CAP);
        assertTrue(due);
        assertLt(g, 1_500_000);
        console2.log("the release on a chain of two thousand links", g);
    }

    function test_steps_gas500() public {
        _measure(500);
    }

    function test_steps_gas1500() public {
        _measure(1500);
    }
}
