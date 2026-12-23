// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";
import {ProgRouter} from "./Fuzz.Support.sol";

/// The FUZZ seat's first-round findings (L-1, L-3), each the deterministic test that showed it, now asserting the
/// behaviour of the bytes that fold them in: the term a notice keeps running past 2^64 - 1 seconds stays running
/// (standard s7, `_sat64`), and no party judges its own contract through an older address of its record, through
/// a router, or as a named judge under its own record (standard s4, s5).
contract FuzzFindings is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000099);

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _one(uint8 t, uint8 r) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0]) = (t, r);
    }

    // ------------------------------------------------------------------ F1 (round 1 L-3)

    /// A notice whose stop second passes 2^64 - 1 keeps the term running: the stop is the last second 64 bits hold,
    /// which no clock reaches; the other side's claims are open and nothing is released until a stop comes.
    function test_F1_noticeStopSecondPast64Bits_termRunsOn() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = type(uint32).max;
        t.offer.notice = type(uint32).max;
        (inst, id) = open(t, quote);
        uint256 t0 = vw(address(inst)).status().t0;
        vm.warp(t0 + uint256(type(uint32).max) + 1);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        MiknahStore.Status memory s = vw(address(inst)).status();
        assertEq(s.lastPeriod, uint64(1) + type(uint32).max, "the period running and notice more");
        assertGt(t0 + (uint256(s.lastPeriod) + 1) * uint256(type(uint32).max), type(uint64).max);
        assertEq(s.tStop, type(uint64).max, "the stop saturates");
        // nothing is due: a stranger cannot release
        vm.prank(address(0xBEEF));
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release("", "");
        // and the serving side's claim is filed, the filing stopping the term now
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        s = vw(address(inst)).status();
        assertEq(s.tStop, vm.getBlockTimestamp(), "the filing stops the term at its second");
        assertEq(s.openClaims, 1);
    }

    // ------------------------------------------------------------------ F2 (round 1 L-1)

    function _engage(address[] memory members, address router) internal {
        bytes32[] memory words = new bytes32[](members.length);
        for (uint256 i = 0; i < members.length; i++) words[i] = WORD;
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _words(uint256 n) internal pure returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = WORD;
    }

    /// The serving side moves its record to S2 and signs with it; the guild's panel still lists its old address
    /// S. S stands under the serving side's record and is no member of the pool: a panel of S alone is no panel,
    /// and with another member beside it the draw seats the other.
    function test_F2a_partysOldAddressIsLeftOutOfThePool() public {
        uint256 newPk = 0x5E2;
        address S2 = vm.addr(newPk);
        vm.prank(SERVING);
        sbook.declare(S2);
        vm.prank(S2);
        sbook.accede(SERVING);
        tok.mint(S2, 1_000_000 ether);
        vm.prank(S2);
        tok.approve(address(logic), type(uint256).max);
        address[] memory ms = new address[](1);
        ms[0] = SERVING;
        _engage(ms, address(0));
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        (t.offer.servingKey, t.offer.servingFund) = (S2, S2);
        inst = deployProxy(t);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        bytes memory ss = sign(newPk, verifier.digest(address(logic), oh));
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.NoMembers.selector);
        inst.init(t, quote, ss, ps, ms, _words(1));
        // a second member beside it: the draw seats that one
        address[] memory ms2 = new address[](2);
        (ms2[0], ms2[1]) = (SERVING, address(0xA11));
        _engage(ms2, address(0));
        inst.init(t, quote, ss, ps, ms2, _words(2));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms2, _words(2));
        id = cid;
        assertEq(inst.seatOf(id, 0).judge, address(0xA11), "the member under no party's record");
        // and once it leaves, the pool is exhausted: the old address of the serving side is never drawn
        vm.prank(address(0xA11), address(0xA11));
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms2, _words(2));
        assertTrue(vw(address(inst)).status().noJudge, "nobody more to draw");
        assertEq(vw(address(inst)).status().seats, 1);
    }

    /// A plain router (the first member no seat holds) names the serving side's own key: no member of the pool,
    /// so nobody is seated and the activation is void.
    function test_F2b_routerNamingAPartySeatsNobody() public {
        ProgRouter r = new ProgRouter();
        r.set(5, 0);
        address[] memory ms = new address[](2);
        (ms[0], ms[1]) = (SERVING, address(0xA11));
        _engage(ms, address(r));
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), ms, _words(2));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, _words(2));
        MiknahStore.Status memory s = vw(address(inst)).status();
        assertEq(s.seats, 0, "the party is not seated");
        assertEq(s.phase, 3);
        assertEq(s.terminal, 2, "Voided");
    }

    /// A named judge whose record is the serving side's (its old key) is refused at init.
    function test_F2c_namedJudgeUnderThePartysRecordIsRefused() public {
        uint256 newPk = 0x5E3;
        address S2 = vm.addr(newPk);
        vm.prank(SERVING);
        sbook.declare(S2);
        vm.prank(S2);
        sbook.accede(SERVING);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(SERVING, quote);
        (t.offer.servingKey, t.offer.servingFund) = (S2, S2);
        inst = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        bytes memory ss = sign(newPk, verifier.digest(address(logic), oh));
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.PartyJudge.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }
}
