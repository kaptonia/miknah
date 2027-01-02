// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Item, Amendment} from "../src/interfaces.sol";

/// ADV seat, round A3, scripts 2 to 4 as a game. One side of a live contract keeps to the standard's text and
/// does nothing clever: it answers what is asked of it within a day. Everyone else plays against it: the other
/// side, strangers, and judges who may walk out or fall silent at the worst second but give no false ruling
/// (what a ruling can take is the ladder both sides signed). The adversary moves between any two transactions of
/// the honest side, picks the second of every move at or beside a window's edge, moves its key, donates, credits,
/// sweeps, holds back the links the honest side signed and registers them when it likes.
///
/// What must hold at the end, in every play:
///   - an honest paying side is out no more than the dues of the term's periods, the standby fee over them, and
///     the fee row the terms have it fund for the other side;
///   - an honest serving side is in no less than the dues of every period of the term (and that row), its bond whole;
///   - nothing stays in the instance but what a judge has not yet taken.
abstract contract AdvA3GameBase is MiknahBase {
    uint32 internal constant P = 10 days;
    uint256 internal constant START = 10_000_000 ether;
    address internal constant STRANGER = address(0x57A6);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);

    Miknah internal inst;
    MiknahTerm internal tm;
    MiknahBench internal bn;
    bytes32 internal id;
    uint8 internal victim; // 0 the serving side is honest, 1 the paying side
    bool internal guildTrack;
    bool internal adv; // in advance
    bool internal honestJudges;
    address[2] internal key; // each side's key in office
    address[][2] internal held; // every address a side has held
    address[] internal members;
    bytes32[] internal words;
    uint256 internal rnd;
    uint256 internal nextKey;
    uint256[24] internal hits;
    uint256[6] internal botHits; // pays, files, contests, follows up; rulings, seats lapsed
    // the one link the honest side has signed and not seen registered
    Amendment internal pendingLink;
    bool internal linkOut;
    uint32 internal seq;
    bytes32 internal headH;
    uint256 internal lfAtEnd;
    uint8 internal rowBy; // who funded the serving side's row

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd)));
        return n == 0 ? 0 : rnd % n;
    }

    function _types() internal view returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        Rung[] memory a = new Rung[](3);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 7 ether, 1);
        cts[0] = ClaimType(0, 10 days, keccak256("unpaid"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[0] = rung(0, 0, 0, 0, 0, 0, 0);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 1);
        b[2] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[1] = ClaimType(1, 10 days, keccak256("failure"), 0, b);
        Rung[] memory c = new Rung[](3);
        c[0] = rung(0, 0, 0, 0, 0, 0, 0);
        c[1] = rung(0, 0, 1, 2500, 0, 0, 1);
        c[2] = rung(0, 0, 2, 10000, 0, 0, 1);
        cts[2] = ClaimType(0, 10 days, keccak256("breach"), 0, c);
        Rung[] memory d = new Rung[](2);
        d[0] = rung(0, 0, 0, 0, 0, 0, 0);
        d[1] = rung(0, 0, 0, 0, adv ? 10000 : 0, 3 ether, 1);
        cts[3] = ClaimType(1, 10 days, keccak256("prepaid"), 0, d);
    }

    function _setUpGame(uint256 seed, uint8 victim_) internal {
        rnd = seed;
        victim = victim_;
        guildTrack = _r(2) == 0;
        adv = _r(2) == 0;
        honestJudges = _r(3) == 0;
        nextKey = 0xC0DE0000;
        fundBoth();
        tok.mint(SERVING, START - 1_000_000 ether);
        tok.mint(PAYING, START - 1_000_000 ether);
        (key[0], key[1]) = (SERVING, PAYING);
        held[0].push(SERVING);
        held[0].push(SERVING_PAYOUT);
        held[1].push(PAYING);
        Q memory q = defaultQuote(_r(2) == 0);
        q.rulingWindow = 4 days;
        q.offerWindow = 2 days;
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
        t.offer.period = P;
        t.offer.dueOffset = 3 days;
        t.offer.inAdvance = adv;
        rowBy = uint8(_r(2));
        t.offer.servingRowBy = rowBy;
        t.offer.responseWindow = 3 days;
        t.offer.followUpWindow = 3 days;
        t.offer.claimTypes = _types();
        if (_r(2) == 0) t.offer.servingPayout = SERVING;
        inst = deployProxy(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        headH = t.offer.termsHash;
        // to the first acceptance
        for (uint256 i = 0; i < 6 && bn.status().phase == 1; i++) {
            if (bn.status().pendingDraw) {
                vm.roll(vm.getBlockNumber() + 1);
                inst.redraw(members, words);
            }
            if (bn.status().phase == 1) {
                uint64 seat = uint64(bn.status().seats - 1);
                address j = inst.seatOf(id, seat).judge;
                vm.prank(j, j);
                inst.accept(id, seat);
            }
        }
        require(bn.status().phase == 2, "live");
    }

    // ------------------------------------------------------------------ reading

    function _stopped(MiknahStore.Status memory s) internal view returns (bool) {
        return s.lastSet && vm.getBlockTimestamp() >= s.tStop;
    }

    function _now(MiknahStore.Status memory s) internal view returns (uint64) {
        return uint64((vm.getBlockTimestamp() - s.t0) / P);
    }

    function _claimant(uint8 ct) internal pure returns (uint8) {
        return ct % 2; // types 0, 2 the serving side's; 1, 3 the paying side's
    }

    function _wealth(uint8 side) internal view returns (uint256 w) {
        for (uint256 i = 0; i < held[side].length; i++) {
            w += tok.balanceOf(held[side][i]) + inst.owed(held[side][i], address(tok));
        }
    }

    // ------------------------------------------------------------------ the adversary

    function _try(address who, address to, bytes memory data) internal returns (bool ok) {
        vm.prank(who, who);
        (ok,) = to.call(data);
    }

    function _one(uint8 a, uint8 b) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        (ty[0], rg[0]) = (a, b);
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](1)));
    }

    /// Moves a side's key on, the adversary acting between the two calls where it is not its own move.
    function _move(uint8 side, bool between) internal {
        address to = vm.addr(++nextKey);
        address from = key[side];
        vm.prank(from);
        sbook.declare(to);
        if (between) _attack();
        vm.prank(to);
        tok.approve(address(logic), type(uint256).max);
        uint256 b = tok.balanceOf(from);
        vm.prank(from);
        tok.transfer(to, b);
        vm.prank(to);
        sbook.accede(from);
        key[side] = to;
        held[side].push(to);
    }

    function _attack() internal {
        MiknahStore.Status memory s = bn.status();
        uint8 foe = 1 - victim;
        address a = key[foe];
        uint256 k = _r(20);
        bool ok;
        uint64 c = uint64(_r(s.claims == 0 ? 1 : s.claims));
        if (k == 0 || k == 1) ok = _try(a, address(inst), _one(uint8(foe + 2 * _r(2)), uint8(1 + _r(2))));
        else if (k == 2) ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.followUp, (c, "")));
        else if (k == 3) ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        else if (k == 4) ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.contest, (c, "")));
        else if (k == 5) ok = _r(4) == 0 && _try(a, address(inst), abi.encodeCall(MiknahTerm.terminate, (foe, "")));
        else if (k == 6) ok = _try(STRANGER, address(inst), abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        else if (k == 7) {
            ok = _try(STRANGER, address(inst), abi.encodeCall(Miknah.advance, (id, uint64(_r(s.seats)))));
        } else if (k == 8) {
            uint8 side = uint8(_r(2));
            ok = _try(STRANGER, address(inst), abi.encodeCall(Miknah.sweep, (held[side][_r(held[side].length)], address(tok))));
        } else if (k == 9) {
            // the adversary settles a period past the paying side's own hand
            uint256 v = 101 ether + _r(3) * 50 ether;
            vm.prank(a);
            tok.transfer(address(inst), v);
            ok = _try(STRANGER, address(inst), abi.encodeCall(MiknahTerm.credit, (s.settled)));
        } else if (k == 10) {
            ok = foe == 1 && _r(2) == 0 && _try(a, address(inst), abi.encodeCall(MiknahTerm.pay, (s.settled)));
        } else if (k == 11) {
            if (_r(3) == 0 && held[foe].length < 6) {
                _move(foe, false);
                ok = true;
            }
        } else if (k == 12) {
            ok = _try(_r(2) == 0 ? STRANGER : a, address(inst), abi.encodeCall(MiknahTerm.release, ("", "")));
        } else if (k == 13) {
            ok = _judgeWalks(s);
        } else if (k == 14) {
            if (linkOut) {
                ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.register, (pendingLink, bytes(""), bytes(""))));
                if (ok) _linkIn();
            }
        } else if (k == 15) {
            ok = _try(STRANGER, address(inst), abi.encodeCall(Miknah.redraw, (members, words)));
        } else if (k == 16) {
            // the honest side's word, forged from the adversary's own hand
            ok = _forge(a, foe, c);
            assertFalse(ok, "an act of the honest side without it");
        } else if (k == 17) {
            ok = _judgeAccepts(s);
        } else {
            ok = _press(a, foe, s.claims);
        }
        if (ok) hits[k]++;
    }

    /// The adversary's next step in the claims under way: it contests the honest side's, it follows up its own.
    function _press(address a, uint8 foe, uint256 n) internal returns (bool ok) {
        for (uint64 i = 0; i < n && !ok; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            if (c.step == 1 && _claimant(c.ctype) == victim) {
                ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.contest, (i, "")));
            } else if (c.step == 2 && _claimant(c.ctype) == foe) {
                ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.followUp, (i, "")));
            }
        }
    }

    function _forge(address a, uint8 foe, uint64 c) internal returns (bool ok) {
        bytes memory bad = sign(0xBAD, keccak256("anything"));
        uint256 f = _r(5);
        MiknahStore.Status memory s = bn.status();
        // a claim answered by the wrong side, an empty slot for the other's word
        if (f == 0) ok = _try(a, address(inst), abi.encodeCall(MiknahTerm.terminate, (victim, _r(2) == 0 ? bytes("") : bad)));
        if (f == 1) ok = _try(a, address(inst), _one(uint8(victim + 2 * _r(2)), 1));
        if (f == 2 && s.claims != 0) {
            uint8 cl = _claimant(bn.claimOf(c).ctype);
            // the honest side's part of the claim: the answer where the adversary claims, the follow-up where it does
            ok = cl == foe
                ? _try(a, address(inst), abi.encodeCall(MiknahTerm.respondPay, (c, "")))
                    || _try(a, address(inst), abi.encodeCall(MiknahTerm.contest, (c, "")))
                : _try(a, address(inst), abi.encodeCall(MiknahTerm.followUp, (c, "")));
        }
        if (f == 3 && s.claims != 0) {
            ok = _try(
                a, address(inst), abi.encodeCall(MiknahTerm.settle, (c, 0, type(uint256).max, foe == 0 ? bytes("") : bad, foe == 1 ? bytes("") : bad))
            );
        }
        if (f == 4) ok = foe == 0 && _try(a, address(inst), abi.encodeCall(MiknahTerm.pay, (s.settled)));
    }

    /// A judge who will not serve leaves, by whichever of its seats.
    function _judgeWalks(MiknahStore.Status memory s) internal returns (bool) {
        if (honestJudges || s.standing == 0 || _r(3) != 0) return false;
        uint64 seat = uint64(s.seats - 1 - _r(s.seats < 4 ? s.seats : 4));
        address j = inst.seatOf(id, seat).judge;
        return _try(j, address(inst), abi.encodeCall(Miknah.resign, (id, seat, sha256(RESIGNATION), RESIGNATION)));
    }

    function _judgeAccepts(MiknahStore.Status memory s) internal returns (bool) {
        if (s.standing == 0) return false;
        address j = inst.seatOf(id, uint64(s.standing - 1)).judge;
        return _try(j, address(inst), abi.encodeCall(Miknah.accept, (id, uint64(s.standing - 1))));
    }

    // ------------------------------------------------------------------ links

    function _signLink() internal {
        MiknahStore.Status memory s = bn.status();
        if (linkOut || s.lastSet) return;
        (, , uint256 d,,) = bn.head();
        delete pendingLink;
        pendingLink.prev = headH;
        pendingLink.seq = seq + 1;
        pendingLink.items.push(Item(int256(1 ether + _r(20) * 1 ether), 1, 0, 0));
        if (_r(3) == 0) pendingLink.items.push(Item(int256(5 ether), 2, 3 days, 0));
        pendingLink.depositPeriods = 3;
        pendingLink.bond = 50 ether + _r(30) * 1 ether;
        pendingLink.notice = uint32(1 + _r(3));
        pendingLink.amendmentHash = keccak256(abi.encode("link", seq + 1, d));
        // the honest side's consent is on the logic under its recorded key: it holds after a move of its key
        bytes32 dg = verifier.digest(address(inst), verifier.hashAmendment(pendingLink));
        vm.prank(key[victim]);
        logic.consent(victim == 0 ? SERVING : PAYING, dg);
        linkOut = true;
    }

    function _linkIn() internal {
        headH = pendingLink.amendmentHash;
        seq = pendingLink.seq;
        linkOut = false;
    }

    // ------------------------------------------------------------------ the honest side

    /// One transaction of the honest side; the adversary may move right before it, in the same second.
    function _do(bytes memory data, string memory what) internal {
        if (_r(4) == 0) _attack();
        vm.prank(key[victim], key[victim]);
        (bool ok, bytes memory ret) = address(inst).call(data);
        if (!ok && bn.status().phase == 3) return;
        if (!ok && ret.length == 4 && bytes4(ret) == MiknahStore.NotOpen.selector) return; // the claim ended meanwhile
        if (!ok && ret.length == 4 && bytes4(ret) == MiknahStore.BadPeriod.selector) return; // the period was settled meanwhile
        if (!ok && ret.length == 4 && bytes4(ret) == MiknahStore.WrongPhase.selector && bn.status().lastSet) return; // notice was given meanwhile
        if (!ok) {
            console2.log(what);
            console2.logBytes(ret);
        }
        assertTrue(ok, what);
    }

    function _payUp(bool all) internal {
        for (uint256 g = 0; g < 40; g++) {
            MiknahStore.Status memory s = bn.status();
            if (s.phase != 2) return;
            uint64 to = _now(s);
            if (s.lastSet && s.lastPeriod < to) to = s.lastPeriod;
            if (s.settled > to) return;
            bool due = all || adv || vm.getBlockTimestamp() >= uint256(s.t0) + (uint256(s.settled) + 1) * P;
            if (!due) return;
            botHits[0]++;
            _do(abi.encodeCall(MiknahTerm.pay, (s.settled)), "the honest side pays");
        }
    }

    function _bot() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.phase != 2) return;
        if (_r(6) == 0 && held[victim].length < 6) _move(victim, true);
        if (_r(3) == 0) _signLink();
        if (bn.status().phase != 2) return;
        if (victim == 1) {
            s = bn.status();
            _payUp(s.openClaims != 0 || s.lastSet);
        } else {
            s = bn.status();
            (,,, bool filed,,) = bn.typeOf(0);
            (,, uint256 dueAt) = bn.dueOf(s.settled);
            bool unpaid = _stopped(s) ? s.settled <= s.lastPeriod : dueAt < vm.getBlockTimestamp() && (!s.lastSet || s.settled <= s.lastPeriod);
            if (!filed && unpaid) {
                botHits[1]++;
                _do(_one(0, 1), "the honest side files for its dues");
            }
        }
        uint256 n = bn.status().claims;
        for (uint64 i = 0; i < n; i++) {
            if (bn.status().phase != 2) return;
            MiknahStore.Claim memory c = bn.claimOf(i);
            uint8 cl = _claimant(c.ctype);
            if (cl != victim && c.step == 1) {
                if (victim == 1) _payUp(true);
                botHits[2]++;
                _do(abi.encodeCall(MiknahTerm.contest, (i, "")), "the honest side contests");
            }
            if (cl == victim && c.step == 2 && vm.getBlockTimestamp() <= c.followBy) {
                botHits[3]++;
                _do(abi.encodeCall(MiknahTerm.followUp, (i, "")), "the honest side follows up");
            }
            _try(STRANGER, address(inst), abi.encodeCall(MiknahTerm.advanceClaim, (i)));
        }
    }

    /// The bench's day: an honest judge rules what is due, true claims of the honest side as filed, every other at 0.
    function _benchDay() internal {
        MiknahStore.Status memory s = bn.status();
        if (s.phase != 2) return;
        if (s.pendingDraw) {
            vm.roll(vm.getBlockNumber() + 1);
            _try(STRANGER, address(inst), abi.encodeCall(Miknah.redraw, (members, words)));
            s = bn.status();
        }
        if (honestJudges || _r(2) == 0) _judgeAccepts(s);
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            if (c.step != 3 || c.seat == 0) continue;
            if (!honestJudges && _r(3) != 0) continue;
            address j = inst.seatOf(id, c.seat - 1).judge;
            uint64 rg = _claimant(c.ctype) == victim ? c.rung : 0;
            if (_try(j, address(inst), abi.encodeCall(Miknah.rule, (id, c.seat - 1, sha256(ENTRY), rg, ENTRY, "")))) botHits[4]++;
        }
        for (uint64 i = 0; i < s.seats; i++) {
            _try(STRANGER, address(inst), abi.encodeCall(Miknah.advance, (id, i)));
        }
    }

    /// A second the adversary likes, before the honest side's next turn at `limit`.
    function _edge(uint256 limit) internal {
        MiknahStore.Status memory s = bn.status();
        uint256 at;
        uint256 k = _r(6);
        if (k == 0) at = uint256(s.t0) + (uint256(_now(s)) + 1) * P;
        else if (k == 1 && s.lastSet) at = s.tStop;
        else if (k == 2 && s.lastSet) at = uint256(s.tStop) + 10 days + _r(2);
        else if (k == 3 && s.claims != 0) at = uint256(bn.claimOf(uint64(_r(s.claims))).respondBy) + _r(2);
        else if (k == 4 && s.claims != 0) at = uint256(bn.claimOf(uint64(_r(s.claims))).followBy) + _r(2);
        else at = vm.getBlockTimestamp() + _r(1 days);
        if (k == 0 && _r(2) == 0) at -= 1;
        if (at > vm.getBlockTimestamp() && at <= limit) {
            vm.warp(at);
            vm.roll(vm.getBlockNumber() + 1);
        }
    }

    function _play(uint256 days_) internal {
        uint256 stop = days_ / 2 + _r(days_ / 2);
        for (uint256 d = 0; d < 400; d++) {
            uint256 limit = vm.getBlockTimestamp() + 1 days;
            for (uint256 m = _r(5); m != 0; m--) {
                if (bn.status().phase != 2) break;
                lfAtEnd = bn.escrow().lf;
                if (_r(3) == 0) _edge(limit);
                _attack();
            }
            if (bn.status().phase != 2) break;
            lfAtEnd = bn.escrow().lf;
            _bot();
            if (bn.status().phase != 2) break;
            lfAtEnd = bn.escrow().lf;
            _benchDay();
            if (d >= stop && !bn.status().lastSet) {
                _do(abi.encodeCall(MiknahTerm.terminate, (victim, "")), "the honest side gives notice");
            }
            if (d > stop) {
                // the honest side releases as soon as it is due, itself alone
                _try(STRANGER, address(inst), abi.encodeCall(MiknahTerm.release, ("", "")));
            }
            if (bn.status().phase != 2) break;
            vm.warp(limit);
            vm.roll(vm.getBlockNumber() + 1);
        }
        assertEq(bn.status().phase, 3, "a contract the honest side alone can bring to its end");
        for (uint64 i = 0; i < bn.status().seats; i++) if (inst.seatOf(id, i).state == 4) botHits[5]++;
        for (uint8 side = 0; side < 2; side++) {
            for (uint256 i = 0; i < held[side].length; i++) inst.sweep(held[side][i], address(tok));
        }
    }

    function _dues() internal view returns (uint256 d, uint256 st) {
        MiknahStore.Status memory s = bn.status();
        for (uint64 n = 0; n <= s.lastPeriod; n++) {
            (uint256 a, uint256 b,) = bn.dueOf(n);
            d += a;
            st += b;
        }
    }

    function _emptyBut() internal view {
        uint256 left;
        MiknahStore.Status memory s = bn.status();
        address[] memory seen = new address[](s.seats);
        for (uint64 i = 0; i < s.seats; i++) {
            address j = inst.seatOf(id, i).judge;
            bool dup;
            for (uint256 k = 0; k < i; k++) if (seen[k] == j) dup = true;
            seen[i] = j;
            if (dup) continue;
            (, uint256 c) = inst.accountOf(j, address(tok));
            left += c;
        }
        assertEq(tok.balanceOf(address(inst)), left, "nothing stays but the judges' own");
    }
}

