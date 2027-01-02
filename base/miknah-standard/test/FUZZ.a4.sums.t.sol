// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {MiknahStore} from "../src/MiknahStore.sol";

/// A contract's dues with nothing else of it: the list of steps grows the way `register` makes it grow, both branches,
/// and the two readings the standard makes of it are open to ask.
contract A4Table is MiknahStore {
    function open(uint256 d) external {
        _steps.push(Step({from: 0, dues: d}));
    }

    /// The whole of what `_baseBefore` answered at the pushing, before it is narrowed to what the store keeps.
    function link(uint64 from, uint256 d) external returns (bool pushed, uint256 hiWord) {
        Step storage last = _steps[_steps.length - 1];
        if (last.from == from) {
            last.dues = d;
        } else {
            (uint256 lo, uint256 hi) = _baseBefore(from);
            _sums.push(Sum({lo: lo, hi: uint64(hi)}));
            _steps.push(Step({from: from, dues: d}));
            return (true, hi);
        }
    }

    function clock(uint64 t0_, uint32 period_, bool adv) external {
        (t0, period, inAdvance) = (t0_, period_, adv);
    }

    function own(uint256 amount, uint32 per, uint64 start) external {
        _own.push(Own({amount: amount, period: per, start: start}));
    }

    function duesOf(uint256 a, uint256 b) external view returns (uint256) {
        return _duesOf(a, b);
    }

    function baseBefore(uint256 n) external view returns (uint256 lo, uint256 hi) {
        return _baseBefore(n);
    }

    function kept(uint256 i) external view returns (uint256 lo, uint256 hi, uint256 sums, uint256 steps) {
        return (_sums[i].lo, _sums[i].hi, _sums.length, _steps.length);
    }
}

