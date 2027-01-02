// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A4. This round's code is the reading of the base dues of a run of periods from sums kept
// with the steps. Here: that reading on the modules' own bytes against a sum made another way (class 2), the write
// that keeps the sums (classes 1, 3, 4, 6), the second a link counts from (class 7).
// =====================================================================================================

/// A settlement token whose `transferFrom` tells a listener before it moves anything, and can fall one unit short.
contract V4Token {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    address public listener;
    bool public short;

    function listen(address l) external {
        listener = l;
    }

    function setShort(bool s) external {
        short = s;
    }

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        if (listener != address(0)) V4Listener(listener).moved();
        if (allowance[f][msg.sender] != type(uint256).max) allowance[f][msg.sender] -= v;
        balanceOf[f] -= v;
        balanceOf[to] += short ? v - 1 : v;
        return true;
    }
}

interface V4Listener {
    function moved() external;
}

/// The steps of the base dues as the test keeps them, and a sum over any run of periods made without the way the
/// source makes it: no sum is kept, no 512-bit product is taken; each word is split into two halves of 128 bits, each
/// half is multiplied by a count of at most 2^64 periods, and the two totals are put together at the end.
abstract contract V4Base is MiknahBase {
    uint256 internal constant MAX = type(uint256).max;
    uint256 internal constant HALF = type(uint128).max;
    uint256 internal constant S_STEPS = 26;
    uint256 internal constant S_SUMS = 65;
    address internal constant STRANGER = address(0x4000000000000000000000000000000000000001);
    bytes32 internal constant TERMS = keccak256("terms document");

    uint64[] internal sFrom;
    uint256[] internal sDues;

    function _clear() internal {
        delete sFrom;
        delete sDues;
    }

    function _step(uint64 from, uint256 d) internal {
        sFrom.push(from);
        sDues.push(d);
    }

    function _over(uint256 a, uint256 b) internal view returns (uint256 lo, uint256 hi) {
        uint256 h;
        uint256 l;
        uint256 len = sFrom.length;
        for (uint256 i = 0; i < len; i++) {
            uint256 x = sFrom[i];
            uint256 y = i + 1 < len ? uint256(sFrom[i + 1]) - 1 : MAX;
            if (x < a) x = a;
            if (y > b) y = b;
            if (x > y) continue;
            h += (sDues[i] >> 128) * (y - x + 1);
            l += (sDues[i] & HALF) * (y - x + 1);
        }
        h += l >> 128;
        (lo, hi) = ((h << 128) | (l & HALF), h >> 128);
    }

    /// What the contract is to answer for periods `a` through `b`: the sum, or 2^256 - 1 where it passes a word.
    function _want(uint256 a, uint256 b) internal view returns (uint256) {
        if (b < a) return 0;
        (uint256 lo, uint256 hi) = _over(a, b);
        return hi != 0 ? MAX : lo;
    }

    function _at(uint256 slot, uint256 i, uint256 member) internal pure returns (bytes32) {
        return bytes32(uint256(keccak256(abi.encode(slot))) + 2 * i + member);
    }

    function _len(Miknah i, uint256 slot) internal view returns (uint256) {
        return uint256(vm.load(address(i), bytes32(slot)));
    }

    /// The model's steps written into an instance, and beside them the sums its `register` would have kept.
    function _plant(Miknah i) internal {
        uint256 len = sFrom.length;
        vm.store(address(i), bytes32(S_STEPS), bytes32(len));
        vm.store(address(i), bytes32(S_SUMS), bytes32(len - 1));
        for (uint256 k = 0; k < len; k++) {
            vm.store(address(i), _at(S_STEPS, k, 0), bytes32(uint256(sFrom[k])));
            vm.store(address(i), _at(S_STEPS, k, 1), bytes32(sDues[k]));
            if (k == 0) continue;
            (uint256 lo, uint256 hi) = _over(0, uint256(sFrom[k]) - 1);
            vm.store(address(i), _at(S_SUMS, k - 1, 0), bytes32(lo));
            vm.store(address(i), _at(S_SUMS, k - 1, 1), bytes32(hi));
        }
    }

    /// The instance's own two arrays are the model's: the steps, their strict order, and one sum for each step but
    /// the first, equal to the halves' total in both words.
    function _sameArrays(Miknah i) internal view {
        uint256 len = sFrom.length;
        assertEq(_len(i, S_STEPS), len, "steps");
        assertEq(_len(i, S_SUMS), len - 1, "one sum for each step but the first");
        for (uint256 k = 0; k < len; k++) {
            assertEq(uint256(vm.load(address(i), _at(S_STEPS, k, 0))), sFrom[k], "from");
            assertEq(uint256(vm.load(address(i), _at(S_STEPS, k, 1))), sDues[k], "dues");
            if (k == 0) continue;
            assertGt(sFrom[k], sFrom[k - 1], "in order");
            (uint256 lo, uint256 hi) = _over(0, uint256(sFrom[k]) - 1);
            assertEq(uint256(vm.load(address(i), _at(S_SUMS, k - 1, 0))), lo, "the sum's low word");
            assertEq(uint256(vm.load(address(i), _at(S_SUMS, k - 1, 1))), hi, "the sum's high word");
        }
    }

    function _bench(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function _fileData(uint8 t, uint8 r) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        (ty[0], rg[0]) = (t, r);
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](1)));
    }

    function _send(address who, address to, bytes memory data) internal returns (bool ok, bytes memory r) {
        vm.prank(who, who);
        (ok, r) = to.call(data);
    }

    function _must(address who, Miknah to, bytes memory data, string memory why) internal {
        (bool ok, bytes memory r) = _send(who, address(to), data);
        if (!ok) emit log_named_bytes("answer", r);
        assertTrue(ok, why);
    }

    function _link(bytes32 prev, uint32 seq, uint256 oldDues, uint256 newDues) internal pure returns (Amendment memory a) {
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice) = (prev, seq, 1, 50 ether, 1);
        if (newDues != oldDues) {
            a.items = new Item[](1);
            a.items[0].form = 1;
            a.items[0].amount = newDues > oldDues ? int256(newDues - oldDues) : -int256(oldDues - newDues);
        }
        a.amendmentHash = keccak256(abi.encode("a4 link", seq, prev));
    }

    function _registerData(Miknah i, Amendment memory a) internal view returns (bytes memory) {
        bytes32 d = verifier.digest(address(i), verifier.hashAmendment(a));
        return abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d)));
    }
}

