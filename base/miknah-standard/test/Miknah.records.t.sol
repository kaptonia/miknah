// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {FixedRouter} from "./replay/ReplayRouters.sol";

/// A party is known by its record in the succession book and never by the address a paper writes (standard
/// s2a, s4): a member of the panel, or a named judge, whose current key is a party's current key takes no seat
/// of that party's contract, on any of the three tracks. And a second the store keeps either fits its 64 bits
/// or stays at the last second they hold (s10).
contract MiknahRecords is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000077);
    uint256 internal constant NEW_PK = 0x5E2;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _status() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(inst)).status();
    }

    /// The serving side hands its record on to a new key, which then signs for it and funds it.
    function _handOn() internal returns (address s2) {
        s2 = vm.addr(NEW_PK);
        vm.prank(SERVING);
        sbook.declare(s2);
        vm.prank(s2);
        sbook.accede(SERVING);
        tok.mint(s2, 1_000_000 ether);
        vm.prank(s2);
        tok.approve(address(logic), type(uint256).max);
    }

    function _engage(address[] memory members, address router) internal returns (bytes32[] memory words) {
        words = new bytes32[](members.length);
        for (uint256 i = 0; i < members.length; i++) words[i] = WORD;
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _guildTermsUnder(address s2, bytes memory quote) internal returns (ContractTerms memory t, bytes memory ss) {
        t = guildTerms(GUILD, WORD, quote);
        t.offer.servingKey = s2;
        t.offer.servingFund = s2;
        (, bytes32 oh) = contractIdOf(t);
        ss = sign(NEW_PK, verifier.digest(address(logic), oh));
    }

    // ------------------------------------------------------------------ the pool, by record (s4)

    function test_pool_leavesOutAPartysOlderAddress() public {
        // the guild recorded the serving side's first address beside one judge
        address[] memory ms = new address[](2);
        (ms[0], ms[1]) = (SERVING, JUDGE_A);
        bytes32[] memory words = _engage(ms, address(0));
        address s2 = _handOn();
        bytes memory quote = encodeQuote(defaultQuote(true));
        (ContractTerms memory t, bytes memory ss) = _guildTermsUnder(s2, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, ss, payingSig(t), ms, words);
        (,,, uint256 size,) = MiknahBench(address(inst)).panel();
        assertEq(size, 1, "the pool holds the one member that stands under no party's record");
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, words);
        assertEq(inst.seatOf(id, 0).judge, JUDGE_A, "whatever the seed, the party's older address is never drawn");
    }

    function test_pool_ofAPartysOlderAddressAloneIsEmpty() public {
        address[] memory ms = new address[](1);
        ms[0] = SERVING;
        bytes32[] memory words = _engage(ms, address(0));
        address s2 = _handOn();
        bytes memory quote = encodeQuote(defaultQuote(true));
        (ContractTerms memory t, bytes memory ss) = _guildTermsUnder(s2, quote);
        inst = deployProxy(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.NoMembers.selector);
        inst.init(t, quote, ss, ps, ms, words);
    }

    function test_router_namingAPartysOlderAddressSeatsNobody() public {
        address[] memory ms = new address[](2);
        (ms[0], ms[1]) = (SERVING, JUDGE_A);
        FixedRouter router = new FixedRouter(0);
        bytes32[] memory words = _engage(ms, address(router));
        address s2 = _handOn();
        bytes memory quote = encodeQuote(defaultQuote(true));
        (ContractTerms memory t, bytes memory ss) = _guildTermsUnder(s2, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, ss, payingSig(t), ms, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(ms, words);
        MiknahStore.Status memory s = _status();
        assertEq(s.seats, 0, "the router's answer names a place outside the pool");
        assertEq(s.terminal, 2, "nobody drawn while activating: void");
    }

    // ------------------------------------------------------------------ the named judge, by record (s5)

    function test_named_judgeUnderThePartysRecordIsRefused() public {
        address s2 = _handOn();
        bytes memory quote = encodeQuote(defaultQuote(true));
        // the judge the terms name is the serving side's first address; guard 16 compares addresses and passes
        ContractTerms memory t = namedTerms(SERVING, quote);
        t.offer.servingKey = s2;
        t.offer.servingFund = s2;
        inst = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        bytes memory ss = sign(NEW_PK, verifier.digest(address(logic), oh));
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.PartyJudge.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    function test_named_judgeUnderThePayingSidesRecordIsRefused() public {
        // the paying side's record moves to a new key; the judge named is its first address
        uint256 pk2 = 0xB0B2;
        address p2 = vm.addr(pk2);
        vm.prank(PAYING);
        sbook.declare(p2);
        vm.prank(p2);
        sbook.accede(PAYING);
        tok.mint(p2, 1_000_000 ether);
        vm.prank(p2);
        tok.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(PAYING, quote);
        t.payingKey = p2;
        t.payingFund = p2;
        inst = deployProxy(t);
        (bytes32 cid,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = sign(pk2, verifier.digest(address(inst), cid));
        vm.expectRevert(MiknahStore.PartyJudge.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    // ------------------------------------------------------------------ a stop second past 64 bits (s10)

    function test_notice_whoseStopSecondPasses64BitsNeverStopsTheTerm() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = type(uint32).max;
        t.offer.notice = type(uint32).max;
        (inst, id) = open(t, quote);
        uint256 t0 = _status().t0;
        // the first period runs out; the paying side gives notice in the second
        vm.warp(t0 + uint256(type(uint32).max) + 1);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        MiknahStore.Status memory s = _status();
        assertEq(s.lastPeriod, uint64(1) + type(uint32).max, "the period running and notice more");
        assertGt(t0 + (uint256(s.lastPeriod) + 1) * uint256(type(uint32).max), type(uint64).max, "past 64 bits");
        assertEq(s.tStop, type(uint64).max, "kept at the last second 64 bits hold");
        // the term runs on: the serving side files inside its window, and nobody releases
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        assertEq(_status().openClaims, 1);
        vm.prank(address(0xBEEF));
        vm.expectRevert();
        term(inst).release("", "");
        assertEq(_status().phase, 2);
    }
}
