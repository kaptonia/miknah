// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// s2a, the ends of a side's money: a payout or a fund the terms write as the side's own key is the side itself
/// and is read at that key's current key at every transfer; any other address is a place and is read as
/// recorded. A key that handed its record on is paid nothing and pays nothing from the accession on.
contract MiknahEnds is MiknahBase {
    uint256 internal constant SERVING2_PK = 0xA11CE2;
    uint256 internal constant PAYING2_PK = 0xB0B2;
    address internal SERVING2;
    address internal PAYING2;
    address internal constant SERVING_WALLET = address(0x5E11A1);
    address internal constant PAYING_WALLET = address(0xB0B0A1);

    Miknah internal inst;
    bytes32 internal id;
    bytes internal quote;

    function setUp() public {
        setUpBase();
        SERVING2 = vm.addr(SERVING2_PK);
        PAYING2 = vm.addr(PAYING2_PK);
        fundBoth();
        quote = encodeQuote(defaultQuote(true));
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    /// Every end the side's own key: the payout and the fund of the serving side, the fund of the paying side.
    function _ownEnds() internal returns (ContractTerms memory tt) {
        tt = namedTerms(JUDGE_A, quote);
        tt.offer.servingPayout = SERVING;
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    /// The new key holds the money and grants the logic its allowance, as the key before it did.
    function _fund(address a) internal {
        tok.mint(a, 1_000_000 ether);
        vm.prank(a);
        tok.approve(address(logic), type(uint256).max);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "the instance holds what its ledger accounts for");
    }

    // ------------------------------------------------------------------ the payout

    function test_ownKeyPayout_isPaidAtTheCurrentKey() public {
        (inst, id) = open(_ownEnds(), quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether - 50 ether + 100 ether, "before the move: the key the terms wrote");
        _move(SERVING, SERVING2);
        uint256 old = tok.balanceOf(SERVING);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(tok.balanceOf(SERVING), old, "the key that handed on is paid nothing");
        assertEq(tok.balanceOf(SERVING2), 100 ether, "the dues go to the key in office");
        assertEq(inst.owed(SERVING, address(tok)), 0);
        _solvent();
    }

    function test_writtenPayout_staysAsRecorded() public {
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        _move(SERVING, SERVING2);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 100 ether, "a written place is read as recorded");
        assertEq(tok.balanceOf(SERVING2), 0);
    }

    // ------------------------------------------------------------------ the funds

    function test_ownKeyFunds_arePulledFromAndReturnedToTheCurrentKeys() public {
        (inst, id) = open(_ownEnds(), quote);
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        _fund(PAYING2);
        uint256 oldS = tok.balanceOf(SERVING);
        uint256 oldP = tok.balanceOf(PAYING);
        // dues: from the paying side's current key to the serving side's
        vm.prank(PAYING2);
        term(inst).pay(0);
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether - 101 ether);
        assertEq(tok.balanceOf(SERVING2), 100 ether);
        // both sides end it: the deposit, the reserve and the paying row return to the paying side's current
        // key; the bond to the serving side's, with the serving row the paying side funded
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING2);
        term(inst).release(sign(SERVING2_PK, d), "");
        assertEq(_b().status().phase, 3);
        assertEq(tok.balanceOf(SERVING), oldS, "nothing returns to the serving key that handed on");
        assertEq(tok.balanceOf(PAYING), oldP, "nothing returns to the paying key that handed on");
        assertEq(tok.balanceOf(SERVING2), 100 ether + 50 ether + 30 ether, "dues, bond, the serving row");
        // the standby fee of the period still running goes back with the rest: the paying side is out the
        // dues and the serving row, and the deposit pulled from the key that handed on returns to the key in office
        assertEq(tok.balanceOf(address(inst)), 0);
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether + 363 ether - 100 ether - 30 ether);
        _solvent();
    }

    function test_writtenFunds_stayAsRecorded() public {
        tok.mint(SERVING_WALLET, 1_000 ether);
        tok.mint(PAYING_WALLET, 1_000 ether);
        vm.prank(SERVING_WALLET);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(PAYING_WALLET);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(SERVING_WALLET);
        logic.acceptFunding(SERVING);
        vm.prank(PAYING_WALLET);
        logic.acceptFunding(PAYING);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.offer.servingFund = SERVING_WALLET;
        tt.payingFund = PAYING_WALLET;
        (inst, id) = open(tt, quote);
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        // the binding to the key the terms wrote holds after that key is handed on
        vm.prank(PAYING2);
        term(inst).pay(0);
        assertEq(tok.balanceOf(PAYING_WALLET), 1_000 ether - 363 ether - 101 ether, "pulled from the written fund");
        assertEq(tok.balanceOf(PAYING2), 0);
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING2);
        term(inst).release(sign(SERVING2_PK, d), "");
        assertEq(tok.balanceOf(SERVING_WALLET), 1_000 ether, "the bond back to the written fund");
        assertEq(tok.balanceOf(PAYING_WALLET), 1_000 ether - 100 ether - 30 ether);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 130 ether);
        assertEq(tok.balanceOf(SERVING2), 0);
    }

    // ------------------------------------------------------------------ claims

    function _fileUnpaid(address by) internal {
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(by);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// The respondent that moved answers from its current key's address: nothing need stand at the address of
    /// the key it left, which whoever holds that key could take first.
    function test_respondPay_pullsFromTheRespondentsCurrentKey() public {
        (inst, id) = open(_ownEnds(), quote);
        _move(PAYING, PAYING2);
        _move(SERVING, SERVING2);
        _fund(PAYING2);
        // the holder of the key that handed on empties its address
        uint256 left = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        tok.transfer(address(0xDEAD), left);
        _fileUnpaid(SERVING2);
        vm.prank(PAYING2);
        term(inst).respondPay(0, "");
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether - 300 ether, "the demand, from the key in office");
        assertEq(tok.balanceOf(SERVING2), 300 ether, "to the claimant's key in office");
        assertEq(_b().claimOf(0).outcome, 1);
        _solvent();
    }

    function test_executedClaim_paysTheClaimantsCurrentKey() public {
        (inst, id) = open(_ownEnds(), quote);
        _fileUnpaid(SERVING);
        _move(SERVING, SERVING2);
        uint256 old = tok.balanceOf(SERVING);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        term(inst).advanceClaim(0);
        assertEq(_b().claimOf(0).outcome, 2, "executed");
        assertEq(tok.balanceOf(SERVING), old);
        assertEq(tok.balanceOf(SERVING2), 300 ether);
    }

    // ------------------------------------------------------------------ amendments

    function test_register_netsMoveAtTheCurrentKeys() public {
        (inst, id) = open(_ownEnds(), quote);
        _move(SERVING, SERVING2);
        _move(PAYING, PAYING2);
        _fund(PAYING2);
        _fund(SERVING2);
        uint256 oldS = tok.balanceOf(SERVING);
        uint256 oldP = tok.balanceOf(PAYING);
        Item[] memory items = new Item[](2);
        items[0] = Item(50 ether, 1, 0, 0); // a raise on the base period
        items[1] = Item(20 ether, 0, 0, 0); // a bonus credited at once
        Amendment memory a;
        (a.prev, a.seq, a.items) = (keccak256("terms document"), 1, items);
        (a.depositPeriods, a.depositExtra, a.bond, a.notice) = (3, 0, 80 ether, 1);
        a.amendmentHash = keccak256("amendment 1");
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        // a signature by the key the terms wrote is refused once that key has handed on
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(inst).register(a, sign(SERVING_PK, d), sign(PAYING2_PK, d));
        term(inst).register(a, sign(SERVING2_PK, d), sign(PAYING2_PK, d));
        // deposit 450, reserve 4.5, two rows of 45: the paying side brings the difference and the bonus
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether - (450 ether + 4.5 ether + 90 ether - 363 ether) - 20 ether);
        // the serving side brings the bond's rise and is paid the bonus, both at its current key
        assertEq(tok.balanceOf(SERVING2), 1_000_000 ether - 30 ether + 20 ether);
        assertEq(tok.balanceOf(SERVING), oldS);
        assertEq(tok.balanceOf(PAYING), oldP);
        _solvent();
    }

    // ------------------------------------------------------------------ activation

    /// An offer that names a key since handed on takes no signature at `init`: neither the one the recorded key
    /// gave, nor one by the key now in office, which the document laws would verify against the recorded key and
    /// refuse. The side opens by its current key's record or call, and its part comes from the current key.
    function test_init_offerNamingAMovedKey_opensByRecordAndPullsFromTheCurrentKey() public {
        ContractTerms memory tt = _ownEnds();
        _move(SERVING, SERVING2);
        _fund(SERVING2);
        inst = deployProxy(tt);
        (, bytes32 oh) = contractIdOf(tt);
        bytes32 od = verifier.digest(address(logic), oh);
        bytes memory ps = payingSig(tt);
        bytes memory byOld = servingSig(tt);
        bytes memory byNew = sign(SERVING2_PK, od);
        address[] memory m;
        bytes32[] memory w;
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(tt, quote, byOld, ps, m, w);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(tt, quote, byNew, ps, m, w);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(tt, quote, "", ps, m, w);
        vm.prank(SERVING2);
        logic.consent(SERVING, od);
        uint256 old = tok.balanceOf(SERVING);
        inst.init(tt, quote, "", ps, m, w);
        assertEq(tok.balanceOf(SERVING), old, "nothing from the key that handed on");
        assertEq(tok.balanceOf(SERVING2), 1_000_000 ether - 50 ether, "the bond from the key in office");
        IGaleedVenue.Seat memory s = inst.seatOf(tt_id(tt), 0);
        assertEq(s.parties[0], SERVING, "the party is reported as recorded");
        assertEq(s.parties[2], SERVING, "and so is each end");
    }

    /// The paying side, signing last, cannot open under a receipt its recorded key did not sign: a slot signed by
    /// the key its record moved to is refused, and its own call opens with the slot empty.
    function test_init_payingSideThatMoved_opensByItsOwnCall() public {
        ContractTerms memory tt = _ownEnds();
        _move(PAYING, PAYING2);
        _fund(PAYING2);
        inst = deployProxy(tt);
        (bytes32 cid,) = contractIdOf(tt);
        bytes memory ss = servingSig(tt);
        bytes memory byNew = sign(PAYING2_PK, verifier.digest(address(inst), cid));
        address[] memory m;
        bytes32[] memory w;
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(tt, quote, ss, byNew, m, w);
        vm.prank(PAYING2);
        inst.init(tt, quote, ss, "", m, w);
        assertEq(_b().status().phase, 2);
        assertEq(tok.balanceOf(PAYING2), 1_000_000 ether - 363 ether, "its part from the key in office");
    }

    function tt_id(ContractTerms memory tt) internal view returns (bytes32 cid) {
        (cid,) = contractIdOf(tt);
    }

    // ------------------------------------------------------------------ what was credited stays

    /// A sum credited before a move stays owed at the address it was credited to: `sweep` pushes it there.
    function test_sweep_pushesWhatWasCreditedWhereItWasCredited() public {
        (inst, id) = open(_ownEnds(), quote);
        // tokens sent in after the end are credited to the paying fund by the sweep that finds them
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        term(inst).release(sign(SERVING_PK, d), "");
        _move(PAYING, PAYING2);
        tok.mint(address(inst), 7 ether);
        uint256 old = tok.balanceOf(PAYING);
        inst.sweep(PAYING2, address(tok));
        assertEq(tok.balanceOf(PAYING2), 7 ether, "a stray after the end goes to the paying side's key in office");
        assertEq(tok.balanceOf(PAYING), old);
    }
}
