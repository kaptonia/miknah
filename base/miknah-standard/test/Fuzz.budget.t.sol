// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw, ProgRouter} from "./Fuzz.Support.sol";

/// The router track up to its seat budget, walked at random: a panel of 140 to 399 members whose router mostly
/// names the next member and now and then burns its gas, answers wrongly or reverts; up to sixteen claims open
/// and disputed; offers accepted, declined or left to run out; judges leaving by resignation on any of their
/// seats and by the lapse of a ruling window; rulings, settlements, releases by either side, sweeps, the claims'
/// clocks and the time between. After every act the walk checks: the seats in flight are exactly the standing
/// seat and the seat of each open claim; at or past 2,048 seats no draw is armed and none was, and a judge's
/// leaving there leaves the contract with no judge; every draw, cold and with its calldata, fits EIP-7825's cap; after a judge leaves none of
/// its seats is in flight; a seat past its ruling window with no ruling ends lapsed (or closed where the parties
/// settle or release its claim); a release by both ends the claims of the sender's side alone; paidThrough <=
/// settled <= lastPeriod + 1. BUDGET_RUNS walks from BUDGET_SEED.
contract FuzzBudget is MiknahBase {
    uint256 internal constant BUDGET = 2048;
    uint256 internal constant TX_CAP = 16_777_216;
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;
    ProgRouter internal router;
    address[] internal ms;
    bytes32[] internal ws;
    uint256 internal nextIdx;
    uint256 internal nClaims;
    uint256 internal rnd;
    uint256 internal pSeats;
    uint256[] internal flying;
    mapping(uint256 => uint8) internal pState;
    mapping(uint256 => uint64) internal pEnd;
    address internal leftJudge;
    bool internal partiesAct;
    uint256 internal guildN;
    // what the walks did
    uint256 internal maxDraw;
    uint256 internal maxDrawSeats;
    uint256 internal maxBurn;
    uint256 internal reached;
    uint256 internal lapsed;
    uint256 internal closedByParties;
    uint256 internal left;
    uint256 internal releasedSide;
    uint256 internal releaseRefused;
    uint256 internal draws;
    uint256 internal acts;

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _next() internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd)));
        return rnd;
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return vw(address(inst)).status();
    }

    function test_budgetWalk() public {
        uint256 seed0 = vm.envOr("BUDGET_SEED", uint256(0xB0D6E7));
        uint256 runs = vm.envOr("BUDGET_RUNS", uint256(24));
        for (uint256 run = 0; run < runs; run++) {
            uint256 snap = vm.snapshotState();
            _walk(uint256(keccak256(abi.encode(seed0, run))));
            // the tallies outlive the snapshot
            uint256[13] memory t = [maxDraw, maxDrawSeats, maxBurn, reached, lapsed, closedByParties, left, releasedSide,
                releaseRefused, draws, acts, maxSeatsSeen, guildN];
            vm.revertToStateAndDelete(snap);
            (maxDraw, maxDrawSeats, maxBurn, reached, lapsed, closedByParties, left) = (t[0], t[1], t[2], t[3], t[4], t[5], t[6]);
            (releasedSide, releaseRefused, draws, acts, maxSeatsSeen, guildN) = (t[7], t[8], t[9], t[10], t[11], t[12]);
        }
        console2.log("walks", runs, "acts", acts);
        console2.log("most seats", maxSeatsSeen);
        console2.log("draws", draws, "walks that reached the budget", reached);
        console2.log("worst draw", maxDraw, "at seats", maxDrawSeats);
        console2.log("worst draw with a router burning its gas", maxBurn);
        console2.log("judges left", left, "seats lapsed past their window", lapsed);
        console2.log("closed past a window by the parties", closedByParties);
        console2.log("releases ending the sender's claims", releasedSide, "refused for the other side's", releaseRefused);
    }

    // ------------------------------------------------------------------ the walk

    function _walk(uint256 seed) internal {
        rnd = seed;
        uint256 n = 140 + _next() % 260;
        // enough seats a judge that the members passed over by the router's odd answers still leave the budget
        // in reach, most of the time
        uint256 per = (BUDGET + n - 31) / (n - 30);
        if (per > 17) per = 17;
        nClaims = per - 1 + _next() % (18 - per);
        if (nClaims == 0) nClaims = 1;
        if (nClaims > 16) nClaims = 16;
        bool auto_ = _next() % 4 != 0;
        _open(n, auto_);
        bool atBudget;
        for (uint256 step = 0; step < 6000; step++) {
            MiknahStore.Status memory s = _st();
            if (s.phase == 3 || s.noJudge) break;
            if (s.seats >= BUDGET) atBudget = true;
            // each act and its checks in a frame of their own, so that this frame's memory does not grow with
            // the walk (and the draw's count does not carry the cost of expanding it)
            this.stepExt(_next());
        }
        if (_st().seats >= BUDGET) atBudget = true;
        if (atBudget) reached++;
        if (vm.envOr("BUDGET_TRACE", false)) {
            MiknahStore.Status memory e = _st();
            console2.log("walk: members", n, "claims", nClaims);
            console2.log("  seats", e.seats, "phase", e.phase);
            console2.log("  noJudge", e.noJudge, "open claims", e.openClaims);
            console2.log("  next index", nextIdx, "last act", lastAct);
        }
        _fullScan();
    }

    function _types(uint256 n) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            Rung[] memory l = new Rung[](3);
            l[1] = Rung(0, 0, 0, 0, 0, 1 ether, uint8(i % 2));
            l[2] = i % 2 == 0 ? Rung(10000, 0, 0, 0, 0, 2 ether, 1) : Rung(0, 0, 0, 5000, 0, 0, 0);
            cts[i] = ClaimType(uint8(i % 2), 30 days, keccak256(abi.encode("walk", i)), uint8(i % 3), l);
        }
    }

    function _open(uint256 n, bool auto_) internal {
        delete ms;
        delete ws;
        delete flying;
        (nextIdx, pSeats) = (0, 0);
        for (uint256 i = 0; i < n; i++) {
            ms.push(address(uint160(0xD40000 + i)));
            ws.push(WORD);
        }
        router = new ProgRouter();
        address g = address(uint160(0x6B0000 + guildN++));
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(g, g);
        pbook.engage(T, ms, ws, keccak256("roster"), exp, address(router));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(auto_);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(g, WORD, quote);
        t.offer.claimTypes = _types(nClaims);
        t.offer.bond = 1000 ether;
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, ws);
        bytes memory cd = abi.encodeCall(Miknah.redraw, (ms, ws));
        intrinsic = 21_000;
        for (uint256 i = 0; i < cd.length; i++) intrinsic += cd[i] == 0 ? 4 : 16;
        vm.roll(vm.getBlockNumber() + 1);
        router.set(0, nextIdx++);
        inst.redraw(ms, ws);
        if (!auto_) {
            address j = inst.seatOf(id, 0).judge;
            vm.prank(j, j);
            inst.accept(id, 0);
        }
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        uint8[] memory ty = new uint8[](nClaims);
        uint8[] memory rg = new uint8[](nClaims);
        bytes[] memory sg = new bytes[](nClaims);
        for (uint256 i = 0; i < nClaims; i++) {
            (ty[i], rg[i]) = (uint8(i), uint8(1 + _next() % 2));
            sg[i] = sign(i % 2 == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), fileHash(uint8(i), rg[i])));
        }
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        for (uint64 c = 0; c < nClaims; c++) {
            uint8 claimant = uint8(c % 2);
            vm.prank(claimant == 0 ? PAYING : SERVING);
            term(inst).contest(c, "");
            vm.prank(claimant == 0 ? SERVING : PAYING);
            term(inst).followUp(c, "");
        }
        pSeats = 0;
        _checks();
    }

    uint256 internal lastAct;

    function stepExt(uint256 r) external {
        require(msg.sender == address(this));
        _act(r);
        acts++;
        _checks();
    }

    function _act(uint256 r) internal {
        (leftJudge, partiesAct) = (address(0), false);
        lastAct = r % 100;
        MiknahStore.Status memory s = _st();
        vm.recordLogs();
        if (s.pendingDraw) {
            _draw(r);
            return;
        }
        if (s.standing == 0) return;
        IGaleedVenue.Seat memory st = inst.seatOf(id, s.standing - 1);
        if (st.accepted == 0) {
            uint256 c = r % 10;
            if (c < 7) {
                vm.prank(st.judge, st.judge);
                inst.accept(id, s.standing - 1);
            } else if (c < 9) {
                vm.warp(uint256(st.windowEnd) + (c == 7 ? 0 : 1));
                _advance(s.standing - 1);
            } else {
                _resign(s.standing - 1);
            }
            return;
        }
        uint256 a = r % 100;
        if (a < 60) _leaveByResign(r >> 8);
        else if (a < 76) _lapse(r >> 8);
        else if (a < 77) _rule(r >> 8);
        else if (a < 78) _settle(r >> 8);
        else if (a < 79) _release(r >> 8);
        else if (a < 90) inst.sweep(address(uint160(r >> 100)), address(tok));
        else if (a < 95) {
            if (s.claims != 0) {
                try term(inst).advanceClaim(uint64((r >> 8) % s.claims)) {} catch (bytes memory why) {
                    assertEq(bytes4(why), MiknahStore.NotYet.selector, "advanceClaim refused other than NotYet");
                }
            }
        } else {
            vm.warp(vm.getBlockTimestamp() + (r >> 8) % 3 days);
        }
    }

    function _draw(uint256 r) internal {
        MiknahStore.Status memory s = _st();
        assertLt(s.seats, BUDGET, "a draw armed at or past the budget");
        vm.roll(vm.getBlockNumber() + ((r >> 200) % 64 == 0 ? 300 : 1));
        uint256 m = r % 1000;
        bool burn;
        if (m < 900) router.set(0, nextIdx++);
        else if (m < 994) {
            // the next member, named after the router burned every unit of its ROUTE_GAS
            router.set(7, nextIdx++);
            burn = true;
        } else if (m < 996) router.set(3, 0);
        else if (m < 998) router.set(4, 0);
        else router.set((r >> 20) % 2 == 0 ? 1 : 6, 0);
        // as a transaction of its own: every account the draw touches cold, its calldata and base counted
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(router));
        (address[] memory m_, bytes32[] memory w_) = (ms, ws); // out of this contract's storage before the count
        uint256 g0 = gasleft();
        inst.redraw(m_, w_);
        uint256 used = g0 - gasleft() + intrinsic;
        draws++;
        assertLt(used, TX_CAP, "a draw past the transaction cap");
        if (used > maxDraw) (maxDraw, maxDrawSeats) = (used, s.seats);
        if (vm.envOr("BUDGET_TRACE_DRAWS", false) && (burn || used > 9_000_000)) {
            console2.log("draw at seats", s.seats, "gas", used);
            console2.log("  burn", burn, "mode", router.mode());
        }
        if (burn && used > maxBurn) maxBurn = used;
    }

    function _advance(uint64 seat) internal {
        uint8 before = inst.seatOf(id, seat).state;
        address j = inst.seatOf(id, seat).judge;
        bool standingSeat = inst.seatOf(id, seat).rungs == 0;
        inst.advance(id, seat);
        uint8 after_ = inst.seatOf(id, seat).state;
        // the judge leaves by a lapse, or by its offer running out on the standing seat
        if (after_ != before && (after_ == 4 || standingSeat)) leftJudge = j;
    }

    function _resign(uint64 seat) internal {
        address j = inst.seatOf(id, seat).judge;
        vm.prank(j, j);
        try inst.resign(id, seat, HR, RESIGNATION) {
            leftJudge = j;
        } catch {}
    }

    /// The standing judge resigns on its standing seat, or on one of its claim seats in flight.
    function _leaveByResign(uint256 r) internal {
        MiknahStore.Status memory s = _st();
        uint64 seat = s.standing - 1;
        if (r % 10 < 3) {
            uint64 cs = _someClaimSeat(r >> 8);
            if (cs != type(uint64).max) seat = cs;
        }
        _resign(seat);
    }

    function _someClaimSeat(uint256 r) internal view returns (uint64) {
        uint256 n = _st().claims;
        if (n == 0) return type(uint64).max;
        for (uint256 i = 0; i < n; i++) {
            uint32 cs = vw(address(inst)).claimOf(uint64((r + i) % n)).seat;
            if (cs != 0) return cs - 1;
        }
        return type(uint64).max;
    }

    /// A disputed seat lets its ruling window run out (or reaches its last second) and anyone advances it.
    function _lapse(uint256 r) internal {
        uint64 cs = _someClaimSeat(r);
        if (cs == type(uint64).max) return;
        IGaleedVenue.Seat memory st = inst.seatOf(id, cs);
        if (st.state != 1) return;
        vm.warp(uint256(st.windowEnd) + ((r >> 64) % 8 == 0 ? 0 : 1));
        _advance(cs);
    }

    function _rule(uint256 r) internal {
        uint64 cs = _someClaimSeat(r);
        if (cs == type(uint64).max) return;
        IGaleedVenue.Seat memory st = inst.seatOf(id, cs);
        if (st.state != 1 || vm.getBlockTimestamp() > st.windowEnd) return;
        vm.prank(st.judge, st.judge);
        inst.rule(id, cs, HE, uint64((r >> 8) % (uint256(st.rungMax) + 1)), ENTRY, "");
    }

    function _settle(uint256 r) internal {
        MiknahStore.Status memory s = _st();
        if (s.openClaims == 0) return;
        uint64 c = uint64(r % s.claims);
        MiknahStore.Claim memory cl = vw(address(inst)).claimOf(c);
        if (cl.step == 0 || cl.step >= 4) return;
        uint256 amount = cl.demand == 0 ? 0 : (r >> 8) % (cl.demand + 1);
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(c, amount, expiry));
        partiesAct = true;
        vm.prank(SERVING);
        term(inst).settle(c, amount, expiry, sign(SERVING_PK, d), sign(PAYING_PK, d));
    }

    function _release(uint256 r) internal {
        uint8 side = uint8(r % 2);
        MiknahStore.Status memory s = _st();
        bool other;
        uint256 own;
        uint8[] memory stepBefore = new uint8[](s.claims);
        for (uint256 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = vw(address(inst)).claimOf(uint64(i));
            stepBefore[i] = c.step;
            if (c.step == 0 || c.step >= 4) continue;
            if (i % 2 == side) own++;
            else other = true;
        }
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        partiesAct = true;
        vm.prank(side == 0 ? SERVING : PAYING);
        try term(inst).release(sign(SERVING_PK, d), sign(PAYING_PK, d)) {
            assertFalse(other, "a release by both ended a claim of the side that did not send it");
            if (own != 0) releasedSide++;
            for (uint256 i = 0; i < s.claims; i++) {
                MiknahStore.Claim memory c = vw(address(inst)).claimOf(uint64(i));
                if (stepBefore[i] != 0 && stepBefore[i] < 4) {
                    assertEq(i % 2, side, "the claim ended was the sender side's");
                    assertEq(c.outcome, 4);
                    assertEq(c.executed, 0);
                }
            }
        } catch (bytes memory why) {
            assertTrue(other, "a release by both refused with only the sender side's claims open");
            assertEq(bytes4(why), MiknahStore.NotOpen.selector);
            releaseRefused++;
        }
    }

    // ------------------------------------------------------------------ the checks

    function _checks() internal {
        MiknahStore.Status memory s = _st();
        Vm.Log[] memory logs = vm.getRecordedLogs();
        // at or past the budget, no DrawArmed
        if (pSeats >= BUDGET) {
            bytes32 armed = keccak256("DrawArmed(uint64,uint64)");
            for (uint256 i = 0; i < logs.length; i++) {
                if (logs[i].emitter == address(inst) && logs[i].topics.length != 0 && logs[i].topics[0] == armed) {
                    fail();
                    console2.log("DrawArmed at seats", pSeats);
                }
            }
        }
        if (s.seats >= BUDGET) {
            assertFalse(s.pendingDraw, "a draw armed at or past the budget");
            if (s.phase == 2 && s.standing == 0) assertTrue(s.noJudge, "past the budget nobody stands: no judge");
        }
        if (s.phase == 2 && s.standing == 0) assertTrue(s.pendingDraw || s.noJudge, "nobody stands, no draw, a judge");
        // paidThrough <= settled <= lastPeriod + 1
        assertLe(s.paidThrough, s.settled, "paidThrough past settled");
        if (s.lastSet) assertLe(s.settled, uint256(s.lastPeriod) + 1, "settled past the last period");
        // the candidates for flight: the seats in flight before the act and the seats it opened
        uint256 nf = flying.length;
        uint256[] memory cand = new uint256[](nf + s.seats - pSeats);
        for (uint256 i = 0; i < nf; i++) cand[i] = flying[i];
        for (uint256 q = pSeats; q < s.seats; q++) cand[nf + q - pSeats] = q;
        bool[] memory want = new bool[](s.seats);
        if (s.standing != 0) want[s.standing - 1] = true;
        uint256 named = s.standing != 0 ? 1 : 0;
        for (uint256 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = vw(address(inst)).claimOf(uint64(i));
            if (c.seat == 0) continue;
            assertTrue(c.step != 0 && c.step < 4, "an ended claim names a seat");
            assertFalse(want[c.seat - 1], "a seat named twice");
            want[c.seat - 1] = true;
            named++;
        }
        delete flying;
        for (uint256 i = 0; i < cand.length; i++) {
            uint256 q = cand[i];
            IGaleedVenue.Seat memory st = inst.seatOf(id, uint64(q));
            bool fly = st.state <= 1;
            assertEq(fly, want[q], "the seats in flight are the standing seat and the open claims' seats");
            if (fly) flying.push(q);
            if (q < pSeats && pState[q] == 1 && st.state != 1 && vm.getBlockTimestamp() > pEnd[q]) {
                if (st.state == 4) lapsed++;
                else if (partiesAct && st.state == 5) closedByParties++;
                else fail();
            }
            if (st.state == 4) assertTrue(q < pSeats && (pState[q] == 4 || (pState[q] == 1 && vm.getBlockTimestamp() > pEnd[q])), "lapsed with no ruling window run out");
            if (leftJudge != address(0) && st.judge == leftJudge) assertGt(st.state, 1, "a seat of the judge who left in flight");
            pState[q] = st.state;
            pEnd[q] = st.windowEnd;
        }
        assertEq(flying.length, named, "every seat named is in flight");
        if (leftJudge != address(0)) left++;
        pSeats = s.seats;
    }

    /// At the walk's end: every seat not in flight is final and kept the state it ended with.
    function _fullScan() internal {
        MiknahStore.Status memory s = _st();
        if (s.seats > maxSeatsSeen) maxSeatsSeen = s.seats;
        for (uint256 q = 0; q < s.seats; q++) {
            IGaleedVenue.Seat memory st = inst.seatOf(id, uint64(q));
            if (st.state > 1) assertEq(st.state, pState[q], "a final seat changed");
        }
    }

    uint256 internal maxSeatsSeen;
    uint256 internal intrinsic;
}