/// The FUZZ seat's reading of the dues, written from the law's words and from no line of the source: a step rules the
/// periods from its own to the one before the next step's. Of a range of periods each step has the part it rules; the
/// parts are added in saturating arithmetic, and again exactly, in limbs of 128 bits.
abstract contract A4Reading is Test {
    struct Part {
        uint256 from;
        uint256 dues;
    }

    struct Item2 {
        uint256 amount;
        uint256 per;
        uint256 start;
    }

    uint256 internal constant MAX = type(uint256).max;
    uint256 internal constant LAST = type(uint64).max;

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    /// How many periods of [a, b] step `i` rules.
    function _ruled(Part[] memory p, uint256 n, uint256 i, uint256 a, uint256 b) internal pure returns (uint256) {
        uint256 x = p[i].from > a ? p[i].from : a;
        uint256 y = b;
        if (i + 1 < n && p[i + 1].from <= b) {
            if (p[i + 1].from == 0) return 0;
            y = p[i + 1].from - 1;
        }
        return y < x ? 0 : y - x + 1;
    }

    /// The dues of [a, b], part by part, stopping at 2^256 - 1.
    function _parts(Part[] memory p, uint256 n, uint256 a, uint256 b) internal pure returns (uint256 sum) {
        if (a > b) return 0;
        for (uint256 i = 0; i < n; i++) {
            if (p[i].from > b) break;
            uint256 c = _ruled(p, n, i, a, b);
            uint256 d = p[i].dues;
            if (c == 0 || d == 0) continue;
            if (d > MAX / c) return MAX;
            if (d * c > MAX - sum) return MAX;
            sum += d * c;
        }
    }

    /// The dues of the first `k` periods as an exact integer of two words.
    function _exact(Part[] memory p, uint256 n, uint256 k) internal pure returns (uint256 lo, uint256 hi) {
        if (k == 0) return (0, 0);
        uint256 low; // the sum of the lower halves' products, and of the upper halves'
        uint256 high;
        for (uint256 i = 0; i < n; i++) {
            if (p[i].from >= k) break;
            uint256 c = _ruled(p, n, i, 0, k - 1);
            low += (p[i].dues & type(uint128).max) * c;
            high += (p[i].dues >> 128) * c;
        }
        high += low >> 128;
        lo = (high << 128) | (low & type(uint128).max);
        hi = high >> 128;
    }

    /// The units of an own-period item due in periods a through b: under payment in advance its k-th unit is due at
    /// start + k * per, in arrears one own period later; a period in advance has its first second and not its last, a
    /// period in arrears its last and not its first.
    function _units(Item2 memory o, bool adv, uint256 from, uint256 to) internal pure returns (uint256) {
        if (adv) return _before(o.start, o.per, to) - _before(o.start, o.per, from);
        return _before(o.start + o.per, o.per, to + 1) - _before(o.start + o.per, o.per, from + 1);
    }

    /// How many of s, s + per, s + 2 per, ... stand before `x`.
    function _before(uint256 s, uint256 per, uint256 x) internal pure returns (uint256) {
        return x <= s ? 0 : (x - s + per - 1) / per;
    }

    function _oneDues(uint256 g, uint256 h) internal pure returns (uint256) {
        uint256 e = h >> 16;
        uint256 s = h % 16;
        if (g == 1) return MAX;
        if (g == 2) return MAX - e % 3;
        if (g == 3) return s < 8 ? 0 : 1;
        if (s == 0) return 0;
        if (s == 1) return 1;
        if (s == 2) return e % 1000;
        if (s == 3) return (uint256(1) << 128) - 2 + e % 4;
        if (s == 4) return (uint256(1) << 192) - 2 + e % 4;
        if (s == 5) return MAX;
        if (s == 6) return MAX - e % 4;
        if (s == 7) return (uint256(1) << 255) - 2 + e % 4;
        if (s == 8) return (uint256(1) << 64) - 2 + e % 4;
        if (s < 12) return h >> (e % 256);
        if (s < 14) return uint256(1) << (e % 256);
        return h;
    }

    /// A list of steps drawn from the seed, the same in the table and in memory; `m` links, of which some fall in the
    /// period of the one before. The last steps reach the last period 64 bits hold.
    function _build(A4Table x, uint256 seed, uint256 m) internal returns (Part[] memory p, uint256 n) {
        p = new Part[](m + 1);
        uint256 g = _r(seed, 1) % 12;
        uint256 wide = _r(seed, 2) % 5;
        p[0] = Part(0, _oneDues(g, _r(seed, 3)));
        x.open(p[0].dues);
        n = 1;
        uint256 at;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = _r(seed, 16 + i);
            uint256 gap = 1 + (h >> 200) % 3;
            if (wide != 0 && (h >> 208) % 4 == 0) gap = 1 + (h >> 64) % (uint256(1) << (8 * wide + (h >> 216) % 25));
            // in one list of five the steps crowd before the last period and end on it
            if (wide == 1 && i == m / 2) gap = LAST - at > m * 4 ? LAST - at - m * 2 : 1;
            if (n > 1 && (h >> 224) % 7 == 0) gap = 0;
            if (at + gap > LAST || (wide < 3 && i + 1 == m)) gap = LAST - at;
            if (at + gap == 0) continue;
            at += gap;
            uint256 d = _oneDues(g, _r(h, 5));
            _linkOf(x, p, n, at, d);
            if (p[n - 1].from != at) n++;
            (p[n - 1].from, p[n - 1].dues) = (at, d);
        }
    }

    function _linkOf(A4Table x, Part[] memory p, uint256 n, uint256 at, uint256 d) internal {
        (bool pushed, uint256 hi) = x.link(uint64(at), d);
        assertEq(pushed, p[n - 1].from != at, "a step for each period and no more");
        if (!pushed) return;
        assertLt(hi, uint256(1) << 64, "the upper word fits what the store keeps of it");
        _keptAt(x, p, n, n - 1, at);
    }

    /// The sum kept with step `i + 1` is the exact sum of the periods before it.
    function _keptAt(A4Table x, Part[] memory p, uint256 n, uint256 i, uint256 at) internal view {
        (uint256 lo, uint256 hi, uint256 sums, uint256 steps) = x.kept(i);
        (uint256 l, uint256 h) = _exact(p, n, at);
        assertEq(lo, l, "the kept sum, lower word");
        assertEq(hi, h, "the kept sum, upper word");
        assertEq(sums + 1, steps, "one sum fewer than steps");
    }

    /// A period: on a step, beside one, near an end, or anywhere.
    function _period(Part[] memory p, uint256 n, uint256 h) internal pure returns (uint256) {
        uint256 w = h % 8;
        uint256 at = p[(h >> 8) % n].from;
        if (w < 4) {
            uint256 j = (h >> 40) % 3;
            return at + j == 0 ? 0 : (at + j - 1 > LAST ? LAST : at + j - 1);
        }
        if (w == 4) return LAST - (h >> 40) % 3;
        if (w == 5) return (h >> 40) % (p[n - 1].from + 5 > LAST ? LAST : p[n - 1].from + 5);
        if (w == 6) return (h >> 40) % 4;
        return (h >> 40) & LAST;
    }

    function _ranged(A4Table x, Part[] memory p, uint256 n, uint256 a, uint256 b) internal view {
        uint256 got = x.duesOf(a, b);
        assertEq(got, _parts(p, n, a, b), "a range's dues, part by part");
        if (a > b) return;
        (uint256 l0, uint256 h0) = _exact(p, n, a);
        (uint256 l1, uint256 h1) = _exact(p, n, b + 1);
        if (l1 < l0) h0++;
        unchecked {
            assertEq(got, h1 != h0 ? MAX : l1 - l0, "a range's dues, from the exact sums");
        }
    }
}

