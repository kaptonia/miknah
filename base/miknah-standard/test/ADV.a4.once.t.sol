// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4: whatever way the dues of a term are collected (paid by hand, credited, answered, taken by
/// silence, ruled, settled, paid out of the deposit when the judge has gone, or two claims on the same dues), and
/// whenever each paper both sides signed is landed, the serving side has the dues of the term's periods once.
contract AdvA4Once is AdvA4Kit {
    uint256 internal rnd;
    bytes[4] internal papers; // settlements both sides signed, landed by whoever likes, whenever it likes
    uint256 internal landed;
    bool internal without; // no settlement among the ways

    function setUp() public {
        setUpBase();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "once")));
        return n == 0 ? 0 : rnd % n;
    }

    function _open() internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.rulingWindow, q.premiumBps) = (4 days, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, 2 days, _r(2) == 0);
        (t.offer.depositPeriods, t.offer.servingRowBy) = (12, 1);
        (t.offer.responseWindow, t.offer.followUpWindow) = (3 days, 3 days);
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        a[1] = rung(5000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 0, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("unpaid"), 2, a);
        cts[1] = ClaimType(0, 30 days, keccak256("unpaid, once more"), 1, a);
        t.offer.claimTypes = cts;
        _begin(t, quote);
    }

    function _paper(uint64 c, uint256 amount) internal view returns (bytes memory) {
        uint256 exp = type(uint256).max;
        bytes32 d = actionDigest(address(inst), settleHash(c, amount, exp));
        return abi.encodeCall(MiknahTerm.settle, (c, amount, exp, sign(pk[0], d), sign(pk[1], d)));
    }

    function _step() internal {
        uint256 k = _r(12);
        uint64 c = uint64(_r(2));
        if (k == 0) _as(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        if (k == 1) _as(_s(), _fileData(uint8(c), uint8(1 + _r(2))));
        if (k == 2) _as(_p(), abi.encodeCall(MiknahTerm.contest, (c, "")));
        if (k == 3) _as(_s(), abi.encodeCall(MiknahTerm.followUp, (c, "")));
        if (k == 4) _as(_p(), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        if (k == 5) _as(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1 + c, sha256(ENTRY), uint64(_r(3)), ENTRY, "")));
        if (k == 6 && _r(4) == 0) _resign(JUDGE_A, 0);
        if (k == 7) _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        if (k == 8) _as(STRANGER, abi.encodeCall(Miknah.advance, (id, 1 + c)));
        if ((k == 9 || k == 10) && !without) {
            (bool ok,) = _as(_r(2) == 0 ? _s() : _p(), papers[_r(4)]);
            if (ok) landed++;
        }
        if (k == 11) vm.warp(vm.getBlockTimestamp() + 1 + _r(5 days));
    }

    function _play(uint256 seed) internal {
        rnd = seed;
        _open();
        for (uint64 i = 0; i < 4; i++) papers[i] = _paper(i % 2, 1 + _r(400 ether));
        vm.warp(vm.getBlockTimestamp() + _r(60 days));
        for (uint256 i = 0; i < 45; i++) _step();
        uint256 got = tok.balanceOf(SERVING_PAYOUT) + inst.owed(SERVING_PAYOUT, address(tok));
        MiknahStore.Status memory s = bn.status();
        uint256 last = s.lastSet ? s.lastPeriod : (vm.getBlockTimestamp() - s.t0) / 10 days;
        assertLe(got, (last + 1) * 100 ether, "the dues of the term's periods, once");
    }

    function testFuzz_A4_theDuesAreCollectedOnce(uint256 seed) public {
        _play(seed);
    }

    /// The same with no settlement landed: the other five ends and the three ways of paying.
    function testFuzz_A4_theDuesAreCollectedOnce_noSettlement(uint256 seed) public {
        without = true;
        _play(seed);
    }

    function test_A4_onceReach() public {
        uint256 n;
        for (uint256 i = 0; i < 60; i++) {
            uint256 snap = vm.snapshotState();
            _play(uint256(keccak256(abi.encode("papers", i))));
            uint256 k = landed;
            vm.revertToStateAndDelete(snap);
            n += k;
        }
        emit log_named_uint("settlements landed in sixty plays", n);
        assertTrue(n > 20);
    }
}
