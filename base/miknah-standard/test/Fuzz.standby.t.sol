// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw, ProgRouter} from "./Fuzz.Support.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";

/// The held standby fee (standard s7) at each moment the standing seat changes: who earns it, and when it goes
/// back to the paying side. Written for the round-2 mutants of the held fee (FUZZ-mut/mutants2.py N04 to N11).
contract FuzzStandby is MiknahBase {
    bytes32 internal HR;
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000044);

    function setUp() public {
        setUpBase();
        fundBoth();
        HR = sha256(RESIGNATION);
    }

    function _ms(uint256 n) internal pure returns (address[] memory m) {
        m = new address[](n);
        for (uint256 i = 0; i < n; i++) m[i] = address(uint160(0xA4A000 + i));
    }

    function _ws(uint256 n) internal pure returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = WORD;
    }

    /// A live guild contract under a quote with or without consent carried, its first judge standing.
    function _guild(bool auto_) internal returns (address a) {
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, _ms(4), _ws(4), keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(auto_);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), _ms(4), _ws(4));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        a = inst.seatOf(id, 0).judge;
        if (!auto_) {
            vm.prank(a, a);
            inst.accept(id, 0);
        }
    }

    /// Period 0 paid a day before its end: its fee (1 ether) held.
    function _payInside() internal {
        vm.warp(vm.getBlockTimestamp() + PERIOD - 1 days);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether);
    }

    function _paid1() internal view returns (uint256 p) {
        (, p,) = vw(address(inst)).paidOut();
    }

    /// N06: a judge who stood to the end of the period and leaves afterwards earns its fee, settled as it leaves.
    function test_s_judgeWhoStoodToTheEndEarnsItOnLeaving() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        _payInside();
        vm.warp(vm.getBlockTimestamp() + 2 days);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "settled to the judge who stood at the period's end");
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
    }

    /// N07: a release by both sides inside the period returns the held fee to the paying side with the rest.
    function test_s_releaseInsideThePeriodReturnsTheHeldFee() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        _payInside();
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(SERVING);
        term(inst).release(ss, ps);
        assertEq(tok.balanceOf(PAYING) - pb, 300 ether + 3 ether + 30 ether + 1 ether, "deposit, reserve, row and the held fee");
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
    }

    /// N04: the next judge accepts after the period ran out with nobody standing: the fee went back to the paying
    /// side, and the judge who accepts earns none of it.
    function test_s_acceptAfterThePeriodRanOutWithNobodyStanding() public {
        address a = _guild(false);
        _payInside();
        vm.prank(a, a);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address b = inst.seatOf(id, 1).judge;
        vm.warp(vm.getBlockTimestamp() + 1 days + 1 hours);
        uint256 p1 = _paid1();
        vm.prank(b, b);
        inst.accept(id, 1);
        assertEq(_paid1() - p1, 1 ether, "back to the paying side at the acceptance");
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0, "the judge who came after earns nothing of it");
    }

    /// N05: the next judge accepts while the period still runs: the fee stays held and is that judge's at the end.
    function test_s_acceptInsideThePeriodEarnsTheFeeAtItsEnd() public {
        address a = _guild(false);
        _payInside();
        vm.prank(a, a);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address b = inst.seatOf(id, 1).judge;
        uint256 p1 = _paid1();
        vm.prank(b, b);
        inst.accept(id, 1);
        assertEq(_paid1(), p1, "nothing back yet");
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether, "still held");
        vm.warp(vm.getBlockTimestamp() + 1 days + 1 hours);
        inst.advance(id, 1);
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether, "the standing seat's advance settles nothing");
        inst.sweep(address(0xD00D), address(tok));
        assertEq(inst.seatOf(id, 1).standbyCredited, 1 ether, "the judge standing at the end, by anyone's sweep");
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
    }

    /// N09: consent carried: the next judge is seated and accepted by the draw after the period ran out with
    /// nobody standing: the fee goes back to the paying side in that draw.
    function test_s_drawAfterThePeriodRanOutWithConsentCarried() public {
        address a = _guild(true);
        _payInside();
        vm.prank(a, a);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.warp(vm.getBlockTimestamp() + 1 days + 1 hours);
        vm.roll(vm.getBlockNumber() + 1);
        uint256 p1 = _paid1();
        inst.redraw(_ms(4), _ws(4));
        assertEq(_paid1() - p1, 1 ether, "back to the paying side in the draw");
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
    }

    /// N11: a period paid after the term stopped and before the period's end: its fee is the judge's at once.
    function test_s_paidAfterTheStopIsCreditedAtOnce() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        vm.prank(PAYING);
        term(inst).pay(0);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 1);
        vm.prank(PAYING);
        term(inst).fileClaim(ty, rg, sg);
        uint256 before = inst.seatOf(id, 0).standbyCredited;
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(inst.seatOf(id, 0).standbyCredited - before, 1 ether, "credited in the payment itself");
        assertEq(vw(address(inst)).escrow().standbyHeld, 0);
    }
}