contract FuzzA4Sums is A4Reading {
    uint256 internal constant PAIRS = 16;

    /// Any range of periods, over any list of steps: what the kept sums answer is what the steps come to one by one.
    function testFuzz_a4_rangesAreTheStepsOneByOne(uint256 seed) public {
        A4Table x = new A4Table();
        (Part[] memory p, uint256 n) = _build(x, seed, 1 + _r(seed, 9) % 24);
        for (uint256 i = 0; i < PAIRS; i++) {
            uint256 h = _r(seed, 1 << 32 | i);
            uint256 a = _period(p, n, h);
            uint256 b = i % 4 == 0 ? a : _period(p, n, _r(h, 1));
            _ranged(x, p, n, a, b);
            _ranged(x, p, n, b, a);
        }
        _ranged(x, p, n, 0, LAST);
        _ranged(x, p, n, LAST, LAST);
    }

    /// The first `n` periods' sum, both words of it, at every kind of `n` up to 2^64.
    function testFuzz_a4_theSumOfTheFirstPeriodsIsExact(uint256 seed) public {
        A4Table x = new A4Table();
        (Part[] memory p, uint256 n) = _build(x, seed, 1 + _r(seed, 9) % 24);
        for (uint256 i = 0; i < PAIRS; i++) {
            uint256 k = _period(p, n, _r(seed, 2 << 32 | i));
            if (i % 5 == 0) k++;
            _baseAtN(x, p, n, k);
        }
        _baseAtN(x, p, n, LAST + 1);
        for (uint256 i = 0; i + 1 < n; i++) _keptAt(x, p, n, i, p[i + 1].from);
    }

    function _baseAtN(A4Table x, Part[] memory p, uint256 n, uint256 k) internal view {
        (uint256 lo, uint256 hi) = x.baseBefore(k);
        (uint256 l, uint256 h) = _exact(p, n, k);
        assertEq(lo, l, "lower word");
        assertEq(hi, h, "upper word");
        assertLt(hi, uint256(1) << 64);
    }

    struct Clock {
        uint256 t0;
        uint256 period;
        bool adv;
    }

    /// The same with items of a period of their own beside the steps, in arrears and in advance.
    function testFuzz_a4_withOwnPeriods(uint256 seed) public {
        A4Table x = new A4Table();
        (Part[] memory p, uint256 n) = _build(x, seed, _r(seed, 9) % 12);
        Clock memory c = Clock(1 + _r(seed, 10) % (1 << 40), 1 + _r(seed, 11) % (seed % 3 == 0 ? 20 : type(uint32).max), _r(seed, 12) % 2 == 0);
        x.clock(uint64(c.t0), uint32(c.period), c.adv);
        Item2[] memory o = new Item2[](1 + _r(seed, 13) % 5);
        for (uint256 i = 0; i < o.length; i++) o[i] = _ownOf(x, c, _r(seed, 3 << 32 | i));
        for (uint256 i = 0; i < PAIRS; i++) {
            uint256 h = _r(seed, 4 << 32 | i);
            uint256 a = _period(p, n, h);
            uint256 b = i % 2 == 0 ? a + (h >> 128) % 4 : _period(p, n, _r(h, 1));
            assertEq(x.duesOf(a, b), _withOwn(p, n, o, c, a, b), "base dues and the units due");
        }
    }

    function _ownOf(A4Table x, Clock memory c, uint256 h) internal returns (Item2 memory o) {
        o.amount = _oneDues(0, _r(h, 1));
        o.per = 1 + (h % 3 == 0 ? (h >> 8) % (2 * c.period) : (h >> 8) % type(uint32).max);
        if (o.per > type(uint32).max) o.per = type(uint32).max;
        o.start = c.t0 + (1 + (h >> 48) % (h % 5 == 0 ? LAST : 9)) * c.period;
        if (o.start > LAST) o.start = LAST;
        x.own(o.amount, uint32(o.per), uint64(o.start));
    }

    function _withOwn(Part[] memory p, uint256 n, Item2[] memory o, Clock memory c, uint256 a, uint256 b) internal pure returns (uint256 sum) {
        if (a > b) return 0;
        sum = _parts(p, n, a, b);
        for (uint256 i = 0; i < o.length; i++) {
            uint256 u = _units(o[i], c.adv, c.t0 + a * c.period, c.t0 + (b + 1) * c.period);
            if (u == 0 || o[i].amount == 0) continue;
            if (o[i].amount > MAX / u || o[i].amount * u > MAX - sum) return MAX;
            sum += o[i].amount * u;
        }
    }

    /// Lists of a thousand steps and more: A4_LONG lists from A4_SEED on, A4_PAIRS ranges of each.
    function test_a4_longLists() public {
        uint256 seed0 = vm.envOr("A4_SEED", uint256(0xA4));
        uint256 lists = vm.envOr("A4_LONG", uint256(2));
        for (uint256 i = 0; i < lists; i++) this.longExt(_r(seed0, i), vm.envOr("A4_PAIRS", uint256(120)));
    }

    function longExt(uint256 seed, uint256 pairs) external {
        A4Table x = new A4Table();
        (Part[] memory p, uint256 n) = _buildLong(x, seed, 1000 + _r(seed, 9) % 4000);
        for (uint256 i = 0; i < pairs; i++) {
            uint256 h = _r(seed, 5 << 32 | i);
            _ranged(x, p, n, _period(p, n, h), _period(p, n, _r(h, 1)));
        }
        for (uint256 i = 0; i < 24; i++) {
            uint256 j = _r(seed, 6 << 32 | i) % (n - 1);
            _keptAt(x, p, n, j, p[j + 1].from);
            _baseAtN(x, p, n, _period(p, n, _r(seed, 7 << 32 | i)));
        }
    }

    /// As `_build`, but the kept sums are tested by the caller, here and there: each test walks the whole list.
    function _buildLong(A4Table x, uint256 seed, uint256 m) internal returns (Part[] memory p, uint256 n) {
        p = new Part[](m + 1);
        uint256 g = _r(seed, 1) % 12;
        p[0] = Part(0, _oneDues(g, _r(seed, 3)));
        x.open(p[0].dues);
        n = 1;
        uint256 at;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = _r(seed, 16 + i);
            uint256 gap = (h >> 224) % 9 == 0 && n > 1 ? 0 : 1;
            if ((h >> 208) % 5 == 0) gap = 1 + (h >> 64) % (uint256(1) << (seed % 48));
            at += gap;
            uint256 d = _oneDues(g, _r(h, 5));
            (bool pushed, uint256 hi) = x.link(uint64(at), d);
            assertEq(pushed, gap != 0);
            assertLt(hi, uint256(1) << 64);
            if (gap != 0) n++;
            (p[n - 1].from, p[n - 1].dues) = (at, d);
        }
    }

    // ------------------------------------------------------------------ the edges, one by one

    /// The largest sums there are: every period at 2^256 - 1, a step on the last period 64 bits hold. The upper word
    /// kept with it is 2^64 - 2, and the sum of all 2^64 periods carries it to 2^64 - 1.
    function test_a4_theLargestSums() public {
        A4Table x = new A4Table();
        x.open(MAX);
        x.link(uint64(LAST), MAX);
        (uint256 lo, uint256 hi,,) = x.kept(0);
        assertEq(hi, LAST - 1);
        assertEq(lo, MAX - LAST + 1);
        (lo, hi) = x.baseBefore(LAST + 1);
        assertEq(hi, LAST);
        assertEq(lo, MAX - LAST);
        assertEq(x.duesOf(0, LAST), MAX);
        assertEq(x.duesOf(LAST, LAST), MAX, "one period at the top of the word is no overflow");
        assertEq(x.duesOf(LAST - 1, LAST), MAX);
        x.link(uint64(LAST), 7);
        assertEq(x.duesOf(LAST, LAST), 7, "a second link in the period: the step's dues, the sum before it untouched");
        assertEq(x.duesOf(LAST - 1, LAST), MAX);
    }

    /// Where the sum of a range comes to 2^256 - 1, to 2^256 and past it, across a step; and a range whose lower word
    /// borrows.
    function test_a4_theSumAtTheTopOfTheWord() public {
        A4Table x = new A4Table();
        x.open(MAX / 3); // three periods come to 2^256 - 1 exactly
        x.link(3, 0);
        x.link(4, 1);
        x.link(5, MAX);
        x.link(6, 9);
        assertEq(x.duesOf(0, 2), MAX);
        assertEq(x.duesOf(0, 3), MAX);
        assertEq(x.duesOf(1, 4), MAX / 3 * 2 + 1);
        assertEq(x.duesOf(0, 4), MAX, "2^256 stops at 2^256 - 1");
        assertEq(x.duesOf(3, 3), 0);
        assertEq(x.duesOf(3, 5), MAX);
        assertEq(x.duesOf(4, 4), 1);
        assertEq(x.duesOf(5, 5), MAX);
        assertEq(x.duesOf(5, 6), MAX);
        assertEq(x.duesOf(6, 6), 9, "past a carry the lower word borrows");
        assertEq(x.duesOf(6, 100), 95 * 9);
        assertEq(x.duesOf(5, 4), 0);
        assertEq(x.duesOf(LAST, 0), 0);
    }
}
