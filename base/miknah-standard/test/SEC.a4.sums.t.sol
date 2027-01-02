// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {MiknahStore} from "../src/MiknahStore.sol";

/// The store's own reading of the dues over steps this box writes the way `register` writes them, beside the
/// reading of the bytes before the sums were kept (the code the third round's fold removed, word for word) and a
/// count period by period that uses neither.
contract SumsBox is MiknahStore {
    function clock(uint64 t0_, uint32 period_, bool adv) external {
        (t0, period, inAdvance) = (t0_, period_, adv);
    }

    function clear() external {
        assembly {
            sstore(_steps.slot, 0)
            sstore(_sums.slot, 0)
            sstore(_own.slot, 0)
        }
    }

    /// `init`'s write for the first step and `register`'s branch for every later one.
    function change(uint64 from, uint256 d) external {
        if (_steps.length == 0) {
            require(from == 0, "init writes step 0");
            _steps.push(Step({from: from, dues: d}));
            return;
        }
        Step storage last = _steps[_steps.length - 1];
        if (last.from == from) {
            last.dues = d;
        } else {
            (uint256 lo, uint256 hi) = _baseBefore(from);
            require(hi <= type(uint64).max, "the high word fits 64 bits");
            _sums.push(Sum({lo: lo, hi: uint64(hi)}));
            _steps.push(Step({from: from, dues: d}));
        }
    }

    function own(uint256 amount, uint32 p, uint64 fromPeriod) external {
        _own.push(Own({amount: amount, period: p, start: _sat64(_periodStart(fromPeriod))}));
    }

    function ranged(uint256 a, uint256 b) public view returns (uint256) {
        return _duesOf(a, b);
    }

    function before(uint256 n) external view returns (uint256 lo, uint256 hi) {
        return _baseBefore(n);
    }

    function lengths() external view returns (uint256, uint256) {
        return (_steps.length, _sums.length);
    }

    function stepAt(uint256 i) external view returns (uint64, uint256) {
        return (_steps[i].from, _steps[i].dues);
    }

    function sumAt(uint256 i) external view returns (uint256, uint256) {
        return (_sums[i].lo, _sums[i].hi);
    }

    /// `_duesOf` as the bytes of the second and third rounds had it.
    function former(uint256 a, uint256 b) public view returns (uint256 sum) {
        if (b < a) return 0;
        // the base dues, step by step over the range
        uint256 n = a;
        uint256 i = 0;
        uint256 len = _steps.length;
        {
            uint256 lo = 0;
            uint256 hi = len;
            while (hi - lo > 1) {
                uint256 mid = (lo + hi) / 2;
                if (_steps[mid].from <= a) lo = mid;
                else hi = mid;
            }
            i = lo;
        }
        while (n <= b) {
            uint256 until = b;
            if (i + 1 < len && _steps[i + 1].from - 1 < until) until = _steps[i + 1].from - 1;
            sum = _addSat(sum, _mulSat(_steps[i].dues, until - n + 1));
            n = until + 1;
            i++;
        }
        for (uint256 j = 0; j < _own.length; j++) {
            Own storage o = _own[j];
            uint256 units = _unitsThrough(o, b) - (a == 0 ? 0 : _unitsThrough(o, a - 1));
            sum = _addSat(sum, _mulSat(o.amount, units));
        }
    }

    /// Every range inside periods 0 to `last` against a count period by period: `d[n]` is what period `n` costs.
    function everyRange(uint256[] calldata d) external view returns (uint256 n) {
        for (uint256 a = 0; a < d.length; a++) {
            uint256 s = 0;
            for (uint256 b = a; b < d.length; b++) {
                unchecked {
                    uint256 t = s + d[b];
                    s = t < s ? type(uint256).max : t;
                }
                require(ranged(a, b) == s, "a range is its periods");
                n++;
            }
            if (a != 0) require(ranged(a, a - 1) == 0, "an empty range is nothing");
        }
    }
}

