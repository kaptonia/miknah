// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Candidate, Item, Amendment} from "../src/interfaces.sol";

/// ADV seat, round A6: several contracts beside each other. A case is its instance, its number and the two keys in
/// office; every act names the case it is done on. A guild of four judges and a named judge serve all of them.
abstract contract AdvA6Kit is MiknahBase {
    address internal constant STRANGER = address(0x57A6);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    bytes32 internal constant H_RELEASE = keccak256(abi.encode(keccak256("Release()")));
    bytes32 internal constant H_TERMINATE = keccak256(abi.encode(keccak256("Terminate()")));

    struct Case {
        Miknah inst;
        bytes32 id;
        bytes32 headH;
        uint32 seq;
        uint256 spk; // the private keys that act now
        uint256 ppk;
        bool guild_;
    }

    Case[] internal cases;
    address[] internal members;
    bytes32[] internal words;
    uint256[4] internal jpk = [uint256(0xA6001), 0xA6002, 0xA6003, 0xA6004];
    Amendment internal lk; // the link under construction

    function _setUpKit(address router) internal {
        setUpBase();
        fundBoth();
        for (uint256 i = 0; i < 4; i++) {
            members.push(vm.addr(jpk[i]));
            words.push(WORD);
        }
        _engage(router);
    }

    function _engage(address router) internal {
        bytes32 th = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(th, members, words, keccak256("roster"), type(uint64).max, router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    // ---- reading ----

    function _bn(uint256 i) internal view returns (MiknahBench) {
        return MiknahBench(address(cases[i].inst));
    }

    function _st(uint256 i) internal view returns (MiknahStore.Status memory) {
        return _bn(i).status();
    }

    function _es(uint256 i) internal view returns (MiknahStore.Escrow memory) {
        return _bn(i).escrow();
    }

    function _S(uint256 i) internal view returns (address) {
        return vm.addr(cases[i].spk);
    }

    function _P(uint256 i) internal view returns (address) {
        return vm.addr(cases[i].ppk);
    }

    function _seatJudge(uint256 i, uint64 seat) internal view returns (address) {
        return cases[i].inst.seatOf(cases[i].id, seat).judge;
    }

    /// The judge who stands by on case `i`, zero where nobody does.
    function _standing(uint256 i) internal view returns (address) {
        uint32 s = _st(i).standing;
        if (s == 0 || cases[i].inst.seatOf(cases[i].id, s - 1).accepted == 0) return address(0);
        return _seatJudge(i, s - 1);
    }

    // ---- opening ----

    function _sigsFor(ContractTerms memory t, uint256 spk, uint256 ppk) internal view returns (bytes memory a, bytes memory b) {
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        a = sign(spk, verifier.digest(address(logic), oh));
        b = sign(ppk, verifier.digest(instanceOf(t), cid));
    }

    function _initData(ContractTerms memory t, bytes memory quote, uint256 spk, uint256 ppk) internal view returns (bytes memory) {
        (bytes memory a, bytes memory b) = _sigsFor(t, spk, ppk);
        bool g = t.offer.candidates[t.pick].guild != address(0);
        return abi.encodeCall(
            Miknah.init, (t, quote, a, b, g ? members : new address[](0), g ? words : new bytes32[](0))
        );
    }

    function _openCase(ContractTerms memory t, bytes memory quote, uint256 spk, uint256 ppk) internal returns (uint256 i) {
        Miknah inst = deployProxy(t);
        (bytes32 cid,) = contractIdOf(t);
        bytes memory data = _initData(t, quote, spk, ppk);
        vm.prank(STRANGER, STRANGER);
        (bool ok, bytes memory ret) = address(inst).call(data);
        if (!ok) emit log_named_bytes("init", ret);
        require(ok, "init");
        i = cases.length;
        cases.push(Case(inst, cid, t.offer.termsHash, 0, spk, ppk, t.offer.candidates[t.pick].guild != address(0)));
    }

    // ---- acts ----

    function _as(uint256 i, address who, bytes memory data) internal returns (bool ok, bytes memory ret) {
        vm.prank(who, who);
        (ok, ret) = address(cases[i].inst).call(data);
    }

    function _must(uint256 i, address who, bytes memory data, string memory what) internal {
        (bool ok, bytes memory ret) = _as(i, who, data);
        if (!ok) emit log_named_bytes(what, ret);
        require(ok, what);
    }

    function _file(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _word(uint256 i, uint256 k, bytes32 h) internal view returns (bytes memory) {
        return sign(k, actionDigest(address(cases[i].inst), h));
    }

    function _releaseBoth(uint256 i) internal view returns (bytes memory) {
        return abi.encodeCall(
            MiknahTerm.release, (_word(i, cases[i].spk, H_RELEASE), _word(i, cases[i].ppk, H_RELEASE))
        );
    }

    function _draw(uint256 i) internal returns (bool ok) {
        if (vm.getBlockNumber() <= _st(i).drawBlock) vm.roll(uint256(_st(i).drawBlock) + 1);
        (ok,) = _as(i, STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
    }

    function _accept(uint256 i) internal {
        uint64 seat = _st(i).standing - 1;
        _must(i, _seatJudge(i, seat), abi.encodeCall(Miknah.accept, (cases[i].id, seat)), "accept");
    }

    function _resign(uint256 i, uint64 seat) internal returns (bool ok) {
        (ok,) = _as(
            i, _seatJudge(i, seat), abi.encodeCall(Miknah.resign, (cases[i].id, seat, sha256(RESIGNATION), RESIGNATION))
        );
    }

    function _rule(uint256 i, uint64 seat, uint64 r) internal returns (bool ok) {
        (ok,) = _as(
            i, _seatJudge(i, seat), abi.encodeCall(Miknah.rule, (cases[i].id, seat, sha256(ENTRY), r, ENTRY, ""))
        );
    }

    /// An empty next link of case `i` in `lk`.
    function _newLink(uint256 i, uint32 dp, int256 dx, uint256 bond, uint32 notice) internal {
        delete lk;
        (lk.prev, lk.seq) = (cases[i].headH, cases[i].seq + 1);
        (lk.depositPeriods, lk.depositExtra, lk.bond, lk.notice) = (dp, dx, bond, notice);
        lk.amendmentHash = keccak256(abi.encode("link", cases[i].seq + 1, cases[i].id));
    }

    function _linkData(uint256 i) internal view returns (bytes memory) {
        bytes32 d = verifier.digest(address(cases[i].inst), verifier.hashAmendment(lk));
        return abi.encodeCall(MiknahTerm.register, (lk, sign(cases[i].spk, d), sign(cases[i].ppk, d)));
    }

    function _register(uint256 i) internal returns (bool ok) {
        (ok,) = _as(i, STRANGER, _linkData(i));
        if (ok) (cases[i].headH, cases[i].seq) = (lk.amendmentHash, lk.seq);
    }

    /// The record of `from` handed to `to`, both keys the test's own.
    function _handOn(uint256 from, uint256 to) internal {
        vm.prank(vm.addr(from));
        sbook.declare(vm.addr(to));
        vm.prank(vm.addr(to));
        tok.approve(address(logic), type(uint256).max);
        vm.prank(vm.addr(to));
        sbook.accede(vm.addr(from));
    }

    function _purse(uint256 k, uint256 amount) internal returns (address a) {
        a = vm.addr(k);
        tok.mint(a, amount);
        vm.prank(a);
        tok.approve(address(logic), type(uint256).max);
    }

    /// The first four bytes of a refusal.
    function _err(bytes memory ret) internal pure returns (bytes4) {
        return ret.length < 4 ? bytes4(0) : bytes4(ret);
    }

    // ---- the end of case `i`, by strangers and the clock ----

    function _finish(uint256 i) internal {
        for (uint256 k = 0; k < 16 && _st(i).phase == 1; k++) {
            if (_st(i).pendingDraw) _draw(i);
            else if (_st(i).standing != 0) _accept(i);
        }
        for (uint256 k = 0; k < 24 && _st(i).phase == 2; k++) _finishRound(i);
        assertEq(_st(i).phase, 3, "the contract ends by the clock");
        _drain(i);
    }

    function _finishRound(uint256 i) internal {
        if (_st(i).pendingDraw) _draw(i);
        if (!_st(i).lastSet) _must(i, _P(i), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice at the end");
        vm.warp(vm.getBlockTimestamp() + 60 days);
        vm.roll(vm.getBlockNumber() + 2);
        uint256 n = _st(i).claims;
        for (uint64 j = 0; j < n; j++) _as(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (j)));
        n = _st(i).seats;
        for (uint64 j = 0; j < n; j++) _as(i, STRANGER, abi.encodeCall(Miknah.advance, (cases[i].id, j)));
        _as(i, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
    }

    /// Everything the ended instance still holds goes to whom it is owed; the judges draw what they have earned.
    function _drain(uint256 i) internal {
        (,, MiknahStore.Once[] memory o) = _bn(i).items();
        for (uint256 k = 0; k < o.length; k++) {
            if (o[k].amount == 0) continue;
            if (vm.getBlockTimestamp() < o[k].at) vm.warp(o[k].at);
            _must(i, STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (k)), "a held one-time sum");
        }
        address[] memory who = _allEnds();
        for (uint256 k = 0; k < who.length; k++) {
            _must(i, STRANGER, abi.encodeCall(Miknah.sweep, (who[k], address(tok))), "sweep");
        }
        uint256 n = _st(i).seats;
        for (uint64 s = 0; s < n; s++) {
            address j = _seatJudge(i, s);
            address jc = sbook.current(j);
            (, uint256 c) = cases[i].inst.accountOf(j, address(tok));
            if (c != 0) _must(i, jc, abi.encodeCall(Miknah.withdraw, (address(tok), j, j)), "a judge draws");
        }
    }

    /// Every address a side of any case is paid at.
    function _allEnds() internal view virtual returns (address[] memory a) {
        a = new address[](4);
        (a[0], a[1], a[2], a[3]) = (STRANGER, SERVING, PAYING, SERVING_PAYOUT);
    }
}
