// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Item, Amendment, Rung} from "../src/interfaces.sol";
import {A3Base, V3Token, V3Listener} from "./VULN.a3.t.sol";
import {V3Router} from "./VULN.a3.words.t.sol";

// =====================================================================================================
// VULN seat, audit round A3, classes 7, 9 and 10: every deadline at its last second and at the next, the costliest
// acts beside parties that burn what they are handed, and the five contracts as code to deploy.
// =====================================================================================================

/// A feed whose answer the test sets.
contract V3Feed {
    int256 public answer = 1e8;
    uint256 public at;
    uint8 public constant decimals = 8;

    function set(uint256 at_) external {
        at = at_;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, at, at, 1);
    }
}

contract VULNa3Clocks is A3Base {
    Miknah internal inst;
    bytes32 internal id;
    address[] internal members;
    bytes32[] internal words;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _ok(address who, bytes memory data, string memory why) internal {
        uint256 snap = vm.snapshotState();
        mustAs(who, address(inst), data, why);
        vm.revertToStateAndDelete(snap);
    }

    function _no(address who, bytes memory data, bytes4 want, string memory why) internal {
        uint256 snap = vm.snapshotState();
        (bool ok, bytes memory r) = sendAs(who, address(inst), data);
        vm.revertToStateAndDelete(snap);
        assertFalse(ok, why);
        assertEq(bytes4(r), want, why);
    }

    /// `advance` on `seat` changes nothing now, or something.
    function _still(uint64 seat, bool still, string memory why) internal {
        uint256 snap = vm.snapshotState();
        bytes32 a = stateOf(inst, id);
        vm.prank(STRANGER);
        inst.advance(id, seat);
        bool same = a == stateOf(inst, id);
        vm.revertToStateAndDelete(snap);
        assertEq(same, still, why);
    }

    function _rule(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.rule, (id, seat, sha256(ENTRY), 1, ENTRY, ""));
    }

    function _resign(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.resign, (id, seat, sha256(ENTRY), ENTRY));
    }

    // 1 the offer's expiry, 2 the offer window

    function test_c7_safe_theOffersTwoClocks() public {
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        vm.warp(t.offer.expiry);
        _ok(STRANGER, data, "the expiry second opens");
        vm.warp(t.offer.expiry + 1);
        _no(STRANGER, data, MiknahStore.Expired.selector, "the next does not");
        vm.warp(t.offer.expiry);
        mustAs(STRANGER, address(inst), data, "open");
        uint256 end = inst.seatOf(id, 0).windowEnd;
        assertEq(end, t.offer.expiry + 3 days);
        vm.warp(end);
        _ok(JUDGE_A, abi.encodeCall(IGaleedVenue.accept, (id, 0)), "the window's last second is the judge's");
        _still(0, true, "and not the clock's");
        vm.warp(end + 1);
        _no(JUDGE_A, abi.encodeCall(IGaleedVenue.accept, (id, 0)), MiknahStore.WindowClosed.selector, "the next is the clock's");
        _still(0, false, "and not the judge's");
        _ok(JUDGE_A, _resign(0), "a stale offer may still be declined, to the same end");
    }

    // 3 the response window, 4 the follow-up window, 5 the ruling window, 6 a settlement's expiry

    function test_c7_safe_aClaimsClocks() public {
        (inst, id,,) = openLive();
        mustAs(SERVING, address(inst), fileData(0, 1, ""), "file");
        bytes memory adv = abi.encodeCall(MiknahTerm.advanceClaim, (0));
        bytes memory con = abi.encodeCall(MiknahTerm.contest, (0, ""));
        bytes memory ans = abi.encodeCall(MiknahTerm.respondPay, (0, ""));
        bytes memory fol = abi.encodeCall(MiknahTerm.followUp, (0, ""));
        uint256 end = bench(inst).claimOf(0).respondBy;
        assertEq(end, vm.getBlockTimestamp() + 7 days);
        vm.warp(end);
        _ok(PAYING, con, "the respondent's last second");
        _ok(PAYING, ans, "the respondent's last second");
        _no(STRANGER, adv, MiknahStore.NotYet.selector, "not the clock's");
        _still(1, true, "not the clock's");
        vm.warp(end + 1);
        _no(PAYING, con, MiknahStore.WindowClosed.selector, "past it");
        _no(PAYING, ans, MiknahStore.WindowClosed.selector, "past it");
        _ok(STRANGER, adv, "the clock's");
        _still(1, false, "the clock's");
        vm.warp(end);
        mustAs(PAYING, address(inst), con, "contest");
        end = bench(inst).claimOf(0).followBy;
        assertEq(inst.seatOf(id, 1).windowEnd, end);
        vm.warp(end);
        _ok(SERVING, fol, "the claimant's last second");
        _no(STRANGER, adv, MiknahStore.NotYet.selector, "not the clock's");
        _still(1, true, "not the clock's");
        vm.warp(end + 1);
        _no(SERVING, fol, MiknahStore.WindowClosed.selector, "past it");
        _ok(STRANGER, adv, "the clock's");
        _still(1, false, "the clock's");
        vm.warp(end);
        mustAs(SERVING, address(inst), fol, "follow up");
        end = inst.seatOf(id, 1).windowEnd;
        assertEq(end, vm.getBlockTimestamp() + 14 days);
        vm.warp(end);
        _ok(JUDGE_A, _rule(1), "the judge's last second");
        _ok(JUDGE_A, _resign(1), "the judge's last second");
        _still(1, true, "not the clock's");
        vm.warp(end + 1);
        _no(JUDGE_A, _rule(1), MiknahStore.WindowClosed.selector, "past it");
        _no(JUDGE_A, _resign(1), MiknahStore.WindowClosed.selector, "past it");
        _still(1, false, "the clock's");
        // a settlement up to its expiry second
        bytes32 h = verifier.digest(address(inst), settleHash(0, 1 ether, end + 1));
        bytes memory set =
            abi.encodeCall(MiknahTerm.settle, (0, 1 ether, end + 1, sign(SERVING_PK, h), sign(PAYING_PK, h)));
        _ok(PAYING, set, "at its expiry");
        vm.warp(end + 2);
        _no(PAYING, set, MiknahStore.SettleExpired.selector, "past it");
    }

    // 7 the claim window against the release that is due, 8 the notice's stop, 9 a period's first second, 10 the held
    // standby fee's second

    function test_c7_safe_theTermsClocks() public {
        (inst, id,,) = openLive();
        uint256 t0 = bench(inst).status().t0;
        bytes memory pay1 = abi.encodeCall(MiknahTerm.pay, (1));
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)), "period 0 in its first second");
        assertEq(bench(inst).escrow().standbyHeld, 1 ether);
        vm.warp(t0 + PERIOD - 1);
        _no(PAYING, pay1, MiknahStore.BadPeriod.selector, "a period has not begun in the last second of the one before");
        uint256 snap = vm.snapshotState();
        MiknahBench(address(inst)).sweep(STRANGER, address(tok));
        assertEq(bench(inst).escrow().standbyHeld, 1 ether, "nor has the one before run out");
        mustAs(JUDGE_A, address(inst), _resign(0), "a judge who leaves here has earned nothing");
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        vm.revertToState(snap);
        vm.warp(t0 + PERIOD);
        _ok(PAYING, pay1, "the next second is the period's");
        MiknahBench(address(inst)).sweep(STRANGER, address(tok));
        assertEq(inst.seatOf(id, 0).standbyCredited, 1 ether, "and the fee is the judge's");
        // notice: the term stops at the first second after its last period
        mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.terminate, (0, "")), "notice");
        uint256 stop = bench(inst).status().tStop;
        assertEq(stop, t0 + 3 * uint256(PERIOD), "periods 1 and 2 are the last");
        Amendment memory a = amendOf(TERMS, 1, new Item[](0), 60 ether);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        bytes memory reg = abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d)));
        vm.warp(stop - 1);
        _ok(STRANGER, reg, "the term's last second takes a link");
        snap = vm.snapshotState();
        mustAs(SERVING, address(inst), fileData(0, 1, ""), "file");
        assertEq(bench(inst).status().tStop, stop - 1, "a filing in the last second overtakes the notice");
        vm.revertToState(snap);
        vm.warp(stop);
        _no(STRANGER, reg, MiknahStore.WrongPhase.selector, "the stop second takes none");
        snap = vm.snapshotState();
        mustAs(SERVING, address(inst), fileData(0, 1, ""), "file");
        assertEq(bench(inst).status().tStop, stop, "and a filing moves no stop");
        vm.revertToState(snap);
        // the claim windows and the release that is due
        bytes memory rel = abi.encodeCall(MiknahTerm.release, ("", ""));
        vm.warp(stop + 30 days);
        _ok(PAYING, fileData(1, 1, ""), "the window's last second files");
        _no(STRANGER, rel, MiknahStore.NotParty.selector, "and releases nothing");
        vm.warp(stop + 30 days + 1);
        _no(PAYING, fileData(1, 1, ""), MiknahStore.WindowClosed.selector, "past it");
        _ok(STRANGER, rel, "anyone releases");
    }

    // 11 the due second on a contract with no judge, 12 a held sum's second

    function test_c7_safe_theDueSecondAndAHeldSums() public {
        (inst, id,,) = openLive();
        Item[] memory items = new Item[](1);
        uint64 at = uint64(vm.getBlockTimestamp() + 40 days);
        items[0] = Item(20 ether, 0, 0, at);
        Amendment memory a = amendOf(TERMS, 1, items, 50 ether);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        MiknahTerm(address(inst)).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        uint256 t0 = bench(inst).status().t0;
        mustAs(JUDGE_A, address(inst), _resign(0), "the judge leaves");
        assertEq(bench(inst).status().lastPeriod, 0);
        uint256 due = t0 + PERIOD + 5 days;
        vm.warp(due);
        MiknahBench(address(inst)).sweep(STRANGER, address(tok));
        assertEq(bench(inst).status().settled, 0, "the due second itself is still the paying side's");
        _ok(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "who pays in it");
        vm.warp(due + 1);
        MiknahBench(address(inst)).sweep(STRANGER, address(tok));
        assertEq(bench(inst).status().settled, 1, "past it the deposit pays");
        assertEq(bench(inst).escrow().deposit, 200 ether);
        vm.warp(at - 1);
        _no(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), MiknahStore.NotYet.selector, "before its second");
        vm.warp(at);
        _ok(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), "at it");
    }

    // 13 a feed's age, 14 a panel's expiry and its block

    function test_c7_safe_aFeedsAge() public {
        V3Feed feed = new V3Feed();
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedUnit, q.maxStale) = (address(tok), address(feed), 1 hours);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        uint256 now_ = vm.getBlockTimestamp();
        feed.set(now_ - 1 hours);
        _ok(STRANGER, data, "as old as the quote allows");
        feed.set(now_ - 1 hours - 1);
        _no(STRANGER, data, MiknahStore.RateStale.selector, "a second older");
        feed.set(now_);
        _ok(STRANGER, data, "this second's");
        feed.set(now_ + 1);
        _no(STRANGER, data, MiknahStore.RateStale.selector, "a second ahead");
    }

    function _engage(address router, uint64 expires) internal {
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(T, members, words, 0, expires, router);
    }

    function _guild(bool auto_) internal returns (bytes memory data) {
        bytes memory quote = encodeQuote(defaultQuote(auto_));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), members, words));
    }

    function test_c7_safe_aPanelsExpiryAndItsBlock() public {
        members = [J1, J2];
        words = [WORD, WORD];
        uint64 end = uint64(vm.getBlockTimestamp() + 1 days);
        _engage(address(0), end);
        bytes memory data = _guild(false);
        _no(STRANGER, data, MiknahVerifier.NoPanel.selector, "the block of the record reads none");
        vm.roll(vm.getBlockNumber() + 1);
        _ok(STRANGER, data, "the next does");
        vm.warp(end);
        _ok(STRANGER, data, "at its expiry second");
        vm.warp(end + 1);
        _no(STRANGER, data, MiknahVerifier.NoPanel.selector, "past it");
    }

    // 15 a draw's deadline, 16 its seed's 256 blocks

    function test_c7_safe_aDrawsDeadlineAndItsSeed() public {
        members = [J1, J2];
        words = [WORD, WORD];
        _engage(address(0), type(uint64).max);
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory data = _guild(false);
        mustAs(STRANGER, address(inst), data, "open");
        MiknahStore.Status memory s = bench(inst).status();
        assertEq(s.drawBlock, vm.getBlockNumber());
        assertEq(s.drawDeadline, vm.getBlockTimestamp() + 3 days);
        bytes memory draw = abi.encodeCall(Miknah.redraw, (members, words));
        _no(STRANGER, draw, MiknahVerifier.DrawPending.selector, "not in the arming block");
        // the block after the arming draws whatever its second
        vm.roll(s.drawBlock + 1);
        vm.warp(s.drawDeadline + 1);
        _ok(STRANGER, draw, "the block after the arming, past the deadline");
        _still(0, true, "and the clock waits for it");
        // from the second block after it the deadline's second divides them
        vm.roll(s.drawBlock + 2);
        vm.warp(s.drawDeadline);
        _ok(STRANGER, draw, "at the deadline");
        _still(0, true, "not the clock's");
        vm.warp(s.drawDeadline + 1);
        _no(STRANGER, draw, MiknahStore.NotPendingDraw.selector, "past it");
        _still(0, false, "the clock's");
        // inside the deadline the seed's last block
        vm.warp(s.drawDeadline);
        vm.roll(s.drawBlock + 256);
        _still(0, true, "the hash is still served");
        uint256 snap = vm.snapshotState();
        inst.redraw(members, words);
        assertEq(bench(inst).status().seats, 1, "and draws");
        vm.revertToState(snap);
        vm.roll(s.drawBlock + 257);
        _still(0, false, "the seed is gone");
        inst.redraw(members, words);
        assertEq(bench(inst).status().terminal, 2, "to the same end as the clock's");
        assertEq(heldBy(inst), 0);
    }

    /// On a live contract the same loss arms the next draw, and the last seat of the drawn judge's clock is the
    /// contract's again.
    function test_c7_safe_aLiveDrawLostIsArmedAgain() public {
        members = [J1, J2];
        words = [WORD, WORD];
        _engage(address(0), type(uint64).max);
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory data = _guild(true);
        mustAs(STRANGER, address(inst), data, "open");
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        address j = inst.seatOf(id, 0).judge;
        mustAs(j, address(inst), _resign(0), "leaves");
        MiknahStore.Status memory s = bench(inst).status();
        assertEq(s.drawDeadline, 0, "no deadline after activation");
        vm.warp(vm.getBlockTimestamp() + 400 days);
        vm.roll(s.drawBlock + 257);
        _still(0, true, "the clock ends nothing");
        inst.redraw(members, words);
        assertEq(bench(inst).status().drawBlock, vm.getBlockNumber(), "armed again");
        assertTrue(bench(inst).status().pendingDraw);
        vm.roll(vm.getBlockNumber() + 256);
        inst.redraw(members, words);
        assertEq(bench(inst).status().seats, 2);
        assertTrue(inst.seatOf(id, 1).judge != j, "the other member, on the seed's last block");
    }

    // 17 the prepaid part of a last period

    function test_c7_safe_thePrepaidPartEndsWithItsPeriod() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 200 ether;
        t.offer.claimTypes[1].ladder[1] = rung(0, 0, 0, 0, 10000, 0, 1);
        (inst, id) = open(t, quote);
        uint256 t0 = bench(inst).status().t0;
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)), "paid ahead");
        vm.warp(t0 + PERIOD - 1);
        uint256 snap = vm.snapshotState();
        mustAs(PAYING, address(inst), fileData(1, 1, ""), "file");
        assertEq(bench(inst).claimOf(0).demand, 100 ether, "cut short in its last second");
        vm.revertToState(snap);
        vm.warp(t0 + PERIOD);
        mustAs(PAYING, address(inst), fileData(1, 1, ""), "file");
        assertEq(bench(inst).claimOf(0).demand, 0, "the next period is the last, and nobody paid it");
    }
}