/// SEC, round A4: the new reading of a run of periods' dues, alone.
contract SECa4Sums is Test {
    SumsBox internal box;
    uint256 internal constant M = type(uint256).max;

    function setUp() public {
        box = new SumsBox();
        box.clock(1_800_000_000, 1, false);
    }

    // ---- integers of two words, by halves of 128 bits: nothing here is the store's way of doing it ----

    function _mul(uint256 x, uint256 y) internal pure returns (uint256 lo, uint256 hi) {
        uint256 m = (1 << 128) - 1;
        (uint256 x0, uint256 x1, uint256 y0, uint256 y1) = (x & m, x >> 128, y & m, y >> 128);
        uint256 a = x0 * y0;
        uint256 b = x1 * y0 + (a >> 128); // under 2^256: (2^128 - 1)^2 + 2^128 - 1
        uint256 c = x0 * y1 + (b & m);
        lo = (c << 128) | (a & m);
        hi = x1 * y1 + (b >> 128) + (c >> 128);
    }

    function _plus(uint256 lo, uint256 hi, uint256 lo2, uint256 hi2) internal pure returns (uint256, uint256) {
        unchecked {
            uint256 t = lo + lo2;
            return (t, hi + hi2 + (t < lo2 ? 1 : 0));
        }
    }

    // ---- every small case there is ----

    uint256[] internal d;
    uint256 internal cases;
    uint256 internal ranges;

    /// Every way to change the dues inside the first five periods (each period changed or not: 32 ways), with
    /// each step's dues any of one unit, 2^255 and 2^256 - 1, and every range of the first eight periods: the
    /// smallest scope that holds zero, one and several steps inside, before, at the ends of and past a range, a
    /// carry, a borrow and a saturation, each at each place.
    function test_a4_everySmallChain_everyRange() public {
        for (uint256 mask = 0; mask < 32; mask++) {
            uint256 k = 1;
            for (uint256 i = 0; i < 5; i++) if (mask >> i & 1 == 1) k++;
            uint256 ways = 3 ** k;
            for (uint256 w = 0; w < ways; w++) this.oneXt(mask, w);
        }
        assertEq(cases, 3 * 4 ** 5, "chains");
        assertEq(ranges, cases * 36, "ranges");
    }

    function _word(uint256 w) internal pure returns (uint256) {
        return w == 0 ? 1 : w == 1 ? 1 << 255 : M;
    }

    function oneXt(uint256 mask, uint256 w) external {
        box.clear();
        uint256[] memory e = new uint256[](8);
        uint256 now_ = _word(w % 3);
        w /= 3;
        box.change(0, now_);
        for (uint256 n = 0; n < 8; n++) {
            if (n != 0 && n < 6 && mask >> (n - 1) & 1 == 1) {
                now_ = _word(w % 3);
                w /= 3;
                box.change(uint64(n), now_);
            }
            e[n] = now_;
        }
        ranges += box.everyRange(e);
        cases++;
    }

    // ---- the exact sums, on long chains and at the far end of the periods ----

    function _dues(uint256 h) internal pure returns (uint256) {
        uint256 c = h % 5;
        if (c == 0) return 0;
        if (c == 1) return M - (h >> 252);
        if (c == 2) return h >> 8;
        if (c == 3) return h >> 180;
        return 1 << (h >> 248);
    }

    uint256[] internal sFrom;
    uint256[] internal sDues;
    uint256[] internal sLo;
    uint256[] internal sHi;

    /// Up to forty changes at periods up to 2^64 - 1, each period changed once or several times: the sums the
    /// store keeps are the exact integers (counted here step by step in halves of 128 bits), one fewer than the
    /// steps, each under 2^320; the steps rise strictly; and `_baseBefore` is exact at both sides of every step
    /// and at 2^64 periods.
    function testFuzz_a4_theSumsAreExact(uint256 seed) public {
        delete sFrom;
        delete sDues;
        delete sLo;
        delete sHi;
        _grow(seed);
        (uint256 a, uint256 b) = box.lengths();
        assertEq(a, sFrom.length, "a step for each period changed");
        assertEq(b, a - 1, "a sum for each step but the first");
        for (uint256 i = 0; i < a; i++) this.stepXt(i);
        this.farXt();
    }

    function _grow(uint256 seed) internal {
        uint256 m = 1 + seed % 40;
        uint256 from = 0;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, i)));
            uint256 v = _dues(h);
            box.change(uint64(from), v);
            sFrom.push(from);
            sDues.push(v);
            // changed again inside the same period, as often as the seed says
            for (uint256 j = 0; i != 0 && j < (h >> 40) % 3; j++) {
                v = _dues(uint256(keccak256(abi.encode(seed, i, j))));
                box.change(uint64(from), v);
                sDues[sDues.length - 1] = v;
            }
            uint256 room = type(uint64).max - from;
            if (room == 0) break;
            uint256 gap = h >> 16;
            gap = h % 7 == 0 ? 1 + gap % room : 1 + gap % (room < 5 ? room : 5);
            from += gap;
        }
        // the exact sums
        (uint256 lo, uint256 hi) = (0, 0);
        for (uint256 i = 0; i < sFrom.length; i++) {
            if (i != 0) {
                (uint256 l, uint256 g) = _mul(sDues[i - 1], sFrom[i] - sFrom[i - 1]);
                (lo, hi) = _plus(lo, hi, l, g);
            }
            sLo.push(lo);
            sHi.push(hi);
        }
    }

    function stepXt(uint256 i) external view {
        (uint64 f, uint256 v) = box.stepAt(i);
        assertEq(uint256(f), sFrom[i], "from");
        assertEq(v, sDues[i], "dues");
        if (i != 0) {
            assertGt(sFrom[i], sFrom[i - 1], "strictly rising");
            (uint256 l, uint256 g) = box.sumAt(i - 1);
            assertEq(l, sLo[i], "the kept sum, low");
            assertEq(g, sHi[i], "the kept sum, high");
        }
        (uint256 lo, uint256 hi) = box.before(sFrom[i]);
        assertEq(lo, sLo[i], "before a step");
        assertEq(hi, sHi[i], "before a step");
        if (i == 0) return;
        // one period earlier: less the dues of the step before
        (lo, hi) = box.before(sFrom[i] - 1);
        (lo, hi) = _plus(lo, hi, sDues[i - 1], 0);
        assertEq(lo, sLo[i], "one period earlier");
        assertEq(hi, sHi[i], "one period earlier");
    }

    function farXt() external view {
        uint256 z = sFrom.length - 1;
        (uint256 l, uint256 g) = _mul(sDues[z], (1 << 64) - sFrom[z]);
        (l, g) = _plus(l, g, sLo[z], sHi[z]);
        (uint256 lo, uint256 hi) = box.before(1 << 64);
        assertEq(lo, l, "2^64 periods");
        assertEq(hi, g, "2^64 periods");
        assertLt(hi, 1 << 64, "under 2^320");
        assertEq(box.ranged(0, type(uint64).max), hi != 0 ? M : lo, "the longest range there is");
    }

    // ---- the reading before and after, own-period items among them ----

    /// The two readings agree on every range of a random chain, under payment in arrears and in advance, with own-
    /// period items registered along the way, small dues and dues that saturate, near the start and near period
    /// 2^64.
    function testFuzz_a4_theFormerReading(uint256 seed, bool adv, uint32 p) public {
        box.clock(uint64(1_800_000_000), p == 0 ? 1 : p, adv);
        uint256 m = 1 + seed % 14;
        uint256 from = 0;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, "c", i)));
            box.change(uint64(from), _dues(h));
            if (i != 0 && h >> 200 & 3 == 0) {
                box.own(h % 3 == 0 ? _dues(h >> 1) : h >> 190, uint32(1 + (h >> 60) % (h % 2 == 0 ? 40 : type(uint32).max)), uint64(from));
            }
            from += 1 + (h >> 24) % (h % 6 == 0 ? type(uint56).max : 6);
        }
        for (uint256 k = 0; k < 24; k++) this.rangeXt(seed, k, from);
        assertEq(box.ranged(type(uint64).max, type(uint64).max), box.former(type(uint64).max, type(uint64).max));
    }

    function rangeXt(uint256 seed, uint256 k, uint256 from) external view {
        uint256 h = uint256(keccak256(abi.encode(seed, "r", k)));
        uint256 a = h % (k % 3 == 0 ? 12 : from + 12);
        uint256 b = a + (h >> 128) % (k % 2 == 0 ? 3 : from + 12);
        assertEq(box.ranged(a, b), box.former(a, b), "one answer");
    }
}
