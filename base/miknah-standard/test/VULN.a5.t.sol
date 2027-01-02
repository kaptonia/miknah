// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V5Kit} from "./VULN.a5.kit.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A5, class 0: a figure fixed at one moment and carried to another. First the six ends of a
// claim measured one against the other and against section 8 worked out here, on states the contract has moved to since
// the claim was filed and the settlement signed.
// =====================================================================================================

/// The ruler: what a claim comes to on the state a call finds, from the views of single periods and from the test's own
/// record of what was paid, the contract's reading of runs of periods, `paidThrough` and `prepaidDone` left aside.
contract VULNa5Ruler is V5Kit {
    uint256 internal rnd;
    bool internal adv;
    ClaimType[] internal kept;
    mapping(uint256 => bool) internal paidN; // paid by hand or by credit
    bool internal paidLast; // the last period collected in full by a claim or out of the deposit
    bool internal counted_; // the prepaid part has been counted

    // the state a call finds, once what has fallen due on a contract with no judge is paid
    uint256 internal fU; // the unpaid dues
    uint256 internal fP; // the prepaid part
    uint256 internal fDep;
    bool internal fOpen; // periods left unsettled
    bool internal fLast; // the last period paid by then

    // before an act
    uint8[4] internal was;
    uint256[4] internal wouldPay;

    // reach
    uint256 internal looks;
    uint256 internal moved_; // looks at a claim worth less than its demand by now
    uint256 internal cut; // settlements that executed less than both sides wrote
    uint256 internal gone; // looks on a contract with no judge

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "a5 ruler")));
        return n == 0 ? 0 : rnd % n;
    }

    function _bps() internal returns (uint16) {
        return [uint16(0), 3333, 5000, 10000, 10000][_r(5)];
    }

    function _min(uint256 a, uint256 b) internal pure returns (uint256) {
        return a < b ? a : b;
    }

    function _makeTypes() internal {
        for (uint8 i = 0; i < 4; i++) {
            ClaimType storage c = kept.push();
            (c.claimant, c.claimWindow, c.classHash, c.noJudgeRung) = (i / 2, 30 days, keccak256(abi.encode("class", i)), uint8(_r(3)));
            c.ladder.push(rung(0, 0, 0, 0, 0, 0, 0));
            for (uint256 k = 0; k < 2; k++) {
                bool s = i < 2;
                c.ladder.push(
                    rung(s ? _bps() : 0, s && _r(2) == 0 ? _bps() : 0, uint32(_r(4) == 0 ? 1 : 0), _r(3) == 0 ? _bps() / 10 : 0,
                        !s && adv ? _bps() : 0, 1 + _r(20 ether), uint8(_r(2)))
                );
            }
        }
    }

    function openExt() external {
        adv = _r(2) == 0;
        _makeTypes();
        Q memory q = defaultQuote(true);
        (q.rulingWindow, q.premiumBps, q.feeBps) = (4 days, uint16(_r(300)), uint16(_r(800)));
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, uint32(_r(4 days)), adv);
        (t.offer.depositPeriods, t.offer.servingRowBy, t.offer.bond) = (uint32(1 + _r(9)), uint8(_r(2)), 1 ether + _r(700 ether));
        (t.offer.responseWindow, t.offer.followUpWindow) = (3 days, 3 days);
        t.offer.claimTypes = kept;
        _begin(t, quote);
    }

    // ---- the model: section 6 step 3 and section 8 on single periods

    function _find() internal {
        MiknahStore.Status memory s = _bn().status();
        uint256 n = s.settled;
        (fDep, fLast) = (_bn().escrow().deposit, paidLast);
        if (s.noJudge && s.phase == 2) {
            uint256 sum;
            for (; n <= s.lastPeriod; n++) {
                (uint256 d,, uint256 due) = _bn().dueOf(uint64(n));
                if (due >= vm.getBlockTimestamp()) break;
                sum += d;
            }
            if (n > s.settled) {
                if (sum <= fDep && n > s.lastPeriod) fLast = true;
                fDep -= _min(sum, fDep);
            }
        }
        (fU, fP, fOpen) = (0, 0, n <= s.lastPeriod);
        for (uint256 m = n; m <= s.lastPeriod; m++) {
            (uint256 d,,) = _bn().dueOf(uint64(m));
            fU += d;
        }
        if (adv && !counted_ && (fLast || paidN[s.lastPeriod]) && s.tStop < s.t0 + (uint256(s.lastPeriod) + 1) * 10 days) {
            (fP,,) = _bn().dueOf(s.lastPeriod);
        }
    }

    /// Rung `r` of claim `c` on the state `_find` read, bounded by the demand alone.
    function _worth(uint64 c, uint8 r) internal view returns (uint256 a) {
        MiknahStore.Claim memory k = _bn().claimOf(c);
        Rung storage g = kept[k.ctype].ladder[r];
        (,,, uint256 counted, uint32 notice) = _bn().head();
        a = fU * g.unpaidBps / 10000 + counted * notice * g.noticeBps / 10000 + counted * g.periods + fP * g.prepaidBps / 10000 + g.fixed_;
        a += (kept[k.ctype].claimant == 0 ? _bn().escrow().depositTarget : _bn().escrow().bondTarget) * g.escrowBps / 10000;
        a = _min(a, k.demand);
    }

    function _part(uint64 c) internal view returns (uint256) {
        return kept[_bn().claimOf(c).ctype].claimant == 0 ? fDep : _bn().escrow().bond;
    }

    function _claimant(uint64 c) internal view returns (address) {
        return kept[_bn().claimOf(c).ctype].claimant == 0 ? SERVING : PAYING;
    }

    function _respondent(uint64 c) internal view returns (address) {
        return kept[_bn().claimOf(c).ctype].claimant == 0 ? PAYING : SERVING;
    }

    // ---- one act of somebody's, and the record kept beside it

    function _note() internal {
        _find();
        uint256 n = _bn().status().claims;
        for (uint64 i = 0; i < n; i++) {
            was[i] = _bn().claimOf(i).step;
            if (was[i] < 4) wouldPay[i] = _worth(i, _bn().claimOf(i).rung);
        }
        for (uint256 i = n; i < 4; i++) was[i] = 0;
    }

    function _act(address who, bytes memory data) internal returns (bool ok) {
        _note();
        (ok,) = _send(who, data);
        if (!ok) return false;
        // the acts of the parties' side alone pay what fell due; the seats' acts are not tried once no seat is in flight
        paidLast = fLast;
        uint256 n = _bn().status().claims;
        for (uint64 i = 0; i < n; i++) {
            MiknahStore.Claim memory k = _bn().claimOf(i);
            if (was[i] == 0 || was[i] == 4 || k.step != 4) continue;
            Rung storage x = kept[k.ctype].ladder[k.ruledRung];
            Rung storage g = kept[k.ctype].ladder[k.rung];
            uint256 m = k.outcome == 1 ? wouldPay[i] : k.executed;
            if (x.unpaidBps == 10000 && m != 0 && fOpen && m >= fU) paidLast = true;
            if (g.prepaidBps != 0 || x.prepaidBps != 0) counted_ = true;
            if (g.unpaidBps != 0 || x.unpaidBps != 0) assertGt(_bn().status().settled, _bn().status().lastPeriod, "settled through the last");
        }
    }

    function _event() internal {
        MiknahStore.Status memory s = _bn().status();
        uint256 k = _r(13);
        uint64 c = uint64(_r(s.claims));
        if (k == 0) {
            if (_act(PAYING, abi.encodeCall(MiknahTerm.pay, (s.settled)))) paidN[_bn().status().settled - 1] = true;
        } else if (k == 1 && (!s.lastSet || s.settled <= s.lastPeriod) && vm.getBlockTimestamp() >= s.t0 + uint256(s.settled) * 10 days && !s.noJudge) {
            (uint256 d, uint256 f,) = _bn().dueOf(s.settled);
            tok.mint(address(inst), d + f);
            if (_act(STRANGER, abi.encodeCall(MiknahTerm.credit, (s.settled)))) paidN[s.settled] = true;
        } else if (k == 2 || k == 3) {
            uint8 ty = uint8(_r(4));
            _act(ty < 2 ? SERVING : PAYING, _file(ty, uint8(1 + _r(2))));
        } else if (k == 12 && !s.lastSet) {
            Amendment memory a = _link(int256(_r(60 ether)) - 25 ether, uint32(1 + _r(9)), 1 ether + _r(700 ether), uint32(1 + _r(2)));
            (, , uint256 now_,,) = _bn().head();
            if (_r(4) == 0) a.items[0] = Item(int256(1 + _r(40 ether)), 2, uint32(1 days + _r(20 days)), 0);
            else if (a.items.length == 1 && int256(now_) + a.items[0].amount <= 0) return;
            if (_act(STRANGER, _linkData(a))) (headH, seq) = (a.amendmentHash, a.seq);
        } else if (k == 11) {
            vm.warp(vm.getBlockTimestamp() + 1 + _r(4 days));
        } else if (s.claims != 0) {
            if (k == 4) _act(_respondent(c), abi.encodeCall(MiknahTerm.contest, (c, "")));
            if (k == 5) _act(_claimant(c), abi.encodeCall(MiknahTerm.followUp, (c, "")));
            if (k == 6) _act(_respondent(c), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
            if (k == 7 && _bn().claimOf(c).seat != 0) _act(JUDGE_A, _rule(_bn().claimOf(c).seat - 1, uint64(_r(3))));
            if (k == 8) _act(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
            if (k == 9) _act(_r(2) == 0 ? SERVING : PAYING, _paper(c, _r(_bn().claimOf(c).demand + 1), MAX));
            if (k == 10 && _r(5) == 0 && !s.noJudge) {
                _note();
                _send(JUDGE_A, _resign(0));
            }
        }
    }

    // ---- every end open to claim `c` at this second, each on its own copy of the state

    function _end(uint64 c, address who, bytes memory data, uint256 want, string memory why) internal {
        uint256 snap = vm.snapshotState();
        _must(who, data, why);
        assertEq(_bn().claimOf(c).executed, want, why);
        MiknahStore.Escrow memory e = _bn().escrow();
        if (_claimant(c) == SERVING) assertEq(e.deposit, fDep - want, why);
        vm.revertToStateAndDelete(snap);
    }

    function lookExt(uint64 c, uint256 some) external {
        _find();
        MiknahStore.Claim memory k = _bn().claimOf(c);
        bool judge = !_bn().status().noJudge;
        uint256 full = _worth(c, k.rung);
        uint256 want = _min(full, _part(c));
        looks++;
        if (!judge) gone++;
        if (full < k.demand) moved_++;
        // settled: at the whole demand, and at a figure below it
        _end(c, SERVING, _paper(c, k.demand, MAX), want, "settled at the demand");
        some = some % (k.demand + 1);
        if (some > want) cut++;
        _end(c, PAYING, _paper(c, some, MAX), _min(some, want), "settled at some figure");
        if (k.seat != 0) _asRuled(c, k);
        if (k.step == 1 && vm.getBlockTimestamp() <= k.respondBy) _asAnswered(c, k, full);
        if (k.step == 1) {
            uint256 snap = vm.snapshotState();
            vm.warp(uint256(k.respondBy) + 1);
            _find();
            want = _min(_worth(c, k.rung), _part(c));
            _end(c, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)), want, "executed on silence");
            vm.revertToStateAndDelete(snap);
        } else if (!judge && !(k.step == 2 && vm.getBlockTimestamp() > k.followBy)) {
            uint8 d = kept[k.ctype].noJudgeRung;
            if (d > k.rung) d = k.rung;
            _end(c, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)), _min(_worth(c, d), _part(c)), "at the default rung");
        }
        if (k.step == 2) {
            uint256 snap = vm.snapshotState();
            vm.warp(uint256(k.followBy) + 1);
            _find();
            _end(c, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)), 0, "lapsed");
            vm.revertToStateAndDelete(snap);
        }
    }

    function _asRuled(uint64 c, MiknahStore.Claim memory k) internal {
        uint256 side = kept[k.ctype].claimant;
        for (uint8 r = 0; r <= k.rung; r++) {
            uint256 want = _min(_worth(c, r), _part(c));
            assertEq(inst.outcomeOf(id, k.seat - 1, r, "").shares[side], want, "as reported before the ruling");
            if (k.step == 3 && vm.getBlockTimestamp() <= inst.seatOf(id, k.seat - 1).windowEnd) _end(c, JUDGE_A, _rule(k.seat - 1, r), want, "ruled");
        }
    }

    function _asAnswered(uint64 c, MiknahStore.Claim memory k, uint256 full) internal {
        address who = _respondent(c);
        uint256 snap = vm.snapshotState();
        uint256 had = tok.balanceOf(who);
        uint256 dep = _bn().escrow().deposit;
        _must(who, abi.encodeCall(MiknahTerm.respondPay, (c, "")), "respondPay");
        // what the row the respondent funded gave back stays in the instance: the fund moves by the payment alone
        assertEq(had - tok.balanceOf(who), full, "paid");
        assertEq(dep - _bn().escrow().deposit, dep - fDep, "out of the fund and not of the escrow");
        vm.revertToStateAndDelete(snap);
        if (_bn().status().noJudge) {
            uint8 d = kept[k.ctype].noJudgeRung;
            if (d > k.rung) d = k.rung;
            _end(c, who, abi.encodeCall(MiknahTerm.contest, (c, "")), _min(_worth(c, d), _part(c)), "contested with no judge");
        }
    }

    function playExt(uint256 seed) external {
        rnd = seed;
        this.openExt();
        vm.warp(vm.getBlockTimestamp() + _r(45 days));
        for (uint256 i = 0; i < 34; i++) {
            _event();
            uint256 n = _bn().status().claims;
            for (uint64 c = 0; c < n; c++) {
                if (_bn().claimOf(c).step < 4) this.lookExt(c, _r(MAX));
            }
        }
        // the test's record of a paid last period is the contract's
        MiknahStore.Status memory s = _bn().status();
        if (s.lastSet) assertEq(s.paidThrough > s.lastPeriod, paidLast || paidN[s.lastPeriod], "paid in full");
    }

    /// Whatever the contract has moved to since the filing and the signing, a settlement, an answer, a silence, each
    /// rung the judge may rule and the default rung all read one ruler; a missed follow-up moves nothing.
    function testFuzz_c0_safe_oneRulerForTheSixEnds(uint256 seed) public {
        this.playExt(seed);
    }

    function test_c0_safe_oneRuler_reach() public {
        uint256[4] memory sum;
        for (uint256 i = 0; i < 40; i++) {
            uint256 snap = vm.snapshotState();
            this.playExt(uint256(keccak256(abi.encode("a5", i))));
            uint256[4] memory x = [looks, moved_, cut, gone];
            vm.revertToStateAndDelete(snap);
            for (uint256 k = 0; k < 4; k++) sum[k] += x[k];
        }
        emit log_named_uint("claims looked at", sum[0]);
        emit log_named_uint("  worth less than their demand by then", sum[1]);
        emit log_named_uint("  settled at less than both sides wrote", sum[2]);
        emit log_named_uint("  with no judge", sum[3]);
        assertTrue(sum[1] > 40 && sum[2] > 40 && sum[3] > 20);
    }
}