// =====================================================================================================
// 9. Gas: the costliest acts beside parties that burn what they are handed
// =====================================================================================================

contract VULNa3Gas is A3Base {
    uint256 internal constant CAP = 1 << 24; // EIP-7825: the gas one transaction may carry
    V3Token internal vt;
    V3Listener internal burner;

    function setUp() public {
        setUpBase();
        vt = new V3Token();
        burner = new V3Listener();
        address[2] memory k = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            vt.mint(k[i], 1_000_000 ether);
            vm.prank(k[i]);
            vt.approve(address(logic), type(uint256).max);
        }
        // three outside ends, each of which burns every unit of gas a push hands it
        vt.mint(address(burner), 1_000_000 ether);
        burner.act(address(vt), abi.encodeCall(V3Token.approve, (address(logic), type(uint256).max)));
        burner.act(address(logic), abi.encodeCall(Miknah.acceptFunding, (SERVING)));
        burner.act(address(logic), abi.encodeCall(Miknah.acceptFunding, (PAYING)));
        burner.act(address(vt), abi.encodeCall(V3Token.listen, (true)));
        burner.setMode(1);
    }

    /// Every end the terms write burns: the payout and both funds, three listeners of one behaviour.
    function _open(bool auto_) internal returns (Miknah inst, bytes32 id) {
        V3Listener[3] memory ends;
        for (uint256 i = 0; i < 3; i++) {
            ends[i] = new V3Listener();
            ends[i].act(address(vt), abi.encodeCall(V3Token.approve, (address(logic), type(uint256).max)));
            ends[i].act(address(logic), abi.encodeCall(Miknah.acceptFunding, (i == 1 ? SERVING : PAYING)));
            ends[i].act(address(vt), abi.encodeCall(V3Token.listen, (true)));
            ends[i].setMode(1);
            vt.mint(address(ends[i]), 100_000 ether);
        }
        Q memory q = defaultQuote(auto_);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(vt);
        (t.offer.servingPayout, t.offer.servingFund, t.payingFund) = (address(ends[0]), address(ends[1]), address(ends[2]));
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
    }

    function _cost(address who, Miknah inst, bytes memory data, string memory name, uint256 pushes) internal {
        uint256 g = gasleft();
        mustAs(who, address(inst), data, name);
        g -= gasleft();
        emit log_named_uint(name, g);
        assertLt(g, pushes * 1_016_000 + 700_000, name);
        assertLt(g, CAP / 3, "a third of a transaction at most");
        assertEq(heldBy(inst), vt.balanceOf(address(inst)), name);
    }

    function test_c9_safe_noActIsPricedOutByTheOtherSide() public {
        (Miknah inst, bytes32 id) = _open(false);
        uint256 snap = vm.snapshotState();
        _cost(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), "a judge declines", 2);
        vm.revertToState(snap);
        vm.warp(vm.getBlockTimestamp() + 3 days + 1);
        _cost(STRANGER, inst, abi.encodeCall(IGaleedVenue.advance, (id, 0)), "an offer runs out", 2);
        (inst, id) = _open(true);
        _cost(PAYING, inst, abi.encodeCall(MiknahTerm.pay, (0)), "pay", 1);
        {
            Item[] memory items = new Item[](2);
            items[0] = Item(-60 ether, 1, 0, 0);
            items[1] = Item(5 ether, 0, 0, 0);
            Amendment memory a = amendOf(TERMS, 1, items, 10 ether);
            bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
            snap = vm.snapshotState();
            _cost(STRANGER, inst, abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d))), "register", 3);
            vm.revertToState(snap);
        }
        mustAs(SERVING, address(inst), fileData(0, 2, ""), "file");
        snap = vm.snapshotState();
        _cost(PAYING, inst, abi.encodeCall(MiknahTerm.respondPay, (0, "")), "respondPay", 1);
        vm.revertToState(snap);
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        snap = vm.snapshotState();
        _cost(JUDGE_A, inst, abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 2, ENTRY, "")), "rule", 1);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        _cost(STRANGER, inst, abi.encodeCall(MiknahTerm.release, ("", "")), "release", 3);
        vm.revertToState(snap);
        // with no judge and a period overdue: the overdue dues are pushed first, then the act's own
        (inst, id) = _open(true);
        mustAs(SERVING, address(inst), fileData(0, 2, ""), "file");
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), "the judge leaves");
        vm.warp(vm.getBlockTimestamp() + 60 days);
        _cost(STRANGER, inst, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "a claim at its default rung, no judge", 2);
        _cost(STRANGER, inst, abi.encodeCall(MiknahTerm.release, ("", "")), "release, no judge", 4);
    }
}