contract AdvA3GamePaying is AdvA3GameBase {
    function setUp() public {
        setUpBase();
    }

    function _round(uint256 seed) internal returns (uint256 slack) {
        _setUpGame(seed, 1);
        _play(60);
        (uint256 d, uint256 st) = _dues();
        uint256 w = _wealth(1);
        uint256 out = START > w ? START - w : 0; // what the adversary gave away may leave it ahead
        uint256 cap = d + st + (rowBy == 0 ? lfAtEnd : 0);
        assertLe(out, cap, "the honest paying side is out more than its dues, the standby fee and one row");
        _emptyBut();
        return cap - out;
    }

    function testFuzz_game_honestPaying(uint256 seed) public {
        _round(seed);
    }
}

contract AdvA3GameServing is AdvA3GameBase {
    function setUp() public {
        setUpBase();
    }

    function _round(uint256 seed) internal {
        _setUpGame(seed, 0);
        _play(60);
        (uint256 d,) = _dues();
        uint256 in_ = _wealth(0);
        assertGe(in_, START + d + (rowBy == 0 ? lfAtEnd : 0), "the honest serving side is in less than the dues of the term's periods");
        _emptyBut();
    }

    function testFuzz_game_honestServing(uint256 seed) public {
        _round(seed);
    }
}

