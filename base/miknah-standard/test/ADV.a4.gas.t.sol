// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4, script 2: every entry of a judge, a side and a stranger on the heaviest contract two sides
/// can make against someone else, each as a whole transaction read cold: sixteen claim types of sixteen rungs (as
/// many as an opening holds), sixteen own-period items, a link a period with dues whose kept sums pass one word,
/// every claim open at once.
contract AdvA4Gas is AdvA4Kit {
    uint256 internal constant TYPES = 16;
    uint256 internal constant RUNGS = 16;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address[] internal members;
    bytes32[] internal words;
    bool internal guildTrack;
    uint256 internal worst;

    function setUp() public {
        setUpBase();
    }

    function _heavyTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](TYPES);
        for (uint256 i = 0; i < TYPES; i++) {
            Rung[] memory a = new Rung[](RUNGS);
            for (uint256 j = 1; j < RUNGS; j++) {
                a[j] = i % 2 == 0 ? rung(uint16(10000 - j), uint16(j), uint32(j), uint16(j), 0, 0, 0) : rung(0, 0, uint32(j), uint16(j), 0, 0, 0);
            }
            cts[i] = ClaimType(uint8(i % 2), 30 days, keccak256(abi.encode("class", i)), uint8(RUNGS - 1), a);
        }
    }

    function _heavy(uint256 links, bool guild_) internal {
        guildTrack = guild_;
        tok.mint(SERVING, 1e30);
        tok.mint(PAYING, type(uint256).max - 1e30);
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
        Q memory q = defaultQuote(!guild_);
        q.feeMax = 3 ether;
        q.feeMin = 1 ether;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t;
        if (guild_) {
            for (uint256 i = 0; i < 3; i++) {
                members.push(vm.addr(0x1000 + i));
                words.push(WORD);
            }
            bytes32 T = logic.PROXY_CODEHASH();
            vm.prank(GUILD);
            pbook.engage(T, members, words, bytes32(uint256(1)), uint64(vm.getBlockTimestamp() + 365 days), address(0));
            vm.roll(vm.getBlockNumber() + 1);
            t = guildTerms(GUILD, WORD, quote);
        } else {
            t = namedTerms(JUDGE_A, quote);
        }
        (t.offer.period, t.offer.dueOffset) = (12, 0);
        t.offer.claimTypes = _heavyTypes();
        t.offer.bond = 5 ether;
        inst = deployProxy(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (id,) = contractIdOf(t);
        (headH, seq) = (t.offer.termsHash, 0);
        (pk[0], pk[1]) = (SERVING_PK, PAYING_PK);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), members, words));
        (bool ok, uint256 g,) = _cold(STRANGER, data, TX_CAP);
        require(ok, "init");
        console2.log("init, sixteen types of sixteen rungs", g);
        if (guild_) {
            vm.roll(vm.getBlockNumber() + 1);
            inst.redraw(members, words);
            _accept(0);
        }
        _links(links);
    }

    function _judge() internal view returns (address) {
        uint32 s = bn.status().standing;
        return inst.seatOf(id, s - 1).judge;
    }

    function _accept(uint64 seat) internal {
        _must(inst.seatOf(id, seat).judge, abi.encodeCall(Miknah.accept, (id, seat)), "accept");
    }

    function _links(uint256 n) internal {
        for (uint256 i = 0; i < n; i++) {
            vm.warp(vm.getBlockTimestamp() + 12);
            _newLink(1, 0, 5 ether, 1);
            _item(i == 0 ? int256(uint256(1) << 250) : (i % 2 == 0 ? int256(1) : -int256(1)), 1, 0, 0);
            if (i == 0) for (uint256 j = 0; j < 16; j++) _item(1, 2, uint32(1 + j), 0);
            if (i + 1 == n) {
                (bool ok, uint256 g,) = _cold(STRANGER, _linkData(), TX_CAP);
                require(ok, "last link");
                (headH, seq) = (lk.amendmentHash, lk.seq);
                console2.log("register, the last link", g);
            } else {
                (bool ok,) = _register();
                require(ok, "link");
            }
        }
        vm.warp(vm.getBlockTimestamp() + 12);
    }

    function _measure(address who, bytes memory data, string memory what) internal {
        (bool ok, uint256 g, bytes memory ret) = _cold(who, data, TX_CAP);
        if (!ok) emit log_named_bytes(what, ret);
        assertTrue(ok, what);
        console2.log(what, g);
        if (g > worst) worst = g;
    }

    /// The same on a copy of the state.
    function _peek(address who, bytes memory data, string memory what) internal {
        uint256 snap = vm.snapshotState();
        _measure(who, data, what);
        uint256 w = worst;
        vm.revertToStateAndDelete(snap);
        worst = w;
    }

    function _fileAll() internal {
        uint8[] memory a = new uint8[](TYPES / 2);
        uint8[] memory b = new uint8[](TYPES / 2);
        uint8[] memory c = new uint8[](TYPES / 2);
        for (uint256 i = 0; i < TYPES / 2; i++) (a[i], b[i], c[i]) = (uint8(2 * i), uint8(RUNGS - 1), uint8(2 * i + 1));
        _measure(_s(), abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](TYPES / 2))), "fileClaim, eight at once (serving)");
        _measure(_p(), abi.encodeCall(MiknahTerm.fileClaim, (c, b, new bytes[](TYPES / 2))), "fileClaim, eight at once (paying)");
    }

    function _claimantOf(uint256 i) internal view returns (address) {
        return i < TYPES / 2 ? _s() : _p();
    }

    function _respondentOf(uint256 i) internal view returns (address) {
        return i < TYPES / 2 ? _p() : _s();
    }

    function _allDisputed() internal {
        for (uint64 i = 0; i < TYPES; i++) {
            bytes memory d = abi.encodeCall(MiknahTerm.contest, (i, ""));
            if (i == 0) _measure(_respondentOf(i), d, "contest");
            else _must(_respondentOf(i), d, "contest");
        }
        for (uint64 i = 0; i < TYPES; i++) {
            bytes memory d = abi.encodeCall(MiknahTerm.followUp, (i, ""));
            if (i == 0) _measure(_claimantOf(i), d, "followUp");
            else _must(_claimantOf(i), d, "followUp");
        }
    }

    function _bytes(uint256 n) internal pure returns (bytes memory e) {
        e = new bytes(n);
        for (uint256 i = 0; i < n; i++) e[i] = bytes1(uint8(33 + i % 90));
    }

    function _rule(uint64 seat, uint64 r) internal view returns (bytes memory) {
        bytes memory e = _bytes(4000);
        return abi.encodeCall(Miknah.rule, (id, seat, sha256(e), r, e, ""));
    }

    function _theJudge() internal {
        uint64 seat = uint64(bn.status().seats) - uint64(TYPES); // the first claim's seat
        address j = _judge();
        _peek(j, _rule(seat, 0), "rule rung 0, entry of 4,000 bytes");
        _peek(j, _rule(seat, uint64(RUNGS - 1)), "rule the rung filed, entry of 4,000 bytes");
        bytes memory e = _bytes(4000);
        _peek(j, abi.encodeCall(Miknah.resign, (id, uint64(bn.status().standing - 1), sha256(e), e)), "resign, sixteen claims open");
        uint256 snap = vm.snapshotState();
        _must(j, _rule(seat, uint64(RUNGS - 1)), "rule");
        _measure(j, abi.encodeCall(Miknah.withdraw, (address(tok), j, j)), "withdraw");
        uint256 w = worst;
        vm.revertToStateAndDelete(snap);
        worst = w;
        snap = vm.snapshotState();
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _measure(STRANGER, abi.encodeCall(Miknah.advance, (id, seat)), "advance, the ruling windows run out");
        if (guildTrack) {
            vm.roll(vm.getBlockNumber() + 1);
            _measure(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)), "redraw");
            address k = _judge();
            _measure(k, abi.encodeCall(Miknah.accept, (id, uint64(bn.status().standing - 1))), "accept, sixteen claims waiting");
        }
        w = worst;
        vm.revertToStateAndDelete(snap);
        worst = w;
    }

    function _theOthers() internal {
        _peek(STRANGER, abi.encodeCall(Miknah.sweep, (PAYING, address(tok))), "sweep");
        uint256 exp = vm.getBlockTimestamp();
        bytes32 h = settleHash(0, 5, exp);
        _peek(_s(), abi.encodeCall(MiknahTerm.settle, (0, 5, exp, "", sign(pk[1], actionDigest(address(inst), h)))), "settle");
        // the serving side settles the paying side's claims, and gives up its own eight with the release
        for (uint64 i = 8; i < TYPES; i++) {
            h = settleHash(i, 0, exp);
            _must(_s(), abi.encodeCall(MiknahTerm.settle, (i, 0, exp, "", sign(pk[1], actionDigest(address(inst), h)))), "settle");
        }
        bytes32 r = keccak256(abi.encode(keccak256("Release()")));
        _measure(_s(), abi.encodeCall(MiknahTerm.release, ("", sign(pk[1], actionDigest(address(inst), r)))), "release, eight claims given up in it");
    }

    function _views() internal {
        _peek(STRANGER, abi.encodeWithSignature("items()"), "items(), read on chain");
        _peek(STRANGER, abi.encodeWithSignature("dueOf(uint64)", 3), "dueOf");
        _peek(STRANGER, abi.encodeCall(Miknah.outcomeOf, (id, uint64(bn.status().seats - TYPES), 15, "")), "outcomeOf");
        _peek(STRANGER, abi.encodeCall(Miknah.seatOf, (id, uint64(bn.status().seats - TYPES))), "seatOf");
    }

    function _table(uint256 links, bool guild_) internal {
        console2.log("links", links);
        _heavy(links, guild_);
        _peek(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        _fileAll();
        assertEq(bn.claimOf(0).demand, type(uint256).max, "a demand that stops at the largest word");
        _allDisputed();
        _views();
        _theJudge();
        _theOthers();
        assertEq(bn.status().phase, 3);
        assertLt(worst, TX_CAP / 2);
        console2.log("the dearest of them", worst);
    }

    function test_A4_gas_named() public {
        _table(300, false);
    }

    function test_A4_gas_guild() public {
        _table(300, true);
    }

    /// The gone judge: overdue dues first, then the default rungs, one claim a call.
    function test_A4_gas_noJudge() public {
        _heavy(300, false);
        _fileAll();
        _allDisputed();
        (bool ok,) = _resign(JUDGE_A, 0);
        require(ok, "resign");
        vm.warp(vm.getBlockTimestamp() + 1 days);
        _measure(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "advanceClaim, the judge gone, the overdue dues first");
        _measure(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "advanceClaim, the next");
        for (uint64 i = 2; i < TYPES; i++) _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)), "advanceClaim");
        _measure(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release, due");
        assertEq(tok.balanceOf(address(inst)), bn.escrow().unpaid);
    }
}