/// The proxy of a contract may be deployed by anyone. Whoever comes second loses the gas it handed the deployer: a
/// creation at an address that is taken burns all of it, so a deployment is handed what one costs and no more.
contract VULNa3Second is A3Base {
    function test_c9_I_aSecondDeploymentBurnsTheGasItIsHanded() public {
        setUpBase();
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        address at = instanceOf(t);
        bytes memory data = abi.encodePacked(id, proxyInitcode());
        uint256 g = gasleft();
        vm.prank(STRANGER);
        (bool ok,) = DEPLOYER.call{gas: 2_000_000}(data);
        uint256 first = g - gasleft();
        assertTrue(ok);
        g = gasleft();
        (ok,) = DEPLOYER.call{gas: 2_000_000}(data);
        uint256 second = g - gasleft();
        assertFalse(ok);
        emit log_named_uint("the first deployment", first);
        emit log_named_uint("the second, handed two million", second);
        assertLt(first, 75_000);
        assertGt(second, 1_900_000);
        g = gasleft();
        (ok,) = DEPLOYER.call{gas: 80_000}(data);
        assertLt(g - gasleft(), 90_000, "handed what one costs, that is the loss");
        // and the instance the stranger deployed opens as any other
        Miknah(at).init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(at));
    }
}

// =====================================================================================================
// 10. The five contracts as code to deploy, and a life under the hard forks that followed cancun
// =====================================================================================================