// -----------------------------------------------------------------------------------------------------
// 2. Numbers: both modules' bytes on planted steps, up to the last period a word of 64 bits names
// -----------------------------------------------------------------------------------------------------

contract VULNa4Sums is V4Base {
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        (inst, id,,) = openLive();
    }

    function _dues(uint256 h) internal pure returns (uint256) {
        uint256 k = h % 7;
        if (k == 0) return MAX - (h >> 200);
        if (k == 1) return h >> 193; // some 2^63: sums that stay in a word
        if (k == 2) return h >> 128; // sums on both sides of 2^192
        if (k == 3) return 0;
        if (k == 4) return 1 << (h >> 8) % 256;
        if (k == 5) return MAX;
        return h;
    }

    function _draw(uint256 seed) internal {
        _clear();
        uint256 m = 1 + seed % 14;
        uint256 from = 0;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, i)));
            sFrom.push(uint64(from));
            sDues.push(_dues(h));
            h = uint256(keccak256(abi.encode(h)));
            from += 1 + (h >> 8) % (h % 4 == 0 ? 1 << 60 : h % 4 == 1 ? 1 << 32 : 5);
        }
    }

    function _somePeriod(uint256 h) internal view returns (uint64) {
        uint256 at = sFrom[(h >> 16) % sFrom.length];
        if (h % 5 == 0) return uint64(h >> 32);
        if (h % 5 == 1) return type(uint64).max - uint64((h >> 32) % 3);
        if (h % 5 == 2) return uint64(at + (h >> 32) % 4);
        if (h % 5 == 3) return uint64(at == 0 ? 0 : at - 1);
        return uint64(at);
    }

    /// The escrow, the demand and the two ends of the unsettled periods written so that a claim reads any run.
    function _run(uint64 a, uint64 b) internal {
        uint256 w = uint256(vm.load(address(inst), bytes32(uint256(41)))) & type(uint64).max; // t0
        w |= uint256(b) << 64 | uint256(1) << 128 | uint256(uint64(vm.getBlockTimestamp())) << 136;
        vm.store(address(inst), bytes32(uint256(41)), bytes32(w));
        vm.store(address(inst), bytes32(uint256(42)), bytes32(uint256(a)));
        assertEq(_bench(inst).status().lastPeriod, b);
        assertEq(_bench(inst).status().settled, a);
    }

    /// The term module's reading (the demand of a claim filed for the unpaid dues) and the bench module's (what the
    /// ruling of that rung would move, nothing bounding it).
    function _claimed(uint64 a, uint64 b) internal returns (uint256 filed, uint256 ruled) {
        _run(a, b);
        _must(SERVING, inst, _fileData(0, 1), "file");
        filed = _bench(inst).claimOf(0).demand;
        vm.store(address(inst), bytes32(uint256(28)), bytes32(MAX)); // the deposit
        vm.store(address(inst), bytes32(uint256(keccak256(abi.encode(43))) + 1), bytes32(MAX)); // the demand
        ruled = inst.outcomeOf(id, 1, 1, "").shares[0];
    }

    function _runs(uint256 seed) internal {
        uint256 snap = vm.snapshotState();
        for (uint256 k = 0; k < 6; k++) {
            uint256 h = uint256(keccak256(abi.encode(seed, "run", k)));
            uint64 a = _somePeriod(h);
            uint64 b = _somePeriod(uint256(keccak256(abi.encode(h))));
            if (k % 3 != 0 && b < a) (a, b) = (b, a);
            (uint256 filed, uint256 ruled) = _claimed(a, b);
            vm.revertToState(snap);
            assertEq(filed, _want(a, b), "the term module");
            assertEq(ruled, _want(a, b), "the bench module");
        }
    }

    function testFuzz_c2_safe_bothModulesReadTheHalvesSum(uint256 seed) public {
        _draw(seed);
        _plant(inst);
        for (uint256 k = 0; k < 24; k++) {
            uint64 n = _somePeriod(uint256(keccak256(abi.encode(seed, "one", k))));
            (uint256 d,,) = _bench(inst).dueOf(n);
            assertEq(d, _want(n, n), "one period");
        }
        _runs(seed);
    }

    /// The last place the numbers reach: the high word kept with a step is at most 2^64 - 2, a carry takes the high
    /// word at 2^64 periods to 2^64 - 1, and there the 64 bits the addition is made in end. One more would wrap.
    function test_c2_safe_theHighWordEndsWhereItsTypeDoes() public {
        _clear();
        _step(0, MAX);
        _step(type(uint64).max, 1 << 64);
        _plant(inst);
        assertEq(uint256(vm.load(address(inst), _at(S_SUMS, 0, 1))), type(uint64).max - 1, "the largest high word kept");
        (, uint256 hi) = _over(0, type(uint64).max);
        assertEq(hi, type(uint64).max, "the largest there is");
        uint64 last = type(uint64).max;
        (uint256 filed, uint256 ruled) = _claimed(last, last);
        assertEq(filed, 1 << 64, "read across the carry and the borrow");
        assertEq(ruled, 1 << 64, "read across the carry and the borrow");
    }

    /// Saturation begins at 2^256 and not one unit below it.
    function test_c2_safe_whereTheWordIsFull() public {
        uint256 snap = vm.snapshotState();
        for (uint256 k = 0; k < 3; k++) {
            _clear();
            _step(0, MAX); // a past beyond the word, not read
            _step(7, 1 << 255);
            _step(8, (1 << 255) - 2 + k);
            _plant(inst);
            (uint256 filed, uint256 ruled) = _claimed(7, 8);
            vm.revertToState(snap);
            assertEq(filed, k == 0 ? MAX - 1 : MAX);
            assertEq(ruled, filed);
        }
    }

    /// The overdue dues of a contract that lost its judge, by each module's own code.
    function testFuzz_c2_safe_theOverdueRun(uint256 seed) public {
        _clear();
        for (uint256 i = 0; i < 1 + seed % 9; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, i)));
            sFrom.push(i == 0 ? 0 : uint64(sFrom[i - 1] + 1 + (h >> 8) % (h % 2 == 0 ? 4 : 1 << 27)));
            sDues.push(_dues(h));
        }
        _plant(inst);
        // a period of one second from second 1: every period up to now but the last few has fallen due
        uint256 w = uint256(vm.load(address(inst), bytes32(uint256(9))));
        w = (w & ~(uint256(type(uint64).max) << 160)) | uint256(1) << 160;
        vm.store(address(inst), bytes32(uint256(9)), bytes32(w));
        vm.store(address(inst), bytes32(0), bytes32(uint256(1) << 16 | 2)); // live, no judge
        vm.store(address(inst), bytes32(uint256(28)), bytes32(MAX));
        uint64 b = uint64(uint256(keccak256(abi.encode(seed, "b"))) % 1_700_000_000);
        uint64 a = uint64(uint256(keccak256(abi.encode(seed, "a"))) % (uint256(b) + 1));
        w = uint256(1) | uint256(b) << 64 | uint256(1) << 128 | uint256(uint64(vm.getBlockTimestamp())) << 136;
        vm.store(address(inst), bytes32(uint256(41)), bytes32(w));
        vm.store(address(inst), bytes32(uint256(42)), bytes32(uint256(a)));
        uint256 snap = vm.snapshotState();
        assertEq(_overdue(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), b), _want(a, b), "the bench");
        vm.revertToState(snap);
        assertEq(_overdue(PAYING, _fileData(1, 1), b), _want(a, b), "the term");
    }

    function _overdue(address who, bytes memory data, uint64 through) internal returns (uint256 amount) {
        vm.recordLogs();
        _must(who, inst, data, "the call");
        Vm.Log[] memory logs = vm.getRecordedLogs();
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].topics[0] != MiknahStore.OverduePaid.selector) continue;
            uint64 t;
            (t, amount) = abi.decode(logs[i].data, (uint64, uint256));
            assertEq(t, through);
            return amount;
        }
        revert("no OverduePaid");
    }
}

