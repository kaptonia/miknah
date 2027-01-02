// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4, scripts 2 to 4 as a game: the judge against everyone. Both sides' keys and every stranger
/// play together and mean the judge harm; the judge keeps to its own quote and its covenant, rules what is put to
/// it, and does nothing clever. After every move of the others, on the state it left:
///   - every ruling the judge owes can be given, at every rung up to the one filed, inside one transaction; it
///     credits what `outcomeOf` said, never less than the quote's least fee, and the judge can draw it at once;
///   - the judge can leave by its standing seat, inside one transaction, and draw what it earned;
///   - what stood to the judge's name has not shrunk, and no seat it answered in time stands lapsed.
/// At the end: every standby fee paid with a period that ran out while the judge stood by came to the judge, and
/// the only way one it stood by for went back is both sides' release inside the period.
contract AdvA4Judge is AdvA4Kit {
    uint32 internal constant P = 10 days;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);

    uint256 internal rnd;
    bool internal guildTrack;
    bool internal advance_;
    address[] internal members;
    bytes32[] internal words;
    uint256 internal nextKey;
    uint256[30] internal hits;
    uint256 internal rulesTried;
    uint256 internal leavesTried;
    uint256 internal worstRule;
    uint256 internal worstLeave;
    uint256 internal worstDraw;
    uint256 internal feesKept; // held standby fees that came to the judge who stood by
    uint256 internal feesBack; // and those that went back while a judge stood by
    uint256 internal walked;
    // before a move: the fee held, the judge who stands by, and what stands to its name
    uint256 internal heldWas;
    uint64 internal periodWas;
    address internal judgeWas;
    uint256 internal nameWas;
    mapping(address => uint256) internal credited; // the most seen to a judge's name, drawn sums counted

    function setUp() public {
        setUpBase();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "judge")));
        return n == 0 ? 0 : rnd % n;
    }

    function _claimTypes() internal view returns (ClaimType[] memory cts) {
        cts = new ClaimType[](5);
        Rung[] memory a = new Rung[](4);
        a[1] = rung(5000, 0, 0, 0, 0, 0, 0);
        a[2] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[3] = rung(10000, 10000, 3, 5000, 0, 7 ether, 1);
        cts[0] = ClaimType(0, 9 days, keccak256("unpaid"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 0);
        b[2] = rung(0, 0, 0, 10000, 0, type(uint256).max, 1);
        cts[1] = ClaimType(1, 9 days, keccak256("failure"), 0, b);
        Rung[] memory c = new Rung[](2);
        c[1] = rung(0, 0, type(uint32).max, 0, 0, 0, 1);
        cts[2] = ClaimType(0, 5 days, keccak256("breach"), 1, c);
        Rung[] memory d = new Rung[](2);
        d[1] = rung(0, 0, 0, 0, advance_ ? 10000 : 0, 1, 1);
        cts[3] = ClaimType(1, 5 days, keccak256("prepaid"), 0, d);
        Rung[] memory e = new Rung[](2);
        e[1] = rung(1, 0, 0, 0, 0, 0, 0);
        cts[4] = ClaimType(0, 5 days, keccak256("a sliver"), 0, e);
    }

    function _open(uint256 seed) internal {
        rnd = seed;
        guildTrack = _r(2) == 0;
        advance_ = _r(2) == 0;
        nextKey = 0xC0DE0000;
        fundBoth();
        tok.mint(SERVING, 1e60);
        tok.mint(PAYING, 1e60);
        Q memory q = defaultQuote(_r(2) == 0);
        (q.rulingWindow, q.offerWindow) = (4 days, 2 days);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t;
        if (guildTrack) {
            for (uint256 i = 0; i < 4; i++) {
                members.push(vm.addr(0x1000 + i));
                words.push(WORD);
            }
            bytes32 T = logic.PROXY_CODEHASH();
            vm.prank(GUILD);
            pbook.engage(T, members, words, bytes32(uint256(1)), uint64(vm.getBlockTimestamp() + 365 days), address(0));
            vm.roll(vm.getBlockNumber() + 1);
            t = guildTerms(GUILD, WORD, quote);
        } else {
            t = namedTerms(JUDGE_A, quote);
        }
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (P, 3 days, advance_);
        t.offer.servingRowBy = uint8(_r(2));
        (t.offer.responseWindow, t.offer.followUpWindow) = (3 days, 3 days);
        t.offer.claimTypes = _claimTypes();
        inst = deployProxy(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        (headH, seq) = (t.offer.termsHash, 0);
        (pk[0], pk[1]) = (SERVING_PK, PAYING_PK);
        for (uint256 i = 0; i < 4 && bn.status().phase == 1; i++) _bench();
        require(bn.status().phase == 2, "live");
    }

    // ------------------------------------------------------------------ the judge

    /// The judge's day: the draw is made, the offer taken, every ruling due is given.
    function _bench() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.pendingDraw) {
            vm.roll(vm.getBlockNumber() + 1);
            _as(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
            s = bn.status();
        }
        if (s.standing != 0) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, s.standing - 1);
            if (st.accepted == 0) _must(st.judge, abi.encodeCall(Miknah.accept, (id, s.standing - 1)), "the judge accepts");
        }
    }

    function _rulings() internal {
        uint256 n = bn.status().seats;
        for (uint64 i = 0; i < n; i++) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, i);
            if (st.state != 1) continue;
            _must(st.judge, _ruleData(i, uint64(_r(st.rungMax + 1))), "the judge rules");
            _note(st.judge);
        }
    }

    function _ruleData(uint64 seat, uint64 r) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.rule, (id, seat, sha256(ENTRY), r, ENTRY, ""));
    }

    function _note(address j) internal {
        (, uint256 c) = inst.accountOf(j, address(tok));
        uint256 all = c + tok.balanceOf(j);
        assertGe(all, credited[j], "what stood to the judge's name has not shrunk");
        credited[j] = all;
    }

    /// Everything the judge may do on this state is done on a copy of it.
    function _judgeCan() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.standing != 0) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, s.standing - 1);
            _note(st.judge);
            if (st.accepted != 0) _canLeave(st.judge, s.standing - 1);
        }
        for (uint64 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, i);
            assertTrue(st.state != 4, "a judge who answers in time has no seat lapsed");
            if (st.state == 1 && vm.getBlockTimestamp() <= st.windowEnd) {
                for (uint64 r = 0; r <= st.rungMax; r++) _canRule(i, r, st.judge);
            }
        }
    }

    function _canLeave(address j, uint64 seat) internal {
        uint256 snap = vm.snapshotState();
        (bool ok, uint256 g,) =
            _cold(j, abi.encodeCall(Miknah.resign, (id, seat, sha256(RESIGNATION), RESIGNATION)), TX_CAP);
        assertTrue(ok, "the judge can leave");
        assertEq(inst.seatOf(id, seat).state, 3);
        uint256 w = _canDraw(j);
        vm.revertToStateAndDelete(snap);
        if (w > worstDraw) worstDraw = w;
        leavesTried++;
        if (g > worstLeave) worstLeave = g;
    }

    function _canRule(uint64 seat, uint64 r, address j) internal {
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, seat, r, "");
        assertGe(o.rulingFee, 5 ether, "the quote's least fee");
        uint256 snap = vm.snapshotState();
        (bool ok, uint256 g, bytes memory ret) = _cold(j, _ruleData(seat, r), TX_CAP);
        if (!ok) emit log_named_bytes("rule", ret);
        assertTrue(ok, "the judge can rule every rung");
        IGaleedVenue.Seat memory st = inst.seatOf(id, seat);
        assertEq(st.state, 2);
        assertEq(st.rulingCredited, o.rulingFee, "what outcomeOf said");
        uint256 w = _canDraw(j);
        vm.revertToStateAndDelete(snap);
        if (w > worstDraw) worstDraw = w;
        rulesTried++;
        if (g > worstRule) worstRule = g;
    }

    function _canDraw(address j) internal returns (uint256 g) {
        (, uint256 c) = inst.accountOf(j, address(tok));
        if (c == 0) return 0;
        uint256 b = tok.balanceOf(j);
        bool ok;
        (ok, g,) = _cold(j, abi.encodeCall(Miknah.withdraw, (address(tok), j, j)), TX_CAP);
        assertTrue(ok, "the judge can draw");
        assertEq(tok.balanceOf(j) - b, c, "all of it");
    }

    // ------------------------------------------------------------------ everyone else

    function _link() internal returns (bool ok) {
        _newLink(uint32(_r(4)), int256(_r(3) * 1e24), 1 + _r(1e24), uint32(1 + _r(3)));
        (,, uint256 d,,) = bn.head();
        uint256 k = _r(6);
        if (k == 0) _item(-int256(d), 1, 0, 0); // the dues to nothing
        if (k == 1) _item(int256(1 + _r(3)), 1, 0, 0);
        if (k == 2) _item(int256(1 + _r(1e40)), 1, 0, 0);
        if (k == 3 && d > 1) _item(-int256(_r(d) + 1), 1, 0, 0);
        if (k == 4) _item(int256(1 + _r(1e22)), 2, uint32(1 + _r(30 days)), 0);
        if (k == 5) _item(_r(2) == 0 ? int256(1 ether) : -int256(1 ether), 0, 0, uint64(vm.getBlockTimestamp() + _r(30 days)));
        if (lk.depositPeriods == 0) lk.depositExtra = int256(uint256(2e45));
        (ok,) = _register();
    }

    function _act(address who, bytes memory data) internal returns (bool ok) {
        (ok,) = _as(who, data);
    }

    function _other(uint8 side, bytes32 h) internal view returns (bytes memory) {
        return sign(pk[side], actionDigest(address(inst), h));
    }

    function _harm() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.phase != 2) return;
        // half the time a case is carried on towards its ruling, half the time anything at all is done
        uint256 k = _r(2) == 0 ? 7 + _r(14) : _r(30);
        bool ok;
        uint64 c = uint64(_r(s.claims == 0 ? 1 : s.claims));
        if (k < 4) ok = _link();
        else if (k < 6) ok = _act(_p(), abi.encodeCall(MiknahTerm.pay, (s.settled)));
        else if (k == 6) ok = _credit(s.settled);
        else if (k < 11) ok = _file();
        else if (k < 16) ok = _press(s.claims, 1);
        else if (k < 21) ok = _press(s.claims, 2);
        else if (k == 21) ok = _r(3) == 0 && _act(_p(), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        else if (k == 22) ok = _r(3) == 0 && _act(_s(), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        else if (k == 23) ok = _r(3) == 0 && _settle(c);
        else if (k == 24) ok = _r(3) == 0 && _notice();
        else if (k == 25) ok = _moveKey(uint8(_r(2)));
        else if (k == 26) ok = _act(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        else if (k == 27) ok = _advance(uint64(_r(s.seats)));
        else ok = _r(3) == 0 && _release();
        if (ok) hits[k]++;
        _heldFee(k > 27);
    }

    function _notice() internal returns (bool) {
        return _act(_r(2) == 0 ? _s() : _p(), abi.encodeCall(MiknahTerm.terminate, (0, _other(0, keccak256(abi.encode(keccak256("Terminate()")))))));
    }

    function _credit(uint64 n) internal returns (bool) {
        (uint256 d, uint256 st,) = bn.dueOf(n);
        if (_r(2) == 0) d += st;
        vm.prank(_p());
        tok.transfer(address(inst), d);
        return _act(STRANGER, abi.encodeCall(MiknahTerm.credit, (n)));
    }

    /// `advance` never refuses: it counts where it moved the seat.
    function _advance(uint64 seat) internal returns (bool) {
        uint8 was = inst.seatOf(id, seat).state;
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, seat)), "advance");
        return inst.seatOf(id, seat).state != was;
    }

    function _file() internal returns (bool) {
        uint8 ty = uint8(_r(5));
        (,,, bool filed,, Rung[] memory l) = bn.typeOf(ty);
        return !filed && _act(ty == 1 || ty == 3 ? _p() : _s(), _fileData(ty, uint8(1 + _r(l.length - 1))));
    }

    /// The two sides carry a claim on: contested where it was filed, followed up where it was contested.
    function _press(uint256 n, uint8 step) internal returns (bool ok) {
        for (uint64 i = 0; i < n && !ok; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            if (c.step != step) continue;
            bool servingClaims = c.ctype != 1 && c.ctype != 3;
            address who = (step == 1) == servingClaims ? _p() : _s();
            ok = _act(who, step == 1 ? abi.encodeCall(MiknahTerm.contest, (i, "")) : abi.encodeCall(MiknahTerm.followUp, (i, "")));
        }
    }

    function _settle(uint64 c) internal returns (bool) {
        uint256 exp = vm.getBlockTimestamp();
        bytes memory sg = _other(0, settleHash(c, 1, exp));
        return _act(_p(), abi.encodeCall(MiknahTerm.settle, (c, 1, exp, sg, "")));
    }

    function _release() internal returns (bool) {
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        return _act(_p(), abi.encodeCall(MiknahTerm.release, (_other(0, h), "")))
            || _act(_s(), abi.encodeCall(MiknahTerm.release, ("", _other(1, h))));
    }

    function _moveKey(uint8 side) internal returns (bool) {
        uint256 to = ++nextKey;
        address from = vm.addr(pk[side]);
        vm.prank(from);
        sbook.declare(vm.addr(to));
        uint256 b = tok.balanceOf(from);
        vm.prank(from);
        tok.transfer(vm.addr(to), b);
        vm.startPrank(vm.addr(to));
        tok.approve(address(logic), type(uint256).max);
        sbook.accede(from);
        vm.stopPrank();
        pk[side] = to;
        return true;
    }

    function _name(address j) internal view returns (uint256) {
        (, uint256 c) = inst.accountOf(j, address(tok));
        return c + tok.balanceOf(j);
    }

    function _before() internal {
        (heldWas, periodWas) = (bn.escrow().standbyHeld, bn.status().heldPeriod);
        uint32 st = bn.status().standing;
        judgeWas = st != 0 && inst.seatOf(id, st - 1).accepted != 0 ? inst.seatOf(id, st - 1).judge : address(0);
        nameWas = judgeWas == address(0) ? 0 : _name(judgeWas);
    }

    /// Where a fee held for the judge who stands by has left the hold, it is the judge's; it goes back to the paying
    /// side by both sides' release and by no other move.
    function _heldFee(bool release) internal {
        if (heldWas == 0 || judgeWas == address(0)) return;
        if (bn.escrow().standbyHeld != 0 && bn.status().heldPeriod == periodWas) return; // held still
        if (_name(judgeWas) >= nameWas + heldWas) {
            feesKept++;
        } else {
            assertTrue(release && bn.status().phase == 3, "a held fee went back though a judge stood by");
            feesBack++;
        }
    }

    function _play(uint256 seed, uint256 moves) internal {
        _open(seed);
        for (uint256 i = 0; i < moves && bn.status().phase == 2; i++) {
            uint256 k = 1 + _r(4);
            for (uint256 j = 0; j < k; j++) {
                _before();
                _harm();
                _judgeCan();
            }
            // the judge answers the same day, and now and then goes
            _rulings();
            if (_r(12) == 0) _walk();
            _bench();
            _judgeCan();
            vm.warp(vm.getBlockTimestamp() + [uint256(1), 12, 1 days, 3 days, 3 days + 1][_r(5)]);
            vm.roll(vm.getBlockNumber() + 1);
        }
    }

    function _walk() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.phase != 2 || s.standing == 0) return;
        IGaleedVenue.Seat memory st = inst.seatOf(id, s.standing - 1);
        if (st.accepted == 0) return;
        (bool ok,) = _resign(st.judge, s.standing - 1);
        assertTrue(ok, "the judge goes");
        walked++;
    }

    function testFuzz_A4_theJudgeAgainstEveryone(uint256 seed) public {
        _play(seed, 25);
    }

    /// The plays do reach what they are for, and what the judge's dearest moves cost in them.
    function test_A4_judgeReach() public {
        uint256[38] memory t;
        for (uint256 i = 0; i < 100; i++) {
            uint256 snap = vm.snapshotState();
            _play(uint256(keccak256(abi.encode("bench", i))), 25);
            uint256[38] memory u = _tally();
            vm.revertToStateAndDelete(snap);
            for (uint256 j = 0; j < 35; j++) t[j] += u[j];
            for (uint256 j = 35; j < 38; j++) if (u[j] > t[j]) t[j] = u[j];
        }
        for (uint256 j = 0; j < 30; j++) emit log_named_uint(string.concat("move ", vm.toString(j)), t[j]);
        string[8] memory n = ["rulings tried", "leavings tried", "held fees to the judge", "held fees back by a release", "judges who left", "dearest rule", "dearest resign", "dearest withdraw"];
        for (uint256 j = 0; j < 8; j++) emit log_named_uint(n[j], t[30 + j]);
        assertTrue(t[30] > 100 && t[31] > 100 && t[32] != 0);
        assertLt(t[35], TX_CAP / 8);
        assertLt(t[36], TX_CAP / 8);
    }

    function _tally() internal view returns (uint256[38] memory t) {
        for (uint256 i = 0; i < 30; i++) t[i] = hits[i];
        (t[30], t[31], t[32], t[33], t[34]) = (rulesTried, leavesTried, feesKept, feesBack, walked);
        (t[35], t[36], t[37]) = (worstRule, worstLeave, worstDraw);
    }
}
