// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw, FuzzToken, FuzzFeed} from "./Fuzz.Support.sol";

/// The FUZZ seat's round-4 tests, for the mutants of the places the earlier rounds touched least: the registration
/// of an amendment (targets, rows, notice, each side's net, the own-period item's start, the one-time sum held),
/// the one-time sums (`claimOnce`), the fee rows (`_lock`, the rows' return, the fee's saturation), the pricing
/// by reference (the rate's second, the two prices, rounding up, the refusals), and `sweep`'s foreign branch.
contract FuzzRound4 is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal head;
    uint32 internal seq;

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _named() internal returns (ContractTerms memory t) {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        (head, seq) = (t.offer.termsHash, 0);
    }

    function _amend(Item[] memory items_, uint32 depositPeriods, uint256 bond, uint32 notice_) internal {
        Amendment memory a;
        a.prev = head;
        a.seq = ++seq;
        a.items = items_;
        a.depositPeriods = depositPeriods;
        a.bond = bond;
        a.notice = notice_;
        a.amendmentHash = keccak256(abi.encode("round 4", seq));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        term(inst).register(a, ss, ps);
        head = a.amendmentHash;
    }

    function _esc() internal view returns (MiknahStore.Escrow memory) {
        return vw(address(inst)).escrow();
    }

    // ------------------------------------------------------------------ registration

    /// An own-period item registered inside period 1 counts from the start of period 2 (Q04).
    function test_q_ownItemCountsFromTheNextPeriod() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        Item[] memory it = new Item[](1);
        it[0] = Item(1 ether, 2, 7 days, 0);
        _amend(it, 3, 50 ether, 1);
        (MiknahStore.Own[] memory own,,) = vw(address(inst)).items();
        uint256 t0 = vw(address(inst)).status().t0;
        assertEq(own.length, 1);
        assertEq(own[0].start, t0 + 2 * uint256(PERIOD));
    }

    /// A link that raises the deposit to four periods and the bond to 60, and gives notice of two periods: the
    /// targets follow the parts, the rows hold the fee, the head carries the notice (Q07, Q08, Q09, Q10); the
    /// paying fund brings the deposit's rise and the serving fund the bond's (Q05, Q06).
    function test_q_registrationRaisesTargetsRowsNotice() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        MiknahStore.Escrow memory e0 = _esc();
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        _amend(new Item[](0), 4, 60 ether, 2);
        MiknahStore.Escrow memory e = _esc();
        assertEq(e.deposit, 400 ether);
        assertEq(e.depositTarget, 400 ether, "the deposit's target follows");
        assertEq(e.bond, 60 ether);
        assertEq(e.bondTarget, 60 ether, "the bond's target follows");
        assertEq(e.rowServing, e.lf, "the serving row holds a fee");
        assertEq(e.rowPaying, e.lf, "the paying row holds a fee");
        (,,,, uint32 n) = vw(address(inst)).head();
        assertEq(n, 2, "the notice registered");
        assertEq(p0 - tok.balanceOf(PAYING), e.deposit + e.reserve + 2 * e.lf - (e0.deposit + e0.reserve + 2 * e0.lf), "the paying side's net in");
        assertEq(s0 - tok.balanceOf(SERVING), 10 ether, "the bond's rise from the serving fund");
    }

    /// A link that lowers the deposit to two periods and the bond to 40: each side's surplus goes back to its own
    /// fund, the serving side's to its fund and not its payout (Q11, Q12).
    function test_q_registrationSendsEachSurplusToItsFund() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 o0 = tok.balanceOf(SERVING_PAYOUT);
        MiknahStore.Escrow memory e0 = _esc();
        _amend(new Item[](0), 2, 40 ether, 1);
        MiknahStore.Escrow memory e = _esc();
        assertEq(e.deposit, 200 ether);
        assertEq(tok.balanceOf(PAYING) - p0, e0.deposit + e0.reserve + 2 * e0.lf - (e.deposit + e.reserve + 2 * e.lf), "the paying side's surplus back to its fund");
        assertEq(tok.balanceOf(SERVING) - s0, 10 ether, "the bond's surplus to the serving fund");
        assertEq(tok.balanceOf(SERVING_PAYOUT), o0, "nothing to the payout");
    }

    /// A link that changes the notice alone moves no money: the head the verifier is given holds both rows of the
    /// paying side and the serving side's bond alone (Q15, Q16).
    function test_q_registrationOfTheNoticeAloneMovesNothing() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        MiknahStore.Escrow memory e0 = _esc();
        _amend(new Item[](0), 3, 50 ether, 3);
        assertEq(tok.balanceOf(PAYING), p0);
        assertEq(tok.balanceOf(SERVING), s0);
        MiknahStore.Escrow memory e = _esc();
        assertEq(e.deposit + e.reserve + e.rowPaying + e.rowServing + e.bond, e0.deposit + e0.reserve + e0.rowPaying + e0.rowServing + e0.bond);
    }

    // ------------------------------------------------------------------ one-time sums

    /// A one-time sum of 5 for the serving side, due in ten days: held (Q14), credited once to the serving payout
    /// from its second (Q21, Q22, Q23, Q24).
    function test_q_oneTimeSumHeldThenCreditedOnce() public {
        _named();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        Item[] memory it = new Item[](1);
        uint64 at = uint64(vm.getBlockTimestamp() + 10 days);
        it[0] = Item(5 ether, 0, 0, at);
        _amend(it, 3, 50 ether, 1);
        assertEq(_esc().onceHeld, 5 ether, "held until its second");
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).claimOnce(0);
        vm.warp(at);
        uint256 o0 = tok.balanceOf(SERVING_PAYOUT);
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 p0 = tok.balanceOf(PAYING);
        term(inst).claimOnce(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - o0, 5 ether, "to the serving payout");
        assertEq(tok.balanceOf(SERVING), s0);
        assertEq(tok.balanceOf(PAYING), p0);
        assertEq(_esc().onceHeld, 0);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).claimOnce(0);
    }

    // ------------------------------------------------------------------ the fee rows

    function _bigType() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        a[1] = Rung(0, 0, 0, 0, 0, 1000 ether, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("big"), 0, a);
        Rung[] memory b = new Rung[](2);
        b[1] = Rung(0, 0, 0, 0, 0, 1e40, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("huge"), 0, b);
    }

    /// The paying side contests a serving-side claim whose fee passes its row: the row is spent, the rest is pulled
    /// from its fund, the fee is locked, the serving row untouched (Q30, Q31, Q32, Q33); the serving side follows
    /// up and settles: each fee goes back to the row it came from (Q34).
    function test_q_feeRowsLockAndReturn() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = _bigType();
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        MiknahStore.Escrow memory e0 = _esc();
        uint256 p0 = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        uint256 fee = vw(address(inst)).claimOf(0).lfRespondent;
        assertGt(fee, e0.rowPaying, "the fee passes the row");
        MiknahStore.Escrow memory e1 = _esc();
        assertEq(p0 - tok.balanceOf(PAYING), fee - e0.rowPaying, "the row spent, the rest from the fund");
        assertEq(e1.rowPaying, 0);
        assertEq(e1.rowServing, e0.rowServing, "the serving row untouched");
        assertEq(e1.locked, fee);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        uint256 fc = vw(address(inst)).claimOf(0).lfClaimant;
        MiknahStore.Escrow memory e2 = _esc();
        uint256 brought = s0 - tok.balanceOf(SERVING);
        assertEq(brought, fc > e0.rowServing ? fc - e0.rowServing : 0, "the serving row spent, the rest from its fund");
        assertEq(e2.locked, fee + fc);
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(0, 0, expiry));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.prank(SERVING);
        term(inst).settle(0, 0, expiry, ss, ps);
        MiknahStore.Escrow memory e3 = _esc();
        assertEq(e3.locked, 0);
        assertEq(e3.rowPaying, fee, "the respondent's fee back to the paying row");
        assertEq(e3.rowServing, e2.rowServing + fc, "the claimant's fee back to the serving row");
    }

    /// The fee on a demand of 10^40 under a fixed part near 2^256: the sum saturates and the maximum lowers it, so
    /// that the contest locks the maximum instead of overflowing (Q36).
    function test_q_feeSaturatesBeforeTheMaximum() public {
        Q memory q = defaultQuote(true);
        q.feeFixed = type(uint256).max - 1e30;
        q.feeMin = 0;
        q.feeMax = 5 ether;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = _bigType();
        t.offer.candidates[0] = Candidate(JUDGE_A, address(0), WORD, keccak256(quote));
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 1);
        vm.prank(PAYING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(SERVING);
        term(inst).contest(0, "");
        assertEq(vw(address(inst)).claimOf(0).lfRespondent, 5 ether);
    }

    // ------------------------------------------------------------------ pricing by reference

    function _priced(FuzzFeed ft, FuzzFeed fu, FuzzToken unit, uint256 feeMin) internal returns (bytes memory why, Vm.Log[] memory logs) {
        Q memory q = defaultQuote(true);
        q.feeUnit = address(unit);
        q.feedToken = address(ft);
        q.feedUnit = address(fu);
        q.maxStale = 1 days;
        q.feeFixed = 0;
        q.feeMin = feeMin;
        q.feeMax = 0;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.recordLogs();
        try inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0)) {
            logs = vm.getRecordedLogs();
        } catch (bytes memory w) {
            why = w;
        }
    }

    function _pricedEvent(Vm.Log[] memory logs) internal view returns (uint256[7] memory v) {
        bytes32 topic = keccak256("Priced(address,uint256,uint256,uint256,uint256,uint256,uint256,uint64)");
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter == address(inst) && logs[i].topics.length != 0 && logs[i].topics[0] == topic) {
                (, v[0], v[1], v[2], v[3], v[4], v[5], v[6]) =
                    abi.decode(logs[i].data, (address, uint256, uint256, uint256, uint256, uint256, uint256, uint64));
                return v;
            }
        }
        revert("no Priced");
    }

    /// Prices 3 and 2 of no decimals, the unit of 18: a minimum of 5 units is 10/3 tokens, rounded up to 4 (Q46);
    /// the event carries each price as its feed answered (Q45) and the earlier of the two seconds (Q40).
    function test_q_pricedRateAndRounding() public {
        FuzzFeed ft = new FuzzFeed();
        FuzzFeed fu = new FuzzFeed();
        FuzzToken unit = new FuzzToken();
        uint256 now_ = vm.getBlockTimestamp();
        ft.set(3, 0, now_ - 100);
        fu.set(2, 0, now_ - 50);
        (bytes memory why, Vm.Log[] memory logs) = _priced(ft, fu, unit, 5);
        assertEq(why.length, 0, "priced");
        uint256[7] memory v = _pricedEvent(logs);
        assertEq(v[1], 4, "the minimum, rounded up");
        assertEq(v[4], 3, "the token's price");
        assertEq(v[5], 2, "the unit's price");
        assertEq(v[6], now_ - 100, "the earlier second");
    }

    /// No feed for either side (both prices 1): the rate's second is the block's (Q41).
    function test_q_pricedWithoutFeedsTakesTheBlocksSecond() public {
        FuzzToken unit = new FuzzToken();
        (bytes memory why, Vm.Log[] memory logs) = _priced(FuzzFeed(address(0)), FuzzFeed(address(0)), unit, 5);
        assertEq(why.length, 0, "priced");
        uint256[7] memory v = _pricedEvent(logs);
        assertEq(v[6], vm.getBlockTimestamp());
        assertEq(v[1], 5);
    }

    function _refused(FuzzFeed ft, FuzzFeed fu, FuzzToken unit) internal {
        (bytes memory why,) = _priced(ft, fu, unit, 5);
        assertEq(bytes4(why), MiknahStore.RateStale.selector);
    }

    /// A zero answer, an answer of exactly 2^128, a feed of 37 decimals, a unit of 37 decimals: each refused as
    /// stale (Q42, Q43, Q44, Q48).
    function test_q_pricedRefusals() public {
        uint256 now_ = vm.getBlockTimestamp();
        FuzzFeed good = new FuzzFeed();
        good.set(2, 0, now_);
        FuzzToken unit = new FuzzToken();
        uint256 snap = vm.snapshotState();
        FuzzFeed f0 = new FuzzFeed();
        f0.set(0, 0, now_);
        _refused(f0, good, unit);
        vm.revertToState(snap);
        FuzzFeed f1 = new FuzzFeed();
        f1.set(int256(uint256(1) << 128), 0, now_);
        _refused(f1, good, unit);
        vm.revertToState(snap);
        FuzzFeed f2 = new FuzzFeed();
        f2.set(3, 37, now_);
        _refused(f2, good, unit);
        vm.revertToState(snap);
        FuzzToken u37 = new FuzzToken();
        u37.setDecimals(37);
        _refused(good, good, u37);
    }

    // ------------------------------------------------------------------ sweep: a foreign token

    /// A token that is not the contract's goes to the paying fund, whoever is named, with its Swept (Q51, Q52).
    function test_q_foreignTokenToThePayingFundWithItsEvent() public {
        _named();
        FuzzToken f = new FuzzToken();
        f.mint(address(inst), 7 ether);
        vm.expectEmit(true, false, false, true, address(inst));
        emit MiknahStore.Swept(PAYING, address(f), 7 ether);
        inst.sweep(address(0xD00D), address(f));
        assertEq(f.realBalance(PAYING), 7 ether);
        assertEq(f.realBalance(address(0xD00D)), 0);
    }
}
