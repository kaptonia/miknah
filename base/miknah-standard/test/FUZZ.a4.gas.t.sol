// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// The gas of every act that reads the dues of a range, on contracts alike in everything but the length of their
/// chain: ten links, a hundred, a thousand, five thousand. Read cold, the transaction's own cost
/// apart. What a longer chain adds is a longer search, a few reads for every doubling, and nothing that grows with it.
contract FuzzA4Gas is MiknahBase {
    Miknah internal m;
    bytes32 internal id;
    bytes32 internal h;
    uint32 internal seq;
    uint256[] internal sizes;
    string[19] internal names = [
        "register, one more",
        "pay",
        "credit",
        "fileClaim",
        "respondPay",
        "settle",
        "release by both, the claim open",
        "advanceClaim, the answer missed",
        "contest",
        "followUp",
        "rule, rung 0",
        "rule, rung 1",
        "rule, rung 2",
        "sweep, the judge gone",
        "pay, the judge gone",
        "credit, the judge gone",
        "fileClaim, the judge gone",
        "release, the judge gone",
        "advanceClaim, the judge gone"
    ];

    /// What ten times the links, or five, may add to an act: three rounds more of each search the act makes, of two to
    /// eight searches, some two and a half thousand gas a round.
    uint256 internal constant ROOM = 45_000;

    function setUp() public {
        setUpBase();
        sizes = [uint256(10), 100, 1000, 5000];
    }

    function _cool() internal {
        vm.cool(address(m));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(tok));
        vm.cool(SUCCESSION);
    }

    function _do(uint256 i, address who, bytes memory data) internal returns (uint256 g) {
        _cool();
        vm.prank(who, who);
        g = gasleft();
        (bool ok, bytes memory why) = address(m).call(data);
        g -= gasleft();
        if (!ok) console2.logBytes(why);
        assertTrue(ok, names[i]);
    }

    // ------------------------------------------------------------------ the contract

    /// Twelve seconds a period, the dues moved by one unit a link, a link a period, nothing paid.
    function _grow(uint256 links) internal {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = 12;
        t.offer.dueOffset = 0;
        t.offer.fee = 1000;
        t.offer.depositPeriods = 0;
        t.offer.depositExtra = 300 ether;
        (m, id) = open(t, quote);
        (h, seq) = (t.offer.termsHash, 0);
        for (uint256 i = 0; i < links; i++) this.linkExt(false);
        _tick(12);
    }

    function _tick(uint256 dt) internal {
        vm.warp(vm.getBlockTimestamp() + dt);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function linkExt(bool told) external returns (uint256[19] memory v) {
        _tick(12);
        Amendment memory a;
        (a.prev, a.seq) = (h, ++seq);
        a.items = new Item[](1);
        a.items[0] = Item(seq % 2 == 0 ? int256(1) : -int256(1), 1, 0, 0);
        (a.depositExtra, a.bond, a.notice) = (300 ether, 50 ether, 1);
        a.amendmentHash = h = keccak256(abi.encode("a4 gas", seq));
        bytes memory sp = sign(PAYING_PK, verifier.digest(address(m), verifier.hashAmendment(a)));
        bytes memory data = abi.encodeCall(MiknahTerm.register, (a, "", sp));
        if (told) {
            v[0] = _do(0, SERVING, data);
            return v;
        }
        vm.prank(SERVING);
        (bool ok,) = address(m).call(data);
        require(ok, "link");
    }

    function _filing(uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory r = new uint8[](1);
        r[0] = rg;
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, r, new bytes[](1)));
    }

    // ------------------------------------------------------------------ the acts

    /// The judge standing by: the first period's dues.
    function payExt() external returns (uint256[19] memory v) {
        uint256 snap = vm.snapshotState();
        v[1] = _do(1, PAYING, abi.encodeCall(MiknahTerm.pay, (0)));
        vm.revertToState(snap);
        tok.mint(address(m), 1010);
        v[2] = _do(2, PAYING, abi.encodeCall(MiknahTerm.credit, (0)));
    }

    /// A claim for the unpaid dues and the notice, and each way it can end without a judge.
    function claimExt() external returns (uint256[19] memory v) {
        v[3] = _do(3, SERVING, _filing(2));
        uint256 snap = vm.snapshotState();
        v[4] = _do(4, PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        vm.revertToState(snap);
        bytes memory sp = sign(PAYING_PK, actionDigest(address(m), settleHash(0, 5000, type(uint64).max)));
        v[5] = _do(5, SERVING, abi.encodeCall(MiknahTerm.settle, (0, 5000, type(uint64).max, "", sp)));
        vm.revertToState(snap);
        sp = sign(PAYING_PK, actionDigest(address(m), keccak256(abi.encode(keccak256("Release()")))));
        v[6] = _do(6, SERVING, abi.encodeCall(MiknahTerm.release, ("", sp)));
        vm.revertToState(snap);
        _tick(8 days);
        v[7] = _do(7, PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
    }

    /// The same claim taken to its ruling, at each rung.
    function rulingExt() external returns (uint256[19] memory v) {
        _do(3, SERVING, _filing(2));
        v[8] = _do(8, PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")));
        v[9] = _do(9, SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")));
        uint256 snap = vm.snapshotState();
        for (uint64 r = 0; r < 3; r++) {
            v[10 + r] = _do(10 + r, JUDGE_A, _ruling(r));
            vm.revertToState(snap);
        }
    }

    function _ruling(uint64 r) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), r, ENTRY, ""));
    }

    function _leave() internal {
        bytes32 word = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        m.resign(id, 0, word, RESIGNATION);
    }

    /// The judge gone and every period but the last overdue: each act pays the overdue dues first.
    function goneExt(uint256 s) external returns (uint256[19] memory v) {
        _leave();
        _tick(1);
        uint64 last = MiknahBench(address(m)).status().lastPeriod;
        assertEq(last, s + 1);
        uint256 snap = vm.snapshotState();
        v[13] = _do(13, PAYING, abi.encodeCall(Miknah.sweep, (PAYING, address(tok))));
        MiknahStore.Status memory after_ = MiknahBench(address(m)).status();
        assertEq(after_.settled, last, "every period but the last");
        vm.revertToState(snap);
        v[14] = _do(14, PAYING, abi.encodeCall(MiknahTerm.pay, (last)));
        vm.revertToState(snap);
        tok.mint(address(m), 2000);
        v[15] = _do(15, PAYING, abi.encodeCall(MiknahTerm.credit, (last)));
        vm.revertToState(snap);
        v[16] = _do(16, SERVING, _filing(1));
        vm.revertToState(snap);
        _tick(40 days);
        v[17] = _do(17, PAYING, abi.encodeCall(MiknahTerm.release, ("", "")));
        vm.revertToState(snap);
    }

    /// A claim open when the judge leaves, contested before: the clock ends it at its default rung.
    function openWhenGoneExt() external returns (uint256[19] memory v) {
        vm.prank(SERVING);
        (bool ok,) = address(m).call(_filing(2));
        require(ok, "file");
        vm.prank(PAYING);
        term(m).contest(0, "");
        _leave();
        _tick(1);
        v[18] = _do(18, PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
    }

    function measureExt(uint256 s) external returns (uint256[19] memory all) {
        uint256 fresh = vm.snapshotState();
        _grow(s);
        assertEq(MiknahBench(address(m)).status().t0 + 12 * (s + 1), vm.getBlockTimestamp());
        uint256 snap = vm.snapshotState();
        _into(all, this.linkExt(true), snap);
        _into(all, this.payExt(), snap);
        _into(all, this.claimExt(), snap);
        _into(all, this.rulingExt(), snap);
        _into(all, this.goneExt(s), snap);
        _into(all, this.openWhenGoneExt(), snap);
        vm.revertToStateAndDelete(fresh);
    }

    /// The numbers live in memory, which no snapshot takes back.
    function _into(uint256[19] memory all, uint256[19] memory v, uint256 snap) internal {
        for (uint256 i = 0; i < 19; i++) if (v[i] != 0) all[i] = v[i];
        vm.revertToState(snap);
    }

    function test_a4_noActCostsMoreForAChainThatIsLonger() public {
        uint256[19][] memory g = new uint256[19][](sizes.length);
        for (uint256 j = 0; j < sizes.length; j++) g[j] = this.measureExt(sizes[j]);
        for (uint256 i = 0; i < 19; i++) {
            uint256[] memory row = new uint256[](sizes.length);
            for (uint256 j = 0; j < sizes.length; j++) row[j] = g[j][i];
            this.rowExt(i, row);
        }
    }

    function rowExt(uint256 i, uint256[] calldata row) external view {
        string memory line = names[i];
        for (uint256 j = 0; j < row.length; j++) {
            line = string.concat(line, " | ", vm.toString(row[j]));
            assertGt(row[j], 0, names[i]);
            if (j != 0) assertLt(row[j], row[j - 1] + ROOM, names[i]);
        }
        console2.log(line);
    }
}
