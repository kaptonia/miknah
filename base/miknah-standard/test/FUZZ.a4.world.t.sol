// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A plain token whose balances are set from outside and stop at 2^256 - 1, so that a contract of any dues can be
/// funded; it can refuse to pay an address.
contract A4Coin {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public refused;

    event Transfer(address indexed from, address indexed to, uint256 value);

    function set(address who, uint256 v) external {
        balanceOf[who] = v;
    }

    function refuse(address who, bool b) external {
        refused[who] = b;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        _move(msg.sender, to, v);
        return true;
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        require(allowance[from][msg.sender] >= v, "allowance");
        _move(from, to, v);
        return true;
    }

    function _move(address from, address to, uint256 v) internal {
        require(!refused[to], "refused");
        balanceOf[from] -= v;
        unchecked {
            uint256 c = balanceOf[to] + v;
            balanceOf[to] = c < v ? type(uint256).max : c;
        }
        emit Transfer(from, to, v);
    }
}

/// Where the layout keeps what the tests read by slot, by the compiler's own word. The slot after `_opened` is the
/// sums' in the present layout, and nobody's in the one before it.
contract A4Slots is MiknahStore {
    function slots() external pure returns (uint256 steps_, uint256 sums_) {
        assembly ("memory-safe") {
            steps_ := _steps.slot
            sums_ := add(_opened.slot, 1)
        }
    }
}