// -----------------------------------------------------------------------------------------------------
// 2, 3, 4. A chain made by `register` alone: nothing written by the test, dues of up to 2^254 a period
// -----------------------------------------------------------------------------------------------------

contract VULNa4Chain is V4Base {
    V4Token internal vt;
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal head;
    uint32 internal seq;
    uint256 internal dues;
    uint256 internal start;
    uint256 internal saturated;
    uint256 internal beyond;

    function setUp() public {
        setUpBase();
        vt = new V4Token();
        vt.mint(PAYING, MAX - 1_000_000 ether);
        vt.mint(SERVING, 1_000_000 ether);
        vm.prank(PAYING);
        vt.approve(address(logic), MAX);
        vm.prank(SERVING);
        vt.approve(address(logic), MAX);
    }

    function _figure(uint256 h) internal pure returns (uint256) {
        uint256 k = h % 5;
        if (k == 0) return 1 + (h >> 200);
        if (k == 1) return (1 << 254) - (h >> 200);
        if (k == 2) return 1 << (8 + (h >> 8) % 246);
        if (k == 3) return 1 + (h >> 2);
        return 1 + (h >> 130);
    }

    function _now() internal view returns (uint64) {
        return uint64((vm.getBlockTimestamp() - start) / 1 days);
    }

    function openExt(uint256 h) external {
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(vt);
        dues = _figure(h) >> (h >> 250) % 5;
        if (dues == 0) dues = 1;
        (t.offer.fee, t.offer.period, t.offer.depositPeriods, t.offer.dueOffset) = (dues, 1 days, 1, 0);
        (inst, id) = open(t, quote);
        (head, seq, start) = (TERMS, 0, vm.getBlockTimestamp());
        _clear();
        _step(0, dues);
    }

    function linkExt(uint256 h, bool near) external {
        // the same period, its last second, the next one's first, or some periods on
        uint256 k = h % 5;
        if (k == 1) vm.warp(start + (uint256(_now()) + 1) * 1 days - 1);
        if (k == 2) vm.warp(start + (uint256(_now()) + 1) * 1 days);
        if (k == 3) vm.warp(vm.getBlockTimestamp() + 1 + (h >> 8) % 4 days);
        if (k == 4) vm.warp(vm.getBlockTimestamp() + (h >> 8) % (near ? 12 days : 400 days));
        uint256 next = _figure(uint256(keccak256(abi.encode(h))));
        Amendment memory a = _link(head, seq + 1, dues, next);
        _must(STRANGER, inst, _registerData(inst, a), "register");
        (head, seq) = (a.amendmentHash, seq + 1);
        if (next == dues) return;
        dues = next;
        uint64 from = _now() + 1;
        uint256 l = sFrom.length;
        if (sFrom[l - 1] == from) sDues[l - 1] = next;
        else _step(from, next);
    }

    function payExt(uint64 n) external {
        uint256 d = _want(n, n);
        _must(PAYING, inst, abi.encodeCall(MiknahTerm.pay, (n)), "pay");
        // the serving side's money goes round, so that a period of 2^254 can be paid more than once
        assertEq(vt.balanceOf(SERVING_PAYOUT), d, "a period's dues, to the unit");
        vm.prank(SERVING_PAYOUT);
        vt.transfer(PAYING, d);
    }

    function claimExt(uint64 a) external {
        uint64 b = _now();
        uint256 want = _want(a, b);
        _must(SERVING, inst, _fileData(0, 1), "file");
        assertEq(_bench(inst).claimOf(0).demand, want, "the unpaid dues of a real chain");
        (, uint256 hi) = _over(0, b);
        if (hi != 0) beyond++;
        if (want == MAX) saturated++;
        uint256 got = inst.outcomeOf(id, 1, 1, "").shares[0];
        uint256 dep = _bench(inst).escrow().deposit;
        assertEq(got, want < dep ? want : dep, "and the ruling's");
    }

    function _life(uint256 seed) internal {
        this.openExt(uint256(keccak256(abi.encode(seed))));
        uint256 m = 1 + seed % 9;
        uint64 paid = 0;
        for (uint256 i = 0; i < m; i++) {
            this.linkExt(uint256(keccak256(abi.encode(seed, i))), seed & 256 != 0);
            _sameArrays(inst);
            // some of the periods begun are paid on the way
            for (uint256 j = 0; j < (seed >> (12 + i)) % 3 && paid <= _now(); j++) this.payExt(paid++);
        }
        for (uint64 n = 0; n < 40; n++) {
            (uint256 d,,) = _bench(inst).dueOf(n);
            assertEq(d, _want(n, n), "a period");
        }
        // on every other chain all but the last few periods are paid: what is left is small beside what lies before it
        if (seed & 256 != 0) while (paid + (seed >> 9) % 3 < _now()) this.payExt(paid++);
        this.claimExt(paid);
        _sameArrays(inst);
    }

    function testFuzz_c2_safe_aChainMadeByRegisterAlone(uint256 seed) public {
        _life(seed);
    }

    /// The walk above does reach what it is for: sums past a word, and claims both saturated and exact beyond one.
    function test_c2_safe_theChainReachesPastAWord() public {
        uint256 snap = vm.snapshotState();
        uint256 s;
        uint256 b;
        for (uint256 i = 0; i < 40; i++) {
            _life(uint256(keccak256(abi.encode("reach", i))));
            s += saturated;
            b += beyond;
            vm.revertToState(snap);
        }
        emit log_named_uint("lives of 40 whose sum passes 2^256", b);
        emit log_named_uint("of them with the claim saturated", s);
        assertGt(s, 3, "claims that saturate");
        assertGt(b, s + 3, "exact differences of sums past a word");
    }
}

