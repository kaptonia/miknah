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

/// An ERC-20 with a blacklist: a transfer to a listed address fails.
contract ListedTokenK1 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public listed;
    uint8 public decimals = 18;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function list(address a) external {
        listed[a] = true;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        _move(msg.sender, to, v);
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        require(allowance[f][msg.sender] >= v, "allowance");
        if (allowance[f][msg.sender] != type(uint256).max) allowance[f][msg.sender] -= v;
        _move(f, to, v);
        return true;
    }

    function _move(address f, address to, uint256 v) internal {
        require(!listed[to] && !listed[f], "listed");
        require(balanceOf[f] >= v, "balance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
    }
}

/// ADV seat, key-move revision, round K1: the adversary with a new tool, the move of a key.
contract MiknahAdvK1 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;

    uint256 internal constant P1_PK = 0xBEEF01;
    uint256 internal constant S1_PK = 0xBEEF02;
    address internal constant ACCOMPLICE = address(0xACC0);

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

    /// `from` hands its record on to `to` on the succession book.
    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        assertEq(sbook.current(from), to);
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
    // (a) the holder of a former key: a digest it recorded while the key was in office spends the successor's money
    // ==================================================================

    /// The paying side's key P0 leaks. Before the paying side notices, the holder of P0 records on the logic the
    /// paying side's consent to `RespondPay(0)` (an action message that names a claim by its number alone, so it
    /// holds for whatever claim takes number 0). The paying side moves to P1 and, to go on paying its dues, has P1
    /// grant the logic an allowance. The serving side, in league with the holder of P0, files its type at the top
    /// rung (a fixed 1,000, far beyond the escrow) and delivers `respondPay` with the empty slot: the recorded
    /// digest carries the paying side's consent, and the instance pulls the 1,000 from P1, the fund the paying
    /// side moved to precisely to be out of the leaked key's reach. No judge sees the claim.
    function test_K1_hit_aDigestTheLeakedKeyRecordedPullsFromTheSuccessorsWallet() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        ClaimType[] memory cts = defaultClaimTypes();
        Rung[] memory a = new Rung[](2);
        (a[0], a[1]) = (_empty(), rung(0, 0, 0, 0, 0, 1000 ether, 1));
        cts[0] = ClaimType(0, 30 days, keccak256("class: penalty"), 0, a);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        // the leak: whoever holds P0 records the paying side's consent to RespondPay(0)
        bytes32 d = actionDigest(address(inst), claimHash("RespondPay", 0));
        vm.prank(PAYING);
        logic.consent(PAYING, d);
        // the paying side moves to P1, carries its money there, and grants the logic an allowance from P1
        address p1 = vm.addr(P1_PK);
        _move(PAYING, p1);
        uint256 rest = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        tok.transfer(p1, rest);
        vm.prank(p1);
        tok.approve(address(logic), type(uint256).max);
        // the paying side's own dues go on from P1, as the revision means
        vm.prank(p1);
        _t().pay(0);
        uint256 p1Before = tok.balanceOf(p1);
        uint256 sBefore = tok.balanceOf(SERVING_PAYOUT);
        // the serving side files at the top rung and answers its own claim with the recorded digest
        vm.warp(vm.getBlockTimestamp() + 10 days);
        _file(SERVING, 0, 1);
        assertEq(_b().claimOf(0).demand, 1000 ether);
        vm.prank(SERVING);
        _t().respondPay(0, "");
        assertEq(_b().claimOf(0).outcome, 1, "paid");
        assertEq(p1Before - tok.balanceOf(p1), 1000 ether, "taken from the successor's wallet");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - sBefore, 1000 ether);
        assertEq(_b().escrow().deposit, 300 ether, "the escrow is untouched: the whole sum came from P1");
        assertEq(tok.balanceOf(PAYING), 0, "the leaked key's own address holds nothing; nothing came from it");
        _solvent();
    }

    /// Control: with no recorded digest, the same delivery is refused.
    function test_K1_control_withoutTheRecordedDigestRespondPayIsRefused() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        _move(PAYING, vm.addr(P1_PK));
        vm.warp(vm.getBlockTimestamp() + 40 days);
        _file(SERVING, 0, 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        _t().respondPay(0, "");
    }

    /// The serving side's key S0 leaks. The holder of S0 writes an open-to-one offer of its own design (the
    /// serving side's fund written as S0, a bond of 900, a type for the accomplice against the whole bond with a
    /// default rung of the whole) and records its digest under S0 on the logic. The serving side moves to S1 and
    /// grants the logic an allowance from S1 for its other contracts. The accomplice opens the offer by its own
    /// call: the recorded digest is the serving side's consent, and the bond is pulled from S1. The accomplice
    /// then files against the bond; silence or a contest under no judge hands it the 900.
    function test_K1_hit_anOfferTheLeakedKeyRecordedOpensOnTheSuccessorsWallet() public {
        fundBoth();
        address s1 = vm.addr(S1_PK);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.bond = 900 ether;
        t.offer.payingKey = ACCOMPLICE;
        t.offer.payingFund = ACCOMPLICE;
        t.offer.expiry = vm.getBlockTimestamp() + 365 days;
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory b = new Rung[](2);
        (b[0], b[1]) = (_empty(), rung(0, 0, 0, 10000, 0, 0, 1));
        cts[0] = ClaimType(1, 30 days, keccak256("class: anything"), 1, b);
        t.offer.claimTypes = cts;
        t.payingKey = ACCOMPLICE;
        t.payingFund = ACCOMPLICE;
        // the leak: whoever holds S0 records the offer's digest under S0
        (, bytes32 oh) = contractIdOf(t);
        bytes32 od = verifier.digest(address(logic), oh);
        vm.prank(SERVING);
        logic.consent(SERVING, od);
        // the serving side moves to S1, carries its money there, and grants the logic an allowance
        _move(SERVING, s1);
        uint256 rest = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        tok.transfer(s1, rest);
        vm.prank(s1);
        tok.approve(address(logic), type(uint256).max);
        uint256 s1Before = tok.balanceOf(s1);
        // the accomplice opens the contract by its own call
        tok.mint(ACCOMPLICE, 1000 ether);
        vm.prank(ACCOMPLICE);
        tok.approve(address(logic), type(uint256).max);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        vm.prank(ACCOMPLICE);
        inst.init(t, quote, "", "", new address[](0), new bytes32[](0));
        assertEq(s1Before - tok.balanceOf(s1), 900 ether, "the bond, pulled from the successor's wallet");
        // the accomplice files against the whole bond; the serving side, never having agreed, is silent
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(ACCOMPLICE, 0, 1);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        uint256 accBefore = tok.balanceOf(ACCOMPLICE);
        _t().advanceClaim(0);
        assertEq(tok.balanceOf(ACCOMPLICE) - accBefore, 900 ether, "the bond, to the accomplice");
        _solvent();
    }

    /// The same with no accomplice at all. The holder of the leaked S0 writes an offer whose paying side is
    /// itself and whose named judge is another key of its own, with its own quote, and records the offer's digest
    /// under S0. After the serving side has moved to S1, the holder opens the contract by its own call (the bond
    /// is pulled from S1), files against the whole bond, and its own judge rules: the 900 leave S1 for good,
    /// although the serving side contested.
    function test_K1_hit_theLeakedKeyAloneOpensAndRulesAContractOnTheSuccessorsWallet() public {
        fundBoth();
        address thief = address(0x7E1F);
        uint256 thiefJudgePk = 0x7E1F02;
        address thiefJudge = vm.addr(thiefJudgePk);
        address s1 = vm.addr(S1_PK);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(thiefJudge, quote);
        t.offer.bond = 900 ether;
        t.offer.payingKey = thief;
        t.offer.payingFund = thief;
        t.offer.expiry = vm.getBlockTimestamp() + 365 days;
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory b = new Rung[](2);
        (b[0], b[1]) = (_empty(), rung(0, 0, 0, 10000, 0, 0, 0));
        cts[0] = ClaimType(1, 30 days, keccak256("class: anything"), 0, b);
        t.offer.claimTypes = cts;
        t.payingKey = thief;
        t.payingFund = thief;
        (, bytes32 oh) = contractIdOf(t);
        bytes32 od = verifier.digest(address(logic), oh);
        vm.prank(SERVING); // the holder of the leaked S0
        logic.consent(SERVING, od);
        _move(SERVING, s1);
        uint256 rest = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        tok.transfer(s1, rest);
        vm.prank(s1);
        tok.approve(address(logic), type(uint256).max);
        uint256 s1Before = tok.balanceOf(s1);
        tok.mint(thief, 1000 ether);
        vm.prank(thief);
        tok.approve(address(logic), type(uint256).max);
        uint256 thiefStart = tok.balanceOf(thief);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        vm.prank(thief);
        inst.init(t, quote, "", "", new address[](0), new bytes32[](0));
        assertEq(s1Before - tok.balanceOf(s1), 900 ether, "the bond, from the successor's wallet");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _file(thief, 0, 1);
        vm.prank(s1); // the serving side contests
        _t().contest(0, "");
        vm.prank(thief);
        _t().followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        vm.prank(thiefJudge, thiefJudge);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(_b().claimOf(0).executed, 900 ether);
        assertEq(tok.balanceOf(thief), thiefStart - 483 ether + 900 ether, "the bond, to the thief (its escrow still to come back)");
        _solvent();
    }

    // ==================================================================
    // (b) the other side's move as a weapon
    // ==================================================================

    /// The serving side moves to an address its token refuses to pay. Its own credits stay owed at that
    /// address; the paying side's acts and the release go through.
    function test_K1_held_aMoveToAnAddressThatCannotBePaidStopsNoOneButTheMover() public {
        ListedTokenK1 lt = new ListedTokenK1();
        Q memory q = defaultQuote(true);
        q.token = address(lt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(lt);
        lt.mint(SERVING, 1000 ether);
        lt.mint(PAYING, 1000 ether);
        vm.prank(SERVING);
        lt.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        lt.approve(address(logic), type(uint256).max);
        t.offer.servingPayout = SERVING; // the payout written as the serving side's own key
        (inst, id) = open(t, quote);
        address s1 = vm.addr(S1_PK);
        _move(SERVING, s1);
        lt.list(s1);
        vm.prank(PAYING);
        _t().pay(0);
        assertEq(inst.owed(s1, address(lt)), 100 ether, "the dues stay owed at the mover's new address");
        bytes memory rs = sign(S1_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
        vm.prank(PAYING);
        _t().release(rs, "");
        assertEq(_b().status().phase, 3, "released");
        assertEq(lt.balanceOf(PAYING), 870 ether, "the paying side has its deposit, reserve, own row and the held standby back");
        assertGt(inst.owed(s1, address(lt)), 100 ether, "the mover's bond and row wait at its own address");
    }

    /// A party may join a judge's record (the judge acceding to the party's key): the judge then acts as the
    /// party's current key and still rules its seat. Only the two acting together get there.
    function test_K1_note_aPartyAndItsJudgeMergeRecords() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        _move(SERVING, JUDGE_A);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        _file(JUDGE_A, 0, 1); // the judge files as the serving side
        vm.prank(PAYING);
        _t().contest(0, "");
        vm.prank(JUDGE_A);
        _t().followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        judgeCall();
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(_b().claimOf(0).outcome, 3, "ruled by the party's own current key");
    }

    // ==================================================================
    // (c) the gate
    // ==================================================================

    /// The paying side moved before `init`: a receipt its new key signs for terms that record the former key
    /// is refused; the new key's own call opens, the slot empty.
    function test_K1_held_theGateTakesNoSuccessorSignatureForAFormerKey() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        (bytes32 cid,) = contractIdOf(t);
        address p1 = vm.addr(P1_PK);
        _move(PAYING, p1);
        bytes memory byP1 = sign(P1_PK, verifier.digest(address(inst), cid));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, ss, byP1, new address[](0), new bytes32[](0));
        bytes memory byP0 = sign(PAYING_PK, verifier.digest(address(inst), cid));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, ss, byP0, new address[](0), new bytes32[](0));
        tok.mint(p1, 1000 ether);
        vm.prank(p1);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(p1);
        inst.init(t, quote, ss, "", new address[](0), new bytes32[](0));
        assertEq(_b().status().phase, 2);
    }

    // ==================================================================
    // (d) a third party's timing
    // ==================================================================

    /// Between the former key's `declare` and the new key's `accede`, the former key is still current: a due
    /// release that anyone sends in that window credits the serving side's bond to the former key's address,
    /// where it stays (a key whose address the token has since blocked keeps it there for good).
    function test_K1_note_aCreditLandsOnTheFormerAddressBetweenDeclareAndAccede() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        vm.prank(SERVING);
        _t().terminate(0, "");
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 30 days + 1);
        address s1 = vm.addr(S1_PK);
        vm.prank(SERVING);
        sbook.declare(s1); // the move begins
        uint256 s0Before = tok.balanceOf(SERVING);
        vm.prank(address(0xBEEF));
        _t().release("", ""); // due: anyone, in the window
        vm.prank(s1);
        sbook.accede(SERVING); // the move lands after
        assertEq(tok.balanceOf(SERVING) - s0Before, 50 ether, "the bond went to the former key's address");
        assertEq(tok.balanceOf(s1), 0);
    }
}