/// Contracts that live by their amendments: a link registered in most periods, the dues moved through every size a word
/// has, the period between twelve seconds and years, and in between and after it the claims, the notice, the judge's
/// leaving, the overdue dues, the sweep and the release. Every act passes through `_go`, which the runs built on this
/// world fill in: what stands here only chooses the acts.
abstract contract A4World is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000a40);
    address internal constant ANYONE = address(0x3000000000000000000000000000000000000a40);
    bytes32 internal constant ROSTER = keccak256("roster");

    struct C {
        Miknah m;
        bytes32 id;
        uint32 period;
        bool guildTrack;
        bool adv;
        uint8 regime;
        bool pays; // the paying side pays as it goes; otherwise the dues stand unpaid
        uint256 goal; // links it takes before the parties turn to anything else
        uint256 links;
        uint256 owns;
    }

    C[] internal cs;
    A4Coin internal coin;
    address[] internal members;
    bytes32[] internal words;
    uint256 internal goalMode; // 0 tens to hundreds of links, 1 thousands
    uint256 internal most = 3;

    function _setUpWorld() internal {
        setUpBase();
        coin = new A4Coin();
        for (uint256 i = 0; i < 4; i++) {
            members.push(address(uint160(0xA400000000000000000000000000000000A01 + i)));
            words.push(WORD);
        }
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, ROSTER, type(uint64).max, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        vm.prank(SERVING);
        coin.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        coin.approve(address(logic), type(uint256).max);
    }

    // ------------------------------------------------------------------ the hook

    /// One act on contract `k`, by `who`.
    function _go(uint256 k, string memory name, address who, bytes memory data) internal virtual returns (bool ok);

    // ------------------------------------------------------------------ small things

    function _h(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _pick8(uint256 r, uint256[8] memory xs) internal pure returns (uint256) {
        return xs[r % 8];
    }

    function _vw(uint256 k) internal view returns (MiknahBench) {
        return MiknahBench(address(cs[k].m));
    }

    function _status(uint256 k) internal view returns (MiknahStore.Status memory) {
        return _vw(k).status();
    }

    /// Both sides' purses full again, so that no act fails for want of a balance the run ran down.
    function _fill() internal {
        coin.set(SERVING, type(uint256).max);
        coin.set(PAYING, type(uint256).max);
    }

    // ------------------------------------------------------------------ the dues

    /// The dues a contract of regime `g` moves to: small and often zero; ordinary; around 2^128; at the top of the word;
    /// anywhere; high with room beside them.
    function _dues(uint256 g, uint256 r) internal pure returns (uint256) {
        uint256 s = (r >> 16) % 5;
        uint256 e = r >> 64;
        if (g == 4) g = (r >> 8) % 4;
        if (g == 0) return s == 0 ? 0 : 1 + e % 1000;
        if (g == 1) return s == 0 ? 1 : 1e18 * (e % 200) + (e >> 100) % 3;
        if (g == 2) {
            if (s == 0) return (uint256(1) << 128) - 1;
            if (s == 1) return uint256(1) << 128;
            if (s == 2) return (uint256(1) << 128) + e % 1000;
            if (s == 3) return (uint256(1) << 127) + (e >> 80);
            return (uint256(1) << 192) - 1 + e % 3;
        }
        if (g == 3) {
            if (s == 0) return type(uint256).max;
            if (s == 1) return type(uint256).max - e % 1000;
            if (s == 2) return uint256(1) << 255;
            if (s == 3) return (uint256(1) << 255) - 1 - e % 3;
            return type(uint256).max - (uint256(1) << (128 + e % 127));
        }
        return (uint256(1) << 250) + (e % (uint256(1) << 192)) * (uint256(1) << 58);
    }

    /// The dues and the bond stand in one balance: where the terms are in advance the bond is not zero, and the dues leave
    /// it room; in arrears a contract whose dues reach the top of the word has no bond.
    function _within(uint256 g, bool adv, uint256 d) internal pure returns (uint256) {
        uint256 top = type(uint256).max - 2e20;
        return g > 2 && adv && d > top ? top - d % 7 : d;
    }

    function _bond(uint256 g, bool adv, uint256 r) internal pure returns (uint256) {
        return (g == 3 || g == 4) && !adv ? 0 : 1 + r % 1e20;
    }

    // ------------------------------------------------------------------ opening

    function _ladders(uint256 r, bool adv) internal pure returns (ClaimType[] memory c) {
        c = new ClaimType[](3);
        Rung[] memory a = new Rung[](4);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, uint8(r % 2));
        a[3] = rung(5000, 0, 2, 1000, 0, 3, 1);
        c[0] = ClaimType(0, uint32(_pick8(r >> 8, [uint256(30 days), 30 days, 0, 1, 365 days, 7 days, 60, type(uint32).max])), "a4 dues", uint8((r >> 16) % 4), a);
        Rung[] memory b = new Rung[](4);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 1);
        b[2] = rung(0, 0, 1, 0, adv ? 10000 : 0, 0, 0);
        b[3] = rung(0, 0, 0, 10000, 0, 1, 1);
        c[1] = ClaimType(1, uint32(_pick8(r >> 24, [uint256(30 days), 30 days, 0, 1, 365 days, 7 days, 60, type(uint32).max])), "a4 service", uint8((r >> 32) % 4), b);
        Rung[] memory d = new Rung[](2);
        d[1] = rung(3333, 0, 0, 0, 0, 0, 0);
        c[2] = ClaimType(0, 90 days, "a4 part of the dues", 1, d);
    }

    function _quoteOf(uint256 g, uint256 r) internal view returns (Q memory q) {
        q.token = address(coin);
        bool top = g == 3 || g == 4;
        q.premiumBps = top ? 0 : uint16(_pick8(r, [uint256(0), 1, 100, 100, 250, 9999, 10000, 500]));
        q.feeBps = top ? 0 : uint16(_pick8(r >> 8, [uint256(0), 1, 1000, 1000, 500, 9999, 10000, 50]));
        q.feeFixed = top ? 0 : (r >> 16) % 3;
        q.feeMax = top ? 0 : _pick8(r >> 24, [uint256(0), 0, 500e18, 1, 1e24, 0, 3e18, 1e19]);
        q.rulingWindow = uint32(_pick8(r >> 32, [uint256(14 days), 14 days, 0, 1, 1 days, 60, 7 days, 60]));
        q.offerWindow = 3 days;
        q.autoAccept = true;
    }

    function _terms(uint256 seed, uint256 g) internal returns (ContractTerms memory t, bytes memory quote) {
        quote = encodeQuote(_quoteOf(g, _h(seed, 1)));
        t = namedTerms(JUDGE_A, quote);
        Offer memory o = t.offer;
        uint256 r = _h(seed, 2);
        o.token = address(coin);
        o.period = uint32(_pick8(r, [uint256(12), 12, 60, 3600, 1 days, 30 days, 365 days, 1000 days]));
        o.inAdvance = (r >> 8) % 2 == 0;
        o.fee = _within(g, o.inAdvance, _dues(g, _h(seed, 3)));
        if (o.fee == 0) o.fee = 5;
        o.dueOffset = uint32((r >> 16) % 3 == 0 ? 0 : (r >> 24) % (2 * uint256(o.period)));
        o.depositPeriods = 1;
        o.bond = _bond(g, o.inAdvance, r >> 64);
        o.notice = uint32(1 + (r >> 72) % 4);
        o.servingRowBy = uint8((r >> 80) % 2);
        o.responseWindow = uint32(_pick8(r >> 88, [uint256(7 days), 7 days, 60, 0, 1 days, 12, 3600, 30 days]));
        o.followUpWindow = uint32(_pick8(r >> 96, [uint256(7 days), 7 days, 60, 0, 1 days, 12, 3600, 30 days]));
        o.claimTypes = _ladders(_h(seed, 4), o.inAdvance);
        o.expiry = vm.getBlockTimestamp() + 1 days;
    }

    function _open(uint256 seed) internal {
        uint256 r = _h(seed, 5);
        uint256 g = r % 6;
        (ContractTerms memory t, bytes memory quote) = _terms(seed, g);
        bool guild = (r >> 8) % 3 == 0;
        if (guild) t.offer.candidates[0] = Candidate(address(0), GUILD, WORD, keccak256(quote));
        C storage c = cs.push();
        c.period = t.offer.period;
        c.guildTrack = guild;
        c.adv = t.offer.inAdvance;
        c.regime = uint8(g);
        c.pays = (r >> 12) % 3 == 0;
        c.goal = goalMode == 1 ? 1200 + (r >> 16) % 2000 : _pick8(r >> 16, [uint256(6), 25, 50, 80, 120, 160, 220, 300]);
        c.m = deployProxy(t);
        (c.id,) = contractIdOf(t);
        _fill();
        bytes memory data = abi.encodeCall(
            Miknah.init,
            (t, quote, servingSig(t), payingSig(t), guild ? members : new address[](0), guild ? words : new bytes32[](0))
        );
        // what was refused is no contract
        if (!_go(cs.length - 1, "init", ANYONE, data)) {
            cs.pop();
        } else if (guild && (r >> 24) % 8 != 0) {
            _tick(12);
            _redraw(cs.length - 1);
        }
    }

    // ------------------------------------------------------------------ the clock

    function _tick(uint256 dt) internal {
        uint256 t = vm.getBlockTimestamp() + dt;
        if (t > type(uint64).max) return;
        vm.warp(t);
        vm.roll(vm.getBlockNumber() + 1 + dt % 3);
    }

    /// Mostly a period on; and the seconds where something turns.
    function _clock(uint256 k, uint256 r) internal {
        uint256 p = cs[k].period;
        uint256 w = r % 16;
        MiknahStore.Status memory s = _status(k);
        if (s.phase == 1) return _tick(12);
        if (goalMode == 1 && cs[k].links < cs[k].goal && w < 13) return _tick(w == 12 ? 0 : p);
        // once the term has stopped the claims' windows are what runs: mostly small moves
        if (s.phase == 2 && s.lastSet && vm.getBlockTimestamp() >= s.tStop && w < 13) return w < 11 ? _tick((r >> 8) % 6) : _tick((r >> 8) % 1 days);
        if (w < 8) return _tick(p);
        if (w < 10) return; // the same second, the same period
        if (w == 10) return _tick(p * (1 + (r >> 8) % 6));
        if (w == 11) return _tick((r >> 8) % p);
        if (w == 12) return _tick((r >> 8) % 64 == 0 ? p * ((r >> 16) % 4000) : p * 2 + 1);
        uint256 to;
        if (w == 13) to = uint256(s.t0) + (uint256(s.settled) + 1) * p;
        else if (s.claims != 0) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64((r >> 8) % s.claims));
            to = c.step == 1 ? c.respondBy : c.followBy;
        }
        to += (r >> 32) % 3;
        if (to > vm.getBlockTimestamp() + 1) _tick(to - 1 - vm.getBlockTimestamp());
        else _tick((r >> 40) % 3 days);
    }

    // ------------------------------------------------------------------ amendments

    /// The items that take the dues from `was` to `to`, one or, past what a signed word holds, two or three.
    function _toward(uint256 was, uint256 to) internal pure returns (Item[] memory it) {
        uint256 gap = to > was ? to - was : was - to;
        uint256 top = uint256(type(int256).max);
        uint256 n = gap == 0 ? 0 : (gap <= top ? 1 : (gap - top <= top ? 2 : 3));
        it = new Item[](n);
        for (uint256 i = 0; i < n; i++) {
            uint256 x = gap > top ? top : gap;
            gap -= x;
            it[i] = Item(to > was ? int256(x) : -int256(x), 1, 0, 0);
        }
    }

    function _with(Item[] memory a, Item memory b) internal pure returns (Item[] memory c) {
        c = new Item[](a.length + 1);
        for (uint256 i = 0; i < a.length; i++) c[i] = a[i];
        c[a.length] = b;
    }

    function _link(uint256 k, uint256 r) internal view returns (Amendment memory a) {
        (bytes32 h, uint32 seq, uint256 d,,) = _vw(k).head();
        uint256 g = cs[k].regime;
        a.prev = h;
        a.seq = seq + 1;
        a.items = _toward(d, _within(g, cs[k].adv, _dues(g, _h(r, 1))));
        a.depositPeriods = g < 2 ? uint32(1 + (r >> 8) % 3) : 1;
        a.depositExtra = g < 2 ? int256((r >> 16) % 3) : int256(0);
        a.bond = _bond(g, cs[k].adv, r >> 24);
        a.notice = uint32(1 + (r >> 32) % 4);
        a.amendmentHash = keccak256(abi.encode("a4 link", r));
        uint256 p = cs[k].period;
        if ((r >> 40) % (g < 3 ? 12 : 90) == 0 && (g < 3 || goalMode == 0) && cs[k].owns < 16) {
            uint256 per = _pick8(r >> 48, [p, p / 2 + 1, p * 2, 7 days, p / 3 + 1, p, 30 days, 1]);
            if (per > type(uint32).max) per = type(uint32).max;
            uint256 v = (r >> 56) % 9 == 0 ? _dues(g, _h(r, 2)) >> 3 : _dues(0, _h(r, 2));
            a.items = _with(a.items, Item(int256(v == 0 ? 1 : v), 2, uint32(per), 0));
        }
        if ((r >> 64) % 14 == 0) {
            int256 v = int256(1 + (r >> 72) % 1000);
            uint64 at = (r >> 88) % 2 == 0 ? 0 : uint64(vm.getBlockTimestamp() + (r >> 96) % (3 * p));
            a.items = _with(a.items, Item((r >> 89) % 2 == 0 ? v : -v, 0, 0, at));
        }
    }

    function _register(uint256 k, uint256 r) internal {
        Amendment memory a = _link(k, r);
        uint256 odd = (r >> 200) % 60;
        if (odd == 0) a.seq++;
        if (odd == 1) a.prev = "elsewhere";
        if (odd == 2) a.depositPeriods = 0;
        bytes memory sp = sign(PAYING_PK, verifier.digest(address(cs[k].m), verifier.hashAmendment(a)));
        _fill();
        uint256 owns;
        for (uint256 i = 0; i < a.items.length; i++) if (a.items[i].form == 2) owns++;
        if (_go(k, _when(k), SERVING, abi.encodeCall(MiknahTerm.register, (a, "", sp)))) {
            cs[k].links++;
            cs[k].owns += owns;
        }
    }

    /// What stood when the link was sent, for the tallies.
    function _when(uint256 k) internal view returns (string memory) {
        MiknahStore.Status memory s = _status(k);
        if (s.pendingDraw) return "register, between two judges";
        if (s.openClaims != 0) return "register, a claim open";
        if (!s.lastSet) return "register";
        return vm.getBlockTimestamp() < s.tStop ? "register, notice given" : "register, the term stopped";
    }

    // ------------------------------------------------------------------ the other acts

    function _payNext(uint256 k) internal returns (bool) {
        _fill();
        return _go(k, "pay", PAYING, abi.encodeCall(MiknahTerm.pay, (_status(k).settled)));
    }

    /// The next period's dues and its fee sent in, or now and then one less, and credited by anybody.
    function _creditNext(uint256 k, uint256 r) internal {
        uint64 n = _status(k).settled;
        (uint256 d, uint256 f,) = _vw(k).dueOf(n);
        address a = address(cs[k].m);
        uint256 has = coin.balanceOf(a);
        unchecked {
            uint256 v = d + f;
            if (v >= d && has + v >= has) coin.set(a, has + v - (r % 5 == 0 && v != 0 ? 1 : 0));
        }
        _go(k, "credit", ANYONE, abi.encodeCall(MiknahTerm.credit, (n)));
    }

    function _keyOf(uint8 side) internal view returns (address) {
        return side == 0 ? SERVING : PAYING;
    }

    function _file(uint256 k, uint256 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        ty[0] = uint8(r % 3);
        rg[0] = uint8(1 + (r >> 8) % (ty[0] == 2 ? 1 : 3));
        (uint8 claimant,,,,,) = _vw(k).typeOf(ty[0]);
        _go(k, "fileClaim", _keyOf(claimant), abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](1))));
    }

    /// The next step of a claim still open, by whoever it falls to.
    function _claimAct(uint256 k, uint256 r) internal {
        MiknahStore.Status memory s = _status(k);
        if (s.claims == 0) return _file(k, r);
        uint64 i = uint64(r % s.claims);
        MiknahStore.Claim memory c = _vw(k).claimOf(i);
        for (uint256 z = 0; z < s.claims && c.step == 4; z++) {
            i = uint64((uint256(i) + 1) % s.claims);
            c = _vw(k).claimOf(i);
        }
        if (c.step == 4) return r % 3 == 0 ? _file(k, r) : _release(k, false);
        (uint8 claimant,,,,,) = _vw(k).typeOf(c.ctype);
        uint256 w = (r >> 16) % 10;
        if (w == 0) return _settleAt(k, i, c.demand == 0 ? 0 : _h(r, 7) % c.demand);
        // a window that has run out leaves the claim to the clock, but for one try in five
        uint256 until = c.step == 1 ? c.respondBy : (c.step == 2 ? c.followBy : type(uint64).max);
        if (w == 1 || (w < 8 && vm.getBlockTimestamp() > until)) {
            _go(k, "advanceClaim", ANYONE, abi.encodeCall(MiknahTerm.advanceClaim, (i)));
            return;
        }
        _fill();
        if (c.step == 1) {
            address who = _keyOf(1 - claimant);
            if (w < 4) _go(k, "respondPay", who, abi.encodeCall(MiknahTerm.respondPay, (i, "")));
            else _go(k, "contest", who, abi.encodeCall(MiknahTerm.contest, (i, "")));
        } else if (c.step == 2) {
            _go(k, "followUp", _keyOf(claimant), abi.encodeCall(MiknahTerm.followUp, (i, "")));
        } else if (c.step == 3 && c.seat != 0) {
            if (vm.getBlockTimestamp() > cs[k].m.seatOf(cs[k].id, c.seat - 1).windowEnd) return _advance(k, c.seat - 1);
            _rule(k, c.seat - 1, uint64((r >> 24) % (uint256(c.rung) + 1)));
        } else {
            _go(k, "advanceClaim", ANYONE, abi.encodeCall(MiknahTerm.advanceClaim, (i)));
        }
    }

    function _settleAt(uint256 k, uint64 i, uint256 v) internal {
        uint256 until = vm.getBlockTimestamp();
        bytes memory sp = sign(PAYING_PK, actionDigest(address(cs[k].m), settleHash(i, v, until)));
        _go(k, "settle", SERVING, abi.encodeCall(MiknahTerm.settle, (i, v, until, "", sp)));
    }

    function _judgeOf(uint256 k, uint64 seat) internal view returns (address) {
        return cs[k].m.seatOf(cs[k].id, seat).judge;
    }

    function _rule(uint256 k, uint64 seat, uint64 rg) internal {
        _go(k, "rule", _judgeOf(k, seat), abi.encodeCall(Miknah.rule, (cs[k].id, seat, sha256(ENTRY), rg, ENTRY, "")));
    }

    function _resign(uint256 k, uint256 r) internal {
        MiknahStore.Status memory s = _status(k);
        if (s.standing == 0) return _sweep(k, r);
        uint64 seat = r % 2 == 0 ? s.standing - 1 : uint64(r % s.seats);
        _go(k, "resign", _judgeOf(k, seat), abi.encodeCall(Miknah.resign, (cs[k].id, seat, sha256(RESIGNATION), RESIGNATION)));
    }

    function _advance(uint256 k, uint256 r) internal {
        uint256 n = _status(k).seats;
        _go(k, "advance", ANYONE, abi.encodeCall(Miknah.advance, (cs[k].id, uint64(n == 0 ? 0 : r % n))));
    }

    function _redraw(uint256 k) internal {
        _go(k, "redraw", ANYONE, abi.encodeCall(Miknah.redraw, (members, words)));
    }

    function _sweep(uint256 k, uint256 r) internal {
        address who = [SERVING, PAYING, SERVING_PAYOUT, JUDGE_A][r % 4];
        _go(k, "sweep", ANYONE, abi.encodeCall(Miknah.sweep, (who, address(coin))));
    }

    function _release(uint256 k, bool both) internal {
        bytes memory sp;
        if (both) sp = sign(PAYING_PK, actionDigest(address(cs[k].m), keccak256(abi.encode(keccak256("Release()")))));
        _go(k, both ? "release by both" : "release", both ? SERVING : ANYONE, abi.encodeCall(MiknahTerm.release, ("", sp)));
    }

    function _terminate(uint256 k, uint8 by) internal {
        _go(k, "terminate", _keyOf(by), abi.encodeCall(MiknahTerm.terminate, (by, "")));
    }

    function _claimOnce(uint256 k, uint256 r) internal {
        _go(k, "claimOnce", ANYONE, abi.encodeCall(MiknahTerm.claimOnce, (r % 3)));
    }

    function _withdraw(uint256 k, uint256 r) internal {
        address j = cs[k].guildTrack ? members[r % 4] : JUDGE_A;
        address to = address(uint160(j) + 0x100);
        _go(k, "withdraw", j, abi.encodeCall(Miknah.withdraw, (address(coin), j, to)));
    }

    // ------------------------------------------------------------------ the walk

    /// One step: the clock first, more often than not, then one act.
    function _step(uint256 r) internal {
        if (cs.length == 0 || (cs.length < most && r % 128 == 0)) return _open(r);
        uint256 k = _h(r, 11) % cs.length;
        uint256 e = cs.length;
        // a contract that has ended is seldom asked again: another is opened in its place
        while (_status(k).phase == 3 && e != 0) {
            k = (k + 1) % cs.length;
            e--;
        }
        if (e == 0 && r % 8 != 0) {
            if (cs.length >= most) delete cs;
            return _open(r);
        }
        // the clock is one for all of them: a contract with a claim open goes first, its windows are short
        for (uint256 i = 0; i < cs.length && _h(r, 14) % 10 != 0; i++) if (_status(i).openClaims != 0) k = i;
        _clock(k, _h(r, 12));
        _act(k, _h(r, 13));
    }

    function _act(uint256 k, uint256 r) internal {
        MiknahStore.Status memory s = _status(k);
        uint256 w = r % 100;
        r >>= 8;
        if (w == 99) coin.refuse(SERVING_PAYOUT, r % 2 == 0);
        if (s.phase == 1 && vm.getBlockTimestamp() > s.drawDeadline) return _advance(k, 0);
        if (s.phase == 1 || (s.pendingDraw && w < 40)) return _redraw(k);
        if (s.phase == 3) return _ended(k, r, w);
        bool stopped = s.lastSet && vm.getBlockTimestamp() >= s.tStop;
        if (!stopped && (cs[k].links < cs[k].goal || w < 40)) return _running(k, r, cs[k].links < cs[k].goal);
        _turned(k, r, w, stopped);
    }

    function _ended(uint256 k, uint256 r, uint256 w) internal {
        if (w < 60) _sweep(k, r);
        else if (w < 80) _claimOnce(k, r);
        else if (w < 90) _withdraw(k, r);
        else _release(k, false);
    }

    /// While the contract still grows: links, and the dues paid now and then.
    function _running(uint256 k, uint256 r, bool young) internal {
        uint256 w = r % (young ? 1500 : 150);
        r >>= 16;
        if (young && goalMode == 1 && w < 2) return _register(k, r);
        if (w == 0) _resign(k, r);
        else if (w == 1) _terminate(k, uint8(r % 2));
        else if (w < 12) _sweep(k, r);
        else if (w < 24) _claimOnce(k, r);
        else if (w < 30) _withdraw(k, r);
        else if (w % 8 != 0) _register(k, r);
        else if (!cs[k].pays && w % 64 != 0) _register(k, r);
        else if (w % 16 != 0) for (uint256 i = 0; i <= r % 12 && _payNext(k); i++) {}
        else if (w % 32 != 0) _payNext(k);
        else _creditNext(k, r);
    }

    /// Grown, or stopped: everything else, the links now and then among it.
    function _turned(uint256 k, uint256 r, uint256 w, bool stopped) internal {
        if (!stopped && w < 12) _terminate(k, uint8(r % 2));
        else if (!stopped && w < 48) _register(k, r);
        else if (w < 48) _claimAct(k, r);
        else if (w < 58) _file(k, r);
        else if (w < 66) _payNext(k);
        else if (w < 72) _creditNext(k, r);
        else if (w < 76) _register(k, r);
        else if (w < 82) _resign(k, r);
        else if (w < 85) _terminate(k, uint8(r % 2));
        else if (w < 88) _advance(k, r);
        else if (w < 92) _sweep(k, r);
        else if (w < 94) _claimOnce(k, r);
        else if (w < 95) _withdraw(k, r);
        else if (w < 96) _release(k, true);
        else _release(k, false);
    }
}
