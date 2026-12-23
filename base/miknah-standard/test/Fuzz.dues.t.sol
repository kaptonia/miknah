// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";

/// An independent reference model of standard s7 and s8, against the contract's public views: the base dues in
/// force in each period (one step per registration, from the period after the one running), the units of every
/// own-period item counted one by one (under payment in arrears each at the end of each of its own periods,
/// under payment in advance at the start), `dueOf(n)` for every period, `head()`'s dues counted, and the demand
/// of a claim of each side (`claimOf`), its six parts read from the reference and summed. The model is built
/// here from the standard's text and never from the contract's internal functions (`_duesOf`, `_unitsThrough`,
/// `_rungAmount`), which it tests through `dueOf`, `head` and `claimOf`.
contract FuzzDues is MiknahBase {
    struct OwnRef {
        uint256 amount;
        uint256 per;
        uint256 start;
    }

    struct StepRef {
        uint256 from;
        uint256 dues;
    }

    Miknah internal inst;
    uint256 internal P;
    bool internal adv;
    uint256 internal t0;
    StepRef[] internal steps;
    OwnRef[] internal own;
    uint256 internal ownSumRef;
    bytes32 internal headH;
    uint32 internal headSeq;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _ps(uint256 n) internal view returns (uint256) {
        return t0 + n * P;
    }

    /// The units of one item that fall due in period n, counted one at a time.
    function _unitsIn(OwnRef memory o, uint256 n) internal view returns (uint256 u) {
        uint256 a = _ps(n);
        uint256 b = _ps(n + 1);
        if (adv) {
            // at the start of each own period: start, start + per, ... in [a, b)
            for (uint256 t = o.start; t < b; t += o.per) if (t >= a) u++;
        } else {
            // at the end of each own period: start + per, start + 2 per, ... in (a, b]
            for (uint256 t = o.start + o.per; t <= b; t += o.per) if (t > a) u++;
        }
    }

    function _refDues(uint256 n) internal view returns (uint256 d) {
        for (uint256 i = 0; i < steps.length; i++) if (steps[i].from <= n) d = steps[i].dues;
        for (uint256 i = 0; i < own.length; i++) d += own[i].amount * _unitsIn(own[i], n);
    }

    function _types(bool inAdv, uint256 r) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        a[1] = Rung(uint16(r % 10001), uint16((r >> 16) % 10001), uint32((r >> 32) % 4), uint16((r >> 48) % 10001), 0, (r >> 64) % 1e20, 0);
        if (a[1].unpaidBps == 0 && a[1].noticeBps == 0 && a[1].periods == 0 && a[1].escrowBps == 0 && a[1].fixed_ == 0) a[1].fixed_ = 1;
        cts[0] = ClaimType(0, 30 days, keccak256("serving"), 1, a);
        Rung[] memory b = new Rung[](2);
        b[1] = Rung(0, 0, uint32((r >> 100) % 4), uint16((r >> 116) % 10001), inAdv ? uint16((r >> 132) % 10001) : 0, (r >> 148) % 1e20, 1);
        if (b[1].periods == 0 && b[1].escrowBps == 0 && b[1].prepaidBps == 0 && b[1].fixed_ == 0) b[1].fixed_ = 1;
        cts[1] = ClaimType(1, 30 days, keccak256("paying"), 1, b);
    }

    function _open(uint256 seed) internal returns (ContractTerms memory t) {
        uint32[5] memory periods = [uint32(30 days), 7 days, 1 days, 3600, 61];
        P = periods[seed % 5];
        adv = (seed >> 8) % 2 == 0;
        Q memory q = defaultQuote(true);
        q.premiumBps = uint16((seed >> 16) % 10001);
        bytes memory quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        t.offer.period = uint32(P);
        t.offer.inAdvance = adv;
        t.offer.dueOffset = uint32((seed >> 32) % (2 * P));
        t.offer.claimTypes = _types(adv, uint256(keccak256(abi.encode(seed, "types"))));
        (inst,) = open(t, quote);
        t0 = vm.getBlockTimestamp();
        steps.push(StepRef(0, 100 ether));
        headH = t.offer.termsHash;
    }

    function _register(uint256 r) internal {
        Amendment memory a;
        a.prev = headH;
        a.seq = headSeq + 1;
        uint256 n = 1 + r % 3;
        a.items = new Item[](n);
        int256 baseDelta;
        for (uint256 i = 0; i < n; i++) {
            uint256 x = uint256(keccak256(abi.encode(r, i)));
            if (x % 2 == 0) {
                int256 amt = int256(1 + (x >> 8) % 40 ether);
                if ((x >> 200) % 3 == 0) amt = -amt;
                a.items[i] = Item(amt, 1, 0, 0);
                baseDelta += amt;
            } else {
                // an own period from P/40 to 3P, so that the reference's unit loop stays short
                uint256 per = P / 40 + 1 + (x >> 16) % (3 * P);
                a.items[i] = Item(int256(1 + (x >> 64) % 3 ether), 2, uint32(per), 0);
            }
        }
        a.depositPeriods = 3;
        a.bond = 50 ether;
        a.notice = 1;
        a.amendmentHash = keccak256(abi.encode("a", r));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        try term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d)) {
            uint256 from = (vm.getBlockTimestamp() - t0) / P + 1;
            uint256 cur = steps[steps.length - 1].dues;
            uint256 nd = uint256(int256(cur) + baseDelta);
            if (nd != cur) {
                if (steps[steps.length - 1].from == from) steps[steps.length - 1].dues = nd;
                else steps.push(StepRef(from, nd));
            }
            for (uint256 i = 0; i < n; i++) {
                if (a.items[i].form != 2) continue;
                OwnRef memory o = OwnRef(uint256(a.items[i].amount), a.items[i].period, _ps(from));
                own.push(o);
                ownSumRef += (o.amount * P + o.per - 1) / o.per;
            }
            headH = a.amendmentHash;
            headSeq = a.seq;
        } catch {}
    }

    function testFuzz_duesAndDemands(uint256 seed) public {
        ContractTerms memory t = _open(seed);
        uint256 regs = 1 + (seed >> 40) % 5;
        for (uint256 i = 0; i < regs; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, "r", i)));
            vm.warp(vm.getBlockTimestamp() + r % (3 * P));
            _register(r >> 64);
        }
        // every period's dues
        (, uint256 hd, uint256 counted,) = _head();
        assertEq(hd, steps[steps.length - 1].dues, "the base dues at the head");
        assertEq(counted, hd + ownSumRef, "the dues counted at the head");
        uint256 last = (vm.getBlockTimestamp() - t0) / P + 4;
        for (uint256 n = 0; n <= last; n++) {
            (uint256 d,,) = vw(address(inst)).dueOf(uint64(n));
            assertEq(d, _refDues(n), string.concat("dueOf(", vm.toString(n), ")"));
        }
        // pay some periods, then both sides file at once: each demand against the reference
        uint256 running = (vm.getBlockTimestamp() - t0) / P;
        uint256 payTo = running == 0 ? 0 : (seed >> 48) % (running + 1);
        if (adv && (seed >> 56) % 2 == 0) payTo = running + 1; // the last period paid ahead
        for (uint256 n = 0; n < payTo; n++) {
            vm.prank(PAYING);
            term(inst).pay(uint64(n));
        }
        uint8[] memory ty = new uint8[](2);
        uint8[] memory rg = new uint8[](2);
        bytes[] memory sg = new bytes[](2);
        (ty[0], ty[1], rg[0], rg[1]) = (0, 1, 1, 1);
        sg[0] = sign(SERVING_PK, actionDigest(address(inst), fileHash(0, 1)));
        sg[1] = sign(PAYING_PK, actionDigest(address(inst), fileHash(1, 1)));
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        MiknahStore.Status memory s = vw(address(inst)).status();
        assertEq(s.lastPeriod, running, "the first filing stops the term at the period running");
        MiknahStore.Escrow memory e = vw(address(inst)).escrow();
        (,,,,, Rung[] memory la) = vw(address(inst)).typeOf(0);
        (,,,,, Rung[] memory lb) = vw(address(inst)).typeOf(1);
        uint256 unsettled;
        for (uint256 n = payTo; n <= running; n++) unsettled += _refDues(n);
        uint256 cnt = hd + ownSumRef;
        Rung memory g = la[1];
        uint256 want = unsettled * g.unpaidBps / 10000 + cnt * t.offer.notice * g.noticeBps / 10000 + cnt * g.periods
            + e.depositTarget * g.escrowBps / 10000 + g.fixed_;
        assertEq(vw(address(inst)).claimOf(0).demand, want, "the serving side's demand");
        uint256 prepaid = adv && payTo > running ? _refDues(running) : 0;
        g = lb[1];
        want = cnt * g.periods + e.bondTarget * g.escrowBps / 10000 + prepaid * g.prepaidBps / 10000 + g.fixed_;
        assertEq(vw(address(inst)).claimOf(1).demand, want, "the paying side's demand");
    }

    function _head() internal view returns (bytes32, uint256, uint256, uint32) {
        (bytes32 h,, uint256 d, uint256 c, uint32 nt) = vw(address(inst)).head();
        return (h, d, c, nt);
    }
}
