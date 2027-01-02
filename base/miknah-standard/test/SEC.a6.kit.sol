// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, ContractTerms, Rung} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// SEC, round A6: one contract on either track, every act a plain call by whoever the test names, every figure read
/// from the views.
abstract contract SECa6Kit is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000006);
    address internal constant STRANGER = address(0x57A6);
    uint32 internal constant P_ = 10 days;
    uint32 internal constant OFFER = 3 days;
    uint32 internal constant RULING = 14 days;
    uint32 internal constant ANSWER = 7 days;
    uint32 internal constant FOLLOW = 5 days;

    Miknah internal inst;
    MiknahTerm internal tm;
    MiknahBench internal bn;
    bytes32 internal id;
    address[] internal members;
    bytes32[] internal words;
    uint256 internal broughtByPaying;
    uint256 internal broughtByServing;

    function _pool(uint256 n) internal {
        delete members;
        delete words;
        for (uint256 i = 0; i < n; i++) {
            members.push(address(uint160((0xA6 << 152) + 1 + i)));
            words.push(WORD);
        }
    }

    /// The serving side's type for the unpaid dues (all of them; those and the notice), and the paying side's against
    /// the bond (half; the whole). The default rungs are the first ones.
    function _twoTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("a6 dues"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 0);
        b[2] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("a6 failure"), 1, b);
    }

    function _shape(ContractTerms memory t) internal pure {
        (t.offer.period, t.offer.dueOffset) = (P_, 2 days);
        (t.offer.responseWindow, t.offer.followUpWindow) = (ANSWER, FOLLOW);
        (t.offer.depositPeriods, t.offer.bond) = (5, 200 ether);
        t.offer.claimTypes = _twoTypes();
    }

    function _q6(bool auto_) internal view returns (Q memory q) {
        q = defaultQuote(auto_);
        (q.offerWindow, q.rulingWindow, q.premiumBps) = (OFFER, RULING, 1000);
        (q.feeMin, q.feeMax) = (10 ether, 10 ether);
    }

    /// A contract of this round's shape: `guild` picks the panel of `members` as the guild recorded it with no router,
    /// or the named judge.
    function _begin(bool guild, bool auto_) internal {
        bytes memory quote = encodeQuote(_q6(auto_));
        ContractTerms memory t;
        if (guild) {
            bytes32 standard = logic.PROXY_CODEHASH();
            vm.prank(GUILD, GUILD);
            pbook.engage(standard, members, words, keccak256("roster"), type(uint64).max, address(0));
            vm.roll(vm.getBlockNumber() + 1);
            t = guildTerms(GUILD, WORD, quote);
        } else {
            t = namedTerms(JUDGE_A, quote);
        }
        _shape(t);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (uint256 p, uint256 s) = (tok.balanceOf(PAYING), tok.balanceOf(SERVING));
        inst.init(t, quote, servingSig(t), payingSig(t), guild ? members : new address[](0), guild ? words : new bytes32[](0));
        (broughtByPaying, broughtByServing) = (p - tok.balanceOf(PAYING), s - tok.balanceOf(SERVING));
    }

    // ---- acts ----

    function _as(address who, bytes memory data) internal returns (bool ok, bytes memory ret) {
        vm.prank(who, who);
        (ok, ret) = address(inst).call(data);
    }

    function _must(address who, bytes memory data, string memory what) internal returns (bytes memory ret) {
        bool ok;
        (ok, ret) = _as(who, data);
        if (!ok) emit log_named_bytes(what, ret);
        require(ok, what);
    }

    function _refused(address who, bytes memory data, bytes4 err, string memory what) internal {
        (bool ok, bytes memory ret) = _as(who, data);
        assertFalse(ok, what);
        assertEq(ret.length >= 4 ? bytes4(ret) : bytes4(0), err, what);
    }

    function _side(uint8 s) internal view returns (address) {
        return s == 0 ? SERVING : PAYING;
    }

    function _fileData(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return bn.status();
    }

    function _judge(uint64 seat) internal view returns (address) {
        return inst.seatOf(id, seat).judge;
    }

    function _drawData() internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.redraw, (members, words));
    }

    function _resignData(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.resign, (id, seat, sha256(RESIGNATION), RESIGNATION));
    }

    function _ruleData(uint64 seat, uint64 r) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.rule, (id, seat, sha256(ENTRY), r, ENTRY, ""));
    }

    function _next() internal {
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _word(uint8 by, bytes32 structHash) internal view returns (bytes memory) {
        return sign(by == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), structHash));
    }

    function _releaseHash() internal pure returns (bytes32) {
        return keccak256(abi.encode(keccak256("Release()")));
    }

    // ---- the ledger ----

    function _ledger() internal view returns (uint256 v) {
        MiknahStore.Escrow memory e = bn.escrow();
        v = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing;
        v += e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    function _solvent(string memory what) internal view {
        require(tok.balanceOf(address(inst)) == _ledger(), what);
    }
}
