// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// The contract's life on the named track: activation, dues, amendments, the six ends of a claim, the loss of
/// the judge and the default rung, notice and release.
contract MiknahLifecycle is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal t;
    Q internal q;

    function setUp() public {
        setUpBase();
    }

    function _live() internal {
        ContractTerms memory tt;
        (inst, id, tt, q) = openLive();
        _keep(tt);
    }

    function _keep(ContractTerms memory tt) internal {
        t.payingKey = tt.payingKey;
        t.payingFund = tt.payingFund;
        t.pick = tt.pick;
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "the instance holds what its ledger accounts for");
    }

    function _status() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(term(inst))).status();
    }

    // ------------------------------------------------------------------ activation

    function test_init_pullsBothSidesAndActivates() public {
        uint256 p0 = 1_000_000 ether;
        _live();
        // deposit 300, reserve 1% of 300, two rows of lf = 10% of max(300, 50) = 30
        assertEq(tok.balanceOf(PAYING), p0 - 300 ether - 3 ether - 60 ether, "paying side's total");
        assertEq(tok.balanceOf(SERVING), p0 - 50 ether, "serving side's bond");
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.deposit, 300 ether);
        assertEq(e.reserve, 3 ether);
        assertEq(e.bond, 50 ether);
        assertEq(e.rowPaying, 30 ether);
        assertEq(e.rowServing, 30 ether);
        MiknahStore.Status memory s = _status();
        assertEq(s.phase, 2, "live");
        assertEq(s.t0, vm.getBlockTimestamp());
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 0);
        assertEq(seat.judge, JUDGE_A);
        assertEq(seat.accepted, vm.getBlockTimestamp());
        assertEq(seat.state, 0);
        assertEq(seat.rungs, 0, "a standing seat has no ladder");
        assertEq(seat.termsHash, keccak256("terms document"));
        assertEq(seat.amount, 350 ether, "deposit and bond");
        assertEq(seat.windowEnd, 0, "no clock runs on an accepted standing seat");
        _solvent();
    }

    function test_init_refusals() public {
        fundBoth();
        Q memory qq = defaultQuote(true);
        bytes memory quote = encodeQuote(qq);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        Miknah i2 = deployProxy(tt);
        bytes memory ss = servingSig(tt);
        bytes memory ps = payingSig(tt);
        address[] memory m;
        bytes32[] memory w;
        // a signature by another key
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        i2.init(tt, quote, ps, ps, m, w);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(tt, quote, ss, ss, m, w);
        // another quote
        qq.feeBps = 999;
        vm.expectRevert(MiknahStore.BadQuote.selector);
        i2.init(tt, encodeQuote(qq), ss, ps, m, w);
        // changed terms name another address
        ContractTerms memory other = namedTerms(JUDGE_A, quote);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        i2.init(other, quote, ss, ps, m, w);
        // past the expiry
        vm.warp(tt.offer.expiry + 1);
        vm.expectRevert(MiknahStore.Expired.selector);
        i2.init(tt, quote, ss, ps, m, w);
        vm.warp(tt.offer.expiry);
        i2.init(tt, quote, ss, ps, m, w);
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        i2.init(tt, quote, ss, ps, m, w);
        // the logic itself is no instance
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.init(tt, quote, ss, ps, m, w);
    }

    function test_init_consentByCallAndByRegistry() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        Miknah i2 = deployProxy(tt);
        (bytes32 cid, bytes32 oh) = contractIdOf(tt);
        address[] memory m;
        bytes32[] memory w;
        // neither signs: a stranger's call carries no consent
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        i2.init(tt, quote, "", "", m, w);
        // the serving side registers its digest on the logic; the paying side calls
        bytes32 od = verifier.digest(address(logic), oh);
        vm.prank(SERVING);
        logic.consent(SERVING, od);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(tt, quote, "", "", m, w);
        vm.prank(PAYING);
        i2.init(tt, quote, "", "", m, w);
        assertEq(MiknahBench(address(MiknahTerm(address(i2)))).status().phase, 2);
        cid;
    }

    function test_offer_acceptThenLive() public {
        fundBoth();
        Q memory qq = defaultQuote(false);
        bytes memory quote = encodeQuote(qq);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        assertEq(_status().phase, 1, "activating");
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 0);
        assertEq(seat.accepted, 0);
        assertEq(seat.windowEnd, vm.getBlockTimestamp() + 3 days);
        // no dues and no claim before the first acceptance
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(inst).pay(0);
        // a stranger, a contract, and the judge through a contract are refused
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.accept(id, 0);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        judgeCall();
        inst.accept(id, 0);
        assertEq(_status().phase, 2);
        assertEq(_status().t0, vm.getBlockTimestamp(), "the first period starts at the acceptance");
        seat = inst.seatOf(id, 0);
        assertEq(seat.accepted, vm.getBlockTimestamp());
        assertEq(seat.windowEnd, 0);
        judgeCall();
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.accept(id, 0);
    }

    function test_decline_voidsAndReturnsEverything() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        MiknahStore.Status memory s = _status();
        assertEq(s.phase, 3);
        assertEq(s.terminal, 2, "Voided");
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether, "the paying side's money is back, the serving row included");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether);
        assertEq(inst.seatOf(id, 0).state, 3);
        assertEq(inst.seatOf(id, 0).accepted, 0, "a decline leaves accepted at zero");
        assertEq(tok.balanceOf(address(inst)), 0);
    }

    function test_offerExpiry_voids() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 3 days);
        inst.advance(id, 0);
        assertEq(_status().phase, 1, "the last second of the window is the offer's");
        assertEq(inst.advanceOf(id, 0).state, 0);
        vm.warp(vm.getBlockTimestamp() + 1);
        assertEq(inst.advanceOf(id, 0).state, 5);
        inst.advance(id, 0);
        assertEq(_status().terminal, 2);
        assertEq(inst.seatOf(id, 0).state, 5, "closed, never lapsed");
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether);
    }

    // ------------------------------------------------------------------ dues

    function test_pay_creditsServingSideAndStandby() public {
        _live();
        uint256 before = tok.balanceOf(PAYING);
        // only the paying side's current key pays
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        term(inst).pay(0);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(PAYING), before - 101 ether, "dues and the 1% standby fee");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 100 ether);
        // the standby fee is the judge's once the period has run out: held until then
        (, uint256 claimable) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 1 ether);
        inst.sweep(JUDGE_A, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 0, "nothing due while the period runs");
        uint256 snap = vm.snapshotState();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        // the standing seat runs no clock of its own (venue/1 s2.12): `advance` and `advanceOf` leave the fee be
        assertEq(inst.advanceOf(id, 0).standbyFee, 0);
        inst.advance(id, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        // anyone's `sweep` settles it once the period has run out
        inst.sweep(JUDGE_A, address(tok));
        (, claimable) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 1 ether);
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether);
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 0);
        vm.revertToState(snap);
        // period 1 has not begun; period 0 is settled
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadPeriod.selector);
        term(inst).pay(1);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadPeriod.selector);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        // anyone credits a period out of tokens sent in the same transaction
        address stranger = address(0x5712);
        tok.mint(stranger, 101 ether);
        vm.startPrank(stranger);
        vm.expectRevert(MiknahStore.Underfunded.selector);
        term(inst).credit(1);
        tok.transfer(address(inst), 101 ether);
        term(inst).credit(1);
        vm.stopPrank();
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether);
        assertEq(_status().settled, 2);
        // period 0's fee fell due at its end; period 1's is held while period 1 runs
        assertEq(MiknahBench(address(term(inst))).escrow().standbyHeld, 1 ether);
        // the judge withdraws to a payout it registers with the first withdrawal
        judgeCall();
        inst.withdraw(address(tok), JUDGE_A, address(0xFEE));
        assertEq(tok.balanceOf(address(0xFEE)), 1 ether);
        _solvent();
    }

    // ------------------------------------------------------------------ amendments

    function _amend(uint32 seq, bytes32 prev, Item[] memory items, uint32 dp, int256 extra, uint256 bond_, uint32 notice_)
        internal
        pure
        returns (Amendment memory a)
    {
        a.prev = prev;
        a.seq = seq;
        a.items = items;
        a.depositPeriods = dp;
        a.depositExtra = extra;
        a.bond = bond_;
        a.notice = notice_;
        a.amendmentHash = keccak256(abi.encode("amendment", seq, prev));
    }

    function _sigs(Amendment memory a) internal view returns (bytes memory ss, bytes memory ps) {
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        return (sign(SERVING_PK, d), sign(PAYING_PK, d));
    }

    function test_register_raiseOwnItemAndBonus() public {
        _live();
        Item[] memory items = new Item[](3);
        items[0] = Item(50 ether, 1, 0, 0); // a raise on the base period
        items[1] = Item(7 ether, 2, 7 days, 0); // a weekly item of its own
        items[2] = Item(20 ether, 0, 0, 0); // a bonus credited at once
        Amendment memory a = _amend(1, keccak256("terms document"), items, 3, 0, 50 ether, 1);
        (bytes memory ss, bytes memory ps) = _sigs(a);
        // counted = 150 + ceil(7 * 30 / 7) = 180; deposit 540; reserve 5.4; lf = 54
        uint256 before = tok.balanceOf(PAYING);
        uint256 payoutBefore = tok.balanceOf(SERVING_PAYOUT);
        term(inst).register(a, ss, ps);
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.deposit, 540 ether);
        assertEq(e.reserve, 5.4 ether);
        assertEq(e.rowPaying, 54 ether);
        // the paying side brings the difference of totals and the bonus
        uint256 oldTotal = 300 ether + 3 ether + 60 ether;
        uint256 newTotal = 540 ether + 5.4 ether + 108 ether;
        assertEq(before - tok.balanceOf(PAYING), newTotal - oldTotal + 20 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - payoutBefore, 20 ether, "the bonus, credited at once");
        (bytes32 h, uint32 seq, uint256 dues_, uint256 counted,) = MiknahBench(address(term(inst))).head();
        assertEq(h, a.amendmentHash);
        assertEq(seq, 1);
        assertEq(dues_, 150 ether);
        assertEq(counted, 180 ether);
        // the period running keeps the old dues; the next carries the raise and the weekly units due in it
        (uint256 d0,,) = MiknahBench(address(term(inst))).dueOf(0);
        assertEq(d0, 100 ether);
        (uint256 d1,,) = MiknahBench(address(term(inst))).dueOf(1);
        // period 1 runs days 30 to 60 after t0; the weekly item starts at day 30: units at days 37, 44, 51, 58
        assertEq(d1, 150 ether + 28 ether);
        // a replay of the link, and a link that does not follow
        vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, uint8(1)));
        term(inst).register(a, ss, ps);
        _solvent();
    }

    function test_register_cutToZeroAndReturn() public {
        _live();
        Item[] memory items = new Item[](1);
        items[0] = Item(-100 ether, 1, 0, 0);
        // dues 0: the deposit may be anything from 0; both sides take money back
        Amendment memory a = _amend(1, keccak256("terms document"), items, 0, 0, 10 ether, 2);
        (bytes memory ss, bytes memory ps) = _sigs(a);
        uint256 pb = tok.balanceOf(PAYING);
        uint256 sb = tok.balanceOf(SERVING);
        term(inst).register(a, ss, ps);
        // lf on max(0, 10) = 1, raised to feeMin 5
        assertEq(tok.balanceOf(PAYING) - pb, 363 ether - 10 ether, "the old total less two rows of 5");
        assertEq(tok.balanceOf(SERVING) - sb, 40 ether);
        items[0] = Item(-1, 1, 0, 0);
        Amendment memory b = _amend(2, a.amendmentHash, items, 0, 0, 10 ether, 2);
        (ss, ps) = _sigs(b);
        vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, uint8(5)));
        term(inst).register(b, ss, ps);
        _solvent();
    }

    function test_register_heldBonusIsCreditedAtItsSecond() public {
        _live();
        Item[] memory items = new Item[](1);
        uint64 at = uint64(vm.getBlockTimestamp() + 10 days);
        items[0] = Item(-30 ether, 0, 0, at); // a deduction the serving side pays the paying side, at a date
        Amendment memory a = _amend(1, keccak256("terms document"), items, 3, 0, 50 ether, 1);
        (bytes memory ss, bytes memory ps) = _sigs(a);
        uint256 sb = tok.balanceOf(SERVING);
        uint256 pb = tok.balanceOf(PAYING);
        term(inst).register(a, ss, ps);
        assertEq(sb - tok.balanceOf(SERVING), 30 ether, "brought in at registration");
        assertEq(tok.balanceOf(PAYING), pb, "held until its second");
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).claimOnce(0);
        vm.warp(at);
        term(inst).claimOnce(0);
        assertEq(tok.balanceOf(PAYING) - pb, 30 ether);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).claimOnce(0);
        _solvent();
    }

    // ------------------------------------------------------------------ claims

    /// Two periods run unpaid, then the serving side files for the unpaid dues.
    function _fileUnpaid(uint8 rung_) internal returns (uint64 claim) {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, rung_);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        return 0;
    }

    function test_fileClaim_stopsTheTermAndOpensASeat() public {
        _fileUnpaid(1);
        MiknahStore.Status memory s = _status();
        assertTrue(s.lastSet);
        assertEq(s.lastPeriod, 2, "the period running");
        assertEq(s.tStop, vm.getBlockTimestamp());
        assertEq(s.openClaims, 1);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.demand, 300 ether, "the dues of periods 0, 1 and 2");
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 1);
        assertEq(seat.judge, JUDGE_A);
        assertEq(seat.accepted, vm.getBlockTimestamp(), "consent carried");
        assertEq(seat.state, 0);
        assertEq(seat.termsHash, keccak256("class: unpaid dues"));
        assertEq(seat.rungs, 3);
        assertEq(seat.rungMax, 1);
        assertEq(seat.amount, 300 ether);
        assertEq(seat.windowEnd, vm.getBlockTimestamp() + 7 days);
        // the type is filed once
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = 2;
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.TypeFiled.selector);
        term(inst).fileClaim(ty, rg, sg);
        // the paying side cannot file the serving side's type, nor rung 0, nor a rung past the ladder
        (ty[0], rg[0]) = (1, 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).fileClaim(ty, rg, sg);
        rg[0] = 0;
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.RungOutOfRange.selector);
        term(inst).fileClaim(ty, rg, sg);
        rg[0] = 3;
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.RungOutOfRange.selector);
        term(inst).fileClaim(ty, rg, sg);
        // no amendment once the term has stopped
        Item[] memory items;
        Amendment memory a = _amend(1, keccak256("terms document"), items, 3, 0, 50 ether, 1);
        (bytes memory ss, bytes memory ps) = _sigs(a);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(inst).register(a, ss, ps);
    }

    function test_claim_paid() public {
        _fileUnpaid(1);
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(pb - tok.balanceOf(PAYING), 300 ether, "the demand in full, from the fund");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.step, 4);
        assertEq(c.outcome, 1);
        assertEq(inst.seatOf(id, 1).state, 5);
        assertEq(_status().settled, 3, "the unpaid periods are settled with the claim");
        // the reserve pays the standby fee on the periods the claim wrote off
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 3 ether, "one percent of the three periods written off, from the reserve");
        assertEq(MiknahBench(address(term(inst))).escrow().reserve, 0);
        // release waits for the paying side's unfiled type: thirty days from the stop
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        vm.prank(PAYING);
        term(inst).release("", "");
        vm.warp(vm.getBlockTimestamp() + 30 days + 1);
        term(inst).release("", "");
        MiknahStore.Status memory s = _status();
        assertEq(s.phase, 3);
        assertEq(s.terminal, 0, "Released");
        assertEq(inst.seatOf(id, 0).state, 5);
        assertEq(tok.balanceOf(address(inst)), 3 ether, "only the judge's standby fee is left to withdraw");
        // the serving row the paying side funded goes to the serving side's payout
        assertEq(tok.balanceOf(SERVING_PAYOUT), 330 ether);
        _solvent();
    }

    function test_claim_silenceExecutes() public {
        _fileUnpaid(2); // unpaid dues and one notice period: 300 + 100
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.demand, 400 ether);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).advanceClaim(0);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, 1);
        assertEq(o.state, 5);
        assertEq(o.shares[0], 300 ether, "bounded by what the deposit holds");
        assertEq(o.shares[1], 0);
        assertEq(o.standbyFee, 0, "the standby fee over the periods written off is the standing seat's");
        inst.advance(id, 1);
        c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 2);
        assertEq(c.executed, 300 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
        assertEq(MiknahBench(address(term(inst))).escrow().deposit, 0);
        assertEq(inst.seatOf(id, 1).state, 5);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 3 ether, "one percent of the three periods written off, from the reserve");
        _solvent();
    }

    function _contestAndFollowUp() internal {
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
    }

    function test_claim_ruled() public {
        _fileUnpaid(2);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        // lf on the demand of 400: 40, from the paying side's row of 30 and 10 more from its fund
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.locked, 40 ether);
        assertEq(e.rowPaying, 0);
        assertEq(inst.seatOf(id, 1).state, 0);
        assertEq(inst.seatOf(id, 1).windowEnd, vm.getBlockTimestamp() + 7 days);
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 1);
        assertEq(seat.state, 1, "disputed");
        assertEq(seat.windowEnd, vm.getBlockTimestamp() + 14 days);
        // the ruling at rung 1: the unpaid dues, the respondent bearing the fee
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, 1, 1, "");
        assertEq(o.state, 2);
        assertEq(o.shares[0], 300 ether);
        assertEq(o.rulingFee, 40 ether);
        assertEq(o.rulingFeeFrom[1], 40 ether);
        assertEq(o.standbyFee, 0, "the standby fee over the periods written off is the standing seat's");
        vm.expectRevert(MiknahStore.RungOutOfRange.selector);
        inst.outcomeOf(id, 1, 3, "");
        // only the judge's direct call rules, on a rung up to the one filed
        bytes32 eh = sha256(ENTRY);
        bytes32 xh = sha256("x");
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        judgeCall();
        vm.expectRevert(MiknahStore.EntryMismatch.selector);
        inst.rule(id, 1, xh, 1, ENTRY, "");
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(inst.seatOf(id, 1).state, 2);
        assertEq(inst.seatOf(id, 1).rulingCredited, 40 ether);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 3 ether, "one percent of the three periods written off, from the reserve");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
        e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.locked, 0);
        assertEq(e.rowServing, 40 ether, "the claimant's fee is back in its row, with the 10 its fund added to lock it");
        // the ruled seat reports the ruling it took
        o = inst.outcomeOf(id, 1, 1, "");
        assertEq(o.shares[0], 300 ether);
        assertEq(o.rulingFee, 40 ether);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.outcomeOf(id, 1, 0, "");
        _solvent();
    }

    function test_claim_ruledDismissal_claimantBearsTheFee() public {
        _fileUnpaid(1);
        _contestAndFollowUp();
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, 1, 0, "");
        assertEq(o.shares[0], 0);
        assertEq(o.rulingFeeFrom[0], 30 ether, "rung 0 names the claimant");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 0, ENTRY, "");
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.rowPaying, 30 ether, "the respondent's fee is back");
        assertEq(e.rowServing, 0);
        assertEq(e.deposit, 300 ether);
        _solvent();
    }

    function test_claim_lapsesWithoutFollowUp() public {
        _fileUnpaid(1);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        assertEq(inst.advanceOf(id, 1).state, 5);
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 5);
        assertEq(MiknahBench(address(term(inst))).escrow().rowPaying, 30 ether);
        assertEq(MiknahBench(address(term(inst))).escrow().deposit, 300 ether);
        assertEq(inst.seatOf(id, 1).state, 5);
        _solvent();
    }

    function test_claim_settled() public {
        _fileUnpaid(1);
        _contestAndFollowUp();
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(0, 120 ether, expiry));
        // one side alone settles nothing
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).settle(0, 120 ether, expiry, "", "");
        vm.prank(PAYING);
        term(inst).settle(0, 120 ether, expiry, sign(SERVING_PK, d), "");
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 4);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 120 ether);
        assertEq(inst.seatOf(id, 1).state, 5, "a settled seat is closed");
        assertEq(inst.seatOf(id, 1).rulingCredited, 0);
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.locked, 0);
        assertEq(e.rowPaying, 30 ether);
        assertEq(e.rowServing, 30 ether);
        _solvent();
    }

    function test_twoClaims_eachItsOwnSeat() public {
        _fileUnpaid(1);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 2);
        // the paying side files its own type within its window, by signature, sent by the serving side
        sg[0] = sign(PAYING_PK, actionDigest(address(inst), fileHash(1, 2)));
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        assertEq(_status().openClaims, 2);
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 2);
        assertEq(seat.termsHash, keccak256("class: service failure"));
        assertEq(seat.amount, 50 ether, "the whole bond");
        // with a claim open the release is no one's but the two sides' together
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        term(inst).advanceClaim(1);
        assertEq(tok.balanceOf(PAYING) - (1_000_000 ether - 363 ether), 50 ether, "the bond, executed to the paying side's fund");
        term(inst).release("", "");
        assertEq(_status().terminal, 0);
        _solvent();
    }

    // ------------------------------------------------------------------ the judge leaves

    function test_resign_leavesNoJudge_overdueThenDefaultRung() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 6 days);
        // periods 0 and 1 are overdue (due five days after their ends); period 2 runs
        uint256 pb = tok.balanceOf(PAYING);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(tok.balanceOf(PAYING), pb, "the judge's leaving moves no party's money");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 0);
        MiknahStore.Status memory s = _status();
        assertTrue(s.noJudge);
        assertEq(s.lastPeriod, 2);
        assertEq(s.tStop, vm.getBlockTimestamp());
        assertEq(inst.seatOf(id, 0).state, 3);
        // the first call from the parties' side pays the overdue dues out of the deposit, before its own act
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 2);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether, "periods 0 and 1");
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.demand, 200 ether, "period 2's dues and one notice period");
        assertEq(c.seat, 0, "no seat: there is no judge");
        // contesting ends it at the default rung, rung 1: the unpaid dues, as far as the deposit reaches
        vm.prank(PAYING);
        term(inst).contest(0, "");
        c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 6);
        assertEq(c.ruledRung, 1);
        assertEq(c.executed, 100 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
        assertEq(MiknahBench(address(term(inst))).escrow().locked, 0, "no fee is taken");
        vm.warp(vm.getBlockTimestamp() + 30 days + 1);
        term(inst).release("", "");
        assertEq(_status().terminal, 1, "NoJudge");
        _solvent();
    }

    function test_rulingWindowLapse_judgeLeaves_defaultRungByAdvanceClaim() public {
        _fileUnpaid(2);
        _contestAndFollowUp();
        vm.warp(vm.getBlockTimestamp() + 14 days);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 1, "the last second is the judge's");
        vm.warp(vm.getBlockTimestamp() + 1);
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, 1);
        assertEq(o.state, 4);
        assertEq(o.shares[0] + o.shares[1], 0, "the lapse moves no party's money");
        uint256 before = tok.balanceOf(SERVING_PAYOUT);
        inst.advance(id, 1);
        assertEq(tok.balanceOf(SERVING_PAYOUT), before);
        assertEq(inst.seatOf(id, 1).state, 4);
        assertEq(inst.seatOf(id, 0).state, 5, "the judge's standing seat closes with it");
        assertTrue(_status().noJudge);
        // the claim was contested: anyone ends it at the default rung, the earlier of rung 1 and the rung filed
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        assertEq(c.outcome, 6);
        assertEq(c.ruledRung, 1);
        // the overdue dues of periods 0 and 1 were paid first, as a fact needing no judge; the default rung
        // then executes what is left unpaid, period 2
        assertEq(c.executed, 100 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - before, 300 ether);
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        assertEq(e.locked, 0);
        assertEq(inst.seatOf(id, 1).rulingCredited, 0, "a judge who lapsed earns no ruling fee");
        _solvent();
    }

    // ------------------------------------------------------------------ notice and release

    function test_terminate_thenReleaseAfterWindows() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 10 days);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).terminate(0, "");
        vm.prank(SERVING);
        term(inst).terminate(0, "");
        MiknahStore.Status memory s = _status();
        assertEq(s.lastPeriod, 1, "the period running and one more");
        assertEq(s.tStop, s.t0 + 2 * PERIOD);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(inst).terminate(1, "");
        // the notice period is payable; nothing past it is
        vm.warp(s.t0 + PERIOD);
        vm.startPrank(PAYING);
        term(inst).pay(0);
        term(inst).pay(1);
        vm.expectRevert(MiknahStore.BadPeriod.selector);
        term(inst).pay(2);
        vm.stopPrank();
        // release waits for the term's end and then for both types' windows
        vm.warp(s.tStop + 30 days);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        vm.warp(s.tStop + 30 days + 1);
        term(inst).release("", "");
        assertEq(_status().terminal, 0);
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether - 202 ether - 30 ether, "two periods with standby, and the serving row");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether);
        _solvent();
    }

    function test_release_byBothSidesAtAnyTime() public {
        _live();
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).release("", "");
        vm.prank(PAYING);
        term(inst).release(sign(SERVING_PK, d), "");
        assertEq(_status().terminal, 0);
        // every act of the term is closed after the end
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(inst).pay(0);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.commit(id, keccak256("m"));
    }

    // ------------------------------------------------------------------ keys and funds

    function test_movedKey_actsAndTheOldKeyDoesNot() public {
        _live();
        address next = address(0xAE77);
        vm.prank(PAYING);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(PAYING);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        term(inst).pay(0);
        // the fund the terms wrote is the paying side's own key: it is the side itself, read at its current key
        // (s2a), so the dues come from the new key's address once it holds them and grants the logic its allowance
        vm.prank(next);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        term(inst).pay(0);
        tok.mint(next, 1_000 ether);
        vm.prank(next);
        tok.approve(address(logic), type(uint256).max);
        uint256 before = tok.balanceOf(PAYING);
        vm.prank(next);
        term(inst).pay(0);
        assertEq(tok.balanceOf(PAYING), before, "nothing leaves the address of the key that handed on");
        assertEq(tok.balanceOf(next), 1_000 ether - 101 ether);
        // a signature by the key the terms recorded is refused once that key has handed on
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Terminate()"))));
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).terminate(1, sign(PAYING_PK, d));
    }

    function test_externalFund_mustBeBound() public {
        address wallet = address(0xC0A1E7);
        tok.mint(wallet, 1_000_000 ether);
        vm.prank(wallet);
        tok.approve(address(logic), type(uint256).max);
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.payingFund = wallet;
        Miknah i2 = deployProxy(tt);
        bytes memory ss = servingSig(tt);
        bytes memory ps = payingSig(tt);
        address[] memory m;
        bytes32[] memory w;
        vm.expectRevert(MiknahStore.FundUnbound.selector);
        i2.init(tt, quote, ss, ps, m, w);
        vm.prank(wallet);
        logic.acceptFunding(PAYING);
        i2.init(tt, quote, ss, ps, m, w);
        assertEq(tok.balanceOf(wallet), 1_000_000 ether - 363 ether, "pulled from the wallet");
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether, "nothing from the key");
    }

    function test_pull_onlyFromAnInstance() public {
        fundBoth();
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
        _live();
        // a contract is open: the logic still pulls for its instance alone
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
        assertTrue(logic.opened(address(inst)));
        assertFalse(logic.opened(address(this)));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.pull(PAYING, PAYING, address(tok), 1 ether);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.consent(PAYING, bytes32(uint256(1)));
    }
}