contract VULNa3Code is A3Base {
    string[5] internal names =
        ["Miknah.sol:Miknah", "MiknahVerifier.sol:MiknahVerifier", "MiknahPanelBook.sol:MiknahPanelBook", "MiknahTerm.sol:MiknahTerm", "MiknahBench.sol:MiknahBench"];
    string[5] internal salts = ["miknah/1", "miknah/1/verify", "miknah/1/panel", "miknah/1/term", "miknah/1/bench"];

    function setUp() public {
        vm.warp(1_800_000_000);
        vm.etch(DEPLOYER, DEPLOYER_CODE);
    }

    /// Each fits EIP-170 and EIP-3860 and one transaction under EIP-7825, floor price of its calldata included; a
    /// deployment short of gas leaves its address empty for the next, and a second one is refused.
    function test_c10_safe_eachContractFitsOneTransaction() public {
        string[3] memory forks = ["cancun", "prague", "osaka"];
        for (uint256 f = 0; f < 3; f++) {
            vm.setEvmVersion(forks[f]);
            uint256 snap = vm.snapshotState();
            for (uint256 i = 0; i < 5; i++) {
                bytes memory code = vm.getCode(names[i]);
                bytes memory data = abi.encodePacked(keccak256(bytes(salts[i])), code);
                assertLe(code.length, 49152, "EIP-3860");
                address at = vm.computeCreate2Address(keccak256(bytes(salts[i])), keccak256(code), DEPLOYER);
                (bool ok,) = DEPLOYER.call{gas: code.length * 150}(data);
                assertFalse(ok, "short of gas");
                assertEq(at.code.length, 0, "nothing is left there");
                (ok,) = DEPLOYER.call{value: 1}(data);
                assertFalse(ok, "value sent along is refused by the constructor");
                uint256 g = gasleft();
                bytes memory ret;
                (ok, ret) = DEPLOYER.call(data);
                g -= gasleft();
                assertTrue(ok);
                assertEq(address(bytes20(ret)), at);
                assertEq(ret.length, 20);
                assertLe(at.code.length, 24576, "EIP-170");
                uint256 whole = g + 21000 + 16 * data.length;
                if (f == 0) emit log_named_uint(names[i], whole);
                assertLt(whole, uint256(1 << 24) / 2, "EIP-7825, half of it");
                (ok,) = DEPLOYER.call{gas: 5_000_000}(data); // a second one meets the account and burns what it is handed
                assertFalse(ok, "one deployment");
            }
            vm.revertToState(snap);
        }
    }

    function test_c10_safe_theDeployersCode() public view {
        assertEq(DEPLOYER_CODE.length, 69);
        assertEq(DEPLOYER.codehash, 0x2fa86add0aed31f33a762c9d88e807c475bd51d0f52bd0955754b2608f7e4989);
    }

}