/// paidThrough and the paid-ahead part (standard s8), for the round-2 mutants N21 and N27.
contract FuzzPaidAhead is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _file(uint8 t, uint8 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (t, r);
        vm.prank(PAYING);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// N21: with no judge, overdue dues the deposit cannot cover are settled but not paid: the last period was
    /// never paid ahead, and a claim for what was paid ahead finds nothing.
    function test_p_overdueTheDepositCannotCoverIsNotPaidAhead() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.depositPeriods = 1;
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory l = new Rung[](2);
        l[1] = Rung(0, 0, 0, 0, 10000, 1 ether, 1);
        cts[0] = ClaimType(1, 30 days, keccak256("ahead"), 0, l);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.warp(vm.getBlockTimestamp() + 6 days);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(vw(address(inst)).status().settled, 3, "periods 0 to 2 settled out of the deposit");
        assertEq(vw(address(inst)).escrow().deposit, 0, "which covered one of them");
        _file(0, 1);
        assertEq(vw(address(inst)).claimOf(0).demand, 1 ether, "the fixed part alone: the last period was never paid");
    }

    /// N27: a claim filed at a rung with no paid-ahead part and ruled at one with it counts the paid-ahead part
    /// as collected: a second claim does not collect it again.
    function test_p_paidAheadCollectedByTheRungRuled() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 1000 ether;
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        a[1] = Rung(0, 0, 0, 0, 10000, 1 ether, 1);
        a[2] = Rung(0, 0, 0, 0, 0, 500 ether, 1);
        cts[0] = ClaimType(1, 30 days, keccak256("ruled lower"), 0, a);
        Rung[] memory b = new Rung[](2);
        b[1] = Rung(0, 0, 0, 0, 10000, 1 ether, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("again"), 0, b);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.prank(PAYING);
        term(inst).pay(1);
        _file(0, 2);
        _file(1, 1);
        vm.prank(SERVING);
        term(inst).contest(0, "");
        vm.prank(PAYING);
        term(inst).followUp(0, "");
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, 1, HE, 1, ENTRY, "");
        assertEq(vw(address(inst)).claimOf(0).executed, 101 ether, "the period paid ahead and the fixed part");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(1);
        assertEq(vw(address(inst)).claimOf(1).executed, 1 ether, "the paid-ahead part was collected once");
    }
}

/// The pool by record (standard s4), for the round-2 mutants N47 and N53.
contract FuzzPoolRecord is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000033);

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _words(uint256 n) internal pure returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = WORD;
    }

    function _engage(address[] memory ms, address router) internal {
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, ms, _words(ms.length), keccak256("roster"), exp, router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    /// N47: the terms write the serving side's older key S while its record now acts by S2, and the panel lists
    /// S2 alone: the pool compares current keys, so S2 is left out and the panel has no pool.
    function test_r_termsWithAnOlderKey_panelWithTheCurrentOne() public {
        uint256 newPk = 0x5E4;
        address S2 = vm.addr(newPk);
        vm.prank(SERVING);
        sbook.declare(S2);
        vm.prank(S2);
        sbook.accede(SERVING);
        address[] memory ms = new address[](1);
        ms[0] = S2;
        _engage(ms, address(0));
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote); // servingKey S, as the terms were written
        inst = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        // the key in office records its consent under the party: a slot at `init` takes the recorded key's
        // signature alone, and only while that key is in office (s2a, s5)
        bytes32 od = verifier.digest(address(logic), oh);
        bytes memory ps = payingSig(t);
        bytes memory byNew = sign(newPk, od);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, byNew, ps, ms, _words(1));
        vm.prank(S2);
        logic.consent(SERVING, od);
        vm.expectRevert(MiknahVerifier.NoMembers.selector);
        inst.init(t, quote, "", ps, ms, _words(1));
    }

    /// N53: a router names the second place of a member the panel lists twice: the member's first place carries
    /// its bits, and the member is seated.
    function test_r_routerNamingARepeatSeatsTheMember() public {
        ProgRouter r = new ProgRouter();
        r.set(0, 1);
        address[] memory ms = new address[](3);
        (ms[0], ms[1], ms[2]) = (address(0xA78), address(0xA78), address(0xA79));
        _engage(ms, address(r));
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, _words(3));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, _words(3));
        assertEq(inst.seatOf(id, 0).judge, address(0xA78));
        assertEq(vw(address(inst)).status().phase, 2);
    }
}

