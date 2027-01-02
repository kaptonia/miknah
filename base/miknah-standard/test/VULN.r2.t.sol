// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Candidate, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {FixedRouter} from "./replay/ReplayRouters.sol";
import {VToken} from "./VULN.r1port.t.sol";

// =====================================================================================================
// VULN seat, audit round 2, carried to the round-3 bytes. The three functions named obsolete_* asserted
// round-2 behaviour the round-3 bytes changed; they are kept as the record and are not run; test/VULN.r3.t.sol
// asserts the new behaviour. VULN seat, audit round 2: the round-1 findings on the new bytes, and the new surfaces by class.
// =====================================================================================================

contract VULN2Named is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    Q internal q;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000077);

    function setUp() public {
        setUpBase();
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    function _one(uint8 ty_, uint8 rg_) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
    }

    function _file(uint8 ty_, uint8 rg_, address by) internal {
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(ty_, rg_);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    function _vtoken() internal returns (VToken v) {
        v = new VToken();
        tok = MockERC20(address(v));
    }

    function _live() internal {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
    }

    function _resign(uint64 seat) internal {
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, seat, h, RESIGNATION);
    }

    // ================================================================== round-1 findings, new behaviour

    /// L-1 (round 1): the claim whose follow-up window ran out lapses after the judge leaves, nothing executed.
    function test_r1L1_lapsedClaimStaysLapsedAfterTheJudgeLeaves() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.offer.claimTypes[1].noJudgeRung = 2;
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(1, 2, PAYING);
        vm.prank(SERVING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _resign(0);
        assertTrue(_b().status().noJudge);
        vm.prank(STRANGER);
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = _b().claimOf(0);
        assertEq(c.outcome, 5, "lapsed by its own clock");
        assertEq(c.executed, 0);
        assertEq(_b().escrow().bond, 50 ether, "the bond is whole");
        _solvent();
    }

    /// L-1 residue: on the fixture's unpaid-dues claim the two orders still differ by the dues that had fallen
    /// due: the lapse before the judge leaves writes periods 0 and 1 off; after it, step 3 pays them first.
    function test_r1L1_fixtureTerms_ordersDifferByTheOverdueDues() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        uint256 snap = vm.snapshotState();
        term(inst).advanceClaim(0);
        _resign(0);
        inst.sweep(SERVING_PAYOUT, address(tok));
        uint256 a = tok.balanceOf(SERVING_PAYOUT);
        vm.revertToState(snap);
        _resign(0);
        vm.prank(STRANGER);
        term(inst).advanceClaim(0);
        uint256 b = tok.balanceOf(SERVING_PAYOUT);
        assertEq(_b().claimOf(0).outcome, 5, "the claim itself lapses in both orders");
        assertEq(a, 0, "lapsed first: periods 0 and 1 written off with it");
        assertEq(b, 200 ether, "judge gone first: periods 0 and 1 paid out of the deposit before the lapse");
    }

    /// I-1 (round 1): the three life sums now stop at 2^256 - 1. The seat counters `standbyCredited` and
    /// `rulingCredited` still add with overflow checks, and the held standby fee now settles inside the `live`
    /// modifier of every parties'-side call: once a seat's counter would pass 2^256 - 1, every such call reverts,
    /// release included, and the deposit stays locked. Extreme amounts only (dues near 2^254 with a 100% premium).
    function obsolete_test_r1I1_residue_seatCounterOverflowFreezesThePartiesSide() public {
        uint256 fee = (uint256(1) << 254) - 1;
        VToken v = _vtoken();
        q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (10000, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (tt.offer.fee, tt.offer.depositPeriods, tt.offer.bond) = (fee, 1, 0);
        v.mint(PAYING, 4 * fee);
        vm.prank(PAYING);
        v.approve(address(logic), type(uint256).max);
        (inst, id) = open(tt, quote);
        for (uint64 k = 0; k < 4; k++) {
            vm.prank(PAYING);
            term(inst).pay(k);
            vm.prank(SERVING_PAYOUT);
            v.transfer(PAYING, fee);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
            inst.advance(id, 0);
            vm.prank(JUDGE_A);
            inst.withdraw(address(v), JUDGE_A, JUDGE_A);
            vm.prank(JUDGE_A);
            v.transfer(PAYING, fee);
        }
        assertEq(inst.seatOf(id, 0).standbyCredited, 4 * fee);
        vm.prank(PAYING);
        term(inst).pay(4);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        bytes memory panic = abi.encodeWithSignature("Panic(uint256)", uint256(0x11));
        vm.expectRevert(panic);
        inst.advance(id, 0);
        vm.prank(PAYING);
        vm.expectRevert(panic);
        term(inst).pay(5);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        vm.expectRevert(panic);
        term(inst).fileClaim(ty, rg, sg);
        bytes32 rd = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory ss = sign(SERVING_PK, rd);
        vm.prank(PAYING);
        vm.expectRevert(panic);
        term(inst).release(ss, "");
        assertEq(_b().escrow().deposit, fee, "the deposit stays where it is");
    }

    /// I-6 (round 1): a judge whose ruling window ran out on a claim seat can no longer resign on the standing
    /// seat; the lapse is recorded by anyone's advance.
    function obsolete_test_r1I6_resignRefusedWhileAnotherSeatsRulingWindowRanOut() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        inst.resign(id, 0, h, RESIGNATION);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed");
        assertEq(inst.seatOf(id, 0).state, 5);
    }

    /// I-11 (round 1), the rule as now written: of a serving row the paying side funded, what the row holds
    /// beyond the funding returns to servingFund. Where the row first paid a ruling fee and the serving side then
    /// topped it up, part of the top-up is counted as funding and goes to servingPayout: both are the serving side's.
    function test_r1I11_ownTopUpCountedAgainstTheFunding() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING); // claim 0, seat 1: demand 400, fee 40
        _file(1, 1, PAYING); // claim 1, seat 2: demand 25, fee 5
        // claim 1: the serving side bears the fee; its row pays 5 to the judge
        vm.prank(SERVING);
        term(inst).contest(1, "");
        vm.prank(PAYING);
        term(inst).followUp(1, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 2, eh, 1, ENTRY, "");
        assertEq(_b().escrow().rowServing, 25 ether);
        // claim 0: the serving side's fee of 40 takes the row's 25 and 15 from servingFund; the paying side bears
        vm.prank(PAYING);
        term(inst).contest(0, "");
        uint256 sf = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(sf - tok.balanceOf(SERVING), 15 ether, "the serving side's own top-up");
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(_b().escrow().rowServing, 40 ether);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        uint256 fundBefore = tok.balanceOf(SERVING);
        uint256 payoutBefore = tok.balanceOf(SERVING_PAYOUT);
        term(inst).release("", "");
        // the bond left (50 - 25 executed) and 10 of the 15 back to the fund; 30 to the payout, 5 of them the
        // serving side's own
        assertEq(tok.balanceOf(SERVING) - fundBefore, 25 ether + 10 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - payoutBefore, 30 ether);
        _solvent();
    }

    // ================================================================== class 4: the logic's two-step fallback

    /// The term module's empty revert hands the call to the bench module, which knows no member of the term
    /// module: a malformed or starved call to a term member still reverts and moves nothing; a term member's
    /// revert with data comes back as it was; the views reach the bench.
    function test_safe_twoStepFallbackNeverLetsABenchMemberAnswerATermCall() public {
        _live();
        uint256 pb = tok.balanceOf(PAYING);
        // malformed calldata: the term module's decoder reverts with nothing, the bench knows no `pay`
        vm.prank(PAYING);
        (bool ok, bytes memory ret) = address(inst).call(abi.encodePacked(MiknahTerm.pay.selector, uint32(0)));
        assertFalse(ok);
        assertEq(ret.length, 0);
        // a call starved of gas runs out inside the term module, falls to the bench, and reverts there
        vm.prank(PAYING);
        (ok, ret) = address(inst).call{gas: 60_000}(abi.encodeCall(MiknahTerm.pay, (uint64(0))));
        assertFalse(ok);
        assertEq(_b().status().settled, 0);
        assertEq(tok.balanceOf(PAYING), pb);
        // a term member's own refusal keeps its bytes
        vm.prank(PAYING);
        (ok, ret) = address(inst).call(abi.encodeCall(MiknahTerm.pay, (uint64(5))));
        assertFalse(ok);
        assertEq(bytes4(ret), MiknahStore.BadPeriod.selector);
        // the views, by the second step and under the tag, answer alike
        (ok, ret) = address(inst).staticcall(abi.encodeCall(MiknahBench.status, ()));
        assertTrue(ok);
        bytes memory viaTag;
        (ok, viaTag) = address(inst).staticcall(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(MiknahBench.status, ())));
        assertTrue(ok);
        assertEq(keccak256(ret), keccak256(viaTag));
        // a paid period, then the same through the fallback
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(_b().status().settled, 1);
    }

    /// I: the views of the bench module are reached only after the term module answers that it knows no such
    /// member; with the term module missing they revert ModuleMissing, though they need nothing of it.
    function test_I_viewsNeedTheTermModule() public {
        _live();
        vm.etch(address(termModule), "");
        vm.expectRevert(MiknahStore.ModuleMissing.selector);
        _b().status();
        // under the tag the bench answers without the term module
        (bool ok,) = address(inst).staticcall(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(MiknahBench.status, ())));
        assertTrue(ok);
    }

    // ================================================================== class 4/5/8: take

    /// `take` is written by an instance inside `init` alone, and an `init` that fails after it leaves no mark.
    function test_safe_takeRollsBackWithAFailedInitAndIsNoRegistryOnAnInstance() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (bytes32 cid, bytes32 oh) = contractIdOf(tt);
        inst = deployProxy(tt);
        bytes memory ss = servingSig(tt);
        bytes memory ps = payingSig(tt);
        // the serving side's allowance is gone: init fails at the pull, after `take`
        vm.prank(SERVING);
        tok.approve(address(logic), 0);
        vm.expectRevert();
        inst.init(tt, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.taken(oh), "the mark went with the failed init");
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        inst.init(tt, quote, ss, ps, new address[](0), new bytes32[](0));
        assertTrue(logic.taken(oh));
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        inst.init(tt, quote, ss, ps, new address[](0), new bytes32[](0));
        // the registry is the logic's: on an instance `take` is refused and `taken` reads empty storage
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.take(cid, oh);
        assertFalse(inst.taken(oh));
        vm.prank(STRANGER);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(cid, oh);
    }

    /// A token's hook inside the pull of `init` cannot mark an offer: it is no instance.
    function test_safe_takeFromATokenHookIsRefused() public {
        VToken v = _vtoken();
        v.mint(SERVING, 1_000_000 ether);
        v.mint(PAYING, 1_000_000 ether);
        vm.prank(SERVING);
        v.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        v.approve(address(logic), type(uint256).max);
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (bytes32 cid,) = contractIdOf(tt);
        v.setHook(address(logic), abi.encodeCall(Miknah.take, (cid, keccak256("another offer"))), false, true);
        (inst, id) = open(tt, quote);
        assertTrue(v.hookRan());
        assertEq(bytes4(v.lastRet()), MiknahStore.NotInstance.selector);
        assertFalse(logic.taken(keccak256("another offer")));
    }

    // ================================================================== class 6: the held standby fee

    /// I: a held standby fee that falls back to the paying side is credited to payingFund and not pushed by the
    /// call that settles it (here a filing, which pushes nothing to payingFund); s2 says a credit to a party is
    /// pushed in the same transaction.
    function test_I_returnedStandbyFeeStaysOwed() public {
        _live();
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(_b().escrow().standbyHeld, 1 ether);
        vm.warp(vm.getBlockTimestamp() + 1 hours);
        _resign(0);
        uint256 pb = tok.balanceOf(PAYING);
        _file(0, 1, SERVING);
        assertEq(_b().escrow().standbyHeld, 0);
        assertEq(inst.owed(PAYING, address(tok)), 1 ether, "credited and left owed");
        assertEq(tok.balanceOf(PAYING), pb);
        _solvent();
    }

    // ================================================================== class 8: a Release() given out earlier

    /// To the judge: a Release() consent given out once now also ends the giver's later open claims at nothing.
    /// The serving side signs a release offer; it is not taken; later the serving side files for unpaid dues; the
    /// paying side joins the old offer and releases, the claim ending `settled` at 0 and the deposit going back.
    function obsolete_test_toJudge_oldReleaseConsentEndsALaterOpenClaimAtNothing() public {
        _live();
        bytes32 rd = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory oldOffer = sign(SERVING_PK, rd);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1, SERVING);
        assertEq(_b().claimOf(0).demand, 300 ether);
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).release(oldOffer, "");
        MiknahStore.Claim memory c = _b().claimOf(0);
        assertEq(c.outcome, 4);
        assertEq(c.executed, 0);
        assertEq(tok.balanceOf(PAYING) - pb, 300 ether + 30 ether, "deposit and its row back; the reserve paid the standby on the write-off");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 30 ether, "the serving row the paying side funded, nothing for the dues");
    }
}

