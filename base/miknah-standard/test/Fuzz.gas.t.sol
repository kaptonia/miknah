// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";
import {ProgRouter} from "./Fuzz.Support.sol";

/// Gas at the bounds (FUZZ seat, part 4): each entry measured in the worst state the terms and the acts can
/// build, printed, and held under the limit a transaction can carry where the quantity is bounded. The figures
/// are measured inside one test (warm and cold slots as the test leaves them), so they approximate one
/// transaction each; EIP-7825 caps a transaction at 2^24 = 16,777,216 gas.
contract FuzzGas is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    uint256 internal constant TX_CAP = 16_777_216;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _ladder(uint256 m, uint8 claimant, uint256 salt) internal pure returns (Rung[] memory l) {
        l = new Rung[](m);
        for (uint256 j = 1; j < m; j++) {
            l[j] = claimant == 0
                ? Rung(uint16(1 + (salt + j) % 10000), uint16(j), uint32(j), uint16(j), 0, j * 1 ether, uint8(j % 2))
                : Rung(0, 0, uint32(j), uint16(100 * j), 0, j * 1 ether, uint8(j % 2));
        }
    }

    function _bigTypes(uint256 n, uint256 m) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            uint8 claimant = uint8(i % 2);
            cts[i] = ClaimType(claimant, 30 days, keccak256(abi.encode("class", i)), 1, _ladder(m, claimant, i));
        }
    }

    function _g(string memory what, uint256 g0) internal view returns (uint256 used) {
        used = g0 - gasleft();
        console2.log(what, used);
    }

    function _file(uint256 n) internal returns (uint8[] memory ty) {
        ty = new uint8[](n);
        uint8[] memory rg = new uint8[](n);
        bytes[] memory sg = new bytes[](n);
        for (uint256 i = 0; i < n; i++) {
            (ty[i], rg[i]) = (uint8(i), 15);
            sg[i] = sign(i % 2 == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), fileHash(uint8(i), 15)));
        }
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// Sixteen claim types of sixteen rungs and thirty-two candidates: init, then sixteen claims filed at once,
    /// contested and followed up, each claim's seat opened, and the release.
    function test_gas_widestTerms() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = _bigTypes(16, 16);
        Candidate[] memory cs = new Candidate[](32);
        for (uint256 i = 0; i < 32; i++) {
            cs[i] = i == 0 ? t.offer.candidates[0] : Candidate(address(uint160(0x9000 + i)), address(0), WORD, keccak256(abi.encode(i)));
        }
        t.offer.candidates = cs;
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 g0 = gasleft();
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        uint256 gi = _g("init 16 types x 16 rungs, 32 candidates", g0);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        g0 = gasleft();
        _file(16);
        uint256 gf = _g("fileClaim 16 claims at once (16 seats)", g0);
        uint256 worstStep;
        for (uint64 c = 0; c < 16; c++) {
            uint8 resp = c % 2 == 0 ? 1 : 0;
            vm.prank(resp == 1 ? PAYING : SERVING);
            g0 = gasleft();
            term(inst).contest(c, "");
            uint256 u = g0 - gasleft();
            if (u > worstStep) worstStep = u;
            vm.prank(resp == 1 ? SERVING : PAYING);
            term(inst).followUp(c, "");
        }
        console2.log("worst contest", worstStep);
        // the judge rules on the last seat; then everything is settled by both sides and released
        g0 = gasleft();
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, 16, HE, 15, ENTRY, "");
        _g("rule rung 15", g0);
        g0 = gasleft();
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 1, HR, RESIGNATION);
        uint256 gr = _g("resign with 17 seats (the judge leaves every seat)", g0);
        // the widest terms the guards take cost more than EIP-7825 lets one transaction carry (the report's G1)
        console2.log("init over the EIP-7825 cap", gi > TX_CAP);
        assertLt(gf, TX_CAP);
        assertLt(gr, TX_CAP);
    }

    /// Steps of the base dues and own-period items: one registration a period for `k` periods with sixteen own
    /// items, nothing paid; then the serving side files for the unpaid dues (the dues of every period through the
    /// last summed step by step), and, the judge gone, the overdue dues paid by the next call.
    function _steps(uint256 k) internal returns (uint256 gFile, uint256 gOverdue) {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = 1 days;
        (inst, id) = open(t, quote);
        bytes32 h = t.offer.termsHash;
        for (uint32 s = 1; s <= k; s++) {
            Amendment memory a;
            a.prev = h;
            a.seq = s;
            a.items = new Item[](s <= 16 ? 2 : 1);
            a.items[0] = Item(s % 2 == 0 ? int256(1 ether) : -int256(1 ether), 1, 0, 0);
            if (s <= 16) a.items[1] = Item(1 ether, 2, uint32(3600 + s), 0);
            a.depositPeriods = 3;
            a.bond = 50 ether;
            a.notice = 1;
            a.amendmentHash = keccak256(abi.encode("g", s));
            bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
            term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
            h = a.amendmentHash;
            vm.warp(vm.getBlockTimestamp() + 1 days);
        }
        uint256 snap = vm.snapshotState();
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(SERVING);
        uint256 g0 = gasleft();
        term(inst).fileClaim(ty, rg, sg);
        gFile = g0 - gasleft();
        vm.revertToStateAndDelete(snap);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        g0 = gasleft();
        inst.sweep(SERVING_PAYOUT, address(tok));
        gOverdue = g0 - gasleft();
    }

    function test_gas_stepsGrowWithRegistrations() public {
        uint256[3] memory ks = [uint256(20), 80, 240];
        for (uint256 i = 0; i < 3; i++) {
            uint256 snap = vm.snapshotState();
            (uint256 f, uint256 o) = _steps(ks[i]);
            console2.log("registrations", ks[i]);
            console2.log("  fileClaim over every step", f);
            console2.log("  overdue paid by sweep", o);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// A guild's live contract whose judges leave one after another, with `claims` claims open and followed up:
    /// each new judge's acceptance opens a seat for every open claim, so the seats grow by claims + 1 a judge, and
    /// the draw reads every member against every seat.
    bool internal steered;
    uint256 internal lastInit;
    uint256 internal next;
    uint256 internal lastDrawSeats; // the seats open when the last draw was made
    uint256 internal minResign; // the cheapest judge's leaving by resignation
    bool internal probeLapse; // measure the ruling window's lapse under advance at every departure, on a snapshot
    uint256 internal minLapse;
    uint256 internal maxLapse;
    bool internal burnProbe; // measure the last draws with a router that burns its ROUTE_GAS, on a snapshot
    uint256 internal maxBurn;
    bool internal cold; // every account the act touches cold before each measured act, as in a transaction of its own
    uint256 internal drawIntrinsic; // the redraw's calldata and the transaction's base
    address internal routerAt;

    /// The accounts and slots an act on the instance touches, cold as at a transaction's start.
    function _cool() internal {
        if (!cold) return;
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(tok));
        vm.cool(SUCCESSION);
        if (routerAt != address(0)) vm.cool(routerAt);
    }

    function _intrinsic(bytes memory cd) internal pure returns (uint256 g) {
        g = 21_000;
        for (uint256 i = 0; i < cd.length; i++) g += cd[i] == 0 ? 4 : 16;
    }

    function _guildDepartures(uint256 members, uint256 claims, bool router) internal returns (uint256 maxDraw, uint256 maxResign, uint256 seats) {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        address[] memory ms = new address[](members);
        bytes32[] memory ws = new bytes32[](members);
        for (uint256 i = 0; i < members; i++) {
            ms[i] = address(uint160(0xA00000 + i));
            ws[i] = WORD;
        }
        address g = address(0x6000000000000000000000000000000000000077);
        ProgRouter r;
        if (router) {
            r = new ProgRouter();
            r.set(steered ? 0 : 5, 0);
        }
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(g, g);
        pbook.engage(T, ms, ws, keccak256("roster"), exp, address(r));
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(g, WORD, quote);
        t.offer.claimTypes = _bigTypes(claims == 0 ? 1 : claims, 2);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 g0 = gasleft();
        inst.init(t, quote, ss, ps, ms, ws);
        lastInit = g0 - gasleft();
        console2.log("  init with the panel", lastInit);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, ws);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        if (claims != 0) {
            uint8[] memory ty = new uint8[](claims);
            uint8[] memory rg = new uint8[](claims);
            bytes[] memory sg = new bytes[](claims);
            for (uint256 i = 0; i < claims; i++) {
                (ty[i], rg[i]) = (uint8(i), 1);
                sg[i] = sign(i % 2 == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), fileHash(uint8(i), 1)));
            }
            vm.prank(SERVING);
            term(inst).fileClaim(ty, rg, sg);
            for (uint64 c = 0; c < claims; c++) {
                vm.prank(c % 2 == 0 ? PAYING : SERVING);
                term(inst).contest(c, "");
                vm.prank(c % 2 == 0 ? SERVING : PAYING);
                term(inst).followUp(c, "");
            }
        }
        // every judge resigns on its standing seat at once; the next is drawn, where a draw follows
        (lastDrawSeats, minResign, minLapse, maxLapse) = (0, type(uint256).max, type(uint256).max, 0);
        routerAt = address(r);
        drawIntrinsic = _intrinsic(abi.encodeCall(Miknah.redraw, (ms, ws)));
        for (uint256 guard = 0;; guard++) {
            assertLe(guard, members, "more judges seated than members");
            MiknahStore.Status memory s = vw(address(inst)).status();
            if (s.noJudge || s.standing == 0) break;
            if (probeLapse && claims != 0) _probeLapse();
            address j = inst.seatOf(id, s.standing - 1).judge;
            _cool();
            vm.prank(j, j);
            g0 = gasleft();
            inst.resign(id, s.standing - 1, HR, RESIGNATION);
            uint256 u = g0 - gasleft();
            if (u > maxResign) maxResign = u;
            if (u < minResign) minResign = u;
            if (!vw(address(inst)).status().pendingDraw) break; // no draw follows: the contract has no judge
            vm.roll(vm.getBlockNumber() + 1);
            if (steered) r.set(0, ++next);
            lastDrawSeats = vw(address(inst)).status().seats;
            if (burnProbe && lastDrawSeats + 2 * (claims + 1) > 2048) {
                // the last draws: on a snapshot, a router that burns every unit of its ROUTE_GAS
                uint256 snap = vm.snapshotState();
                r.set(7, next);
                _cool();
                g0 = gasleft();
                inst.redraw(ms, ws);
                u = g0 - gasleft();
                vm.revertToStateAndDelete(snap);
                if (u > maxBurn) maxBurn = u; // after the revert, which would undo it
            }
            _cool();
            g0 = gasleft();
            inst.redraw(ms, ws);
            u = g0 - gasleft();
            if (u > maxDraw) maxDraw = u;
            if (vm.envOr("GAS_TRACE", false) && next % 20 == 0) console2.log("  draw at seats", lastDrawSeats, "gas", u);
        }
        seats = vw(address(inst)).status().seats;
    }

    /// On a snapshot: the first claim's seat lets its ruling window run out and anyone advances it; the seat
    /// lapses and its judge leaves the contract.
    function _probeLapse() internal {
        uint256 snap = vm.snapshotState();
        uint64 cs = vw(address(inst)).claimOf(0).seat - 1;
        vm.warp(uint256(inst.seatOf(id, cs).windowEnd) + 1);
        _cool();
        uint256 g0 = gasleft();
        inst.advance(id, cs);
        uint256 u = g0 - gasleft();
        assertEq(inst.seatOf(id, cs).state, 4, "the seat lapsed");
        vm.revertToStateAndDelete(snap);
        // after the revert, which would undo them
        if (u < minLapse) minLapse = u;
        if (u > maxLapse) maxLapse = u;
    }

    function test_gas_guildDepartures() public {
        uint256[12] memory ns = [uint256(10), 40, 80, 120, 10, 40, 80, 120, 40, 80, 120, 160];
        uint256[12] memory cs = [uint256(16), 16, 16, 16, 16, 16, 16, 16, 4, 4, 0, 0];
        for (uint256 i = 0; i < 12; i++) {
            bool rt = i >= 4 && i < 8;
            uint256 snap = vm.snapshotState();
            console2.log(rt ? "router, members" : "no router, members", ns[i]);
            console2.log("  claims open", cs[i]);
            (uint256 d, uint256 r, uint256 s) = _guildDepartures(ns[i], cs[i], rt);
            console2.log("  seats at the end", s);
            console2.log("  worst redraw", d);
            console2.log("  worst resign", r);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// G1 (round 1 L-2): a panel of fifty members with sixteen claims open and followed up, every judge leaving in
    /// turn. The draw is one pass over the panel's bits now: its cost stays flat as the seats grow (850 of them at
    /// the end), where round 1 measured 19.7M gas for the last draws.
    function test_G1_redrawCostIsFlatInTheSeats() public {
        (uint256 d, uint256 r, uint256 s) = _guildDepartures(50, 16, false);
        console2.log("seats", s, "worst redraw", d);
        console2.log("worst resign", r);
        assertEq(s, 850);
        assertLt(d, 2_000_000, "a draw costs one pass over the panel, and the seats it opens");
    }

    /// The panels at the edge of a transaction: init's one quadratic pass, and then the judges' departures, whose
    /// leaving walks the open claims and the standing seat alone.
    function test_gas_bigPanels() public {
        uint256[3] memory ms = [uint256(200), 400, 300];
        uint256[3] memory cs = [uint256(16), 0, 16];
        for (uint256 k = 0; k < 3; k++) {
            uint256 snap = vm.snapshotState();
            console2.log("no router, members", ms[k], "claims open", cs[k]);
            (uint256 d, uint256 r, uint256 s) = _guildDepartures(ms[k], cs[k], false);
            console2.log("  seats at the end", s);
            console2.log("  worst redraw", d);
            console2.log("  worst resign", r);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// The router track with a router that names the next member at once (a guild's router that reads little of
    /// the view): the instance itself reads every seat to hand the router its list of judges, up to the seat
    /// budget, where the draws stop.
    function test_gas_routerTrackReadsEverySeat() public {
        steered = true;
        uint256[2] memory ms = [uint256(100), 300];
        for (uint256 k = 0; k < 2; k++) {
            uint256 snap = vm.snapshotState();
            next = 0;
            console2.log("steered router, members", ms[k], "claims open 16");
            (uint256 d, uint256 r, uint256 s) = _guildDepartures(ms[k], 16, true);
            console2.log("  seats at the end", s);
            console2.log("  worst redraw", d);
            console2.log("  worst resign", r);
            assertLe(lastDrawSeats, 2047);
            vm.revertToStateAndDelete(snap);
        }
        steered = false;
    }

    /// Round 2, L-1, on this round's bytes: the router track stops drawing at the seat budget. A panel of 290
    /// members whose init fits a transaction, sixteen claims open and followed up, a guild router that answers at
    /// once: every judge that takes the seat and leaves adds seventeen seats. The draws stop at 2,040 seats: the
    /// judge seated there leaves with 2,057 seats open, arms no draw, and the contract has no judge; every draw
    /// made fit a transaction.
    function test_R2L1_routerTrackStopsDrawingAtTheSeatBudget() public {
        (steered, next, cold) = (true, 0, true);
        (uint256 d, uint256 r, uint256 s) = _guildDepartures(290, 16, true);
        (steered, cold) = (false, false);
        MiknahStore.Status memory st = vw(address(inst)).status();
        console2.log("seats", s, "worst redraw", d);
        console2.log("seats at the last draw", lastDrawSeats, "worst resign", r);
        console2.log("the redraw's calldata and base", drawIntrinsic);
        assertLt(lastInit, TX_CAP, "init fits");
        assertLt(d + drawIntrinsic, TX_CAP, "and so does every draw, cold, with its calldata");
        assertEq(lastDrawSeats, 2040, "the last draw at 2,040 seats");
        assertEq(s, 2057, "the judge it seated left with 2,057 open");
        assertTrue(st.noJudge, "the contract has no judge");
        assertFalse(st.pendingDraw, "no draw armed");
        assertEq(st.phase, 2);
        assertEq(st.openClaims, 16, "the claims stay open, to end by default");
        // the entries after the budget: each claim ends at its default rung, anyone sweeps, anyone releases
        uint256 worst;
        for (uint64 c = 0; c < 16; c++) {
            _coolNow();
            uint256 g0 = gasleft();
            term(inst).advanceClaim(c);
            uint256 u = g0 - gasleft();
            if (u > worst) worst = u;
        }
        _coolNow();
        uint256 g1 = gasleft();
        inst.sweep(SERVING_PAYOUT, address(tok));
        uint256 gs = g1 - gasleft();
        _coolNow();
        g1 = gasleft();
        term(inst).release("", "");
        uint256 gr = g1 - gasleft();
        console2.log("after the budget, cold: worst advanceClaim", worst, "sweep", gs);
        console2.log("  release", gr);
        assertEq(vw(address(inst)).status().phase, 3, "released");
        assertLt(worst + gs + gr, 3_000_000);
    }

    function _coolNow() internal {
        bool c = cold;
        cold = true;
        _cool();
        cold = c;
    }

    /// The router track's worst draw inside the budget: panels up to the largest whose init fits with sixteen
    /// types, sixteen claims open, every draw up to the last (2,040 seats open) measured with a router that
    /// answers at once, and the last two also with one that burns all of its ROUTE_GAS.
    function test_gas_routerTrackWorstDrawInTheBudget() public {
        uint256[3] memory ms = [uint256(250), 298, 340];
        uint256[3] memory cs = [uint256(16), 16, 7];
        for (uint256 k = 0; k < 3; k++) {
            uint256 snap = vm.snapshotState();
            (steered, burnProbe, next, maxBurn, cold) = (true, true, 0, 0, true);
            (uint256 d,, uint256 s) = _guildDepartures(ms[k], cs[k], true);
            (steered, burnProbe, cold) = (false, false, false);
            console2.log("steered router, members", ms[k], "claims open", cs[k]);
            console2.log("  init", lastInit);
            console2.log("  worst redraw", d, "last draw at seats", lastDrawSeats);
            console2.log("  worst redraw with a router burning its gas", maxBurn);
            console2.log("  the redraw's calldata and base", drawIntrinsic);
            console2.log("  a transaction's worst", maxBurn + drawIntrinsic);
            console2.log("  seats at the end", s);
            assertLt(d + drawIntrinsic, TX_CAP);
            assertLt(maxBurn + drawIntrinsic, TX_CAP);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// The judge's leaving does not walk the seats: resignation on the standing seat and the ruling window's
    /// lapse under advance cost the same at 17 seats and at 3,400 (no router, 200 members, sixteen claims open).
    function test_gas_resignAndLapseFlatInTheSeats() public {
        (probeLapse, cold) = (true, true);
        (, uint256 r, uint256 s) = _guildDepartures(200, 16, false);
        (probeLapse, cold) = (false, false);
        console2.log("no router, members 200, claims 16, cold, seats at the end", s);
        console2.log("  resign min", minResign, "max", r);
        console2.log("  lapse min", minLapse, "max", maxLapse);
        assertEq(s, 3400, "no budget without a router: every member drawn");
        assertLt(r - minResign, 60_000, "resign flat in the seats");
        assertLt(maxLapse - minLapse, 60_000, "the lapse flat in the seats");
        assertLt(r, 1_000_000);
        assertLt(maxLapse, 1_000_000);
    }

    /// The largest panel init takes inside EIP-7825's cap, with the transaction's intrinsic gas and its calldata
    /// counted (4 a zero byte, 16 any other): default types, and sixteen types of two rungs; with no router and
    /// with one.
    function test_gas_largestPanelInitTakes() public {
        for (uint256 k = 0; k < 4; k++) {
            bool router = k % 2 == 1;
            uint256 types = k < 2 ? 0 : 16;
            uint256 lo = 100;
            uint256 hi = 600;
            while (lo < hi) {
                uint256 mid = (lo + hi + 1) / 2;
                if (_initCost(mid, router, types) <= TX_CAP) lo = mid;
                else hi = mid - 1;
            }
            console2.log(router ? "router" : "no router", types == 0 ? "default types" : "16 types x 2 rungs");
            console2.log("  largest panel", lo, "cost", _initCost(lo, router, types));
            console2.log("  one more", _initCost(lo + 1, router, types));
        }
    }

    function _initCost(uint256 n, bool router, uint256 types) internal returns (uint256 cost) {
        uint256 snap = vm.snapshotState();
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        address[] memory m = new address[](n);
        bytes32[] memory w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) {
            m[i] = address(uint160(0xB00000 + i));
            w[i] = WORD;
        }
        address g = address(0x6000000000000000000000000000000000000079);
        address r = router ? address(new ProgRouter()) : address(0);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(g, g);
        pbook.engage(T, m, w, keccak256("roster"), exp, r);
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(g, WORD, quote);
        if (types != 0) t.offer.claimTypes = _bigTypes(types, 2);
        inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 intrinsic = _intrinsic(abi.encodeCall(Miknah.init, (t, quote, ss, ps, m, w)));
        (cold, routerAt) = (true, r);
        _cool();
        cold = false;
        uint256 g0 = gasleft();
        inst.init(t, quote, ss, ps, m, w);
        cost = g0 - gasleft() + intrinsic;
        vm.revertToStateAndDelete(snap);
    }

    /// init alone, by panel size: the freezing's pass over the panel is the square of its length.
    function test_gas_initByPanelSize() public {
        uint256[5] memory ms = [uint256(100), 300, 500, 700, 900];
        for (uint256 k = 0; k < 5; k++) {
            uint256 snap = vm.snapshotState();
            Q memory q = defaultQuote(true);
            bytes memory quote = encodeQuote(q);
            address[] memory m = new address[](ms[k]);
            bytes32[] memory w = new bytes32[](ms[k]);
            for (uint256 i = 0; i < ms[k]; i++) {
                m[i] = address(uint160(0xB00000 + i));
                w[i] = WORD;
            }
            address g = address(0x6000000000000000000000000000000000000078);
            bytes32 T = logic.PROXY_CODEHASH();
            uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
            vm.prank(g, g);
            pbook.engage(T, m, w, keccak256("roster"), exp, address(0));
            vm.roll(vm.getBlockNumber() + 1);
            ContractTerms memory t = guildTerms(g, WORD, quote);
            inst = deployProxy(t);
            bytes memory ss = servingSig(t);
            bytes memory ps = payingSig(t);
            uint256 g0 = gasleft();
            inst.init(t, quote, ss, ps, m, w);
            console2.log("init, members", ms[k], "gas", g0 - gasleft());
            vm.roll(vm.getBlockNumber() + 1);
            g0 = gasleft();
            inst.redraw(m, w);
            console2.log("  first redraw", g0 - gasleft());
            vm.revertToStateAndDelete(snap);
        }
    }

    /// The widest ladders with one candidate, and the widest candidates with the default types.
    function test_gas_initShapes() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        uint256[4] memory nt = [uint256(16), 16, 8, 2];
        uint256[4] memory nr = [uint256(16), 12, 16, 3];
        for (uint256 k = 0; k < 4; k++) {
            uint256 snap = vm.snapshotState();
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            t.offer.claimTypes = _bigTypes(nt[k], nr[k]);
            if (k == 3) {
                Candidate[] memory c32 = new Candidate[](32);
                for (uint256 i = 0; i < 32; i++) {
                    c32[i] = i == 0 ? t.offer.candidates[0] : Candidate(address(uint160(0x9000 + i)), address(0), WORD, keccak256(abi.encode(i)));
                }
                t.offer.candidates = c32;
            }
            inst = deployProxy(t);
            bytes memory ss = servingSig(t);
            bytes memory ps = payingSig(t);
            uint256 g0 = gasleft();
            inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
            console2.log("init types", nt[k], "rungs", nr[k]);
            console2.log("  candidates", k == 3 ? 32 : 1, "gas", g0 - gasleft());
            vm.revertToStateAndDelete(snap);
        }
    }
}
