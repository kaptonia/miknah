// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../../src/IGaleedVenue.sol";
import {Miknah} from "../../src/Miknah.sol";
import {MiknahTerm} from "../../src/MiknahTerm.sol";
import {MiknahBench} from "../../src/MiknahBench.sol";
import {MiknahStore} from "../../src/MiknahStore.sol";
import {MiknahVerifier} from "../../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../../src/interfaces.sol";
import {MiknahBase} from "../MiknahBase.sol";

/// A Chainlink-shaped feed whose answer the test sets.
contract SetFeedR4 {
    int256 public answer;
    uint8 public decimals;
    uint256 public updatedAt;

    constructor(int256 a, uint8 d) {
        (answer, decimals, updatedAt) = (a, d, block.timestamp);
    }

    function set(int256 a, uint256 at) external {
        (answer, updatedAt) = (a, at);
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, updatedAt, updatedAt, 1);
    }
}

/// A unit of account with decimals and nothing else.
contract UnitR4 {
    uint8 public decimals = 6;
}

/// ADV seat, audit round 4: the directions not walked in rounds 1 to 3 (the last period's two components under
/// each side's choice of the stop second, the ruling fee against a release in flight, amendments raced by a
/// filing, a quote by reference end to end).
contract MiknahAdvR4 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal constant RELEASE_HASH = keccak256(abi.encode(keccak256("Release()")));

    function setUp() public {
        setUpBase();
    }

    function _t() internal view returns (MiknahTerm) {
        return MiknahTerm(address(inst));
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _empty() internal pure returns (Rung memory) {
        return rung(0, 0, 0, 0, 0, 0, 0);
    }

    function _file(address from, uint8 ty_, uint8 rg_) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
        vm.prank(from);
        _t().fileClaim(ty, rg, sg);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    // ==================================================================
    // the last period: neither component reads how much of it ran
    // ==================================================================

    /// Payment in advance, a refund type at `prepaidBps` 10000. The paying side pays period 0 at its start, takes
    /// the service for all of it but the last second, and then files its refund: the term stops in period 0, and
    /// the refund is period 0's whole dues, out of the serving side's bond.
    function test_R4_note_prepaidIsNotProRated_thePayingSideStopsAtThePeriodsLastSecond() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 500 ether;
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory b = new Rung[](2);
        (b[0], b[1]) = (_empty(), rung(0, 0, 0, 0, 10000, 0, 1));
        cts[0] = ClaimType(1, 30 days, keccak256("class: prepaid refund"), 1, b);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        uint64 t0 = _b().status().t0;
        vm.prank(PAYING);
        _t().pay(0);
        vm.warp(t0 + PERIOD - 1); // the last second of period 0
        _file(PAYING, 0, 1);
        assertEq(_b().claimOf(0).demand, 100 ether, "the whole period, for the one second it did not run");
        uint256 pb = tok.balanceOf(PAYING);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _t().advanceClaim(0);
        assertEq(tok.balanceOf(PAYING) - pb, 100 ether);
        _solvent();
    }

    /// Payment in arrears, the serving side's type for the unpaid dues. The paying side has paid period 0 on
    /// time. In the first second of period 1 the serving side files: period 1, run for one second, is the term's
    /// last, and its whole dues are unpaid.
    function test_R4_note_unpaidCountsTheWholeRunningPeriod_theServingSideStopsAtItsFirstSecond() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        uint64 t0 = _b().status().t0;
        vm.warp(t0 + PERIOD); // period 0 has ended
        vm.prank(PAYING);
        _t().pay(0);
        _file(SERVING, 0, 1); // the first second of period 1
        assertEq(_b().status().lastPeriod, 1);
        assertEq(_b().claimOf(0).demand, 100 ether, "period 1 in full");
        uint256 sb = tok.balanceOf(SERVING_PAYOUT);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _t().advanceClaim(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - sb, 100 ether, "out of the deposit");
        _solvent();
    }

    // ==================================================================
    // a ruling in flight and a release by the claimant
    // ==================================================================

    /// The judge's ruling, rung 0 with the claimant bearing the fee, is in the mempool. The claimant lands a
    /// release first, by its own call, with a Release() the respondent signed long before: its own claim ends
    /// settled at nothing, its locked fee goes back to its row, and the judge earns nothing for the work done.
    function test_R4_note_aRulingInFlightIsOvertakenByTheClaimantsRelease() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        bytes memory payingRelease = sign(PAYING_PK, actionDigest(address(inst), RELEASE_HASH));
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1);
        vm.prank(PAYING);
        _t().contest(0, "");
        vm.prank(SERVING);
        _t().followUp(0, "");
        uint256 snap = vm.snapshotState();
        // the ruling lands
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 0, ENTRY, "");
        assertEq(inst.seatOf(id, 1).rulingCredited, 30 ether, "the claimant's fee, to the judge");
        vm.revertToState(snap);
        // the claimant's release lands first
        vm.prank(SERVING);
        _t().release("", payingRelease);
        assertEq(_b().claimOf(0).outcome, 4);
        assertEq(inst.seatOf(id, 1).rulingCredited, 0, "nothing for the judge");
        judgeCall();
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.rule(id, 1, eh, 0, ENTRY, "");
        _solvent();
    }

    // ==================================================================
    // an amendment both sides signed, and a filing that lands first
    // ==================================================================

    /// Both sides sign a link that raises the bond; before anyone registers it the serving side files a claim,
    /// the term stops, and the link can no longer be registered.
    function test_R4_note_aSignedAmendmentIsShutOutByAFilingThatLandsFirst() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        Amendment memory a;
        a.prev = keccak256("terms document");
        a.seq = 1;
        a.items = new Item[](0);
        a.depositPeriods = 3;
        a.bond = 500 ether;
        a.notice = 1;
        a.amendmentHash = keccak256("amendment 1");
        bytes32 d = actionDigest(address(inst), verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(SERVING, 0, 1);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        _t().register(a, ss, ps);
    }

    // ==================================================================
    // a quote by reference, end to end
    // ==================================================================

    /// The fee's amounts are priced once at `init` from the two feeds and frozen: a later move of either feed
    /// changes no fee and no cap; the cap the amendment meets is the frozen one; a stale feed at `init` refuses.
    function test_R4_held_aQuoteByReferenceIsPricedOnceAndFrozen() public {
        fundBoth();
        SetFeedR4 fT = new SetFeedR4(2e8, 8); // the settlement token is worth 2 units of account
        SetFeedR4 fU = new SetFeedR4(1e8, 8);
        UnitR4 unit = new UnitR4();
        Q memory q = defaultQuote(true);
        q.feeUnit = address(unit);
        q.feedToken = address(fT);
        q.feedUnit = address(fU);
        q.maxStale = 1 hours;
        q.feeMin = 10e6; // 10 units: 5 tokens
        q.feeMax = 1000e6; // 1000 units: 500 tokens
        q.amountCap = 300e6; // dues at most 300 units: 150 tokens
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        // stale feed: refused
        fT.set(2e8, vm.getBlockTimestamp() - 2 hours);
        vm.expectRevert(MiknahStore.RateStale.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        fT.set(2e8, vm.getBlockTimestamp());
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        MiknahStore.Escrow memory e = _b().escrow();
        assertEq(e.lf, 30 ether, "10% of 300, inside the converted min 5 and max 500");
        // the feeds move tenfold: nothing changes
        fT.set(2e7, vm.getBlockTimestamp());
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(SERVING, 0, 1);
        vm.prank(PAYING);
        _t().contest(0, "");
        assertEq(_b().claimOf(0).lfRespondent, 30 ether, "10% of the demand 300, inside the frozen bounds");
        _solvent();
    }

    /// The cap an amendment meets is the one frozen at `init`, in the settlement token.
    function test_R4_held_theCapAnAmendmentMeetsIsTheFrozenOne() public {
        fundBoth();
        SetFeedR4 fT = new SetFeedR4(2e8, 8);
        SetFeedR4 fU = new SetFeedR4(1e8, 8);
        UnitR4 unit = new UnitR4();
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) = (address(unit), address(fT), address(fU), 1 hours);
        (q.feeMin, q.feeMax) = (10e6, 1000e6); // 5 and 500 tokens
        q.amountCap = 300e6; // 150 tokens
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        fT.set(1, vm.getBlockTimestamp()); // the feed collapses: no effect
        Item[] memory items = new Item[](1);
        items[0] = Item(51 ether, 1, 0, 0); // dues 151: past the frozen cap of 150
        Amendment memory a;
        (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice, a.amendmentHash) =
            (keccak256("terms document"), 1, items, 3, 50 ether, 1, keccak256("amendment 1"));
        bytes32 d = actionDigest(address(inst), verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, uint8(8)));
        _t().register(a, ss, ps);
        items[0] = Item(50 ether, 1, 0, 0); // dues 150: at the cap
        a.items = items;
        d = actionDigest(address(inst), verifier.hashAmendment(a));
        _t().register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        (,, uint256 dues_,,) = _b().head();
        assertEq(dues_, 150 ether);
        _solvent();
    }

    // ==================================================================
    // the ruling fee: lock, return and owner in every end
    // ==================================================================

    /// For each fee bearer and each funding of the serving row, a ruling pays the bearer's locked fee to the
    /// judge and returns the other's to its own row; every other end returns both.
    function test_R4_held_rulingFeeTable() public {
        for (uint8 rowBy = 0; rowBy < 2; rowBy++) {
            for (uint8 bearer = 0; bearer < 2; bearer++) {
                uint256 snap = vm.snapshotState();
                fundBoth();
                bytes memory quote = encodeQuote(defaultQuote(true));
                ContractTerms memory t = namedTerms(JUDGE_A, quote);
                t.offer.servingRowBy = rowBy;
                ClaimType[] memory cts = defaultClaimTypes();
                cts[0].ladder[1].feeBearer = bearer;
                t.offer.claimTypes = cts;
                (inst, id) = open(t, quote);
                vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
                _file(SERVING, 0, 1); // demand 300: fee 30 each
                vm.prank(PAYING);
                _t().contest(0, "");
                vm.prank(SERVING);
                _t().followUp(0, "");
                MiknahStore.Escrow memory before = _b().escrow();
                assertEq(before.locked, 60 ether);
                bytes32 eh = sha256(ENTRY);
                judgeCall();
                inst.rule(id, 1, eh, 1, ENTRY, "");
                MiknahStore.Escrow memory e = _b().escrow();
                assertEq(e.locked, 0);
                assertEq(inst.seatOf(id, 1).rulingCredited, 30 ether, "the bearer's fee");
                if (bearer == 0) {
                    assertEq(e.rowServing, 0, "the claimant's fee went to the judge");
                    assertEq(e.rowPaying, 30 ether, "the respondent's came back");
                } else {
                    assertEq(e.rowServing, 30 ether);
                    assertEq(e.rowPaying, 0);
                }
                _solvent();
                vm.revertToState(snap);
            }
        }
    }
}
