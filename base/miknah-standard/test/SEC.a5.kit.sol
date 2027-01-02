// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

/// SEC, round A5: one contract on the named track, every act sent as a plain call by whoever the test names, and
/// the figures of a claim read from the views alone, never from the store's own functions.
abstract contract SECa5Kit is MiknahBase {
    address internal constant STRANGER = address(0x57A6);
    uint256 internal constant FOREVER = type(uint256).max;

    Miknah internal inst;
    MiknahTerm internal tm;
    MiknahBench internal bn;
    bytes32 internal id;
    ContractTerms internal terms_;
    bytes32 internal headH;
    uint32 internal seq;

    struct Cfg {
        bool adv;
        uint32 depositPeriods;
        int256 depositExtra;
        uint256 bond;
        uint16 premium;
        uint8 rowBy;
        uint32 rulingWindow;
        bool auto_;
    }

    Cfg internal cfg;

    function _kit() internal {
        setUpBase();
        cfg = Cfg(false, 5, 0, 500 ether, 100, 0, 14 days, true);
    }

    /// The contract of the default fixture under `cfg`, with the claim types handed in.
    function _open(ClaimType[] memory cts) internal {
        fundBoth();
        Q memory q = defaultQuote(cfg.auto_);
        (q.premiumBps, q.rulingWindow) = (cfg.premium, cfg.rulingWindow);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.inAdvance, t.offer.depositPeriods, t.offer.depositExtra) = (cfg.adv, cfg.depositPeriods, cfg.depositExtra);
        (t.offer.bond, t.offer.servingRowBy) = (cfg.bond, cfg.rowBy);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (headH, seq) = (t.offer.termsHash, 0);
    }

    function _type(uint8 claimant, string memory name, uint8 noJudge, Rung[] memory l) internal pure returns (ClaimType memory) {
        return ClaimType(claimant, 60 days, keccak256(bytes(name)), noJudge, l);
    }

    function _two(Rung memory a) internal pure returns (Rung[] memory l) {
        l = new Rung[](2);
        l[1] = a;
    }

    function _three(Rung memory a, Rung memory b) internal pure returns (Rung[] memory l) {
        l = new Rung[](3);
        (l[1], l[2]) = (a, b);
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

    function _wait(uint256 s) internal {
        vm.warp(vm.getBlockTimestamp() + s);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _fileData(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _file(uint8 claimant, uint8 ty, uint8 rg) internal {
        _must(_side(claimant), _fileData(ty, rg), "file");
    }

    function _pay(uint64 n) internal {
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (n)), "pay");
    }

    /// The claim contested by its respondent and followed up by its claimant.
    function _joined(uint8 claimant, uint64 c) internal {
        _must(_side(1 - claimant), abi.encodeCall(MiknahTerm.contest, (c, "")), "contest");
        _must(_side(claimant), abi.encodeCall(MiknahTerm.followUp, (c, "")), "follow up");
    }

    function _rule(uint64 seat, uint64 r) internal {
        _must(JUDGE_A, abi.encodeCall(Miknah.rule, (id, seat, sha256(ENTRY), r, ENTRY, "")), "rule");
    }

    function _resign(uint64 seat) internal {
        _must(JUDGE_A, abi.encodeCall(Miknah.resign, (id, seat, sha256(RESIGNATION), RESIGNATION)), "resign");
    }

    /// The word one side gives on a settlement, for the other to land.
    function _word(uint8 by, uint64 c, uint256 amount, uint256 expiry) internal view returns (bytes memory) {
        return sign(by == 0 ? SERVING_PK : PAYING_PK, actionDigest(address(inst), settleHash(c, amount, expiry)));
    }

    /// The settlement call the side `lander` sends with the other side's word.
    function _settleData(uint8 lander, uint64 c, uint256 amount, uint256 expiry) internal view returns (bytes memory) {
        bytes memory w = _word(1 - lander, c, amount, expiry);
        return abi.encodeCall(MiknahTerm.settle, (c, amount, expiry, lander == 0 ? bytes("") : w, lander == 0 ? w : bytes("")));
    }

    /// The next link, with one item or none, under both sides' signatures, sent by a stranger. Everything else as
    /// the terms have it.
    function _linkData(int256 amount, uint8 form, uint32 per, uint64 at, uint32 notice_) internal view returns (bytes memory) {
        Amendment memory a;
        a.items = new Item[](amount == 0 ? 0 : 1);
        if (amount != 0) a.items[0] = Item(amount, form, per, at);
        (a.prev, a.seq, a.notice) = (headH, seq + 1, notice_);
        (a.depositPeriods, a.depositExtra, a.bond) = (cfg.depositPeriods, cfg.depositExtra, cfg.bond);
        a.amendmentHash = keccak256(abi.encode("SEC a5", id, seq + 1));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        return abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d)));
    }

    function _link(int256 amount, uint8 form, uint32 per, uint64 at, uint32 notice_) internal {
        _must(STRANGER, _linkData(amount, form, per, at, notice_), "register");
        seq++;
        headH = keccak256(abi.encode("SEC a5", id, seq));
    }

    // ---- what each side has ----

    function _servingHas() internal view returns (uint256) {
        return tok.balanceOf(SERVING_PAYOUT) + inst.owed(SERVING_PAYOUT, address(tok));
    }

    function _payingHas() internal view returns (uint256) {
        return tok.balanceOf(PAYING) + inst.owed(PAYING, address(tok));
    }

    function _judgeHas() internal view returns (uint256 c) {
        (, c) = inst.accountOf(JUDGE_A, address(tok));
    }

    /// What the instance holds is what its ledger says, one part after another.
    function _solvent() internal view {
        assertEq(tok.balanceOf(address(inst)), _ledger(), "the balance is the ledger");
    }

    function _ledger() internal view returns (uint256 v) {
        MiknahStore.Escrow memory e = bn.escrow();
        v = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing;
        v += e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    // ---- the measure of a rung, from the text of s8 and the views ----

    /// The six parts of s8's table on the state of this moment, on figures of ordinary size.
    function _measure(uint64 claim, uint256 r) internal view returns (uint256 v) {
        MiknahStore.Claim memory c = bn.claimOf(claim);
        (uint8 claimant,,,,, Rung[] memory l) = bn.typeOf(c.ctype);
        Rung memory g = l[r];
        v = (_left() * g.unpaidBps) / 10000;
        (,,, uint256 counted, uint32 notice_) = bn.head();
        v += (counted * notice_ * g.noticeBps) / 10000 + counted * g.periods;
        MiknahStore.Escrow memory e = bn.escrow();
        v += ((claimant == 0 ? e.depositTarget : e.bondTarget) * g.escrowBps) / 10000;
        v += (_ahead() * g.prepaidBps) / 10000 + g.fixed_;
    }

    /// The dues of the periods through the last that stand unsettled, one period at a time.
    function _left() internal view returns (uint256 v) {
        MiknahStore.Status memory s = bn.status();
        for (uint64 n = s.settled; n <= s.lastPeriod; n++) {
            (uint256 d,,) = bn.dueOf(n);
            v += d;
        }
    }

    /// The dues of the last period, where they were paid ahead and the term stopped inside it. Whether a claim has
    /// counted them once already no view tells: the word is read from the store.
    function _ahead() internal view returns (uint256 d) {
        MiknahStore.Status memory s = bn.status();
        if (!cfg.adv || s.paidThrough <= s.lastPeriod || _countedOnce()) return 0;
        if (s.tStop >= uint256(s.t0) + (uint256(s.lastPeriod) + 1) * PERIOD) return 0;
        (d,,) = bn.dueOf(s.lastPeriod);
    }

    /// `prepaidDone`: slot 42, the byte after `settled` and `paidThrough`.
    function _countedOnce() internal view returns (bool) {
        return (uint256(vm.load(address(inst), bytes32(uint256(42)))) >> 128) & 1 != 0;
    }
}