/// How often each move of the adversary lands, over a fixed run of plays: the game is no walkover.
contract AdvA3GameReach is AdvA3GameBase {
    function setUp() public {
        setUpBase();
    }

    function test_game_reach() public {
        uint256[24] memory sum;
        uint256[6] memory bots;
        uint256[3] memory ends;
        uint256[2] memory exact;
        for (uint256 g = 0; g < 60; g++) {
            uint256 snap = vm.snapshotState();
            _setUpGame(uint256(keccak256(abi.encode("reach", g))), uint8(g % 2));
            _play(60);
            uint256[24] memory h = hits;
            uint256[6] memory b = botHits;
            uint8 term_ = bn.status().terminal;
            // the honest side's bound, met to the last unit: the paying side's from below, the serving side's from above
            (uint256 d, uint256 st) = _dues();
            uint256 row = rowBy == 0 ? lfAtEnd : 0;
            if (victim == 0 ? _wealth(0) == START + d + row : _wealth(1) + d + st + row == START) exact[victim]++;
            vm.revertToStateAndDelete(snap);
            for (uint256 i = 0; i < 24; i++) sum[i] += h[i];
            for (uint256 i = 0; i < 6; i++) bots[i] += b[i];
            ends[term_]++;
        }
        for (uint256 i = 0; i < 20; i++) console2.log("adversary's move, landed", i, sum[i]);
        for (uint256 i = 0; i < 6; i++) console2.log("honest acts, rulings, lapses", i, bots[i]);
        console2.log("released, no judge", ends[0], ends[1]);
        console2.log("plays that end on the bound itself: serving side, paying side", exact[0], exact[1]);
        assertTrue(sum[0] != 0 && sum[13] != 0 && sum[14] != 0 && ends[0] != 0 && ends[1] != 0);
    }
}
