// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V5Kit} from "./VULN.a5.kit.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A5, class 0, paper by paper and word by word: what each figure and each reference a side
// signed, and each figure the contract wrote down, comes to on a state that has moved since.
// =====================================================================================================

contract V5Feed {
    int256 internal answer;
    uint8 public constant decimals = 8;

    function set(int256 a) external {
        answer = a;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, block.timestamp, block.timestamp, 1);
    }
}

contract VULNa5Stale is V5Kit {
    uint256 internal got0;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _got() internal view returns (uint256) {
        return tok.balanceOf(SERVING_PAYOUT) - got0;
    }

    /// Dues of 100 in arrears, a deposit of five, no premium. Two periods run unpaid, and in the second the serving side
    /// files its two types, which count the same dues (200): the first with `Oa` beside them, the second with `Ob`.
    function _twoOnTheSameDues(Rung[] memory a, Rung[] memory b) internal {
        Q memory q = defaultQuote(true);
        q.premiumBps = 0;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.depositPeriods = 9;
        t.offer.claimTypes = _pair(0, a, b);
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(SERVING, _file(0, 1), "file the first");
        _must(SERVING, _file(1, 1), "file the second");
        got0 = tok.balanceOf(SERVING_PAYOUT);
    }

    function _bothOrders(bytes memory x, bytes memory y) internal returns (uint256 xy, uint256 yx) {
        uint256 snap = vm.snapshotState();
        _must(SERVING, x, "first");
        _must(PAYING, y, "second");
        xy = _got();
        vm.revertToState(snap);
        _must(PAYING, y, "second, first");
        _must(PAYING, x, "first, second");
        yx = _got();
        vm.revertToState(snap);
    }

    // ---- settlements of two claims on one sum (A5-I1)

    /// One dispute, two claims on the same 200 of dues, agreed at 150 in all and written as the plain reader writes it: the
    /// first at 150, the second at nothing. Either side may land either paper, so the respondent chooses the order; the
    /// one at nothing, landed first, marks the periods settled, and the 150 it signed for then moves nothing.
    function test_c0_I_theOrderOfTwoSettlementsDecides() public {
        _twoOnTheSameDues(_ladder(10000, 0, 0, 0), _ladder(10000, 10000, 0, 0));
        (uint256 paying_, uint256 nothing_) = _bothOrders(_paper(0, 150 ether, MAX), _paper(1, 0, MAX));
        assertEq(paying_, 150 ether, "the paying one first");
        assertEq(nothing_, 0, "the one at nothing first");
    }

    /// The same with no second paper: a claim the claimant let go in reliance on the settlement it holds lapses by
    /// anyone's call, and takes the dues with it. Landed before that second the settlement is worth its figure.
    function test_c0_I_aSiblingThatLapsedTakesTheDuesWithIt() public {
        _twoOnTheSameDues(_ladder(10000, 0, 0, 0), _ladder(10000, 10000, 0, 0));
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (1, "")), "contest the second");
        bytes memory held = _paper(0, 150 ether, MAX);
        // the first is contested too, so that no silence executes it
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest the first");
        _must(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up the first alone");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        uint256 snap = vm.snapshotState();
        _must(SERVING, held, "landed in time");
        assertEq(_got(), 150 ether);
        vm.revertToState(snap);
        _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "the respondent sends the clock first");
        _must(SERVING, held, "landed after");
        assertEq(_got(), 0);
    }

    /// The same of the last period's dues paid ahead, the serving side answering.
    function test_c0_I_theSameOfTheDuesPaidAhead() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.inAdvance, t.offer.bond) = (true, 500 ether);
        t.offer.claimTypes = _pair(1, _ladder(0, 0, 10000, 0), _ladder(0, 0, 10000, 30 ether));
        _begin(t, quote);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _must(PAYING, _file(0, 1), "file");
        _must(PAYING, _file(1, 1), "file the second");
        uint256 had = tok.balanceOf(PAYING);
        uint256 snap = vm.snapshotState();
        _must(PAYING, _paper(0, 80 ether, MAX), "the paying one");
        _must(SERVING, _paper(1, 0, MAX), "the one at nothing");
        assertEq(tok.balanceOf(PAYING) - had, 80 ether);
        vm.revertToState(snap);
        _must(SERVING, _paper(1, 0, MAX), "the one at nothing");
        _must(SERVING, _paper(0, 80 ether, MAX), "the paying one");
        assertEq(tok.balanceOf(PAYING) - had, 0);
    }

    /// What a client writes instead (A5-I1). Two claims count the same dues `D` whole, the first with `Oa` beside them and
    /// the second with `Ob`. A sum of `x` for both: up to `Oa + Ob` it is split between what each counts alone; past it
    /// the rest is written into both papers. Whichever lands first, the two together move `x`, and neither side has to
    /// hand its words over last.
    function testFuzz_c0_safe_twoSettlementsWrittenForEitherOrder(uint256 x, uint256 Oa, uint256 Ob) public {
        (Oa, Ob) = (Oa % 90 ether, 1 + Ob % 90 ether);
        _twoOnTheSameDues(_ladder(10000, 0, 0, Oa), _ladder(10000, 0, 0, Ob));
        x = x % (200 ether + Oa + Ob + 1);
        uint256 a;
        uint256 b;
        if (x <= Oa + Ob) {
            a = x < Oa ? x : Oa;
            b = x - a;
        } else {
            a = x - Ob;
            b = x - Oa;
        }
        (uint256 xy, uint256 yx) = _bothOrders(_paper(0, a, MAX), _paper(1, b, MAX));
        assertEq(xy, x, "the first first");
        assertEq(yx, x, "the second first");
    }

    // ---- a paper names a claim by its number (A5-I2)

    /// `Settle` too names a claim by its number alone. Both sides agree, before anything is filed, that the serving side's
    /// claim will end at 40 in its favour; the paying side files first, and its own claim takes the number.
    function test_c0_I_aSettlementSignedBeforeTheClaimTakesWhateverHasItsNumber() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        bytes memory p = _paper(0, 20 ether, vm.getBlockTimestamp() + 1 days);
        uint256 had = tok.balanceOf(PAYING);
        _must(PAYING, _file(1, 2), "the paying side files first");
        _must(SERVING, _file(0, 1), "the claim the two meant has number 1");
        _must(PAYING, p, "settle");
        assertEq(tok.balanceOf(PAYING) - had, 20 ether, "out of the bond, to the paying side");
        assertEq(_bn().escrow().bond, 30 ether);
    }

    // ---- the other papers, landed on a later state

    /// `RespondPay` carries no figure and is read at the landing; the fee of a claim is read from the demand, whatever the
    /// claim is worth by then.
    function test_c0_safe_anAnswerIsWorthTheStateItLandsOn() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        _must(SERVING, _file(0, 1), "file for 200");
        bytes memory w = _one("RespondPay", 0, PAYING_PK);
        bytes memory c = _one("Contest", 0, PAYING_PK);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        uint256 snap = vm.snapshotState();
        uint256 had = tok.balanceOf(PAYING);
        _must(SERVING, abi.encodeCall(MiknahTerm.respondPay, (0, w)), "the claimant lands the answer");
        assertEq(had - tok.balanceOf(PAYING), 100 ether, "what is still unpaid");
        // the standby fee out of the reserve is that of the one period written off
        assertEq(inst.seatOf(id, 0).standbyCredited, 2 ether, "one period's at the payment, one out of the reserve");
        vm.revertToState(snap);
        _must(SERVING, abi.encodeCall(MiknahTerm.contest, (0, c)), "the claimant lands the contest");
        assertEq(_bn().claimOf(0).lfRespondent, 20 ether, "a tenth of the demand of 200");
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], 100 ether);
        assertEq(inst.outcomeOf(id, 1, 1, "").rulingFee, 20 ether);
    }

    /// `FileClaim` names a type and a rung: the demand is that of the second it lands. A side's word given out lets the
    /// other spend the type when it is worth nothing (section 2a: every signature is given for good).
    function test_c0_safe_aFilingIsWorthTheStateItLandsOn() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1);
        bytes[] memory w = new bytes[](1);
        w[0] = _word(SERVING_PK, fileHash(0, 1));
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        rg[0] = 1;
        uint256 snap = vm.snapshotState();
        _must(SERVING, abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, w)), "at once");
        assertEq(_bn().claimOf(0).demand, 200 ether);
        vm.revertToState(snap);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (1)), "pay 1");
        _must(PAYING, abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, w)), "landed by the other side");
        assertEq(_bn().claimOf(0).demand, 0);
        _not(SERVING, _file(0, 2), MiknahStore.TypeFiled.selector, "a type is filed once");
    }

    /// `Terminate()` carries no period and is counted from the one it lands in; a notice restated since is the notice
    /// that counts, and one restated after it is given moves no end already fixed.
    function test_c0_safe_aNoticeIsCountedFromItsLanding() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        bytes memory w = _word(SERVING_PK, keccak256(abi.encode(keccak256("Terminate()"))));
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD));
        Amendment memory a = _link(0, 3, 50 ether, 4);
        _must(STRANGER, _linkData(a), "a notice of four");
        (headH, seq) = (a.amendmentHash, a.seq);
        _must(PAYING, abi.encodeCall(MiknahTerm.terminate, (0, w)), "the other side lands it");
        assertEq(_bn().status().lastPeriod, 7);
        a = _link(0, 3, 50 ether, 1);
        _must(STRANGER, _linkData(a), "a notice of one, while it runs");
        assertEq(_bn().status().lastPeriod, 7, "the end stands");
        assertEq(_bn().status().tStop, _bn().status().t0 + 8 * uint256(PERIOD));
    }

    /// A consent to `Release()` given while nothing was claimed ends no claim filed since; the claimant's own call does.
    function test_c0_safe_anEarlierReleaseReachesNoLaterClaim() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        bytes memory w = _word(SERVING_PK, keccak256(abi.encode(keccak256("Release()"))));
        bytes memory v = _word(PAYING_PK, keccak256(abi.encode(keccak256("Release()"))));
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _must(SERVING, _file(0, 1), "file");
        _not(PAYING, abi.encodeCall(MiknahTerm.release, (w, "")), MiknahStore.NotOpen.selector, "the respondent's call");
        _must(SERVING, abi.encodeCall(MiknahTerm.release, ("", v)), "the claimant's");
        assertEq(_bn().status().phase, 3);
    }

    /// A link both sides signed in the first period and landed in the fourth: its place in the chain is fixed by `prev`
    /// and `seq`, and what each side brings is what it was at the signing, since nothing but a link moves the escrow
    /// while the term runs. The time alone is read at the landing: the period the dues count from, and whether the
    /// one-time sum's second has come.
    function test_c0_safe_aLinkLandedLateBringsWhatItWouldHaveBrought() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        Amendment memory a = _link(40 ether, 4, 80 ether, 2);
        Item[] memory it = new Item[](2);
        (it[0], it[1]) = (a.items[0], Item(7 ether, 0, 0, uint64(vm.getBlockTimestamp() + 40 days)));
        a.items = it;
        bytes memory data = _linkData(a);
        uint256 p = tok.balanceOf(PAYING);
        uint256 s = tok.balanceOf(SERVING);
        uint256 snap = vm.snapshotState();
        _must(STRANGER, data, "at once");
        p -= tok.balanceOf(PAYING);
        s -= tok.balanceOf(SERVING);
        assertEq(_bn().escrow().onceHeld, 7 ether, "held until its second");
        vm.revertToState(snap);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD) + 5 days);
        (uint256 p1, uint256 s1) = (tok.balanceOf(PAYING), tok.balanceOf(SERVING));
        got0 = tok.balanceOf(SERVING_PAYOUT);
        _must(STRANGER, data, "ninety-five days later");
        assertEq(p1 - tok.balanceOf(PAYING), p, "the same net");
        assertEq(s1 - tok.balanceOf(SERVING), s, "the same net");
        assertEq(_got(), 7 ether, "its second has come");
        (uint256 d3,,) = _bn().dueOf(3);
        (uint256 d4,,) = _bn().dueOf(4);
        assertEq(d3, 100 ether);
        assertEq(d4, 140 ether);
    }

    /// Two papers of one place in the chain: the first landed shuts the other out for good.
    function test_c0_safe_twoLinksOfOnePlace() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        bytes memory x = _linkData(_link(10 ether, 3, 50 ether, 1));
        bytes memory y = _linkData(_link(20 ether, 3, 50 ether, 1));
        _must(STRANGER, x, "one");
        (bool ok,) = _send(STRANGER, y);
        assertFalse(ok, "the other");
        (ok,) = _send(STRANGER, x);
        assertFalse(ok, "the same again");
    }

    // ---- figures the contract wrote down

    /// The four priced amounts are `init`'s for the contract's life: a feed that moves a thousandfold either way changes
    /// neither the fee row of a link nor the fee of a claim.
    function test_c0_safe_thePricesStayAsInitFrozeThem() public {
        V5Feed f = new V5Feed();
        f.set(2e8); // the unit is worth two of the token
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedUnit, q.maxStale, q.feeFixed) = (address(new V5Feed()), address(f), 1 days, 3 ether);
        (q.feeBps, q.feeMin, q.feeMax) = (1000, 0, 0);
        bytes memory quote = encodeQuote(q);
        // the unit has eight decimals and the token eighteen: 3e18 of the unit are 6e28 of the token, out of reach
        vm.mockCall(q.feeUnit, abi.encodeWithSignature("decimals()"), abi.encode(uint8(18)));
        _begin(namedTerms(JUDGE_A, quote), quote);
        assertEq(_bn().escrow().lf, 36 ether, "2 x 3 and a tenth of the deposit");
        for (uint256 k = 0; k < 2; k++) {
            f.set(k == 0 ? int256(2e11) : int256(2e5));
            uint256 snap = vm.snapshotState();
            _must(STRANGER, _linkData(_link(0, 4, 50 ether, 1)), "a link");
            assertEq(_bn().escrow().lf, 46 ether);
            vm.revertToState(snap);
            vm.warp(vm.getBlockTimestamp() + 1);
            _must(SERVING, _file(0, 1), "file for 100");
            _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
            assertEq(_bn().claimOf(0).lfRespondent, 16 ether);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// Settled is not paid: dues a settlement ended at less than their sum are paid ahead by nobody, so the paying side
    /// has nothing of them to claim back; ended at their whole sum they were paid, and the part that did not run is.
    function test_c0_safe_whatASettlementWroteOffWasNeverPaidAhead() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.inAdvance, t.offer.bond) = (true, 500 ether);
        t.offer.claimTypes = _pair(0, _ladder(10000, 0, 0, 0), _ladder(0, 0, 10000, 10 ether));
        t.offer.claimTypes[1].claimant = 1;
        _begin(t, quote);
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        _must(SERVING, _file(0, 1), "file for period 1");
        for (uint256 k = 0; k < 2; k++) {
            uint256 snap = vm.snapshotState();
            _must(SERVING, _paper(0, k == 0 ? 100 ether : 100 ether - 1, MAX), "settle");
            assertEq(_bn().status().settled, 2, "settled either way");
            assertEq(_bn().status().paidThrough, k == 0 ? 2 : 1, "paid in the one alone");
            _must(PAYING, _file(1, 1), "the paying side's claim");
            assertEq(_bn().claimOf(1).demand, k == 0 ? 110 ether : 10 ether);
            vm.revertToState(snap);
        }
    }

    /// Every part of the escrow stands at the figure the chain's head gives it until the term stops, whatever is paid and
    /// credited meanwhile, so that a link's net is always measured from the figures it was signed on.
    function testFuzz_c0_safe_theEscrowStandsAtTheHeadUntilTheStop(uint256 seed) public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = seed % 2 == 0;
        t.offer.servingRowBy = uint8(seed / 2 % 2);
        _begin(t, quote);
        uint32 dp = 3;
        for (uint256 i = 0; i < 14; i++) {
            seed = uint256(keccak256(abi.encode(seed)));
            uint256 k = seed % 5;
            if (k == 0) _send(PAYING, abi.encodeCall(MiknahTerm.pay, (_bn().status().settled)));
            if (k == 1) vm.warp(vm.getBlockTimestamp() + (seed >> 8) % 50 days);
            if (k == 2 && i > 7) _send(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")));
            if (k > 2) {
                Amendment memory a = _link(int256((seed >> 8) % 90 ether) - 30 ether, 1 + uint32((seed >> 100) % 6), 1 + (seed >> 130) % 400 ether, 1);
                (bool ok,) = _send(STRANGER, _linkData(a));
                if (ok) (headH, seq, dp) = (a.amendmentHash, a.seq, a.depositPeriods);
            }
            if (_bn().status().lastSet && vm.getBlockTimestamp() >= _bn().status().tStop) return;
            _atTheHead(dp, q);
        }
    }

    function _atTheHead(uint32 dp, Q memory q) internal view {
        MiknahStore.Escrow memory e = _bn().escrow();
        (,,, uint256 counted,) = _bn().head();
        assertEq(e.deposit, e.depositTarget, "deposit");
        assertEq(e.bond, e.bondTarget, "bond");
        assertEq(e.reserve, dp * counted / 100, "reserve");
        assertEq(e.lf, lfOf(q, e.deposit > e.bond ? e.deposit : e.bond), "one row's fee");
        assertEq(e.rowPaying, e.lf);
        assertEq(e.rowServing, e.lf);
        assertEq(e.locked, 0);
    }

    /// The end of a side's money read for the credit is the end the push goes to, though the record moves inside the
    /// first push of a release: what is credited at an address is paid there.
    function test_c0_safe_anEndReadOnceIsPaidOnce() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = SERVING;
        _begin(t, quote);
        address next = vm.addr(0xA5A5);
        vm.prank(SERVING);
        sbook.declare(next);
        uint256 s = tok.balanceOf(SERVING);
        // inside the transfer to the paying side's fund the new key accedes
        V5Accede h = new V5Accede(address(sbook), SERVING);
        vm.etch(address(tok), address(new V5Hooked()).code);
        V5Hooked(address(tok)).arm(PAYING, address(h), next);
        bytes memory w = _word(PAYING_PK, keccak256(abi.encode(keccak256("Release()"))));
        _must(SERVING, abi.encodeCall(MiknahTerm.release, ("", w)), "release");
        assertEq(sbook.current(SERVING), next, "the record moved inside the call");
        // the bond and the serving row the paying side funded, both read before the first push
        assertEq(tok.balanceOf(SERVING) - s, 80 ether, "paid where they were credited");
        assertEq(inst.owed(SERVING, address(tok)) + inst.owed(next, address(tok)), 0);
        assertEq(tok.balanceOf(address(inst)), 0);
    }
}

/// The mock token's storage under a transfer that calls out once.
contract V5Hooked {
    string public name;
    string public symbol;
    uint8 public decimals;
    uint256 public totalSupply;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => uint256) public received;
    address internal at;
    address internal hook;
    address internal arg;

    function arm(address a, address h, address x) external {
        (at, hook, arg) = (a, h, x);
    }

    function transfer(address to, uint256 v) external returns (bool) {
        if (to == at) {
            at = address(0);
            V5Accede(hook).go(arg);
        }
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        return true;
    }
}

interface V5Vm {
    function prank(address) external;
}

contract V5Accede {
    address internal immutable book;
    address internal immutable from;

    constructor(address b, address f) {
        (book, from) = (b, f);
    }

    function go(address next) external {
        V5Vm(address(uint160(uint256(keccak256("hevm cheat code"))))).prank(next);
        (bool ok,) = book.call(abi.encodeWithSignature("accede(address)", from));
        require(ok, "accede");
    }
}
