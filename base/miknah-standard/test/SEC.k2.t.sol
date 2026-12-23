// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {MiknahPanelBook} from "../src/MiknahPanelBook.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// SEC seat, key-move revision, round K2: from the accession on, nothing a key that handed its record on does
/// counts, entry by entry and form by form (its call, its signature relayed by the other side or a third party,
/// its new record on the logic), on the parties' side and on the judge's and the guild's; and the window between
/// `declare` and `accede`. Every test passes on the audited bytes.
contract SecK2 is MiknahBase {
    uint256 internal constant S2_PK = 0xA11CE2;
    uint256 internal constant P2_PK = 0xB0B2;
    uint256 internal constant J2_PK = 0x10D6F2;
    address internal S2;
    address internal P2;
    address internal J2;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);

    Miknah internal inst;
    bytes32 internal id;
    bytes internal quote;

    function setUp() public {
        setUpBase();
        S2 = vm.addr(S2_PK);
        P2 = vm.addr(P2_PK);
        J2 = vm.addr(J2_PK);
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

    function _one(uint8 t, uint8 r, bytes memory sig) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        (ty, rg, sg) = (new uint8[](1), new uint8[](1), new bytes[](1));
        (ty[0], rg[0], sg[0]) = (t, r, sig);
    }

    function _d(bytes32 structHash) internal view returns (bytes32) {
        return actionDigest(address(inst), structHash);
    }

    function _ownEnds() internal returns (ContractTerms memory t) {
        t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = SERVING;
    }

    // ------------------------------------------------------------------ the parties' side

    /// The paying side moves. Its former key's own calls are refused at every entry that takes a party's call,
    /// its new records on the logic are refused, and every signature it makes after the move, relayed by the
    /// other side, is refused at every slot; its former address is paid nothing and pays nothing.
    function test_k2_formerKey_afterTheMove_nothingCounts() public {
        (inst, id) = open(_ownEnds(), quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1);
        // the serving side files, so that each claim entry has something to act on
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, "");
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        _move(PAYING, P2, true);
        uint256 p0 = tok.balanceOf(PAYING);

        // its own calls
        uint256 exp = vm.getBlockTimestamp() + 1 days;
        bytes32 dPay = _d(claimHash("RespondPay", 0));
        vm.startPrank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        term(inst).pay(1);
        (ty, rg, sg) = _one(1, 1, "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).fileClaim(ty, rg, sg);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).respondPay(0, "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).contest(0, "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).settle(0, 0, exp, "", "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).terminate(1, "");
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        // its new record on the logic under the recorded key
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(PAYING, dPay);
        vm.stopPrank();

        // its signatures made after the move, relayed by the serving side
        bytes memory s = sign(PAYING_PK, dPay);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).respondPay(0, s);
        s = sign(PAYING_PK, _d(claimHash("Contest", 0)));
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).contest(0, s);
        s = sign(PAYING_PK, _d(fileHash(1, 1)));
        (ty, rg, sg) = _one(1, 1, s);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).fileClaim(ty, rg, sg);
        s = sign(PAYING_PK, _d(settleHash(0, 0, exp)));
        vm.prank(SERVING);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).settle(0, 0, exp, "", s);
        s = sign(PAYING_PK, _d(keccak256(abi.encode(keccak256("Release()")))));
        vm.prank(SERVING);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).release("", s);

        // its former address: nothing pulled, nothing new credited; the respondent's payment comes from the new key
        uint256 p2 = tok.balanceOf(P2);
        vm.prank(P2);
        term(inst).respondPay(0, "");
        assertEq(tok.balanceOf(PAYING), p0, "the key that handed on pays nothing");
        assertGt(p2 - tok.balanceOf(P2), 0, "the key in office pays");
        assertEq(inst.owed(PAYING, address(tok)), 0, "nothing new credited to the former address");
    }

    /// Before any claim stops the term: the former key's signature, relayed by a third party, registers no
    /// amendment and gives no notice; the new key's does.
    function test_k2_register_and_terminate_formerKeysSignature_refused() public {
        (inst, id) = open(_ownEnds(), quote);
        _move(PAYING, P2, true);
        Item[] memory items;
        Amendment memory a = Amendment(keccak256("terms document"), 1, items, 3, 0, 50 ether, 1, keccak256("link"));
        bytes32 ad = _d(verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, ad);
        bytes memory oldPs = sign(PAYING_PK, ad);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        term(inst).register(a, ss, oldPs);
        bytes32 td = _d(keccak256(abi.encode(keccak256("Terminate()"))));
        bytes memory oldT = sign(PAYING_PK, td);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        term(inst).terminate(1, oldT);
        bytes memory newPs = sign(P2_PK, ad);
        vm.prank(STRANGER);
        term(inst).register(a, ss, newPs);
        (, uint32 seq,,,) = bench(inst).head();
        assertEq(seq, 1, "the key in office registers");
    }

    // ------------------------------------------------------------------ the window between declare and accede

    /// Between the former key's `declare` and the new key's `accede` the former key is still current: what falls
    /// due in between is paid at its address; from the accession on, at the new key.
    function test_k2_declareToAccede_window() public {
        (inst, id) = open(_ownEnds(), quote);
        vm.prank(SERVING);
        sbook.declare(S2);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING) - s0, 100 ether, "declared, not yet acceded: the former key is still current");
        vm.prank(S2);
        sbook.accede(SERVING);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(tok.balanceOf(SERVING) - s0, 100 ether, "nothing more at the former key");
        assertEq(tok.balanceOf(S2), 100 ether, "the new key from the accession on");
    }

    // ------------------------------------------------------------------ the judge's side and the guild's

    /// A judge that moves: its former key accepts, rules and resigns nothing, and registers no payout and
    /// withdraws nothing; the new key does each.
    function test_k2_judgesFormerKey_actsNowhere() public {
        bytes memory q = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, q);
        (inst, id) = open(t, q);
        _move(JUDGE_A, J2, false);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.accept(id, 0);
        vm.prank(J2, J2);
        inst.accept(id, 0);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, "");
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        bytes32 rh = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.resign(id, 0, rh, RESIGNATION);
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        inst.setPayout(JUDGE_A, JUDGE_A);
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        inst.withdraw(address(tok), JUDGE_A, JUDGE_A);
        vm.prank(J2, J2);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        vm.prank(J2);
        inst.withdraw(address(tok), JUDGE_A, J2);
        assertGt(tok.balanceOf(J2), 0, "the ruling fee to the payout the key in office named");
    }

    /// For the judge (an in-office step): a payout the judge's key registered on an instance while in office,
    /// written as that key's own address, stays the payout after the move (venue/1 s7 item 14: once per key);
    /// the ruling fee earned after the move is pushed there, and the new key cannot name another.
    function test_k2_note_judgesPayoutRegisteredInOffice_staysAfterTheMove() public {
        bytes memory q = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, q);
        (inst, id) = open(t, q);
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, JUDGE_A);
        _move(JUDGE_A, J2, false);
        vm.prank(J2, J2);
        inst.accept(id, 0);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, "");
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        vm.prank(J2, J2);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        vm.prank(J2);
        vm.expectRevert(MiknahStore.PayoutSet.selector);
        inst.setPayout(JUDGE_A, J2);
        vm.prank(J2);
        vm.expectRevert(MiknahStore.PayoutSet.selector);
        inst.withdraw(address(tok), JUDGE_A, J2);
        uint256 a0 = tok.balanceOf(JUDGE_A);
        vm.prank(J2);
        inst.withdraw(address(tok), JUDGE_A, address(0));
        assertGt(tok.balanceOf(JUDGE_A) - a0, 0, "the fee earned after the move goes to the payout registered in office");
        assertEq(tok.balanceOf(J2), 0, "nothing at the key in office");
    }

    /// A guild that moves: its former key records no panel on the book.
    function test_k2_guildsFormerKey_recordsNoPanel() public {
        address g = address(0x6000000000000000000000000000000000000001);
        address g2 = address(0x6000000000000000000000000000000000000002);
        _move(g, g2, false);
        address[] memory ms = new address[](1);
        bytes32[] memory ws = new bytes32[](1);
        (ms[0], ws[0]) = (address(0x0A01), WORD);
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 1 days);
        vm.prank(g, g);
        vm.expectRevert(MiknahPanelBook.NotCurrent.selector);
        pbook.engage(key, ms, ws, keccak256("roster"), exp, address(0));
        vm.prank(g2, g2);
        pbook.engage(key, ms, ws, keccak256("roster"), exp, address(0));
        assertEq(pbook.count(g, key), 1, "recorded under the record's root");
    }
}