/// The resignation past a window (standard s3, s9), for the round-2 mutants B05, N66 and N67.
contract FuzzResignWindows is MiknahBase {
    bytes32 internal HR;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        HR = sha256(RESIGNATION);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        uint8[] memory ty = new uint8[](2);
        uint8[] memory rg = new uint8[](2);
        bytes[] memory sg = new bytes[](2);
        (ty[0], rg[0], ty[1], rg[1]) = (0, 1, 1, 1);
        sg[0] = sign(SERVING_PK, actionDigest(address(inst), fileHash(0, 1)));
        sg[1] = sign(PAYING_PK, actionDigest(address(inst), fileHash(1, 1)));
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// B05: a claim's seat whose response window ran out takes no resignation; its clock decides it first.
    function test_w_noResignationPastAResponseWindow() public {
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        inst.resign(id, 1, HR, RESIGNATION);
    }

    /// N66, N67 (round 3: venue/1 s2.10): a judge who let one claim's ruling window run out may still resign on
    /// its standing seat, which has no window; the seat whose window ran out takes `lapsed` in the same call, from
    /// the window's last second plus one, and `closed` at the last second itself.
    function test_w_resignationElsewherePastARulingWindowLapsesThatSeat() public {
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        uint64 end = inst.seatOf(id, 1).windowEnd;
        assertEq(inst.seatOf(id, 1).state, 1);
        vm.warp(end);
        uint256 snap = vm.snapshotState();
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION); // at the window's last second a ruling was still possible
        assertEq(inst.seatOf(id, 0).state, 3);
        assertEq(inst.seatOf(id, 1).state, 5, "closed at the window's last second");
        assertEq(inst.seatOf(id, 2).state, 5, "the other claim's seat, past its response window with no ruling due: closed");
        vm.revertToState(snap);
        vm.warp(uint256(end) + 1);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(id, 0, HR, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned on the seat named");
        assertEq(inst.seatOf(id, 1).state, 4, "the ruling window it let run out: lapsed");
        assertEq(inst.seatOf(id, 2).state, 5, "the seat whose response window ran out, no ruling due: closed");
        assertTrue(vw(address(inst)).status().noJudge, "the named judge left: no judge");
    }
}

/// The router's view lists the judges seated (venue/1 s4), for the round-2 mutant N58.
contract FuzzSeatedList is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000022);

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    /// N58: a plain router (the first member no seat holds) reads the list of judges in its view: after the first
    /// judge leaves, it names the second member, who is seated.
    function test_l_routerSeesTheJudgeWhoLeft() public {
        ProgRouter r = new ProgRouter();
        r.set(5, 0);
        address[] memory ms = new address[](2);
        (ms[0], ms[1]) = (address(0xA81), address(0xA82));
        bytes32[] memory ws = new bytes32[](2);
        (ws[0], ws[1]) = (WORD, WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, ms, ws, keccak256("roster"), exp, address(r));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, ws);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, ws);
        assertEq(inst.seatOf(id, 0).judge, address(0xA81));
        bytes32 h = sha256(RESIGNATION);
        vm.prank(address(0xA81), address(0xA81));
        inst.resign(id, 0, h, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, ws);
        assertEq(inst.seatOf(id, 1).judge, address(0xA82), "the router read the seated judge from its view");
        assertFalse(vw(address(inst)).status().noJudge);
    }
}
