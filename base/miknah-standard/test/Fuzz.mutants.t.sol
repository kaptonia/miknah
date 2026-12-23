// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";
import {FuzzToken} from "./Fuzz.Support.sol";

/// Tests the FUZZ seat wrote for the gaps its mutants showed: each one pins a behaviour of standard s2 to s10 that
/// no earlier test read, at a boundary, a cap, a rounding or an order a mutant moved. The comment names the
/// mutant (FUZZ-mut/mutants.py) each one kills.
contract FuzzMutants is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal T_;
    bytes32 internal HR;
    bytes32 internal HE;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000055);

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _live() internal returns (Q memory q) {
        ContractTerms memory t;
        (inst, id, t, q) = openLive();
    }

    function _openWith(ContractTerms memory t, bytes memory quote) internal {
        (inst, id) = open(t, quote);
    }

    function _file(uint8 t, uint8 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (t, r);
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(t);
        vm.prank(claimant == 0 ? SERVING : PAYING);
        term(inst).fileClaim(ty, rg, sg);
    }

    function _contest(uint64 c) internal {
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(vw(address(inst)).claimOf(c).ctype);
        vm.prank(claimant == 0 ? PAYING : SERVING);
        term(inst).contest(c, "");
    }

    function _follow(uint64 c) internal {
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(vw(address(inst)).claimOf(c).ctype);
        vm.prank(claimant == 0 ? SERVING : PAYING);
        term(inst).followUp(c, "");
    }

    function _judge() internal {
        vm.prank(JUDGE_A, JUDGE_A);
    }

    // ------------------------------------------------------------------ the bench

    /// B02: a follow-up window that ran out ends the claim with nothing, and advanceOf says so.
    function test_m_advanceOfLapseExecutesNothing() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(1, 2);
        _contest(0);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, 1);
        assertEq(o.state, 5);
        assertEq(o.shares[0] + o.shares[1], 0, "a missed follow-up executes nothing");
        inst.advance(id, 1);
        assertEq(vw(address(inst)).claimOf(0).outcome, 5);
        assertEq(vw(address(inst)).claimOf(0).executed, 0);
    }

    /// B04: rule refuses a rung past the rung filed (venue/1 s7, precondition 11).
    function test_m_ruleRefusesARungPastTheOneFiled() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        _file(0, 1);
        _contest(0);
        _follow(0);
        _judge();
        vm.expectRevert(MiknahStore.RungOutOfRange.selector);
        inst.rule(id, 1, HE, 2, ENTRY, "");
    }

    /// B05, B11: on an accepted seat past its window neither resign nor rule lands; the clock decides.
    function test_m_resignAndRuleRefusedPastTheRulingWindow() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        _file(0, 1);
        _contest(0);
        _follow(0);
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _judge();
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        inst.resign(id, 1, HR, RESIGNATION);
        _judge();
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        inst.rule(id, 1, HE, 1, ENTRY, "");
        // at the window's last second the ruling still lands
        vm.warp(vm.getBlockTimestamp() - 1);
        _judge();
        inst.rule(id, 1, HE, 1, ENTRY, "");
    }

    /// B06: a draw made in the 256th block after the arming still finds its seed; one later does not.
    function test_m_drawSeedServedFor256Blocks() public {
        _guildOffer(4, false);
        uint64 armed = vw(address(inst)).status().drawBlock;
        vm.roll(uint256(armed) + 256);
        inst.advance(id, 0);
        assertEq(vw(address(inst)).status().phase, 1, "the 256th block may still draw");
        vm.roll(uint256(armed) + 257);
        inst.advance(id, 0);
        assertEq(vw(address(inst)).status().phase, 3, "past it the activation is void");
    }

    // ------------------------------------------------------------------ the gate and the logic

    /// L01: an offer is accepted through its expiry second.
    function test_m_initAtTheExpirySecond() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        vm.warp(t.offer.expiry);
        _openWith(t, quote);
        assertEq(vw(address(inst)).status().phase, 2);
    }

    /// L03: dues equal to the quote's cap are within it.
    function test_m_duesAtTheCap() public {
        Q memory q = defaultQuote(true);
        q.amountCap = 100 ether;
        bytes memory quote = encodeQuote(q);
        _openWith(namedTerms(JUDGE_A, quote), quote);
        assertEq(vw(address(inst)).status().phase, 2);
    }

    function _tokenTerms(FuzzToken tk) internal returns (ContractTerms memory t, bytes memory quote) {
        Q memory q = defaultQuote(true);
        q.token = address(tk);
        quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(tk);
        tk.mint(SERVING, 1e30);
        tk.mint(PAYING, 1e30);
        vm.prank(SERVING);
        tk.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        tk.approve(address(logic), type(uint256).max);
    }

    /// L04: a token whose transferFrom answers false moves no escrow in, even where it moved the units.
    function test_m_pullRefusesAFalseAnswer() public {
        FuzzToken tk = new FuzzToken();
        (ContractTerms memory t, bytes memory quote) = _tokenTerms(tk);
        tk.setRet(2);
        Miknah i0 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        i0.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // a token that answers nothing is taken
        tk.setRet(1);
        i0.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// S04: a pull is measured by what arrived: a token that takes a fee leaves the pull short and init reverts.
    function test_m_pullShortRefused() public {
        FuzzToken tk = new FuzzToken();
        (ContractTerms memory t, bytes memory quote) = _tokenTerms(tk);
        tk.setFee(1);
        Miknah i0 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.PullShort.selector);
        i0.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// L08: an offer is accepted through the last second of its window.
    function test_m_acceptAtTheWindowEnd() public {
        Q memory q = defaultQuote(false);
        bytes memory quote = encodeQuote(q);
        _openWith(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + 3 days);
        _judge();
        inst.accept(id, 0);
        assertEq(vw(address(inst)).status().phase, 2);
    }

    /// L09, S06: a push that leaves nothing leaves the credit owed; a withdrawal that moves nothing reverts.
    function test_m_failedPushesStayOwed() public {
        FuzzToken tk = new FuzzToken();
        (ContractTerms memory t, bytes memory quote) = _tokenTerms(tk);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        tk.setBlocked(SERVING_PAYOUT, true);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(inst.owed(SERVING_PAYOUT, address(tk)), 100 ether, "the dues stay owed");
        assertEq(tk.balanceOf(SERVING_PAYOUT), 0);
        assertEq(vw(address(inst)).escrow().unpaid, 101 ether);
        // the judge's payout refuses too: the withdrawal reverts and its credit stays
        tk.setBlocked(address(0xFEE), true);
        _judge();
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        inst.withdraw(address(tk), JUDGE_A, address(0xFEE));
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tk));
        assertEq(c, 1 ether);
        tk.setBlocked(SERVING_PAYOUT, false);
        inst.sweep(SERVING_PAYOUT, address(tk));
        assertEq(tk.balanceOf(SERVING_PAYOUT), 100 ether);
        assertEq(inst.owed(SERVING_PAYOUT, address(tk)), 0);
    }

    /// L10: a payout address is registered once.
    function test_m_payoutOnce() public {
        _live();
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, address(0xFEE));
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.PayoutSet.selector);
        inst.setPayout(JUDGE_A, address(0xFEF));
    }

    /// L12: a party's registry entry is written by its current key, and not by a key it handed on.
    function test_m_registryByTheCurrentKey() public {
        address next = address(0xAE78);
        vm.prank(PAYING);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(PAYING);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(PAYING, keccak256("d"));
        vm.prank(next);
        logic.consent(PAYING, keccak256("d"));
        assertTrue(logic.consented(PAYING, keccak256("d")));
    }

    /// S35: the judge's direct call: a contract's constructor (no code yet, but not tx.origin) is refused.
    function test_m_directRefusesAConstructor() public {
        Q memory q = defaultQuote(false);
        bytes memory quote = encodeQuote(q);
        _openWith(namedTerms(JUDGE_A, quote), quote);
        // the judge hands its record to the address a contract will be created at
        bytes memory code = abi.encodePacked(type(AcceptInConstructor).creationCode, abi.encode(address(sbook), address(inst), id, JUDGE_A));
        bytes32 salt = keccak256("ctor");
        address at = vm.computeCreate2Address(salt, keccak256(code), address(this));
        vm.prank(JUDGE_A);
        sbook.declare(at);
        AcceptInConstructor c;
        assembly {
            c := create2(0, add(code, 32), mload(code), salt)
        }
        assertEq(address(c), at);
        assertTrue(c.acceded(), "the constructor took the record");
        assertFalse(c.accepted(), "and its accept was refused");
        assertEq(inst.seatOf(id, 0).accepted, 0);
    }

    /// S36: an unknown seat is UnknownSeat, not a panic.
    function test_m_unknownSeat() public {
        _live();
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        inst.seatOf(id, 1);
    }

    // ------------------------------------------------------------------ fees, rows and rounding

    function _typesFixed(uint256 fixedAmount) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](1);
        Rung[] memory a = new Rung[](2);
        a[1] = Rung(0, 0, 0, 0, 0, fixedAmount, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("fixed"), 1, a);
    }

    /// S02: a claim's fee is lowered to feeMax.
    function test_m_claimFeeClampedAtMax() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = _typesFixed(100_000 ether);
        _openWith(t, quote);
        vm.warp(vm.getBlockTimestamp() + 1);
        _file(0, 1);
        _contest(0);
        assertEq(vw(address(inst)).claimOf(0).lfRespondent, 500 ether, "10% of 100,000 lowered to 500");
    }

    /// S03, S38: the standby fee is floor(dues x premiumBps / 10000), the remainder below 10000 kept.
    function test_m_standbyRounding() public {
        Q memory q = defaultQuote(true);
        q.premiumBps = 137;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.fee = 123_456_789;
        t.offer.bond = 1;
        _openWith(t, quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        uint256 fee_ = 123_456_789;
        assertEq(inst.seatOf(id, 0).standbyCredited, (fee_ * 137) / 10000);
        // and on the period a claim writes off, at the premium and not at the fee rate (under the reserve)
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1);
        vm.prank(PAYING);
        term(inst).pay(2);
        _file(0, 1);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 4 * ((fee_ * 137) / 10000));
    }

    /// S05: the credits to each side are counted.
    function test_m_paidOutCountsTheParties() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        (uint256 s, uint256 p, uint256 j) = vw(address(inst)).paidOut();
        assertEq(s, 100 ether);
        assertEq(p, 0);
        assertEq(j, 1 ether);
    }

    // ------------------------------------------------------------------ dues

    function _registerOwn(uint32 per) internal {
        Item[] memory items = new Item[](1);
        items[0] = Item(1 ether, 2, per, 0);
        Amendment memory a;
        a.prev = keccak256("terms document");
        a.seq = 1;
        a.items = items;
        a.depositPeriods = 3;
        a.bond = 50 ether;
        a.notice = 1;
        a.amendmentHash = keccak256("own");
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
    }

    /// S07, S08: an own-period item's units: at the start of each own period under payment in advance, at the end
    /// in arrears.
    function test_m_ownUnitsInAdvanceAndArrears() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        _openWith(t, quote);
        _registerOwn(15 days);
        // period 1 runs days 30 to 60; units at days 30 and 45, the one at day 60 is period 2's
        (uint256 d1,,) = vw(address(inst)).dueOf(1);
        assertEq(d1, 100 ether + 2 ether);
        (uint256 d0,,) = vw(address(inst)).dueOf(0);
        assertEq(d0, 100 ether);
        // in arrears: days 37, 44, 51, 58 and, at the end of period 1, none at day 60
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        _openWith(t2, quote);
        _registerOwn(7 days);
        (d1,,) = vw(address(inst)).dueOf(1);
        assertEq(d1, 100 ether + 4 ether);
        (uint256 d2,,) = vw(address(inst)).dueOf(2);
        assertEq(d2, 100 ether + 4 ether, "days 65, 72, 79, 86");
        // an own period equal to the base period: one unit at the end of each period, the first at its first end
        ContractTerms memory t3 = namedTerms(JUDGE_A, quote);
        _openWith(t3, quote);
        _registerOwn(PERIOD);
        (d1,,) = vw(address(inst)).dueOf(1);
        assertEq(d1, 101 ether, "the unit at day 60 falls in period 1");
    }

    /// S09: steps at consecutive periods.
    function test_m_stepsAtConsecutivePeriods() public {
        _live();
        int256[3] memory raise = [int256(10 ether), int256(20 ether), int256(-5 ether)];
        bytes32 h = keccak256("terms document");
        for (uint32 s = 1; s <= 3; s++) {
            Item[] memory items = new Item[](1);
            items[0] = Item(raise[s - 1], 1, 0, 0);
            Amendment memory a;
            (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice) = (h, s, items, 3, 50 ether, 1);
            a.amendmentHash = keccak256(abi.encode("step", s));
            bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
            term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
            h = a.amendmentHash;
            vm.warp(vm.getBlockTimestamp() + PERIOD);
        }
        uint256[5] memory want = [uint256(100 ether), 110 ether, 130 ether, 125 ether, 125 ether];
        for (uint64 n = 0; n < 5; n++) {
            (uint256 d,,) = vw(address(inst)).dueOf(n);
            assertEq(d, want[n]);
        }
        // and the unpaid dues of periods 0 to 3 summed step by step
        _file(0, 1);
        assertEq(vw(address(inst)).claimOf(0).demand, 100 ether + 110 ether + 130 ether + 125 ether);
    }

    /// S19: a remedy written in notice periods counts the own-period items.
    function test_m_noticeCountsOwnItems() public {
        _live();
        _registerOwn(7 days);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.prank(PAYING);
        term(inst).pay(1);
        // counted = 100 + ceil(1 x 30 / 7) = 105 (ether); rung 2: the unpaid dues of period 2 and one notice period
        _file(0, 2);
        (uint256 d2,,) = vw(address(inst)).dueOf(2);
        assertEq(vw(address(inst)).claimOf(0).demand, d2 + uint256(100 ether + 4285714285714285715));
    }

    /// T02: credit settles a period only out of tokens covering its dues and the standby fee.
    function test_m_creditNeedsTheStandbyToo() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        tok.mint(address(inst), 100 ether);
        vm.expectRevert(MiknahStore.Underfunded.selector);
        term(inst).credit(0);
        tok.mint(address(inst), 1 ether);
        term(inst).credit(0);
        assertEq(vw(address(inst)).status().settled, 1);
    }

    /// T05: a one-time item due now is credited with its link.
    function test_m_onceDueNowIsCreditedAtOnce() public {
        _live();
        Item[] memory items = new Item[](1);
        items[0] = Item(20 ether, 0, 0, uint64(vm.getBlockTimestamp()));
        Amendment memory a;
        (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice) = (keccak256("terms document"), 1, items, 3, 50 ether, 1);
        a.amendmentHash = keccak256("bonus now");
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        term(inst).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        assertEq(vw(address(inst)).escrow().onceHeld, 0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 20 ether);
    }

    /// T19: no standby fee is pulled for a judge who has not accepted.
    function test_m_noStandbyToAnOffer() public {
        _guildOffer(3, false);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(3), _ws(3));
        address j = inst.seatOf(id, 0).judge;
        vm.prank(j, j);
        inst.accept(id, 0);
        // the judge leaves; the next one is offered the seat and has not answered
        vm.prank(j, j);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(3), _ws(3));
        assertEq(inst.seatOf(id, 1).accepted, 0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(pb - tok.balanceOf(PAYING), 100 ether, "the dues alone");
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
    }

    // ------------------------------------------------------------------ claims

    /// S12: a term stops once: a later filing moves neither its last period nor its stop.
    function test_m_termStopsOnce() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(0, 1);
        MiknahStore.Status memory s0 = vw(address(inst)).status();
        vm.warp(vm.getBlockTimestamp() + 20 days);
        _file(1, 1);
        MiknahStore.Status memory s1 = vw(address(inst)).status();
        assertEq(s1.lastPeriod, s0.lastPeriod);
        assertEq(s1.tStop, s0.tStop);
    }

    /// S21: a term that stopped at the end of its last period (notice ran out) has nothing paid ahead.
    function test_m_prepaidNoneWhenTheLastPeriodRanOut() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.claimTypes = _prepaidTypes(2);
        _openWith(t, quote);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        assertEq(vw(address(inst)).status().tStop, vm.getBlockTimestamp(), "the stop is the end of the last period");
        _file(0, 1);
        assertEq(vw(address(inst)).claimOf(0).demand, 1 ether, "the fixed part alone: nothing was paid ahead");
    }

    function _prepaidTypes(uint256 n) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            Rung[] memory a = new Rung[](2);
            a[1] = Rung(0, 0, 0, 0, 10000, 1 ether, 1);
            cts[i] = ClaimType(1, 30 days, keccak256(abi.encode("prepaid", i)), 1, a);
        }
    }

    /// S27: what was paid ahead is counted once over two claims.
    function test_m_prepaidCountedOnce() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        t.offer.bond = 1000 ether;
        t.offer.claimTypes = _prepaidTypes(2);
        _openWith(t, quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.prank(PAYING);
        term(inst).pay(1);
        _file(0, 1);
        _file(1, 1);
        assertEq(vw(address(inst)).claimOf(0).demand, 101 ether);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        term(inst).advanceClaim(1);
        assertEq(vw(address(inst)).claimOf(0).executed, 101 ether);
        assertEq(vw(address(inst)).claimOf(1).executed, 1 ether, "the second sees what is left");
    }

    /// S22: the standby fee over written-off periods is bounded by the reserve.
    function test_m_standbyBoundedByTheReserve() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 6 * PERIOD);
        _file(0, 1);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(vw(address(inst)).escrow().reserve, 0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 3 ether, "the reserve, not 1% of seven periods");
    }

    /// S23: the standby fee over written-off periods is the same at every rung the judge rules, rung 0 included.
    function test_m_standbyAtRungZero() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        _file(0, 1);
        _contest(0);
        _follow(0);
        _judge();
        inst.rule(id, 1, HE, 0, ENTRY, "");
        assertEq(inst.seatOf(id, 0).standbyCredited, 3 ether, "1% of the three periods' dues");
    }

    /// S25: silence is executed only after the response window's last second.
    function test_m_silenceAfterTheWindow() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        _file(0, 1);
        uint64 by = vw(address(inst)).claimOf(0).respondBy;
        vm.warp(by);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).advanceClaim(0);
        vm.warp(uint256(by) + 1);
        term(inst).advanceClaim(0);
    }

    /// S29: with no judge a contested claim ends at the earlier of the default rung and the rung filed.
    function test_m_defaultRungNoHigherThanFiled() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes[1].noJudgeRung = 2;
        _openWith(t, quote);
        _judge();
        inst.resign(id, 0, HR, RESIGNATION);
        _file(1, 1);
        _contest(0);
        assertEq(vw(address(inst)).claimOf(0).outcome, 6);
        assertEq(vw(address(inst)).claimOf(0).ruledRung, 1);
        assertEq(vw(address(inst)).claimOf(0).executed, 25 ether, "half the bond, the rung filed");
    }

    /// S30: overdue dues are paid out of the deposit as far as it reaches.
    function test_m_overdueBoundedByTheDeposit() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 5 * PERIOD + 6 days);
        _judge();
        inst.resign(id, 0, HR, RESIGNATION);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(vw(address(inst)).escrow().deposit, 0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
    }

    /// S31, S37: a period's dues have fallen due only once their due second has passed, and the periods paid are
    /// marked settled.
    function test_m_overdueAtTheDueSecond() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD);
        _judge();
        inst.resign(id, 0, HR, RESIGNATION);
        // the term stopped in period 2; period 1's dues fall due at t0 + 60 days + 5 days
        (,, uint256 due1) = vw(address(inst)).dueOf(1);
        vm.warp(due1);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(vw(address(inst)).status().settled, 1, "period 0 paid, period 1 not yet fallen due at its second");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 100 ether);
        vm.warp(due1 + 1);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(vw(address(inst)).status().settled, 2);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether);
    }

    /// T08: a type is filed through the last second of its window from the stop.
    function test_m_fileAtTheWindowEnd() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(0, 1);
        uint64 stop = vw(address(inst)).status().tStop;
        vm.warp(uint256(stop) + 30 days);
        _file(1, 1);
        assertEq(vw(address(inst)).status().claims, 2);
    }

    /// T09: the follow-up window is followUpWindow from the contest.
    function test_m_followUpWindowIsItsOwn() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.followUpWindow = 3 days;
        _openWith(t, quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(1, 1);
        _contest(0);
        assertEq(vw(address(inst)).claimOf(0).followBy, vm.getBlockTimestamp() + 3 days);
        assertEq(inst.seatOf(id, 1).windowEnd, vm.getBlockTimestamp() + 3 days);
    }

    /// T11: a settlement above the demand is refused.
    function test_m_settleAboveTheDemand() public {
        _live();
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(1, 1);
        uint256 demand = vw(address(inst)).claimOf(0).demand;
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = actionDigest(address(inst), settleHash(0, demand + 1, expiry));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadClaim.selector);
        term(inst).settle(0, demand + 1, expiry, ss, ps);
    }

    // ------------------------------------------------------------------ sweep and foreign tokens

    /// B08: while the contract runs, a stray of its token stays stray (credit may use it); sweep sends it nowhere.
    function test_m_strayStaysWhileLive() public {
        _live();
        tok.mint(address(inst), 7 ether);
        inst.sweep(PAYING, address(tok));
        assertEq(inst.owed(PAYING, address(tok)), 0);
        assertEq(tok.balanceOf(address(inst)) - vw(address(inst)).escrow().deposit - vw(address(inst)).escrow().reserve - vw(address(inst)).escrow().bond
            - vw(address(inst)).escrow().rowPaying - vw(address(inst)).escrow().rowServing, 7 ether);
    }

    /// B09: a foreign token that moves the settlement token's units is refused.
    function test_m_foreignSweepThatMovesTheTokenRefused() public {
        MainToken mt = new MainToken();
        AliasToken al = new AliasToken(mt);
        mt.setAlias(address(al));
        Q memory q = defaultQuote(true);
        q.token = address(mt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(mt);
        mt.mint(SERVING, 1e24);
        mt.mint(PAYING, 1e24);
        vm.prank(SERVING);
        mt.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        mt.approve(address(logic), type(uint256).max);
        _openWith(t, quote);
        uint256 bal = mt.balanceOf(address(inst));
        vm.expectRevert(MiknahStore.NotForeign.selector);
        inst.sweep(PAYING, address(al));
        assertEq(mt.balanceOf(address(inst)), bal);
    }

    // ------------------------------------------------------------------ the verifier's guards

    function _guardOf(ContractTerms memory t, bytes memory quote) internal returns (bytes memory err) {
        Miknah i0 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        try i0.init(t, quote, ss, ps, new address[](0), new bytes32[](0)) {} catch (bytes memory e) {
            err = e;
        }
    }

    /// V03: a rung that recovers what was paid ahead is the paying side's under payment in advance alone.
    function test_m_prepaidOnlyInAdvance() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.claimTypes[1].ladder[1].prepaidBps = 5000;
        assertEq(_guardOf(t, quote), abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(11)));
    }

    /// V06: the nonce is at most 2^53 - 1.
    function test_m_nonceBound() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.nonce = 2 ** 53;
        assertEq(_guardOf(t, quote), abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(20)));
        t.offer.nonce = 2 ** 53 - 1;
        assertEq(_guardOf(t, quote).length, 0);
    }

    /// A consent signed with s = n/2 + 1 (a high s) is no consent (the recovery itself: Fuzz.verifier.t.sol).
    function test_m_highSJustAboveHalf() public {
        (uint8 v, bytes32 r,) = vm.sign(SERVING_PK, keccak256("x"));
        uint256 half = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141 >> 1;
        bytes memory sig = abi.encodePacked(r, bytes32(half + 1), v);
        assertFalse(verifier.consents(address(logic), address(0), SERVING, keccak256("x"), sig));
        assertTrue(ecrecover(keccak256("x"), v, r, bytes32(half + 1)) != address(0), "ecrecover itself would answer");
    }

    // ------------------------------------------------------------------ the guild track

    function _ms(uint256 n) internal pure returns (address[] memory m) {
        m = new address[](n);
        for (uint256 i = 0; i < n; i++) m[i] = address(uint160(0xA5A000 + i));
    }

    function _ws(uint256 n) internal pure returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = WORD;
    }

    function _guildOffer(uint256 n, bool auto_) internal {
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        address[] memory ms = _ms(n);
        bytes32[] memory ws = _ws(n);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, ms, ws, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(auto_);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, ws);
    }

    /// L13: a judge who declined an offer on a live contract cannot take it back.
    function test_m_declinedOfferStaysDeclined() public {
        _guildOffer(4, false);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address j0 = inst.seatOf(id, 0).judge;
        vm.prank(j0, j0);
        inst.accept(id, 0);
        vm.prank(j0, j0);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(4), _ws(4));
        address j1 = inst.seatOf(id, 1).judge;
        vm.prank(j1, j1);
        inst.resign(id, 1, HR, RESIGNATION);
        assertEq(inst.seatOf(id, 1).state, 3);
        vm.prank(j1, j1);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.accept(id, 1);
    }

    /// P01, P02, P04: the panel book's rejections: an expiry not after now, two words, a key that handed on.
    function test_m_panelBookRejections() public {
        bytes32 T = logic.PROXY_CODEHASH();
        address[] memory ms = _ms(2);
        bytes32[] memory ws = _ws(2);
        uint64 nowT = uint64(vm.getBlockTimestamp());
        vm.prank(GUILD, GUILD);
        vm.expectRevert(bytes4(keccak256("ExpiresNotInFuture()")));
        pbook.engage(T, ms, ws, keccak256("r"), nowT, address(0));
        ws[1] = keccak256("another word");
        vm.prank(GUILD, GUILD);
        vm.expectRevert(bytes4(keccak256("WordsDiffer()")));
        pbook.engage(T, ms, ws, keccak256("r"), nowT + 1, address(0));
        ws[1] = WORD;
        address next = address(0x6E77);
        vm.prank(GUILD);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(GUILD);
        vm.prank(GUILD, GUILD);
        vm.expectRevert(bytes4(keccak256("NotCurrent()")));
        pbook.engage(T, ms, ws, keccak256("r"), nowT + 1, address(0));
        vm.prank(next, next);
        pbook.engage(T, ms, ws, keccak256("r"), nowT + 1, address(0));
        assertEq(pbook.count(GUILD, T), 1, "recorded under the guild's root");
    }

    /// B07: an activation opens at most three seats.
    function test_m_threeSeatsThenVoid() public {
        _guildOffer(5, false);
        for (uint256 k = 0; k < 3; k++) {
            vm.roll(vm.getBlockNumber() + 1);
            inst.redraw(_ms(5), _ws(5));
            address j = inst.seatOf(id, uint64(k)).judge;
            vm.prank(j, j);
            inst.resign(id, uint64(k), HR, RESIGNATION);
        }
        assertEq(vw(address(inst)).status().phase, 3);
        assertEq(vw(address(inst)).status().terminal, 2);
    }
}

/// A settlement token with a second address for the same balances (a double-entry token): the alias's transfer
/// moves the main token's units of its caller.
contract MainToken is FuzzToken {
    address public alias_;

    function setAlias(address a) external {
        alias_ = a;
    }

    function aliasMove(address from, address to, uint256 v) external {
        require(msg.sender == alias_);
        require(bal[from] >= v);
        bal[from] -= v;
        bal[to] += v;
    }
}

contract AliasToken {
    MainToken internal main;

    constructor(MainToken m) {
        main = m;
    }

    function balanceOf(address who) external view returns (uint256) {
        return main.balanceOf(who);
    }

    function transfer(address to, uint256 v) external returns (bool) {
        main.aliasMove(msg.sender, to, v);
        return true;
    }
}

/// Takes a judge's record in its constructor, then tries the judge's direct call from there.
contract AcceptInConstructor {
    bool public acceded;
    bool public accepted;

    constructor(address book, address inst, bytes32 id, address holder) {
        (bool ok,) = book.call(abi.encodeWithSignature("accede(address)", holder));
        acceded = ok;
        (ok,) = inst.call(abi.encodeWithSignature("accept(bytes32,uint64)", id, uint64(0)));
        accepted = ok;
    }
}
