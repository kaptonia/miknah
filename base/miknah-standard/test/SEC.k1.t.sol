// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// SEC seat, key-move revision, round K1: the gate's slots in every combination of key in office and key
/// moved, the funds' bindings across a move, ends written as another key, and one side's failing pulls.
/// Every test passes on the audited bytes.
contract SecK1 is MiknahBase {
    uint256 internal constant S2_PK = 0xA11CE2;
    uint256 internal constant P2_PK = 0xB0B2;
    address internal S2;
    address internal P2;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);
    address internal constant FUNDX = address(0x00f0F0f0f0F0F0f0F0F0F0F0F0f0F0f0f0F0f0F0);

    Miknah internal inst;
    bytes32 internal id;
    bytes internal quote;

    function setUp() public {
        setUpBase();
        S2 = vm.addr(S2_PK);
        P2 = vm.addr(P2_PK);
        fundBoth();
        quote = encodeQuote(defaultQuote(true));
    }

    function bench(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function _move(address from, address to, bool funded) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        if (funded) {
            tok.mint(to, 1_000_000 ether);
            vm.prank(to);
            tok.approve(address(logic), type(uint256).max);
        }
    }

    function _sigOffer(uint256 pk, ContractTerms memory t) internal view returns (bytes memory) {
        (, bytes32 oh) = contractIdOf(t);
        return sign(pk, verifier.digest(address(logic), oh));
    }

    function _sigContract(uint256 pk, ContractTerms memory t) internal view returns (bytes memory) {
        (bytes32 cid,) = contractIdOf(t);
        return sign(pk, verifier.digest(instanceOf(t), cid));
    }

    function _init(Miknah m, ContractTerms memory t, bytes memory ss, bytes memory ps) internal {
        m.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    // ------------------------------------------------------------------ the gate: opens2

    /// The serving slot: a signature only from the recorded key, and only while it is in office; an empty slot
    /// by the current key's call or by a digest recorded under the recorded key (by it while in office, or by
    /// the key in office now); a third party's call with nothing recorded is no consent.
    function test_k1_opens2_servingSlot_everyCombination() public {
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah m = deployProxy(t);
        bytes memory ps = payingSig(t);
        (, bytes32 oh) = contractIdOf(t);
        bytes32 od = verifier.digest(address(logic), oh);
        uint256 snap = vm.snapshotState();

        // in office, signed by the recorded key: opens
        _init(m, t, _sigOffer(SERVING_PK, t), ps);
        assertEq(bench(m).status().phase, 2);
        vm.revertToState(snap);

        // in office, empty, a third party's call, nothing recorded: refused
        vm.prank(STRANGER);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _init(m, t, "", ps);

        // the recorded key records the digest while in office, then moves: still a consent, pulled at the new key
        vm.prank(SERVING);
        logic.consent(SERVING, od);
        _move(SERVING, S2, true);
        vm.prank(STRANGER);
        _init(m, t, "", ps);
        assertEq(tok.balanceOf(S2), 1_000_000 ether - 50 ether, "the bond from the key in office");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether, "nothing from the key that handed on");
        vm.revertToState(snap);

        _move(SERVING, S2, true);
        uint256 snap2 = vm.snapshotState();
        // moved: the recorded key's signature is refused, and so is the new key's
        bytes memory oldSig = _sigOffer(SERVING_PK, t);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _init(m, t, oldSig, ps);
        bytes memory newSig = _sigOffer(S2_PK, t);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _init(m, t, newSig, ps);
        // moved: the former key's call and its new record are no consent
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(SERVING, od);
        vm.prank(SERVING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _init(m, t, "", ps);
        // moved: the new key's call opens
        vm.prank(S2);
        _init(m, t, "", ps);
        assertEq(bench(m).status().phase, 2);
        vm.revertToState(snap2);
        // moved: the new key records the digest under the recorded key; a third party opens
        vm.prank(S2);
        logic.consent(SERVING, od);
        vm.prank(STRANGER);
        _init(m, t, "", ps);
        assertEq(bench(m).status().phase, 2);
    }

    /// The paying slot, the same rule, under the instance's domain.
    function test_k1_opens2_payingSlot_everyCombination() public {
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah m = deployProxy(t);
        bytes memory ss = servingSig(t);
        uint256 snap = vm.snapshotState();
        _move(PAYING, P2, true);
        bytes memory oldSig = _sigContract(PAYING_PK, t);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        _init(m, t, ss, oldSig);
        bytes memory newSig = _sigContract(P2_PK, t);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        _init(m, t, ss, newSig);
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        _init(m, t, ss, "");
        uint256 p2 = tok.balanceOf(P2);
        vm.prank(P2);
        _init(m, t, ss, "");
        assertEq(p2 - tok.balanceOf(P2), 300 ether + 3 ether + 60 ether, "the paying side's escrow from the key in office");
        vm.revertToState(snap);
    }

    /// An open offer: the paying side's key comes from the contract terms; a side whose key has moved names
    /// either key there, and either way opens by its key in office.
    function test_k1_openOffer_payingSideNamesItsFormerKey_opensByCall() public {
        ContractTerms memory t = namedTerms(JUDGE_A, quote); // the offer names no paying side
        _move(PAYING, P2, true);
        Miknah m = deployProxy(t);
        bytes memory ss = servingSig(t);
        uint256 p2 = tok.balanceOf(P2);
        vm.prank(P2);
        _init(m, t, ss, "");
        assertEq(p2 - tok.balanceOf(P2), 363 ether);
        assertEq(m.seatOf(contractIdOf2(t), 0).parties[1], PAYING, "the record keeps the key the terms wrote");
    }

    function contractIdOf2(ContractTerms memory t) internal view returns (bytes32 cid) {
        (cid,) = contractIdOf(t);
    }

    // ------------------------------------------------------------------ the funds' bindings across a move

    /// An outside fund bound to the recorded key: after the move it is still drawn on by the contracts in flight
    /// and by a new contract that records the former key, opened by the key in office; a new contract that
    /// records the new key needs a binding of its own; the key that handed on opens nothing.
    function test_k1_binding_staysWithTheRecordedKey() public {
        tok.mint(FUNDX, 1_000_000 ether);
        vm.prank(FUNDX);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(FUNDX);
        logic.acceptFunding(SERVING);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingFund = FUNDX;
        (inst, id) = open(t, quote);
        assertEq(tok.balanceOf(FUNDX), 1_000_000 ether - 50 ether);
        _move(SERVING, S2, true);
        // a new offer recording the new key with the same fund: unbound
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        (t2.offer.servingKey, t2.offer.servingFund) = (S2, FUNDX);
        Miknah m2 = deployProxy(t2);
        bytes memory ps2 = payingSig(t2);
        vm.prank(S2);
        vm.expectRevert(MiknahStore.FundUnbound.selector);
        _init(m2, t2, "", ps2);
        // a new offer recording the former key with the same fund, opened by the key in office: bound
        ContractTerms memory t3 = namedTerms(JUDGE_A, quote);
        t3.offer.servingFund = FUNDX;
        Miknah m3 = deployProxy(t3);
        bytes memory ps3 = payingSig(t3);
        vm.prank(SERVING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _init(m3, t3, "", ps3);
        vm.prank(S2);
        _init(m3, t3, "", ps3);
        assertEq(tok.balanceOf(FUNDX), 1_000_000 ether - 100 ether, "the record's fund, for the record's new key");
    }

    // ------------------------------------------------------------------ an end written as another key

    /// An end the terms write as another side's key, or a judge's key, is a place: the serving side's fund
    /// written as the paying side's key stays there after the paying side moves, and so does a payout written as
    /// the judge's key.
    function test_k1_endWrittenAsAnotherKey_isAPlace() public {
        vm.prank(PAYING);
        logic.acceptFunding(SERVING); // the paying side's key, bound as the serving side's outside fund
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingFund = PAYING;
        t.offer.servingPayout = JUDGE_A;
        (inst, id) = open(t, quote);
        _move(PAYING, P2, true);
        _move(SERVING, S2, true);
        uint256 judge0 = tok.balanceOf(JUDGE_A);
        vm.prank(P2);
        term(inst).pay(0);
        assertEq(tok.balanceOf(JUDGE_A) - judge0, 100 ether, "the payout written as the judge's key is a place");
        bytes32 r = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(S2);
        logic.consent(SERVING, r);
        uint256 pk0 = tok.balanceOf(PAYING);
        vm.prank(P2);
        term(inst).release("", "");
        assertEq(tok.balanceOf(PAYING) - pk0, 50 ether, "the bond back to the place the terms wrote");
    }

    // ------------------------------------------------------------------ one side's pulls fail

    /// The paying side moves to a key that grants no allowance: its own payment fails, the serving side's claim
    /// runs to execution out of the deposit, the release goes through, and the paying side's money goes back to
    /// its key in office.
    function test_k1_onlyTheMovingSidesOwnActsStop() public {
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        _move(PAYING, P2, false);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1);
        vm.prank(P2);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        term(inst).pay(0);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(bench(inst).claimOf(0).executed, 200 ether);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        term(inst).release("", "");
        assertEq(tok.balanceOf(P2), 100 ether + 3 ether - 2 ether + 30 ether, "deposit left, reserve left, its row, at the key in office");
        assertEq(bench(inst).status().phase, 3);
    }

    // ------------------------------------------------------------------ release by the side in office

    /// After both sides moved, the claimant's key in office gives its own claim up by release; the former key
    /// cannot send it.
    function test_k1_release_bySideInOffice() public {
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
        _move(SERVING, S2, true);
        _move(PAYING, P2, true);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (1, 1);
        vm.prank(P2);
        term(inst).fileClaim(ty, rg, sg);
        bytes32 r = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory sSig = sign(S2_PK, r);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release(sSig, "");
        vm.prank(S2);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        term(inst).release("", sign(P2_PK, r));
        vm.prank(P2);
        term(inst).release(sSig, "");
        assertEq(bench(inst).claimOf(0).outcome, 4);
        assertEq(bench(inst).status().phase, 3);
    }

    // ------------------------------------------------------------------ Voided after a move

    /// The serving side moves while the named judge's offer stands; the judge declines: the bond the key that
    /// handed on put in goes to the key in office, the end as it is read at the return.
    function test_k1_void_returnsTheBondToTheKeyInOffice() public {
        bytes memory q = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, q);
        (inst, id) = open(t, q);
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether - 50 ether);
        _move(SERVING, S2, false);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(bench(inst).status().terminal, 2, "Voided");
        assertEq(tok.balanceOf(S2), 50 ether, "to the key in office");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether - 50 ether, "not to the address it came from");
    }
}
