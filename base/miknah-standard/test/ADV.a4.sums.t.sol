// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4, script 1: two sides who hold both keys work on the two tables the dues are read from. Every
/// link goes in by `register` on a real instance; what the contract then says a period and a range of periods cost
/// is set against the standard's section 7 told another way: the dues of a period are the base dues at the chain's
/// head when the period before it ended, and a range is the sum of its periods, counted here by doubling and adding
/// over two words, no product taken anywhere.
contract AdvA4Sums is AdvA4Kit {
    // what the head stood at, from period `a` through period `b`
    uint256[] internal segA;
    uint256[] internal segB;
    uint256[] internal segV;
    uint256 internal head_;
    uint256 internal rnd;
    uint256 internal per;
    uint256 internal t0;
    uint256 internal off;
    uint256 internal prem;
    bool internal advance_;
    bool internal big;
    // what was reached
    uint256 internal overWord; // a range past one word
    uint256 internal overSum; // a sum kept past one word
    uint256 internal inPlace;

    function setUp() public {
        setUpBase();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "a4")));
        return n == 0 ? 0 : rnd % n;
    }

    function _value() internal returns (uint256) {
        uint256 k = _r(8);
        if (k == 0) return 0;
        if (k == 1) return 1 + _r(3);
        if (!big) return 1 + _r(1e24);
        if (k == 2) return type(uint256).max - 1e30 - _r(1000);
        if (k == 3) return (uint256(1) << 255) - 2 + _r(4);
        if (k == 4) return (uint256(1) << 128) - 2 + _r(4);
        return (uint256(1) << (200 + _r(55))) + _r(type(uint128).max);
    }

    function _open() internal {
        big = _r(3) != 0;
        per = [uint256(1), 7, 1 days][_r(3)];
        off = _r(4) * per;
        advance_ = _r(2) == 0;
        prem = big ? 0 : _r(10001);
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (uint16(prem), 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (uint32(per), uint32(off), advance_);
        (t.offer.depositPeriods, t.offer.bond) = (1, 5);
        head_ = 1 + _r(1000);
        t.offer.fee = head_;
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("all"), 1, a);
        Rung[] memory b = new Rung[](2);
        b[1] = rung(3333, 0, 0, 0, 0, 0, 1);
        cts[1] = ClaimType(0, 30 days, keccak256("a third"), 1, b);
        t.offer.claimTypes = cts;
        tok.mint(SERVING, 1e30);
        tok.mint(PAYING, type(uint256).max - 1e30);
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
        _begin(t, quote);
        t0 = vm.getBlockTimestamp();
        _seg(0, 0);
    }

    function _seg(uint256 a, uint256 b) internal {
        segA.push(a);
        segB.push(b);
        segV.push(head_);
    }

    function _period() internal view returns (uint256) {
        return (vm.getBlockTimestamp() - t0) / per;
    }

    /// Time goes on by `k` periods and a bit: the periods passed ran at the head as it stood.
    function _go(uint256 k) internal {
        uint256 p = _period();
        if (k == 0) return;
        vm.warp(t0 + (p + k) * per + _r(per));
        _seg(p + 1, p + k);
    }

    /// The dues of periods `a` through `b` in two words, by doubling and adding.
    function _told(uint256 a, uint256 b) internal view returns (uint256 lo, uint256 hi) {
        uint256 n = segA.length;
        for (uint256 i = 0; i <= n; i++) {
            (uint256 x, uint256 y, uint256 v) = i < n ? (segA[i], segB[i], segV[i]) : (segB[n - 1] + 1, type(uint64).max, head_);
            if (x < a) x = a;
            if (y > b) y = b;
            if (x <= y) (lo, hi) = _plus(lo, hi, v, y - x + 1);
        }
    }

    function _plus(uint256 lo, uint256 hi, uint256 v, uint256 times) internal pure returns (uint256, uint256) {
        uint256 vh = 0;
        unchecked {
            while (times != 0) {
                if (times & 1 == 1) {
                    uint256 s = lo + v;
                    hi += vh + (s < lo ? 1 : 0);
                    lo = s;
                }
                vh = (vh << 1) | (v >> 255);
                v <<= 1;
                times >>= 1;
            }
        }
        return (lo, hi);
    }

    function _toldSat(uint256 a, uint256 b) internal returns (uint256) {
        if (b < a) return 0;
        (uint256 lo, uint256 hi) = _told(a, b);
        if (hi != 0) overWord++;
        return hi != 0 ? type(uint256).max : lo;
    }

    function _share(uint256 x, uint256 bps) internal pure returns (uint256) {
        return (x / 10000) * bps + ((x % 10000) * bps) / 10000;
    }

    function _move(uint256 to) internal returns (bool ok) {
        _newLink(1, 0, 5, uint32(1 + _r(3)));
        int256 most = type(int256).max;
        uint256 d = to > head_ ? to - head_ : head_ - to;
        bool up = to > head_;
        while (d != 0) {
            uint256 x = d > uint256(most) ? uint256(most) : d;
            _item(up ? int256(x) : -int256(x), 1, 0, 0);
            d -= x;
        }
        uint256 before = _steps();
        uint256 was = head_;
        (ok,) = _register();
        if (ok) {
            head_ = to;
            // a step is written where the dues moved and none starts at the next period already
            if (was == to) assertEq(_steps(), before, "no step where the dues stand");
            else if (_steps() == before) inPlace++;
        }
        assertEq(uint256(vm.load(address(inst), bytes32(uint256(65)))) + 1, _steps(), "one sum fewer than steps");
        (,, uint256 dues_,,) = bn.head();
        assertEq(dues_, head_, "the head");
    }

    function _steps() internal view returns (uint256 n) {
        (, MiknahStore.Step[] memory st,) = bn.items();
        return st.length;
    }

    function _payPeriods(uint256 k) internal {
        for (uint256 i = 0; i < k; i++) {
            uint64 n = bn.status().settled;
            if (n > _period()) return;
            uint256 b = tok.balanceOf(_p());
            (bool ok,) = _as(_p(), abi.encodeCall(MiknahTerm.pay, (n)));
            if (!ok) return;
            uint256 d = _toldSat(n, n);
            assertEq(b - tok.balanceOf(_p()), d + _share(d, prem), "a period paid");
        }
    }

    function _views() internal {
        uint256 n = segA.length;
        for (uint256 i = 0; i < n; i++) {
            _view(segA[i]);
            _view(segB[i]);
            if (segA[i] != 0) _view(segA[i] - 1);
            _view(segB[i] + 1);
        }
        _view(_period() + 1 + _r(50));
        _view(type(uint64).max);
    }

    function _view(uint256 n) internal {
        (uint256 d,,) = bn.dueOf(uint64(n));
        assertEq(d, _toldSat(n, n), "a period's dues");
    }

    function _walkLinks() internal {
        uint256 m = 2 + _r(12);
        for (uint256 i = 0; i < m; i++) {
            if (_r(3) != 0) _go(per == 1 && _r(4) == 0 ? 1 + _r(1 << 33) : 1 + _r(20));
            _move(_value());
            if (_r(4) == 0) _payPeriods(1 + _r(3));
        }
        if (_r(3) != 0) _go(1 + _r(12));
        for (uint256 i = 0; i + 1 < _steps(); i++) {
            // `_sums[i].hi`, the second of its two words
            if (uint256(vm.load(address(inst), bytes32(uint256(keccak256(abi.encode(uint256(65)))) + 2 * i + 1))) != 0) overSum++;
        }
    }

    /// The claim for all the unsettled dues, and for a third of them: filed, ruled as filed.
    function _byClaim() internal {
        uint8 ty = uint8(_r(2));
        uint256 whole = _toldSat(bn.status().settled, _period());
        uint256 want = ty == 0 ? whole : _share(whole, 3333);
        _must(_s(), _fileData(ty, 1), "file");
        assertEq(bn.claimOf(0).demand, want, "the demand");
        uint256 dep = bn.escrow().deposit;
        uint256 res = bn.escrow().reserve;
        uint256 b = tok.balanceOf(SERVING_PAYOUT);
        if (_r(2) == 0) {
            vm.warp(vm.getBlockTimestamp() + 7 days + 1);
            _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        } else {
            _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
            _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
            assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], want < dep ? want : dep, "what a ruling would move");
            _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), "rule");
        }
        assertEq(tok.balanceOf(SERVING_PAYOUT) - b, want < dep ? want : dep, "what it moved");
        uint256 st = _share(whole, prem);
        assertEq(bn.claimOf(0).standby, st < res ? st : res, "the standby fee over what it wrote off");
    }

    /// The judge gone: what has fallen due is paid out of the deposit by the next call.
    function _byLoss() internal {
        uint256 last = _period();
        uint256 from = bn.status().settled;
        (bool ok,) = _resign(JUDGE_A, 0);
        assertTrue(ok, "resign");
        vm.warp(vm.getBlockTimestamp() + _r(3 * per + off + 2));
        uint256 k = 0;
        while (from + k <= last && k < 400 && _dueAt(from + k) < vm.getBlockTimestamp()) k++;
        if (k == 400) k = _binary(from, last); // a long run: the last period fallen due, by halving
        uint256 want = k == 0 ? 0 : _toldSat(from, from + k - 1);
        uint256 dep = bn.escrow().deposit;
        uint256 b = tok.balanceOf(SERVING_PAYOUT);
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "sweep");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - b, want < dep ? want : dep, "the overdue dues");
        if (k != 0) assertEq(bn.status().settled, from + k, "settled");
    }

    function _dueAt(uint256 n) internal view returns (uint256) {
        return t0 + (advance_ ? n : n + 1) * per + off;
    }

    function _binary(uint256 from, uint256 last) internal view returns (uint256) {
        uint256 lo = from;
        uint256 hi = last;
        while (lo < hi) {
            uint256 mid = (lo + hi + 1) / 2;
            if (_dueAt(mid) < vm.getBlockTimestamp()) lo = mid;
            else hi = mid - 1;
        }
        return lo - from + 1;
    }

    function _play(uint256 seed) internal {
        rnd = seed;
        _open();
        _walkLinks();
        _views();
        if (_r(2) == 0) _byClaim();
        else _byLoss();
    }

    function testFuzz_A4_theDuesByTheTextAndByTheTables(uint256 seed) public {
        _play(seed);
    }

    /// The plays do reach what they are for.
    function test_A4_sumsReach() public {
        uint256[3] memory got;
        for (uint256 i = 0; i < 40; i++) {
            uint256 snap = vm.snapshotState();
            _play(uint256(keccak256(abi.encode("reach", i))));
            (uint256 a, uint256 b, uint256 c) = (overWord, overSum, inPlace);
            vm.revertToStateAndDelete(snap);
            got[0] += a;
            got[1] += b;
            got[2] += c;
        }
        emit log_named_uint("ranges past one word", got[0]);
        emit log_named_uint("sums kept past one word", got[1]);
        emit log_named_uint("links that changed a step in place", got[2]);
        assertTrue(got[0] != 0 && got[1] != 0 && got[2] != 0);
    }
}