// =====================================================================================================
// The guild track: the bitmap across words, repeats, and the router's place
// =====================================================================================================

contract VULN2Guild is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    Miknah internal inst;
    bytes32 internal id;
    address[] internal members;
    bytes32[] internal words;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    /// 300 places: 0..255 the serving side's key (out of the pool), 256 J1, 257 J2, 258..299 J1 again.
    function _panel300() internal {
        delete members;
        delete words;
        for (uint256 i = 0; i < 300; i++) {
            members.push(i < 256 ? SERVING : (i == 257 ? J2 : J1));
            words.push(WORD);
        }
    }

    function _openOn(address router, bool auto_) internal {
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, router);
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(auto_));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
    }

    function _draw() internal {
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
    }

    function _resign(uint64 seat) internal {
        address j = inst.seatOf(id, seat).judge;
        bytes32 h = sha256(RESIGNATION);
        vm.prank(j, j);
        inst.resign(id, seat, h, RESIGNATION);
    }

    /// No router: the pool is the two places of the second word; the draws seat both, once each, and the third
    /// finds the pool empty.
    function test_safe_bitmapAcrossWordsWithRepeats() public {
        _panel300();
        uint256 g = gasleft();
        _openOn(address(0), true);
        emit log_named_uint("engage and init, 300 places", g - gasleft());
        (,,, uint256 size,) = _b().panel();
        assertEq(size, 2, "places 256 and 257");
        _draw();
        address a = inst.seatOf(id, 0).judge;
        assertTrue(a == J1 || a == J2);
        _resign(0);
        _draw();
        address b = inst.seatOf(id, 1).judge;
        assertTrue((b == J1 || b == J2) && b != a, "the other one");
        _resign(1);
        g = gasleft();
        _draw();
        emit log_named_uint("the third draw, 300 places", g - gasleft());
        assertTrue(_b().status().noJudge, "the pool is empty");
        assertEq(_b().status().seats, 2);
    }

    /// A router naming a repeat of J1 seats J1 by its first place; naming it again after J1 left seats nobody;
    /// naming the serving side's key seats nobody.
    function test_safe_routerPlaceIsTheFirstPlace() public {
        _panel300();
        _openOn(address(new FixedRouter(299)), true);
        _draw();
        assertEq(inst.seatOf(id, 0).judge, J1);
        _resign(0);
        _draw();
        assertTrue(_b().status().noJudge, "J1's place is drawn");
    }

    /// I: the pool leaves out a party's record but tells its own members apart by address: two addresses of one
    /// member's record are two places, so a judge who resigned is drawn back under its other address and the
    /// same current key judges again.
    function test_I_poolDistinctByAddressNotByRecord() public {
        uint256 pk2 = 0xA0B2;
        address j1b = vm.addr(pk2);
        vm.prank(J1);
        sbook.declare(j1b);
        vm.prank(j1b);
        sbook.accede(J1);
        assertEq(sbook.current(J1), j1b);
        delete members;
        delete words;
        members.push(J1);
        members.push(j1b);
        words.push(WORD);
        words.push(WORD);
        _openOn(address(0), true);
        (,,, uint256 size,) = _b().panel();
        assertEq(size, 2, "one record, two places");
        _draw();
        address first = inst.seatOf(id, 0).judge;
        bytes32 h = sha256(RESIGNATION);
        vm.prank(j1b, j1b);
        inst.resign(id, 0, h, RESIGNATION);
        _draw();
        address second = inst.seatOf(id, 1).judge;
        assertTrue(first != second);
        assertEq(sbook.current(first), sbook.current(second), "the same key stands again");
        assertEq(_b().status().phase, 2);
    }

    function test_safe_routerNamingAPartyKeyOnAnotherWordSeatsNobody() public {
        _panel300();
        _openOn(address(new FixedRouter(200)), false);
        _draw();
        assertEq(_b().status().phase, 3, "an activating contract is void");
        assertEq(_b().status().terminal, 2);
    }
}
