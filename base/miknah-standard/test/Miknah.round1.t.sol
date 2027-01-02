// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {FixedRouter} from "./replay/ReplayRouters.sol";

/// What the first audit round and the standard's reader asked of the contract: the standby fee credited once
/// its period has run out, the serving side's own money in a row the paying side funded, the release both sides
/// sign with claims open, a claim's clocks before the default rung, and a router that names a party's key.
contract MiknahRound1 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    Q internal q;

    function setUp() public {
        setUpBase();
    }

    function _live() internal {
        (inst, id,, q) = openLive();
    }

    function _file(uint8 ctype, uint8 rung_, address by) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ctype, rung_);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "the instance holds what its ledger accounts for");
    }

    // ------------------------------------------------------------------ the standby fee (standard s7)

    function test_standby_judgeWhoLeavesInsideThePeriodEarnsNothingForIt() public {
        _live();
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(pb - tok.balanceOf(PAYING), 101 ether);
        // the judge resigns in the period's first hour: the fee paid with the period was never the judge's
        vm.warp(vm.getBlockTimestamp() + 1 hours);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        (, uint256 claimable) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 0, "nothing for a period the judge did not stand through");
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        // the term stopped with the judge's leaving: the held fee goes back to the paying side at the next act
        uint256 before = tok.balanceOf(PAYING);
        inst.sweep(PAYING, address(tok));
        vm.warp(vm.getBlockTimestamp() + 31 days);
        term(inst).release("", "");
        assertEq(tok.balanceOf(PAYING) - before, 1 ether + 300 ether + 3 ether + 30 ether, "the fee, the deposit, the reserve, its row");
        _solvent();
    }

    function test_standby_paidAfterThePeriodIsCreditedAtOnce() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "period 0 has run out");
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "period 1 still runs");
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 1 ether);
        // the next payment settles the one before it
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(2);
        assertEq(inst.seatOf(id, 0).standbyCredited, 2 ether);
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 1 ether);
        _solvent();
    }

    function test_standby_heldFeeFollowsTheJudgeWhoStandsAtThePeriodsEnd() public {
        _live();
        vm.prank(PAYING);
        term(inst).pay(0);
        // the term is cut by a claim while period 0 runs: the judge stands by at the stop and is paid for it
        vm.warp(vm.getBlockTimestamp() + 2 days);
        _file(1, 1, PAYING);
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 1 ether);
        inst.sweep(JUDGE_A, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "due once the term has stopped");
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 0);
        _solvent();
    }

    // ------------------------------------------------------------------ the rows at the end (standard s2)

    function test_release_servingSidesOwnMoneyInAPayingFundedRowReturnsToItsFund() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        // the serving side's claim at rung 2: demand 400, fee 40 against a row of 30
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        uint256 fundBefore = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(fundBefore - tok.balanceOf(SERVING), 10 ether, "the serving side's fund tops its row up");
        // both sides settle at nothing and release
        bytes32 d = verifier.digest(address(inst), settleHash(0, 0, vm.getBlockTimestamp() + 1 days));
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        vm.prank(PAYING);
        term(inst).settle(0, 0, vm.getBlockTimestamp() + 1 days, "", "");
        assertEq(MiknahBench(address(term(inst))).escrow().rowServing, 40 ether);
        uint256 payoutBefore = tok.balanceOf(SERVING_PAYOUT);
        fundBefore = tok.balanceOf(SERVING);
        bytes32 r = verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        vm.prank(PAYING);
        term(inst).release("", "");
        assertEq(tok.balanceOf(SERVING) - fundBefore, 50 ether + 10 ether, "the bond and its own top-up, back at the fund");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - payoutBefore, 30 ether, "the row the paying side funded");
        _solvent();
    }

    // ------------------------------------------------------------------ release under both consents (standard s10)

    function test_release_bothSidesWithAClaimOpen_endsItSettledAtNothing() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        assertEq(inst.seatOf(id, 1).state, 1);
        // a stranger cannot, one side alone cannot
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).release("", "");
        bytes32 r = verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(SERVING);
        logic.consent(SERVING, r);
        // the claim is the serving side's: the paying side cannot end it by a release, whatever consents it holds
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", "");
        // the serving side gives its claim up by sending the release itself, with the paying side's consent
        vm.prank(PAYING);
        logic.consent(PAYING, r);
        vm.prank(SERVING);
        term(inst).release("", "");
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 4, "settled");
        assertEq(c.executed, 0);
        assertEq(inst.seatOf(id, 1).state, 5, "the claim's seat closes");
        assertEq(inst.seatOf(id, 1).rulingCredited, 0);
        MiknahStore.Status memory s = MiknahBench(address(term(inst))).status();
        assertEq(s.phase, 3);
        assertEq(s.terminal, 0);
        assertEq(s.openClaims, 0);
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.locked + e.deposit + e.bond + e.rowPaying + e.rowServing + e.reserve, 0);
        _solvent();
    }

    // ------------------------------------------------------------------ a claim's clocks first (standard s6, s8)

    function test_noJudge_aClaimPastItsFollowUpWindowLapses() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        // the claimant lets its follow-up window run out; then the judge leaves on the standing seat
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        uint256 before = tok.balanceOf(SERVING_PAYOUT);
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 5, "lapsed by its own clock, judge or no judge");
        assertEq(c.executed, 0);
        // what the call paid first is the overdue dues, a fact that needs no judge
        assertEq(tok.balanceOf(SERVING_PAYOUT) - before, 200 ether, "periods 0 and 1, overdue");
        _solvent();
    }

    function test_noJudge_aContestedClaimInsideItsWindowEndsAtTheDefaultRung() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        term(inst).advanceClaim(0);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).outcome, 6);
        _solvent();
    }

    // ------------------------------------------------------------------ the router and the parties (standard s4)

    function test_router_namingAPartysKeySeatsNobody() public {
        fundBoth();
        Q memory gq = defaultQuote(true);
        bytes memory quote = encodeQuote(gq);
        address guild = address(0x6000000000000000000000000000000000000001);
        address[] memory members = new address[](2);
        bytes32[] memory words = new bytes32[](2);
        (members[0], members[1], words[0], words[1]) = (PAYING, JUDGE_A, WORD, WORD);
        FixedRouter router = new FixedRouter(0);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 365 days);
        vm.prank(guild, guild);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(router));
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(guild, WORD, quote);
        uint256 pb = tok.balanceOf(PAYING);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        MiknahStore.Status memory s = MiknahBench(address(term(inst))).status();
        assertEq(s.seats, 0, "the paying side's own key is never seated");
        assertEq(s.terminal, 2, "no usable panel while activating: void");
        assertEq(tok.balanceOf(PAYING), pb);
    }

    // ------------------------------------------------------------------ what a claim collects (standard s8)

    function test_respondPay_paysWhatIsStillOwed_notTheDemandAsFiled() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).demand, 400 ether, "periods 0 to 2 and one notice period");
        // the judge leaves inside the response window; period 0 has fallen due, period 1 has not
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        uint256 payout = tok.balanceOf(SERVING_PAYOUT);
        uint256 fund = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - payout, 400 ether, "what was owed, once");
        assertEq(fund - tok.balanceOf(PAYING), 300 ether, "the fund pays what the deposit did not");
        assertEq(MiknahBench(address(term(inst))).claimOf(0).outcome, 1);
        _solvent();
    }

    function _advanceTerms() internal returns (ContractTerms memory t, bytes memory quote) {
        fundBoth();
        q = defaultQuote(true);
        quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.dueOffset = 0;
        // the serving side's type for unpaid dues; the paying side's for dues paid ahead
        Rung[] memory a = new Rung[](2);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        Rung[] memory b = new Rung[](2);
        b[0] = rung(0, 0, 0, 0, 0, 0, 0);
        b[1] = rung(0, 0, 0, 0, 10000, 0, 1);
        t.offer.claimTypes = new ClaimType[](2);
        t.offer.claimTypes[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 0, a);
        t.offer.claimTypes[1] = ClaimType(1, 30 days, keccak256("class: dues paid ahead"), 0, b);
    }

    function test_prepaid_aPeriodAClaimWroteOffWasNeverPaidAhead() public {
        (ContractTerms memory t, bytes memory quote) = _advanceTerms();
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        // periods 1 and 2 are never paid; the serving side files for them, the paying side contests, and the
        // serving side lets its follow-up window run out: the claim lapses and collects nothing
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        _file(0, 1, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).outcome, 5, "lapsed");
        assertEq(MiknahBench(address(term(inst))).claimOf(0).executed, 0);
        MiknahStore.Status memory s = MiknahBench(address(term(inst))).status();
        assertEq(s.settled, 3, "written off");
        assertEq(s.paidThrough, 1, "and never paid");
        // the last period is settled and was never paid: the paying side has nothing paid ahead to claim back
        _file(1, 1, PAYING);
        assertEq(MiknahBench(address(term(inst))).claimOf(1).demand, 0, "nothing was paid ahead");
        _solvent();
    }

    /// Dues a claim collected in full were paid, by whatever way the money came: out of the deposit on silence,
    /// or from the paying side's fund by `respondPay`. The last period, paid so and cut short, is paid ahead.
    function test_prepaid_aPeriodAClaimCollectedInFullWasPaidAhead() public {
        (ContractTerms memory t, bytes memory quote) = _advanceTerms();
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        _file(0, 1, SERVING);
        uint256 snap = vm.snapshotState();
        // on silence: the two periods out of the deposit
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).executed, 200 ether);
        assertEq(MiknahBench(address(term(inst))).status().paidThrough, 3);
        _file(1, 1, PAYING);
        assertEq(MiknahBench(address(term(inst))).claimOf(1).demand, 100 ether, "the last period, collected in full and cut short");
        _solvent();
        vm.revertToState(snap);
        // by `respondPay`: the same two periods from the paying side's fund
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(MiknahBench(address(term(inst))).status().paidThrough, 3);
        _file(1, 1, PAYING);
        assertEq(MiknahBench(address(term(inst))).claimOf(1).demand, 100 ether, "the same by the paying side's own payment");
        _solvent();
    }

    function test_prepaid_aPeriodPaidAheadAndCutShortIsClaimed() public {
        (ContractTerms memory t, bytes memory quote) = _advanceTerms();
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + 3 days);
        _file(1, 1, PAYING);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).demand, 100 ether, "period 0's dues, paid ahead and cut short at the filing");
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[1], 50 ether, "executed as far as the bond reaches");
    }

    function test_executedRung_marksTheDuesItCollectedAsSettled() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        // rung 1 the unpaid dues, rung 2 a fixed sum that names no dues
        Rung[] memory a = new Rung[](3);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(0, 0, 0, 0, 0, 250 ether, 1);
        t.offer.claimTypes[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 1, a);
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 2, SERVING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(MiknahBench(address(term(inst))).claimOf(0).executed, 250 ether, "rung 1's dues of 300, bounded by the demand of 250");
        assertEq(MiknahBench(address(term(inst))).status().settled, 3, "the dues the ruling collected are settled");
        // the judge leaves: nothing of those periods is paid a second time
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        vm.warp(vm.getBlockTimestamp() + 60 days);
        uint256 before = tok.balanceOf(SERVING_PAYOUT);
        term(inst).release("", "");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - before, 30 ether, "its row alone");
        _solvent();
    }

    // ------------------------------------------------------------------ one offer, one contract (standard s5)

    function test_offer_opensOneContract() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Candidate[] memory cs = new Candidate[](2);
        cs[0] = t.offer.candidates[0];
        cs[1] = Candidate(address(0xBEEF), address(0), WORD, keccak256(quote));
        t.offer.candidates = cs;
        (inst, id) = open(t, quote);
        // the same offer under the other pick is another contract id, and is refused
        t.pick = 1;
        Miknah second = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        second.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // and nobody but an instance marks an offer
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(keccak256("some contract"), keccak256("some offer"));
    }

    // ------------------------------------------------------------------ the draw's cost (standard s4)

    function test_draw_costsOnePassOverThePanel_whateverTheSeatsOpened() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        address guild = address(0x6000000000000000000000000000000000000001);
        uint256 n = 300;
        address[] memory members = new address[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) {
            members[i] = address(uint160(0x00100000000000000000000000000000000A0000) + uint160(i));
            words[i] = WORD;
        }
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(guild, guild);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(guild, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        bytes32 h = sha256(RESIGNATION);
        uint256 worst;
        uint256 firstLeave;
        uint256 lastLeave;
        for (uint64 k = 0; k < 60; k++) {
            vm.roll(vm.getBlockNumber() + 1);
            uint256 g = gasleft();
            inst.redraw(members, words);
            g -= gasleft();
            if (g > worst) worst = g;
            address j = inst.seatOf(id, k).judge;
            vm.prank(j, j);
            g = gasleft();
            inst.resign(id, k, h, RESIGNATION);
            g -= gasleft();
            if (k == 1) firstLeave = g;
            lastLeave = g;
        }
        assertLt(worst, 3_000_000, "a draw over three hundred members after sixty seats stays far inside one transaction");
        // a judge's leaving walks the claims and never the seats
        assertLt(lastLeave, firstLeave + 20_000, "a resignation costs the same after sixty seats as after two");
        assertEq(MiknahBench(address(term(inst))).status().seats, 60);
    }
}
