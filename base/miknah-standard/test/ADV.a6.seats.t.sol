// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A6, script 3: every line of play of one side with some of the guild's members in its pay, up to a
/// depth, against another side that answers at once and members who take the seat and rule the truth at once. Every
/// claim filed is false. What the careful side loses is what a bought member ruled or, with no judge left, what the
/// default rung it signed gives; a member who did his work is never on record as silent and has every fee he earned.
contract AdvA6Seats is AdvA6Kit {
    uint256 internal constant ACTS = 11;
    uint256 internal bought; // the members in the attacker's pay, a bit each
    bool internal serves; // the attacker serves
    uint256 internal i_;
    uint256 internal s0;
    uint256 internal p0;
    uint256 internal lines;
    uint256 internal worst; // the most the careful side lost on a line where a bought member ruled or no judge was left
    uint256 internal rulings; // the honest rulings given
    uint256 internal ends; // lines that ended with no judge
    mapping(address => uint256) internal ruled; // the honest rulings by member, on this line

    function setUp() public {
        _setUpKit(address(0));
    }

    function _claimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        for (uint256 k = 0; k < 4; k++) {
            Rung[] memory l = new Rung[](3);
            bool s = k < 2;
            l[1] = s ? rung(10000, 0, 0, 0, 0, 0, 1) : rung(0, 0, 0, 5000, 0, 0, 1);
            l[2] = k == 0 ? rung(10000, 10000, 0, 0, 0, 0, 1) : rung(0, 0, 0, s ? 6000 : 10000, 0, 0, 1);
            // the second type of each side is one whose sides wrote a default that pays
            cts[k] = ClaimType(s ? 0 : 1, 30 days, keccak256(abi.encode("type", k)), k == 1 ? 2 : (k == 3 ? 1 : 0), l);
        }
    }

    function _start(bool auto_, uint256 number) internal {
        Q memory q = defaultQuote(auto_);
        (q.rulingWindow, q.offerWindow) = (10 days, 3 days);
        bytes memory quote = encodeQuote(q);
        nonceCounter = number;
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        (t.offer.bond, t.offer.claimTypes) = (200 ether, _claimTypes());
        s0 = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT);
        p0 = tok.balanceOf(PAYING);
        i_ = _openCase(t, quote, SERVING_PK, PAYING_PK);
        _answer();
    }

    function _isBought(address j) internal view returns (bool) {
        for (uint256 k = 0; k < 4; k++) if (vm.addr(jpk[k]) == j) return bought >> k & 1 != 0;
        return false;
    }

    // ---- the careful side, the honest members, and dues paid the day a period begins ----

    function _answer() internal {
        for (uint256 r = 0; r < 12; r++) if (!this.roundX()) return;
        revert("the answers settle");
    }

    function roundX() external returns (bool moved) {
        MiknahStore.Status memory s = _st(i_);
        if (s.phase == 3) return false;
        if (s.pendingDraw) return _draw(i_);
        if (s.standing != 0 && !_isBought(_seatJudge(i_, s.standing - 1)) && _standing(i_) == address(0)) {
            _accept(i_);
            return true;
        }
        if (s.phase != 2) return false;
        if (_payDay(s)) return true;
        for (uint64 c = 0; c < s.claims; c++) if (_answerClaim(c)) return true;
    }

    function _payDay(MiknahStore.Status memory s) internal returns (bool ok) {
        if (s.lastSet && s.settled > s.lastPeriod) return false;
        if (vm.getBlockTimestamp() < uint256(s.t0) + uint256(s.settled) * PERIOD) return false;
        (ok,) = _as(i_, PAYING, abi.encodeCall(MiknahTerm.pay, (s.settled)));
    }

    function _answerClaim(uint64 c) internal returns (bool ok) {
        MiknahStore.Claim memory k = _bn(i_).claimOf(c);
        if (k.step == 1) (ok,) = _as(i_, serves ? PAYING : SERVING, abi.encodeCall(MiknahTerm.contest, (c, "")));
        if (k.step == 3 && k.seat != 0) {
            address j = _seatJudge(i_, k.seat - 1);
            if (!_isBought(j)) {
                ok = _rule(i_, k.seat - 1, 0);
                if (ok) ruled[j]++;
            }
        }
    }

    // ---- the attacker ----

    function _act(uint256 a) internal returns (bool ok) {
        address me = serves ? SERVING : PAYING;
        MiknahStore.Status memory s = _st(i_);
        if (a < 2) (ok,) = _as(i_, me, _file(serves ? uint8(a) : uint8(a + 2), 2));
        else if (a == 2) {
            for (uint64 c = 0; c < s.claims; c++) {
                (bool one,) = _as(i_, me, abi.encodeCall(MiknahTerm.followUp, (c, "")));
                ok = ok || one;
            }
        } else if (a == 3) {
            for (uint64 c = 0; c < s.claims; c++) {
                uint32 seat = _bn(i_).claimOf(c).seat;
                if (seat != 0 && _isBought(_seatJudge(i_, seat - 1)) && _rule(i_, seat - 1, 2)) return true;
            }
        } else if (a == 4 || a == 5) {
            if (s.standing == 0 || !_isBought(_seatJudge(i_, s.standing - 1))) return false;
            if (a == 5) return _resign(i_, s.standing - 1);
            if (_standing(i_) != address(0)) return false;
            (ok,) = _as(i_, _seatJudge(i_, s.standing - 1), abi.encodeCall(Miknah.accept, (cases[i_].id, s.standing - 1)));
        } else ok = _more(a, me, s);
    }

    function _more(uint256 a, address me, MiknahStore.Status memory s) internal returns (bool ok) {
        if (a == 6) (ok,) = _as(i_, me, abi.encodeCall(MiknahTerm.terminate, (serves ? 0 : 1, "")));
        else if (a == 7) {
            for (uint64 c = 0; c < s.claims; c++) {
                (bool one,) = _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
                ok = ok || one;
            }
        } else if (a == 8) {
            bytes32 h = keccak256(abi.encode(_st(i_), _es(i_)));
            for (uint64 k = 0; k < s.seats; k++) _as(i_, STRANGER, abi.encodeCall(Miknah.advance, (cases[i_].id, k)));
            ok = h != keccak256(abi.encode(_st(i_), _es(i_)));
        } else if (a == 9) {
            vm.warp(vm.getBlockTimestamp() + 3 days + 1); // past an offer
            vm.roll(vm.getBlockNumber() + 300);
            ok = true;
        } else {
            vm.warp(vm.getBlockTimestamp() + 10 days + 1); // past a response, a follow-up or a ruling
            vm.roll(vm.getBlockNumber() + 300);
            ok = true;
        }
    }

    // ---- the search ----

    function _walk(uint256 depth) internal {
        for (uint256 a = 0; a < ACTS; a++) {
            uint256 snap = vm.snapshotState();
            (bool ok, uint256[4] memory n) = this.nodeX(a, depth);
            vm.revertToStateAndDelete(snap);
            if (!ok) continue;
            lines += n[0];
            if (n[1] > worst) worst = n[1];
            rulings += n[2];
            ends += n[3];
        }
    }

    function nodeX(uint256 a, uint256 depth) external returns (bool ok, uint256[4] memory n) {
        (lines, worst, rulings, ends) = (0, 0, 0, 0);
        ok = _act(a);
        if (!ok) return (false, n);
        _answer();
        if (depth > 1 && _st(i_).phase != 3) _walk(depth - 1);
        n = [lines + 1, worst, rulings, ends];
        uint256[3] memory m = this.scoreX();
        if (m[0] > n[1]) n[1] = m[0];
        n[2] += m[1];
        n[3] += m[2];
    }

    /// The line taken to its end by the careful side, the honest members and strangers, and reckoned.
    function scoreX() external returns (uint256[3] memory m) {
        for (uint256 k = 0; k < 20 && _st(i_).phase != 3; k++) {
            this.lastX();
            _answer();
        }
        assertEq(_st(i_).phase, 3, "it ends");
        _drain(i_);
        m = this.reckonX();
    }

    function lastX() external {
        MiknahStore.Status memory s = _st(i_);
        if (s.phase == 2 && !s.lastSet) _must(i_, PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
        vm.warp(vm.getBlockTimestamp() + 31 days);
        vm.roll(vm.getBlockNumber() + 2);
        for (uint64 c = 0; c < s.claims; c++) _as(i_, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        for (uint64 k = 0; k < s.seats; k++) _as(i_, STRANGER, abi.encodeCall(Miknah.advance, (cases[i_].id, k)));
        _as(i_, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
    }

    function reckonX() external view returns (uint256[3] memory m) {
        MiknahStore.Status memory s = _st(i_);
        uint256 excuse; // what bought rulings and signed defaults moved, with the fees of the bought rulings
        for (uint64 c = 0; c < s.claims; c++) {
            MiknahStore.Claim memory k = _bn(i_).claimOf(c);
            if (k.outcome == 3) excuse += k.executed + (k.ruledRung == 0 ? 0 : k.ruling);
            else if (k.outcome == 6) excuse += k.executed;
            else assertEq(k.executed, 0, "a claim answered moves nothing but by a ruling or a default");
        }
        m[2] = s.noJudge ? 1 : 0;
        m[0] = _loss(s, excuse);
        for (uint256 j = 0; j < 4; j++) m[1] += _member(s, vm.addr(jpk[j]));
    }

    /// What the careful side is out by beyond the dues of the term, the standby fee and the row it gave.
    function _loss(MiknahStore.Status memory s, uint256 excuse) internal view returns (uint256 lost) {
        uint256 d = s.terminal == 2 ? 0 : (uint256(s.lastPeriod) + 1) * 100 ether;
        uint256 row = s.terminal == 2 ? 0 : 30 ether;
        if (serves) {
            uint256 out = p0 - tok.balanceOf(PAYING);
            assertLe(out, d + d / 100 + row + excuse, "the paying side");
            if (out > d + row) lost = out - d - row;
        } else {
            uint256 has = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT);
            assertGe(has + excuse, s0 + d + row, "the serving side");
            if (has < s0 + d + row) lost = s0 + d + row - has;
        }
    }

    /// An honest member: no seat of his lapsed or resigned, a fee for every ruling he gave.
    function _member(MiknahStore.Status memory s, address j) internal view returns (uint256 n) {
        if (_isBought(j)) return 0;
        n = ruled[j];
        uint256 had;
        for (uint64 k = 0; k < s.seats; k++) {
            if (_seatJudge(i_, k) != j) continue;
            uint8 st = cases[i_].inst.seatOf(cases[i_].id, k).state;
            assertTrue(st != 3 && st != 4, "no silence and no leaving on his record");
            uint256 f = cases[i_].inst.seatOf(cases[i_].id, k).rulingCredited;
            had += f;
            // 200 on the first type, 180 on the second, 200 or 100 by the paying side: a tenth, no less than 5
            assertTrue(f == 0 || f >= 5 ether);
            if (st == 2) assertGt(f, 0, "every ruling is paid");
        }
        if (n != 0) assertGe(had, n * 5 ether, "each of them");
    }

    function _search(bool serves__, uint256 bought_, bool auto_, uint256 number, uint256 depth) internal returns (uint256[4] memory n) {
        uint256 snap = vm.snapshotState();
        n = this.searchX(serves__, bought_, auto_, number, depth);
        vm.revertToStateAndDelete(snap);
    }

    function searchX(bool serves__, uint256 bought_, bool auto_, uint256 number, uint256 depth) external returns (uint256[4] memory) {
        (serves, bought) = (serves__, bought_);
        _start(auto_, number);
        _walk(depth);
        return [lines, worst, rulings, ends];
    }

    /// Nobody bought: nothing lost on any line, by either side, with consent carried or not.
    function test_A6_seats_nobodyBought() public {
        uint256 d = vm.envOr("DEPTH", uint256(3));
        for (uint256 k = 0; k < 4; k++) {
            uint256[4] memory n = _search(k & 1 != 0, 0, k & 2 != 0, 700 + k, d);
            _say(k, n);
            // the standby fee of at most four periods is all a line can differ by
            assertLe(n[1], 4 ether, "nothing lost");
            assertEq(n[3], 0, "and a judge to the end");
        }
    }

    /// Three of the four bought, over several openings (each another order of the draws).
    function test_A6_seats_someBought() public {
        uint256 d = vm.envOr("DEPTH", uint256(3));
        for (uint256 k = 0; k < 8; k++) _say(k, _search(k & 1 != 0, 7 << (k & 1), k & 2 != 0, 800 + k, d));
    }

    /// All four bought: the most there is to buy is the ladders' tops and the defaults both sides wrote.
    function test_A6_seats_allBought() public {
        uint256 d = vm.envOr("DEPTH", uint256(3));
        for (uint256 k = 0; k < 2; k++) {
            uint256[4] memory n = _search(k == 0, 15, true, 900 + k, d);
            _say(k, n);
            assertGt(n[1], 0, "a bought bench rules for its buyer");
        }
    }

    /// Between two judges. A period stands unpaid, its claim is contested, the judge leaves; the claim goes on without
    /// a seat, the old one staying closed, and ends by either side's word as it would with a judge, nobody earning a
    /// fee; or it waits, and the judge who follows has a seat of his own, a whole ruling window and the fee.
    function test_A6_seats_betweenTwoJudges() public {
        Q memory q = defaultQuote(false);
        bytes memory quote = encodeQuote(q);
        i_ = _openCase(guildTerms(GUILD, WORD, quote), quote, SERVING_PK, PAYING_PK);
        assertTrue(_draw(i_));
        _accept(i_);
        address first = _standing(i_);
        _must(i_, SERVING, _file(0, 1), "file");
        _must(i_, PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        assertTrue(_resign(i_, 0));
        assertEq(_bn(i_).claimOf(0).seat, 0, "no seat while nobody sits");
        _must(i_, SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        assertEq(_seatState(1), 5, "the seat he left stays closed");
        uint256 snap = vm.snapshotState();
        bytes32 h = settleHash(0, 40 ether, type(uint256).max);
        _must(i_, SERVING, abi.encodeCall(MiknahTerm.settle, (0, 40 ether, type(uint256).max, _word(i_, SERVING_PK, h), _word(i_, PAYING_PK, h))), "settle");
        assertEq(_bn(i_).claimOf(0).executed, 40 ether);
        (,, uint256 toJudges) = _bn(i_).paidOut();
        assertEq(toJudges, 0, "nobody stood by");
        vm.revertToState(snap);
        assertTrue(_draw(i_));
        assertEq(_bn(i_).claimOf(0).seat, 0, "nor while the next one thinks");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _accept(i_);
        uint64 seat = _bn(i_).claimOf(0).seat - 1;
        assertTrue(_seatJudge(i_, seat) == _standing(i_) && _standing(i_) != first);
        assertEq(cases[i_].inst.seatOf(cases[i_].id, seat).windowEnd, vm.getBlockTimestamp() + q.rulingWindow, "a whole window");
        assertTrue(_rule(i_, seat, 1));
        assertEq(_bn(i_).claimOf(0).executed, 100 ether);
        (, uint256 had) = cases[i_].inst.accountOf(first, address(tok));
        assertEq(had, 0, "the one who left has none of it");
        (, had) = cases[i_].inst.accountOf(_standing(i_), address(tok));
        assertEq(had, 10 ether + 1 ether, "the fee of the claim, and the standby fee of the period it wrote off");
    }

    function _seatState(uint64 k) internal view returns (uint8) {
        return cases[i_].inst.seatOf(cases[i_].id, k).state;
    }

    function _say(uint256 k, uint256[4] memory n) internal {
        emit log_named_uint("opening", k);
        emit log_named_uint("  lines", n[0]);
        emit log_named_decimal_uint("  the careful side's worst", n[1], 18);
        emit log_named_uint("  honest rulings", n[2]);
        emit log_named_uint("  ended with no judge", n[3]);
    }
}