contract VULNa3Forks is A3Base {
    address internal router;

    function setUp() public {
        setUpBase();
        fundBoth();
        router = address(new V3Router());
    }

    /// One life, step for step the same under each fork: activation, dues, a claim ruled, a draw, a release.
    function test_c10_safe_oneLifeUnderEachFork() public {
        bytes32 first = this.life("cancun");
        assertEq(this.life("prague"), first, "prague");
        assertEq(this.life("osaka"), first, "osaka");
    }

    function life(string calldata fork) external returns (bytes32 h) {
        vm.setEvmVersion(fork);
        uint256 snap = vm.snapshotState();
        (Miknah inst, bytes32 id,,) = openLive();
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        vm.warp(vm.getBlockTimestamp() + PERIOD + 7);
        mustAs(SERVING, address(inst), fileData(0, 2, ""), "file");
        mustAs(PAYING, address(inst), fileData(1, 1, ""), "file");
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), "rule");
        h = stateOf(inst, id);
        vm.warp(vm.getBlockTimestamp() + 40 days);
        inst.advance(id, 2);
        MiknahTerm(address(inst)).release("", "");
        h = keccak256(abi.encode(h, stateOf(inst, id), tok.balanceOf(PAYING), tok.balanceOf(SERVING), tok.balanceOf(SERVING_PAYOUT)));
        // the guild track, through a router and a lost seed
        address[] memory m = new address[](2);
        bytes32[] memory w = new bytes32[](2);
        (m[0], m[1], w[0], w[1]) = (J1, J2, WORD, WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(T, m, w, 0, type(uint64).max, router);
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        (id,) = contractIdOf(t);
        inst = deployProxy(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(m, w);
        assertEq(inst.seatOf(id, 0).judge, J2);
        mustAs(J2, address(inst), abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), "leaves");
        vm.roll(vm.getBlockNumber() + 257);
        inst.redraw(m, w);
        h = keccak256(abi.encode(h, stateOf(inst, id)));
        vm.revertToState(snap);
    }
}
