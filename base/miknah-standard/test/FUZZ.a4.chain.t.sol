// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {A4World, A4Slots} from "./FUZZ.a4.world.t.sol";
import {A4Reading} from "./FUZZ.a4.sums.t.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Amendment} from "../src/interfaces.sol";

/// Beside each contract of the world a book the test keeps for itself: which dues stood in force over which periods, by
/// what the chain's end said when each period began (standard s7: a link's periodic items count from the period after
/// it), and the items of a period of their own. Whatever the contract then says a range of periods comes to, the book
/// says too: each period's dues as asked and as paid, what a claim for the unpaid dues demands, what is taken out of
/// the deposit when no judge is left, and the sums the contract keeps with its steps.
contract FuzzA4Chain is A4World, A4Reading {
    struct Span {
        uint256 from;
        uint256 dues;
    }

    mapping(address => Span[]) internal spans; // each from its first period to the next one's
    mapping(address => Item2[]) internal ownOf;
    mapping(address => uint256) internal known; // the periods below this one are in the book
    mapping(address => bool) internal advOf;
    mapping(address => uint256) internal offsetOf;
    uint256 internal stepsSlot;
    uint256 internal sumsSlot;
    uint256 internal acts;
    uint256 internal lenWas; // the list of steps before the act: how many, the last one's period and dues
    uint256 internal fromWas;
    uint256 internal duesWas;
    uint256[8] internal n; // links, periods asked, periods paid, demands, overdue sums, kept sums, longest list, saturated
    bool internal deep;

    function setUp() public {
        _setUpWorld();
        (stepsSlot, sumsSlot) = new A4Slots().slots();
    }

    // ------------------------------------------------------------------ the book

    function _nowPeriod(uint256 k) internal view returns (uint256) {
        return (vm.getBlockTimestamp() - _status(k).t0) / cs[k].period;
    }

    /// Every period that has begun since the last act began under the dues the chain's end says now.
    function _write(uint256 k) internal {
        if (_status(k).phase != 2) return;
        address a = address(cs[k].m);
        uint256 p = _nowPeriod(k);
        if (p < known[a]) return;
        (,, uint256 d,,) = _vw(k).head();
        spans[a].push(Span(known[a], d));
        known[a] = p + 1;
    }

    /// The book as a list of parts: the periods begun, and those to come under the dues at the chain's end.
    function _book(uint256 k) internal view returns (Part[] memory p, uint256 m) {
        address a = address(cs[k].m);
        m = spans[a].length + 1;
        p = new Part[](m);
        for (uint256 i = 0; i + 1 < m; i++) p[i] = Part(spans[a][i].from, spans[a][i].dues);
        (,, uint256 d,,) = _vw(k).head();
        p[m - 1] = Part(known[a], d);
    }

    function _said(uint256 k, uint256 a, uint256 b) internal view returns (uint256 sum) {
        if (a > b) return 0;
        (Part[] memory p, uint256 m) = _book(k);
        sum = _parts(p, m, a, b);
        Item2[] storage o = ownOf[address(cs[k].m)];
        bool adv = advOf[address(cs[k].m)];
        uint256 t0 = _status(k).t0;
        for (uint256 i = 0; i < o.length; i++) {
            uint256 u = _units(o[i], adv, t0 + a * cs[k].period, t0 + (b + 1) * cs[k].period);
            if (u == 0) continue;
            if (o[i].amount > MAX / u || o[i].amount * u > MAX - sum) return MAX;
            sum += o[i].amount * u;
        }
    }

    // ------------------------------------------------------------------ the act and the tests after it

    function _go(uint256 k, string memory name, address who, bytes memory data) internal override returns (bool ok) {
        acts++;
        address to = address(cs[k].m);
        if (cs[k].id != 0 && _codeAt(name, "init")) _frozen(to, data);
        else _write(k);
        MiknahStore.Status memory s = _status(k);
        uint256 deposit = _vw(k).escrow().deposit;
        (lenWas, fromWas, duesWas) = _end(k);
        vm.recordLogs();
        vm.prank(who, who);
        (ok,) = to.call(data);
        Vm.Log[] memory logs = vm.getRecordedLogs();
        if (!ok) return false;
        _write(k); // the first period, where the act began the term
        if (bytes(name)[0] == "r" && bytes(name)[2] == "g") _linked(k, data); // "register", whatever stood then
        _heard(k, logs, s, deposit);
        _asked(k);
        if (deep || acts % 4 == 0) _tried(k);
    }

    function _codeAt(string memory a, string memory b) internal pure returns (bool) {
        return keccak256(bytes(a)) == keccak256(bytes(b));
    }

    /// Payment in advance or in arrears, and the days to pay, out of the terms opened under.
    function _frozen(address to, bytes memory data) internal {
        (bool adv, uint256 off) = this.termsExt(data);
        (advOf[to], offsetOf[to]) = (adv, off);
    }

    /// Registered: the items of their own period, from the period after this one; the step and the sum kept with it.
    function _linked(uint256 k, bytes memory data) internal {
        n[0]++;
        address a = address(cs[k].m);
        uint256 from = _nowPeriod(k) + 1;
        uint256 start = uint256(_status(k).t0) + from * cs[k].period;
        (uint256[] memory amount, uint256[] memory per) = this.itemsExt(data);
        for (uint256 i = 0; i < amount.length; i++) if (per[i] != 0) ownOf[a].push(Item2(amount[i], per[i], start > LAST ? LAST : start));
        // a link that moves the dues adds a step at the next period or, in the period of the last one, changes that step
        (uint256 len, uint256 last, uint256 d) = _end(k);
        (,, uint256 now_,,) = _vw(k).head();
        assertEq(d, now_, "the last step is the dues at the chain's end");
        assertEq(len, lenWas + (now_ != duesWas && fromWas != from ? 1 : 0), "a step where the dues moved, one a period");
        assertEq(last, now_ != duesWas ? from : fromWas, "from the period after the link's");
        _kept(k);
    }

    function _end(uint256 k) internal view returns (uint256 len, uint256 from, uint256 d) {
        address a = address(cs[k].m);
        len = uint256(vm.load(a, bytes32(stepsSlot)));
        if (len == 0) return (0, 0, 0);
        uint256 at = uint256(keccak256(abi.encode(stepsSlot))) + 2 * (len - 1);
        return (len, uint256(vm.load(a, bytes32(at))), uint256(vm.load(a, bytes32(at + 1))));
    }

    /// The list of steps is one longer than the sums and rises; the last sum is what the periods before the last step
    /// come to in the book.
    function _kept(uint256 k) internal {
        address a = address(cs[k].m);
        uint256 len = uint256(vm.load(a, bytes32(stepsSlot)));
        assertEq(uint256(vm.load(a, bytes32(sumsSlot))) + 1, len, "a sum for every step but the first");
        if (len > n[6]) n[6] = len;
        if (len < 2) return;
        uint256 at = uint256(keccak256(abi.encode(stepsSlot))) + 2 * (len - 1);
        uint256 from = uint256(vm.load(a, bytes32(at)));
        assertLt(uint256(vm.load(a, bytes32(at - 2))), from, "the steps rise");
        at = uint256(keccak256(abi.encode(sumsSlot))) + 2 * (len - 2);
        (Part[] memory p, uint256 m) = _book(k);
        (uint256 lo, uint256 hi) = _exact(p, m, from);
        assertEq(uint256(vm.load(a, bytes32(at))), lo, "the kept sum, lower word");
        assertEq(uint256(vm.load(a, bytes32(at + 1))), hi, "the kept sum, upper word");
        n[5]++;
    }

    /// What the act itself said of dues: periods paid, a claim's demand, the overdue dues.
    function _heard(uint256 k, Vm.Log[] memory logs, MiknahStore.Status memory s, uint256 deposit) internal {
        uint256 settled = s.settled;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != address(cs[k].m)) continue;
            bytes32 t = logs[i].topics[0];
            if (t == MiknahStore.PeriodPaid.selector) {
                (uint256 d,,) = abi.decode(logs[i].data, (uint256, uint256, bool));
                assertEq(d, _said(k, uint256(logs[i].topics[1]), uint256(logs[i].topics[1])), "a period paid");
                n[2]++;
            } else if (t == MiknahStore.OverduePaid.selector) {
                (uint64 through, uint256 v) = abi.decode(logs[i].data, (uint64, uint256));
                uint256 all = _said(k, settled, through);
                assertEq(v, all < deposit ? all : deposit, "the overdue dues, as far as the deposit reaches");
                _dueYet(k, through);
                settled = uint256(through) + 1;
                n[4]++;
            } else if (t == MiknahStore.ClaimFiled.selector) {
                (uint8 ty, uint8 rg, uint256 demand) = abi.decode(logs[i].data, (uint8, uint8, uint256));
                _demanded(k, settled, ty, rg, demand);
            }
        }
    }

    function _dueYet(uint256 k, uint256 through) internal view {
        MiknahStore.Status memory s = _status(k);
        uint256 per = cs[k].period;
        address a = address(cs[k].m);
        uint256 at = uint256(s.t0) + (advOf[a] ? through : through + 1) * per + offsetOf[a];
        assertLt(at, vm.getBlockTimestamp(), "due");
        if (through < s.lastPeriod) assertGe(at + per, vm.getBlockTimestamp(), "and the next is not");
    }

    /// The two rungs that are dues and nothing else: all of the unpaid, and a third of them.
    function _demanded(uint256 k, uint256 settled, uint8 ty, uint8 rg, uint256 demand) internal {
        if (ty == 1 || rg != 1) return;
        uint256 all = _said(k, settled, _status(k).lastPeriod);
        if (all == MAX) n[7]++;
        assertEq(demand, ty == 0 ? all : (all / 10000) * 3333 + ((all % 10000) * 3333) / 10000, "a claim's demand");
        n[3]++;
    }

    /// The dues of a few periods as the contract answers them.
    function _asked(uint256 k) internal {
        MiknahStore.Status memory s = _status(k);
        if (s.phase != 2) return;
        address a = address(cs[k].m);
        uint256[5] memory at = [uint256(s.settled), known[a], known[a] - 1, _h(acts, 1) % (known[a] + 3), spans[a][_h(acts, 2) % spans[a].length].from];
        for (uint256 i = 0; i < 5; i++) {
            (uint256 d,,) = _vw(k).dueOf(uint64(at[i]));
            assertEq(d, _said(k, at[i], at[i]), "a period's dues");
            n[1]++;
        }
    }

    /// A claim for the unpaid dues filed now, or the judge gone and the dues overdue some while later, in a frame undone.
    function _tried(uint256 k) internal {
        MiknahStore.Status memory s = _status(k);
        if (s.phase != 2 || s.lastSet) return;
        uint256 now_ = vm.getBlockTimestamp();
        (bool ok, bytes memory why) = address(this).call(abi.encodeCall(this.tryExt, (k, _h(acts, 3))));
        ok;
        vm.warp(now_);
        (bool well, uint256[8] memory m) = abi.decode(why, (bool, uint256[8]));
        assertTrue(well, "the tests in the frame undone");
        n = m;
    }

    function tryExt(uint256 k, uint256 r) external {
        require(msg.sender == address(this));
        bytes memory out;
        try this.tryIn(k, r) {
            out = abi.encode(true, n);
        } catch (bytes memory why) {
            if (why.length != 0) console2.logBytes(why);
            out = abi.encode(false, n);
        }
        assembly ("memory-safe") {
            revert(add(out, 32), mload(out))
        }
    }

    function tryIn(uint256 k, uint256 r) external {
        MiknahStore.Status memory s = _status(k);
        uint256 p = cs[k].period;
        if (r % 3 != 0) {
            (uint8[] memory ty, uint8[] memory rg) = (new uint8[](1), new uint8[](1));
            (ty[0], rg[0]) = (r % 4 == 0 ? 2 : 0, 1);
            _inFrame(k, SERVING, abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](1))), false);
        } else if (s.standing != 0) {
            address j = cs[k].m.seatOf(cs[k].id, s.standing - 1).judge;
            _inFrame(k, j, abi.encodeCall(Miknah.resign, (cs[k].id, s.standing - 1, sha256(RESIGNATION), RESIGNATION)), false);
            vm.warp(vm.getBlockTimestamp() + (r >> 8) % (3 * p + 2));
            _inFrame(k, ANYONE, abi.encodeCall(Miknah.sweep, (SERVING, address(coin))), true);
        }
    }

    function _inFrame(uint256 k, address who, bytes memory data, bool may) internal {
        MiknahStore.Status memory s = _status(k);
        uint256 deposit = _vw(k).escrow().deposit;
        vm.recordLogs();
        vm.prank(who, who);
        (bool ok,) = address(cs[k].m).call(data);
        assertTrue(ok || may, "the act lands");
        if (ok) _heard(k, vm.getRecordedLogs(), s, deposit);
    }

    // ------------------------------------------------------------------ calldata read back

    function termsExt(bytes calldata data) external pure returns (bool adv, uint256 off) {
        (ContractTerms memory t,,,,,) = abi.decode(data[4:], (ContractTerms, bytes, bytes, bytes, address[], bytes32[]));
        return (t.offer.inAdvance, t.offer.dueOffset);
    }

    function itemsExt(bytes calldata data) external pure returns (uint256[] memory amount, uint256[] memory per) {
        (Amendment memory a,,) = abi.decode(data[4:], (Amendment, bytes, bytes));
        amount = new uint256[](a.items.length);
        per = new uint256[](a.items.length);
        for (uint256 i = 0; i < amount.length; i++) if (a.items[i].form == 2) (amount[i], per[i]) = (uint256(a.items[i].amount), a.items[i].period);
    }

    // ------------------------------------------------------------------ the runs

    function stepExt(uint256 r) external {
        _step(r);
    }

    function _run(uint256 seed, uint256 depth) internal {
        delete cs;
        for (uint256 d = 0; d < depth; d++) this.stepExt(_h(seed, d));
    }

    /// Chains of up to some hundred links with every act of the standard in between.
    /// forge-config: default.fuzz.runs = 24
    function testFuzz_a4_theDuesAreTheBooks(uint256 seed) public {
        _run(seed, 160);
        assertGt(n[1], 0);
    }

    /// A real contract as far as its clocks go: periods of a second, dues of 2^256 - 1, and a link after some 2^63 of them,
    /// then another. The sums kept are of 319 bits, a claim's demand stops at the top of the word, and the periods after
    /// the links come to what the links say.
    function test_a4_theFarEnd() public {
        ContractTerms memory t;
        bytes memory quote;
        uint256 seed;
        // the world's own terms, at their shortest period and highest dues
        (t, quote) = _terms(seed, 3);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance, t.offer.fee) = (1, 0, false, type(uint256).max);
        t.offer.claimTypes = _ladders(0, false);
        t.offer.bond = 0; // the deposit alone fills the word
        C storage c = cs.push();
        (c.period, c.regime, c.goal) = (1, 3, 1);
        c.m = deployProxy(t);
        (c.id,) = contractIdOf(t);
        _fill();
        assertTrue(_go(0, "init", ANYONE, abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)))));
        deep = true;
        for (uint256 i = 0; i < 3; i++) {
            _tick(i == 0 ? (uint256(1) << 63) + 12345 : (uint256(1) << 61) + i);
            Amendment memory a = _link(0, 0x100);
            (,, uint256 d,,) = _vw(0).head();
            a.items = _toward(d, i == 0 ? 7 : (i == 1 ? type(uint256).max - 1 : 0));
            a.notice = 1;
            bytes memory sp = sign(PAYING_PK, verifier.digest(address(c.m), verifier.hashAmendment(a)));
            _fill();
            assertTrue(_go(0, "register", SERVING, abi.encodeCall(MiknahTerm.register, (a, "", sp))));
        }
        assertEq(n[5], 3, "three sums kept");
        assertGt(uint256(vm.load(address(c.m), bytes32(uint256(keccak256(abi.encode(sumsSlot))) + 1))), uint256(1) << 62, "of which the upper word");
        _tick(5);
        _file(0, 0x100);
        assertGt(n[3], 0);
    }

    /// A4_RUNS walks of A4_DEPTH acts from A4_SEED on.
    function test_a4_chainCampaign() public {
        uint256 seed0 = vm.envOr("A4_SEED", uint256(0xA4));
        uint256 runs = vm.envOr("A4_RUNS", uint256(4));
        uint256 depth = vm.envOr("A4_DEPTH", uint256(400));
        deep = true;
        for (uint256 i = 0; i < runs; i++) _run(_h(seed0, i), depth);
        assertGt(n[6], 20, "the lists of steps grew");
        assertGt(n[4], 0, "overdue dues were paid");
        assertGt(n[7], 0, "a demand stopped at the top of the word");
        console2.log("acts", acts, "links registered", n[0]);
        console2.log("periods asked", n[1], "paid", n[2]);
        console2.log("demands", n[3], "of them saturated", n[7]);
        console2.log("overdue sums", n[4], "kept sums", n[5]);
        console2.log("longest list of steps", n[6]);
    }
}
