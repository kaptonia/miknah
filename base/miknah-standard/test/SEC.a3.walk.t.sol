// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Offer, Candidate, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// SEC, round A3: a walk over one contract of random terms on either track, with both sides' records moving in
/// between, checked after every call: what the instance holds is its ledger and the strays sent to it, to the unit;
/// what it owes is owed to the addresses this walk knows; every pull names a recorded key and comes from that
/// side's fund as it reads at that call; a key that handed its record on never loses a unit. Then the contract is
/// brought to its end by strangers and clocks alone, and the last unit leaves it.
contract SECa3Walk is MiknahBase {
    address internal constant SF = address(0x5F01);
    address internal constant PF = address(0x7F01);
    address internal constant STRANGER = address(0x3001);
    address internal constant GUILD = address(0x6001);
    uint256 internal constant KEYS = 5;
    uint256 internal constant MEMBERS = 5;

    uint256 internal rng;
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal T;
    bytes internal quote;
    uint256 internal sAt; // which of a side's keys is in office
    uint256 internal pAt;
    address[] internal members;
    bytes32[] internal words;
    address[] internal holders;
    uint256 internal stray;
    uint256 internal onceSeen;
    // what each retired key held when it handed on
    mapping(address => uint256) internal floor_;
    // how often each action was taken, for the control
    uint256[32] internal done;
    bytes32 internal EH;
    bytes32 internal RH;

    function setUp() public {
        setUpBase();
        (EH, RH) = (sha256(ENTRY), sha256(RESIGNATION));
        for (uint256 i = 0; i < KEYS; i++) {
            _fund(_s(i));
            _fund(_p(i));
        }
        _fund(SF);
        _fund(PF);
        holders.push(SERVING_PAYOUT);
        for (uint256 i = 0; i < MEMBERS; i++) {
            members.push(address(uint160(0x1000 + i)));
            words.push(WORD);
        }
        vm.prank(SF);
        logic.acceptFunding(SERVING);
        vm.prank(PF);
        logic.acceptFunding(PAYING);
    }

    function _fund(address a) internal {
        tok.mint(a, 1e36);
        vm.prank(a);
        tok.approve(address(logic), type(uint256).max);
        holders.push(a);
    }

    function _spk(uint256 i) internal pure returns (uint256) {
        return i == 0 ? SERVING_PK : 0x51000 + i;
    }

    function _ppk(uint256 i) internal pure returns (uint256) {
        return i == 0 ? PAYING_PK : 0x91000 + i;
    }

    function _s(uint256 i) internal pure returns (address) {
        return vm.addr(_spk(i));
    }

    function _p(uint256 i) internal pure returns (address) {
        return vm.addr(_ppk(i));
    }

    function _r(uint256 n) internal returns (uint256) {
        rng = uint256(keccak256(abi.encode(rng)));
        return rng % n;
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(inst)).status();
    }

    function _amt(uint256 whole) internal returns (uint256) {
        return 1 + _r(whole * 1 ether); // odd units, so that every floor shows
    }

    // ------------------------------------------------------------------
    // the contract
    // ------------------------------------------------------------------

    function _open() internal {
        Q memory q = defaultQuote(_r(2) == 0);
        (q.premiumBps, q.feeBps) = (uint16(_r(1500)), uint16(_r(3000)));
        (q.feeFixed, q.feeMin) = (_r(2) * _amt(3), _r(2) * _amt(5));
        q.feeMax = _r(2) == 0 ? 0 : _amt(80);
        (q.rulingWindow, q.offerWindow) = (uint32(1 days + _r(20 days)), uint32(_r(4 days)));
        quote = encodeQuote(q);
        bool g = _r(2) == 0;
        ContractTerms memory t = g ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        Offer memory o = t.offer;
        o.fee = _amt(200);
        o.inAdvance = _r(2) == 0;
        o.period = uint32(1 days + _r(40 days));
        o.dueOffset = uint32(_r(10 days));
        o.depositPeriods = uint32(1 + _r(5));
        o.depositExtra = int256(_r(20 ether));
        o.bond = _amt(120);
        o.notice = uint32(1 + _r(3));
        o.servingRowBy = uint8(_r(2));
        (o.responseWindow, o.followUpWindow) = (uint32(_r(9 days)), uint32(_r(9 days)));
        uint256 pay_ = _r(3);
        o.servingPayout = pay_ == 0 ? SERVING : pay_ == 1 ? SERVING_PAYOUT : PF;
        if (_r(2) == 0) o.servingFund = SF;
        if (_r(2) == 0) t.payingFund = PF;
        o.claimTypes = _types(o.inAdvance);
        if (g) {
            bytes32 T_ = logic.PROXY_CODEHASH();
            vm.prank(GUILD, GUILD);
            pbook.engage(T_, members, words, WORD, uint64(vm.getBlockTimestamp() + 3650 days), address(0));
            vm.roll(vm.getBlockNumber() + 1);
        }
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        inst.init(t, quote, a, b, g ? members : new address[](0), g ? words : new bytes32[](0));
        _keep(t);
    }

    /// What the walk reads of the terms afterwards.
    function _keep(ContractTerms memory t) internal {
        T.offer.servingFund = t.offer.servingFund;
        T.payingFund = t.payingFund;
        T.offer.fee = t.offer.fee;
        T.offer.period = t.offer.period;
    }

    function _types(bool inAdvance) internal returns (ClaimType[] memory c) {
        c = new ClaimType[](4);
        Rung[] memory l = new Rung[](3);
        l[1] = rung(uint16(1 + _r(10000)), uint16(_r(10001)), 0, 0, 0, 0, uint8(_r(2)));
        l[2] = rung(10000, uint16(_r(10001)), uint32(_r(2)), 0, 0, _amt(2), uint8(_r(2)));
        c[0] = ClaimType(0, uint32(_r(30 days)), keccak256("dues"), uint8(_r(3)), l);
        l = new Rung[](3);
        l[1] = rung(0, 0, 0, uint16(1 + _r(10000)), 0, 0, uint8(_r(2)));
        l[2] = rung(0, 0, 1, 10000, 0, 0, uint8(_r(2)));
        c[1] = ClaimType(1, uint32(_r(30 days)), keccak256("service"), uint8(_r(3)), l);
        l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, 0, _amt(30), uint8(_r(2)));
        c[2] = ClaimType(0, uint32(_r(30 days)), keccak256("fixed"), uint8(_r(2)), l);
        l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, inAdvance ? uint16(1 + _r(10000)) : 0, inAdvance ? 0 : 1 ether, uint8(_r(2)));
        c[3] = ClaimType(1, uint32(_r(30 days)), keccak256("prepaid"), uint8(_r(2)), l);
    }

    // ------------------------------------------------------------------
    // the acts
    // ------------------------------------------------------------------

    function _call(address from, bytes memory data) internal returns (bool ok) {
        vm.prank(from, from);
        (ok,) = address(inst).call(data);
    }

    function _sig(bool serving, bytes32 h) internal view returns (bytes memory) {
        return sign(serving ? _spk(sAt) : _ppk(pAt), actionDigest(address(inst), h));
    }

    function _judgeOf(uint64 seat) internal view returns (address j) {
        j = inst.seatOf(id, seat).judge;
    }

    function _step(uint256 a) internal returns (bool ok) {
        MiknahStore.Status memory st = _st();
        address s = _s(sAt);
        address p = _p(pAt);
        uint64 c = st.claims == 0 ? 0 : uint64(_r(st.claims));
        uint64 k = st.seats == 0 ? 0 : uint64(st.seats - 1 - _r(st.seats < 4 ? st.seats : 4));
        if (a == 0) return _pass(_r(4) == 0 ? _r(2 * uint256(T.offer.period)) : _r(3 days));
        if (a == 1) return _call(p, abi.encodeCall(MiknahTerm.pay, (st.settled)));
        if (a == 2) return _creditIn(st);
        if (a == 3) {
            uint256 v = _amt(3);
            tok.mint(address(inst), v);
            stray += v;
            return true;
        }
        if (a == 4) return _amendment();
        if (a == 5) return _fileOne(s, p);
        if (a >= 6 && a <= 8) return _answer(a, c, st, s, p);
        if (a == 9) return _settle(c, st, s);
        if (a == 10) return _call(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        if (a == 11) {
            if (_r(6) != 0) return false;
            bool by = _r(2) == 0;
            return _call(by ? s : p, abi.encodeCall(MiknahTerm.terminate, (by ? 0 : 1, "")));
        }
        if (a == 12) {
            if (_r(30) != 0) return false;
            bytes32 h = keccak256(abi.encode(keccak256("Release()")));
            return _call(_r(2) == 0 ? s : p, abi.encodeCall(MiknahTerm.release, (_sig(true, h), _sig(false, h))));
        }
        if (a == 13) return _sweep(holders[_r(holders.length)]);
        if (a == 14) {
            vm.roll(vm.getBlockNumber() + (_r(12) == 0 ? 300 : 1));
            return _call(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
        }
        if (st.seats != 0) {
            if (a == 15 && st.standing != 0) {
                return _call(_judgeOf(uint64(st.standing - 1)), abi.encodeCall(IGaleedVenue.accept, (id, uint64(st.standing - 1))));
            }
            if (a == 16 && _r(4) == 0) return _call(_judgeOf(k), abi.encodeCall(IGaleedVenue.resign, (id, k, RH, RESIGNATION)));
            if (a == 17) return _call(_judgeOf(k), abi.encodeCall(IGaleedVenue.rule, (id, k, EH, uint64(_r(3)), ENTRY, "")));
            if (a == 18) return _call(STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, k)));
            if (a == 19) {
                address j = _judgeOf(k);
                return _call(j, abi.encodeCall(IGaleedVenue.withdraw, (address(tok), j, j)));
            }
        }
        if (a == 20) return _handOn();
        if (a == 21) return _call(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (onceSeen == 0 ? 0 : _r(onceSeen))));
        if (a == 22) return _call(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        return false;
    }

    function _pass(uint256 dt) internal returns (bool) {
        vm.warp(vm.getBlockTimestamp() + dt);
        vm.roll(vm.getBlockNumber() + 1 + dt / 1 hours);
        return true;
    }

    /// Someone's tokens for the running period, in one call: what the strays lack is sent, and the credit takes them.
    function _creditIn(MiknahStore.Status memory st) internal returns (bool ok) {
        if (st.phase != 2) return false;
        (uint256 d, uint256 sb,) = MiknahBench(address(inst)).dueOf(st.settled);
        bool stands = st.standing != 0 && inst.seatOf(id, uint64(st.standing - 1)).accepted != 0;
        uint256 need = d + (stands ? sb : 0);
        if (stray < need) {
            tok.mint(address(inst), need - stray);
            stray = need;
        }
        ok = _call(STRANGER, abi.encodeCall(MiknahTerm.credit, (st.settled)));
        if (ok) stray -= need;
    }

    function _amendment() internal returns (bool ok) {
        (bytes32 h, uint32 seq, uint256 dues_,,) = MiknahBench(address(inst)).head();
        Amendment memory a;
        (a.prev, a.seq, a.depositPeriods, a.notice) = (h, seq + 1, uint32(1 + _r(5)), uint32(1 + _r(3)));
        (a.depositExtra, a.bond) = (int256(_r(10 ether)), _amt(150));
        a.amendmentHash = keccak256(abi.encode(h, seq));
        a.items = new Item[](_r(4));
        for (uint256 i = 0; i < a.items.length; i++) {
            uint256 f = _r(3);
            int256 v = int256(_amt(20));
            if (f != 2 && _r(2) == 0) v = -v;
            if (f == 1 && v < 0 && uint256(-v) > dues_ / 8) v = -v;
            a.items[i] = Item(v, uint8(f), f == 2 ? uint32(1 days + _r(60 days)) : 0, 0);
            if (f == 0 && _r(2) == 0) a.items[i].at = uint64(vm.getBlockTimestamp() + _r(20 days));
        }
        bytes32 d = verifier.hashAmendment(a);
        ok = _call(STRANGER, abi.encodeCall(MiknahTerm.register, (a, _sig(true, d), _sig(false, d))));
        if (ok) (,, onceSeen) = _onceCount();
    }

    function _onceCount() internal view returns (uint256 own, uint256 steps, uint256 once) {
        (MiknahStore.Own[] memory x, MiknahStore.Step[] memory y, MiknahStore.Once[] memory z) = MiknahBench(address(inst)).items();
        return (x.length, y.length, z.length);
    }

    function _fileOne(address s, address p) internal returns (bool) {
        if (_r(3) != 0) return false;
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        ty[0] = uint8(_r(4));
        ru[0] = uint8(1 + _r(ty[0] < 2 ? 2 : 1));
        bool bySelf = _r(2) == 0;
        bool serving = ty[0] % 2 == 0;
        if (!bySelf) sg[0] = _sig(serving, fileHash(ty[0], ru[0]));
        return _call(serving == bySelf ? s : p, abi.encodeCall(MiknahTerm.fileClaim, (ty, ru, sg)));
    }

    function _answer(uint256 a, uint64 c, MiknahStore.Status memory st, address s, address p) internal returns (bool) {
        if (st.claims == 0) return false;
        bool claimantServes = MiknahBench(address(inst)).claimOf(c).ctype % 2 == 0;
        if (a == 6) return _r(2) == 0 && _call(claimantServes ? p : s, abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        if (a == 7) return _call(claimantServes ? p : s, abi.encodeCall(MiknahTerm.contest, (c, "")));
        return _call(claimantServes ? s : p, abi.encodeCall(MiknahTerm.followUp, (c, "")));
    }

    function _settle(uint64 c, MiknahStore.Status memory st, address s) internal returns (bool) {
        if (st.claims == 0 || _r(3) != 0) return false;
        uint256 v = _r(MiknahBench(address(inst)).claimOf(c).demand + 1);
        uint256 e = vm.getBlockTimestamp();
        bytes32 h = settleHash(c, v, e);
        return _call(s, abi.encodeCall(MiknahTerm.settle, (c, v, e, "", _sig(false, h))));
    }

    function _sweep(address who) internal returns (bool ok) {
        ok = _call(STRANGER, abi.encodeCall(IMiknahSweep.sweep, (who, address(tok))));
        if (ok && _st().phase == 3) stray = 0;
    }

    function _handOn() internal returns (bool) {
        bool serving = _r(2) == 0;
        uint256 at = serving ? sAt : pAt;
        if (at + 1 == KEYS || _r(3) != 0) return false;
        address from = serving ? _s(at) : _p(at);
        address to = serving ? _s(at + 1) : _p(at + 1);
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        floor_[from] = tok.balanceOf(from);
        if (serving) sAt++;
        else pAt++;
        return true;
    }

    // ------------------------------------------------------------------
    // what holds after every call
    // ------------------------------------------------------------------

    function _check() internal {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        MiknahStore.Status memory st = _st();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertEq(tok.balanceOf(address(inst)), held + stray, "the ledger and the strays, to the unit");
        uint256 sum;
        for (uint256 i = 0; i < holders.length; i++) {
            sum += inst.owed(holders[i], address(tok));
        }
        for (uint256 i = 0; i < MEMBERS; i++) {
            (, uint256 c) = inst.accountOf(members[i], address(tok));
            sum += c;
        }
        (, uint256 cj) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(sum + cj, e.unpaid, "what is owed is owed to someone");
        sum = 0;
        uint256 open_;
        for (uint64 i = 0; i < st.claims; i++) {
            MiknahStore.Claim memory c = MiknahBench(address(inst)).claimOf(i);
            sum += c.lfRespondent + c.lfClaimant;
            if (c.step < 4) open_++;
        }
        assertEq(sum, e.locked, "locked on open claims");
        assertEq(open_, st.openClaims);
        if (st.phase == 3) assertEq(held, e.onceHeld + e.unpaid, "an ended contract holds no escrow");
        if (st.lastSet) assertLe(st.settled, uint256(st.lastPeriod) + 1);
        assertLe(st.paidThrough, st.settled);
        for (uint256 i = 0; i < sAt; i++) assertGe(tok.balanceOf(_s(i)), floor_[_s(i)], "a retired key loses nothing");
        for (uint256 i = 0; i < pAt; i++) assertGe(tok.balanceOf(_p(i)), floor_[_p(i)], "a retired key loses nothing");
        // every pull of the call
        address sf = T.offer.servingFund == SERVING ? _s(sAt) : T.offer.servingFund;
        address pf = T.payingFund == PAYING ? _p(pAt) : T.payingFund;
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] != MiknahStore.Pulled.selector) continue;
            assertEq(l[i].emitter, address(logic));
            address key = address(uint160(uint256(l[i].topics[1])));
            address fund = address(uint160(uint256(l[i].topics[2])));
            assertTrue((key == SERVING && fund == sf) || (key == PAYING && fund == pf), "a side's fund as it reads now");
            (address tk, address to,) = abi.decode(l[i].data, (address, address, uint256));
            assertTrue(tk == address(tok) && to == address(inst));
        }
    }

    // ------------------------------------------------------------------
    // the end, by strangers and clocks alone
    // ------------------------------------------------------------------

    function _finish() internal {
        for (uint256 round = 0; round < 120; round++) {
            MiknahStore.Status memory st = _st();
            if (st.phase == 3) break;
            _pass(45 days);
            if (st.pendingDraw) _call(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
            if (st.pendingDraw && st.phase == 1) _call(STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, 0)));
            // a draw armed long ago has lost its seed; the one it arms is drawn in the next block
            vm.roll(vm.getBlockNumber() + 1);
            if (_st().pendingDraw) _call(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
            st = _st();
            // the one thing a stranger cannot do: a term with no claim, no notice and a judge runs on
            if (st.phase == 2 && !st.lastSet) _call(_s(sAt), abi.encodeCall(MiknahTerm.terminate, (0, "")));
            for (uint64 k = st.seats > 8 ? uint64(st.seats - 8) : 0; k < st.seats; k++) {
                _call(STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, k)));
            }
            for (uint64 i = 0; i < st.claims; i++) _call(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)));
            _call(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
            _check();
        }
        assertEq(uint256(_st().phase), 3, "the contract ends");
        _pass(400 days);
        for (uint256 i = 0; i < onceSeen; i++) _call(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (i)));
        for (uint256 r = 0; r < 2; r++) {
            for (uint256 i = 0; i < holders.length; i++) _sweep(holders[i]);
        }
        for (uint256 i = 0; i <= MEMBERS; i++) {
            address j = i == MEMBERS ? JUDGE_A : members[i];
            _call(j, abi.encodeCall(IGaleedVenue.withdraw, (address(tok), j, j)));
        }
        _check();
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit leaves");
        assertTrue(logic.opened(address(inst)));
    }

    function _walk(uint256 seed, uint256 steps) internal {
        rng = seed;
        vm.recordLogs();
        _open();
        _check();
        for (uint256 i = 0; i < steps; i++) {
            uint256 a = _r(23);
            if (_step(a)) done[a]++;
            _check();
        }
        _finish();
    }

    function testFuzz_a3_walk(uint256 seed) public {
        _walk(seed, 50);
    }

    /// The control: over sixty walks every act of the list is taken at least once (the counts are logged).
    function test_a3_theWalkReachesEveryAct() public {
        uint256[32] memory total;
        for (uint256 n = 0; n < 60; n++) {
            uint256 snap = vm.snapshotState();
            _walk(uint256(keccak256(abi.encode("SEC a3", n))), 120);
            for (uint256 i = 0; i < 23; i++) total[i] += done[i];
            assertTrue(vm.revertToState(snap));
        }
        for (uint256 i = 0; i < 23; i++) {
            emit log_named_uint(vm.toString(i), total[i]);
            assertGt(total[i], 0, vm.toString(i));
        }
    }
}

interface IMiknahSweep {
    function sweep(address who, address token) external;
}