// -----------------------------------------------------------------------------------------------------
// 1, 3, 4, 6. The write
// -----------------------------------------------------------------------------------------------------

contract VULNa4Write is V4Base, V4Listener {
    V4Token internal vt;
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal seen;
    uint256 internal calls;
    uint256 internal midSteps;
    uint256 internal midSums;
    uint256 internal midHead;
    bool internal reentered;

    function setUp() public {
        setUpBase();
        vt = new V4Token();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            vt.mint(who[i], 1_000_000 ether);
            vm.prank(who[i]);
            vt.approve(address(logic), MAX);
        }
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.token, t.offer.depositPeriods) = (address(vt), 1);
        (inst, id) = open(t, quote);
        _step(0, 100 ether);
    }

    function _begun() internal view returns (bytes32 h) {
        uint64 cur = uint64((vm.getBlockTimestamp() - _bench(inst).status().t0) / PERIOD);
        for (uint64 n = 0; n <= cur; n++) {
            (uint256 d, uint256 s, uint256 at) = _bench(inst).dueOf(n);
            h = keccak256(abi.encode(h, d, s, at));
        }
    }

    /// What a third contract meets inside the pull of a link, after the step and its sum are written.
    function moved() external {
        calls++;
        (midSteps, midSums) = (_len(inst, S_STEPS), _len(inst, S_SUMS));
        (,, midHead,,) = _bench(inst).head();
        seen = _begun();
        (bool ok,) = address(inst).call(abi.encodeCall(MiknahTerm.credit, (0)));
        (bool ok2,) = address(inst).call(abi.encodeCall(Miknah.sweep, (STRANGER, address(vt))));
        reentered = ok || ok2;
    }

    /// The write is one stretch of the call: the sum's length and two words, the step's length and two words, with no
    /// call out between the first and the last; and in the middle of the link, where the token is called, the two
    /// arrays already stand together, no period begun has changed its dues, and no act can be entered.
    function test_c1_safe_noCallSeesAHalfWrittenStep() public {
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD));
        bytes32 before_ = _begun();
        Amendment memory a = _link(TERMS, 1, 100 ether, 170 ether);
        bytes memory data = _registerData(inst, a);
        vt.listen(address(this));
        vm.startStateDiffRecording();
        (bool ok,) = address(inst).call(data);
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        assertTrue(ok);
        assertEq(calls, 1, "one side pays in");
        assertEq(midSteps, 2);
        assertEq(midSums, 1);
        assertEq(midHead, 100 ether, "the chain's head moves after the money");
        assertEq(seen, before_, "no begun period is touched");
        assertFalse(reentered);
        _oneStretch(acc);
        _step(4, 170 ether);
        _sameArrays(inst);
    }

    function _oneStretch(Vm.AccountAccess[] memory acc) internal view {
        bytes32[6] memory want = [
            bytes32(S_SUMS), _at(S_SUMS, 0, 0), _at(S_SUMS, 0, 1), bytes32(S_STEPS), _at(S_STEPS, 1, 0), _at(S_STEPS, 1, 1)
        ];
        uint256 k = 0;
        uint256 where = MAX;
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (!s.isWrite || s.account != address(inst)) continue;
                if (k == 0 && s.slot != want[0]) continue;
                if (k == 6) {
                    for (uint256 m = 0; m < 6; m++) assertTrue(s.slot != want[m], "written once");
                    continue;
                }
                assertEq(s.slot, want[k], "the six writes, in order");
                if (k == 0) where = i;
                assertEq(i, where, "no call between them");
                k++;
            }
        }
        assertEq(k, 6, "all six");
    }

    /// A link whose money does not arrive leaves neither a step nor a sum, and the same link lands later.
    function test_c6_safe_aLinkThatIsNotPaidLeavesNoStepAndNoSum() public {
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD));
        bytes memory data = _registerData(inst, _link(TERMS, 1, 100 ether, 170 ether));
        vt.setShort(true);
        (bool ok, bytes memory r) = address(inst).call(data);
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.PullShort.selector);
        _sameArrays(inst);
        vt.setShort(false);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        (ok,) = address(inst).call(data);
        assertTrue(ok);
        _step(5, 170 ether);
        _sameArrays(inst);
    }

    /// Nothing but `register` writes the sums, whoever sends what: a life of the contract with every other act in it,
    /// each write the instance makes looked at.
    function test_c3_safe_theSumsHaveOneWriter() public {
        vm.startStateDiffRecording();
        _must(PAYING, inst, abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _must(STRANGER, inst, abi.encodeCall(Miknah.sweep, (JUDGE_A, address(vt))), "sweep");
        vt.mint(address(inst), 101 ether);
        _must(STRANGER, inst, abi.encodeCall(MiknahTerm.credit, (1)), "credit");
        _must(SERVING, inst, abi.encodeCall(MiknahTerm.terminate, (0, "")), "terminate");
        _must(SERVING, inst, _fileData(0, 2), "file");
        _must(PAYING, inst, _fileData(1, 1), "file");
        _must(PAYING, inst, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(SERVING, inst, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        _must(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), "rule");
        _must(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.setPayout, (JUDGE_A, address(0x99))), "payout");
        _must(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.withdraw, (address(vt), JUDGE_A, address(0))), "withdraw");
        _must(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), "resign");
        vm.warp(vm.getBlockTimestamp() + 8 days);
        _must(STRANGER, inst, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "the clock");
        vm.warp(vm.getBlockTimestamp() + 60 days);
        _must(STRANGER, inst, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        assertEq(_bench(inst).status().phase, 3);
        uint256 writes = 0;
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (!s.isWrite || s.account != address(inst)) continue;
                writes++;
                assertTrue(s.slot != bytes32(S_SUMS) && s.slot != bytes32(S_STEPS), "neither length");
                uint256 base = uint256(keccak256(abi.encode(S_SUMS)));
                assertTrue(uint256(s.slot) < base || uint256(s.slot) - base > 1 << 70, "no word of a sum");
            }
        }
        assertGt(writes, 60);
        _sameArrays(inst);
    }

    /// The new array stands last and beside nothing: its length in slot 65 of an instance, the two logs of the logic
    /// (offers taken, instances opened) untouched by a link, and the logic's own slot 65 empty.
    function test_c4_safe_theNewSlotIsTheInstancesOwn() public {
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        (bool ok,) = address(inst).call(_registerData(inst, _link(TERMS, 1, 100 ether, 20 ether)));
        assertTrue(ok);
        assertEq(_len(inst, 65), 1);
        for (uint256 s = 55; s < 58; s++) assertEq(_len(inst, s), 0, "a mapping's own slot");
        for (uint256 s = 61; s < 65; s++) assertEq(_len(inst, s), 0, "the logic's registries, on an instance");
        for (uint256 s = 0; s < 70; s++) assertEq(vm.load(address(logic), bytes32(s)), 0, "the logic keeps nothing in a slot");
        assertTrue(logic.opened(address(inst)));
        assertTrue(uint256(vm.load(address(logic), keccak256(abi.encode(address(inst), uint256(64))))) == 1, "slot 64 still names it");
        assertEq(uint256(vm.load(address(inst), bytes32(uint256(66)))), 0, "nothing after it");
    }
}

