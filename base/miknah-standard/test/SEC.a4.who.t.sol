// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Candidate, Amendment} from "../src/interfaces.sol";
import {SECa4Kit} from "./SEC.a4.kit.sol";

/// SEC, round A4: the reasons by which earlier rounds let a way go by ("both sides must consent", "its own
/// choice", "anyone may do it"), each put to whoever stands outside it: the judge who stands by, the guild, a
/// fund that serves another contract, a judge who follows another.
contract SECa4Who is SECa4Kit {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);

    function setUp() public {
        _kit();
    }

    // ------------------------------------------------------------------
    // "both sides must consent": the judge does not
    // ------------------------------------------------------------------

    /// The quote's `amountCap` bounds the base dues and nothing else (amendment/1 s5.2 step 11 reads `dues_k`):
    /// a judge who takes no contract above 150 a period has one of 1,100 before it, by a link both sides sign,
    /// the base dues at 100 all the while. An item on the period itself is refused at the cap. What the judge has
    /// left is its standby fee over the whole and the resignation it can send at any second.
    function test_a4_note_theCapReadsTheBaseDuesAlone() public {
        cfg.cap = 150 ether;
        _open();
        _at(0, 1 days);
        Amendment memory a = _linkOf(60 ether, 0, 0, 0, 0);
        (bytes memory x, bytes memory y) = _slots(a);
        vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, 8));
        term(inst).register(a, x, y);
        _own(1000 ether, cfg.period);
        (,, uint256 dues, uint256 counted,) = MiknahBench(address(inst)).head();
        assertEq(dues, 100 ether);
        assertEq(counted, 1100 ether);
        _at(1, 0);
        (uint256 d, uint256 standby,) = MiknahBench(address(inst)).dueOf(1);
        assertEq(d, 1100 ether, "a period past seven times the cap");
        assertEq(standby, 11 ether, "the fee follows what the period costs");
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3, "at any second, and no lapse");
    }

    /// Dues that go by one-time sums carry no standby fee: base dues of nothing and a sum of 100 with a link
    /// each period, paid through the instance, and a judge who stood by for four periods has nothing.
    function test_a4_note_oneTimeSumsCarryNoStandbyFee() public {
        _open();
        _at(0, 1);
        _register(_linkOf(-100 ether, 0, 0, 100 ether, 0));
        for (uint64 n = 1; n < 5; n++) {
            _at(n, 1);
            _register(_linkOf(0, 0, 0, 100 ether, 0));
        }
        for (uint64 n = 0; n < 5; n++) _pay(n);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 600 ether, "five sums and the first period");
        assertEq(_claimable(), 1 ether, "the first period's fee alone");
    }

    /// The reserve is restated by every link (s7): written to nothing after the judge took the seat, it pays no
    /// standby fee over the periods a claim writes off (s8, "as far as the reserve reaches").
    function test_a4_note_aLinkEmptiesTheReserve() public {
        _open();
        assertEq(_es().reserve, 3 ether);
        uint256 snap = vm.snapshotState();
        this.sixUnpaidXt();
        assertEq(_claimable(), 3 ether, "the reserve, over six unpaid periods");
        vm.revertToStateAndDelete(snap);
        (cfg.depositPeriods, cfg.depositExtra) = (0, 5300 ether);
        _link(1 ether);
        assertEq(_es().reserve, 0);
        assertEq(_es().deposit, 5300 ether, "the deposit as it was");
        this.sixUnpaidXt();
        assertEq(_claimable(), 0, "six periods stood by for nothing");
    }

    function sixUnpaidXt() external {
        _at(5, 1);
        _file(0, 1);
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
    }

    // ------------------------------------------------------------------
    // the judge who follows
    // ------------------------------------------------------------------

    address[] internal members;
    bytes32[] internal words;

    function _openGuild(uint256 n) internal {
        fundBoth();
        for (uint256 i = 0; i < n; i++) {
            members.push(address(uint160(0x1000 + i)));
            words.push(WORD);
        }
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, keccak256("roster"), uint64(_now() + 3650 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        t.offer.candidates[0] = Candidate(address(0), GUILD, WORD, keccak256(quote));
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        _draw();
        _began();
    }

    function _draw() internal {
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
    }

    /// Two sides who lengthened the chain before the second judge was drawn put nothing past it either: a thousand
    /// links, a claim over all of them, the first judge silent; the judge who follows has its ruling window
    /// whole, from its own seating, and rules inside one transaction.
    function test_a4_theJudgeWhoFollowsALongChain() public {
        (cfg.period, cfg.dueOffset, cfg.fee, cfg.depositPeriods, cfg.depositExtra) = (12, 0, 1000, 1, 300 ether);
        _openGuild(4);
        for (uint256 i = 0; i < 1000; i++) {
            vm.warp(_now() + 12);
            Amendment memory a = _linkOf(i % 2 == 0 ? int256(1) : -int256(1), 0, 0, 0, 0);
            (bytes memory x, bytes memory y) = _slots(a);
            term(inst).register(a, x, y);
            (headH, seq) = (a.amendmentHash, a.seq);
        }
        vm.warp(_now() + 12);
        _file(0, 1);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(_now() + 14 days + 1);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 4, "the first judge was silent");
        vm.warp(_now() + 100 days);
        vm.roll(vm.getBlockNumber() + 300);
        inst.redraw(members, words); // the seed is lost: armed again
        _draw();
        assertEq(inst.seatOf(id, 3).state, 1, "due from the judge who follows");
        assertEq(inst.seatOf(id, 3).windowEnd, _now() + 14 days, "its own window, whole");
        address j = inst.seatOf(id, 3).judge;
        // periods 0 to 1,001 at 1,000 and 1,001 by turns: 501 at the first and 501 at the second
        assertEq(inst.outcomeOf(id, 3, 1, "").shares[0], 1_002_000 + 500);
        vm.prank(j, j);
        (bool ok,) = address(inst).call{gas: 1_000_000}(abi.encodeCall(Miknah.rule, (id, 3, EH, 1, ENTRY, "")));
        assertTrue(ok, "one ruling, a million gas");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 1_002_500);
        _solvent();
    }

    // ------------------------------------------------------------------
    // "the guild's own": the two sides are outside it
    // ------------------------------------------------------------------

    /// A guild that records one panel after another that runs out makes `init` walk back over them: some 12,000 gas
    /// a record. It gets no more by it than by the one record that declines the contract (s4); the frozen panel
    /// of a contract already open is read no more.
    function test_a4_theGuildsRecordsAreWalkedAtInitAlone() public {
        _openGuild(4);
        bytes32 key = logic.PROXY_CODEHASH();
        uint256 g0 = _initCost(0);
        for (uint256 i = 0; i < 200; i++) {
            vm.prank(GUILD, GUILD);
            pbook.engage(key, members, words, bytes32(i), uint64(_now() + 1), address(0));
        }
        vm.warp(_now() + 2);
        uint256 per = (_initCost(1) - g0) / 200;
        assertLt(per, 15_000, "a record walked over");
        // the contract open before them draws on as before
        address j = inst.seatOf(id, 0).judge;
        vm.prank(j, j);
        inst.resign(id, 0, RH, RESIGNATION);
        _draw();
        assertTrue(inst.seatOf(id, 1).judge != j);
    }

    function _initCost(uint256 k) internal returns (uint256 used) {
        uint256 snap = vm.snapshotState();
        used = this.initXt(k);
        vm.revertToStateAndDelete(snap);
    }

    function initXt(uint256) external returns (uint256) {
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        t.offer.nonce = 777;
        t.offer.candidates[0] = Candidate(address(0), GUILD, WORD, keccak256(quote));
        Miknah other = deployProxy(t);
        (bytes memory x, bytes memory y) = (servingSig(t), payingSig(t));
        vm.cool(address(pbook));
        uint256 g = gasleft();
        other.init(t, quote, x, y, members, words);
        return g - gasleft();
    }

    // ------------------------------------------------------------------
    // "its own fund": the other contracts of the same key
    // ------------------------------------------------------------------

    /// One fund, two contracts, two counterparties: what the second contract's sides and strangers do pulls
    /// nothing under the first one's name; the pool runs dry only by the fund's own key's consents, and the first
    /// contract then says so (`TransferFailed`) and stands.
    function test_a4_oneFundTwoContracts() public {
        _open();
        Miknah first = inst;
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        t.offer.servingPayout = address(0x77);
        (inst, id) = open(t, quote);
        _began();
        uint256 p0 = tok.balanceOf(PAYING);
        // every act the paying side did not consent to
        vm.startPrank(SERVING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        term(inst).pay(0);
        Amendment memory a = _linkOf(1000 ether, 0, 0, 0, 0);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).register(a, "", "");
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1);
        vm.stopPrank();
        assertEq(tok.balanceOf(PAYING), p0);
        // the pool, drawn on by its own key's word in the second contract
        vm.prank(PAYING);
        tok.approve(address(logic), 4000 ether);
        _link(1000 ether);
        assertLt(tok.allowance(PAYING, address(logic)), 1000 ether);
        vm.prank(PAYING);
        term(first).pay(0);
        vm.prank(PAYING);
        tok.approve(address(logic), 0);
        vm.warp(t0 + 40 days);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        vm.prank(PAYING);
        term(first).pay(1);
        assertEq(MiknahBench(address(first)).status().settled, 1, "it stands as it stood");
    }
}