// -----------------------------------------------------------------------------------------------------
// 7. The second a link counts from
// -----------------------------------------------------------------------------------------------------

contract VULNa4Seconds is V4Base {
    Miknah internal inst;
    bytes32 internal id;
    uint256 internal t0;

    function _open(uint32 period) internal {
        setUpBase();
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.depositPeriods) = (period, 1);
        (inst, id) = open(t, quote);
        t0 = _bench(inst).status().t0;
        _step(0, 100 ether);
    }

    function _due(uint64 n) internal view returns (uint256 d) {
        (d,,) = _bench(inst).dueOf(n);
    }

    /// The last second of a period, the first of the next, a second link in one period, and the stop.
    function test_c7_safe_aLinksFirstPeriod() public {
        _open(PERIOD);
        vm.warp(t0 + PERIOD - 1);
        Amendment memory a = _link(TERMS, 1, 100 ether, 70 ether);
        _must(STRANGER, inst, _registerData(inst, a), "in the last second of period 0");
        Amendment memory b = _link(a.amendmentHash, 2, 70 ether, 130 ether);
        vm.warp(t0 + PERIOD);
        _must(STRANGER, inst, _registerData(inst, b), "in the first second of period 1");
        assertEq(_due(0), 100 ether);
        assertEq(_due(1), 70 ether, "period 1 is the first link's");
        assertEq(_due(2), 130 ether, "period 2 the second's");
        // two more in the same period: the last alone counts, and what was kept of the periods before stands
        a = _link(b.amendmentHash, 3, 130 ether, 1 ether);
        _must(STRANGER, inst, _registerData(inst, a), "a third");
        b = _link(a.amendmentHash, 4, 1 ether, 90 ether);
        vm.warp(t0 + 2 * uint256(PERIOD) - 1);
        _must(STRANGER, inst, _registerData(inst, b), "a fourth");
        _step(1, 70 ether);
        _step(2, 90 ether);
        _sameArrays(inst);
        // a link of the notice's last period changes no period of the term, and a stopped term takes none
        _must(SERVING, inst, abi.encodeCall(MiknahTerm.terminate, (0, "")), "notice");
        uint256 stop = _bench(inst).status().tStop;
        assertEq(stop, t0 + 3 * uint256(PERIOD));
        a = _link(b.amendmentHash, 5, 90 ether, 40 ether);
        bytes memory data = _registerData(inst, a);
        vm.warp(stop);
        (bool ok, bytes memory r) = _send(STRANGER, address(inst), data);
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.WrongPhase.selector, "the stop second");
        vm.warp(stop - 1);
        _must(STRANGER, inst, data, "the second before");
        assertEq(_due(2), 90 ether, "the term's last period keeps its dues");
        assertEq(_due(3), 40 ether);
        vm.warp(stop);
        _must(SERVING, inst, _fileData(0, 1), "file");
        assertEq(_bench(inst).claimOf(0).demand, 260 ether, "periods 0 to 2: 100, 70, 90");
    }

    /// Periods of one second, a link in the last second 64 bits hold: the step's period is still a word of 64 bits,
    /// and the sums are read there.
    function test_c7_safe_theLastSecondThereIs() public {
        _open(1);
        Amendment memory a = _link(TERMS, 1, 100 ether, 7 ether);
        vm.warp(type(uint64).max);
        _must(STRANGER, inst, _registerData(inst, a), "a link at the end of the clock");
        uint64 from = uint64(type(uint64).max - t0) + 1;
        _step(from, 7 ether);
        _sameArrays(inst);
        assertEq(_due(from - 1), 100 ether);
        assertEq(_due(from), 7 ether);
        assertEq(_due(type(uint64).max), 7 ether);
    }
}
