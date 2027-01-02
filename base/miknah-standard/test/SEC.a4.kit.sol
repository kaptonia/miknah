// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, ClaimType, Candidate, Rung, Item, Amendment} from "../src/interfaces.sol";

/// SEC, round A4: one contract at a time, its chain of amendments, and beside it what each of its periods costs,
/// written from the standard's s7 alone: the base dues of a period are what the last amendment registered before
/// the period began left (the terms' fee before any), and a unit of an own-period item falls in the period that
/// holds the second it falls due at. Periods and units are counted one by one; none of the store's formulas is
/// here.
abstract contract SECa4Kit is MiknahBase {
    uint256 internal constant MAXW = type(uint256).max;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);

    struct Cfg {
        uint32 period;
        uint32 dueOffset;
        uint256 fee;
        uint32 depositPeriods;
        int256 depositExtra;
        uint256 bond;
        bool adv;
        uint8 rowBy;
        uint16 premium;
        uint256 cap;
        bool auto_;
    }

    Cfg internal cfg;
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal headH;
    uint32 internal seq;
    uint256 internal t0;
    uint256 internal sPk;
    uint256 internal pPk;
    bytes32 internal EH;
    bytes32 internal RH;

    // the count: the period each change of the base dues starts in, and its value; the own-period items
    uint256[] internal cFrom;
    uint256[] internal cDues;
    uint256[] internal oAmount;
    uint256[] internal oPeriod;
    uint256[] internal oStart;

    function _kit() internal {
        setUpBase();
        (EH, RH) = (sha256(ENTRY), sha256(RESIGNATION));
        (sPk, pPk) = (SERVING_PK, PAYING_PK);
        cfg = Cfg(PERIOD, 5 days, 100 ether, 3, 5000 ether, 5000 ether, false, 0, 100, 0, true);
    }

    // ---- opening ----

    /// The default types, or, for payment in advance, a paying side's type that takes the prepaid part.
    function _types() internal view virtual returns (ClaimType[] memory c) {
        c = defaultClaimTypes();
        if (cfg.adv) c[1].ladder[1] = rung(0, 0, 0, 0, 10000, 0, 1);
    }

    function _terms(bytes memory quote) internal returns (ContractTerms memory t) {
        t = namedTerms(JUDGE_A, quote);
        t.offer.fee = cfg.fee;
        t.offer.period = cfg.period;
        t.offer.dueOffset = cfg.dueOffset;
        t.offer.depositPeriods = cfg.depositPeriods;
        t.offer.depositExtra = cfg.depositExtra;
        t.offer.bond = cfg.bond;
        t.offer.inAdvance = cfg.adv;
        t.offer.servingRowBy = cfg.rowBy;
        t.offer.claimTypes = _types();
    }

    function _quote() internal view returns (bytes memory) {
        Q memory q = defaultQuote(cfg.auto_);
        q.premiumBps = cfg.premium;
        q.amountCap = cfg.cap;
        return encodeQuote(q);
    }

    function _open() internal {
        fundBoth();
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        (inst, id) = open(t, quote);
        _began();
    }

    function _began() internal {
        headH = keccak256("terms document");
        seq = 0;
        t0 = vm.getBlockTimestamp();
        delete cFrom;
        delete cDues;
        delete oAmount;
        delete oPeriod;
        delete oStart;
        cFrom.push(0);
        cDues.push(cfg.fee);
    }

    // ---- the clock ----

    function _now() internal view returns (uint256) {
        return vm.getBlockTimestamp();
    }

    /// `off` seconds into period `n`.
    function _at(uint256 n, uint256 off) internal {
        vm.warp(t0 + n * cfg.period + off);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _running() internal view returns (uint256) {
        return (_now() - t0) / cfg.period;
    }

    // ---- the count (s7) ----

    function _cost(uint256 n) internal view returns (uint256 v) {
        for (uint256 i = 0; i < cFrom.length; i++) if (cFrom[i] <= n) v = cDues[i];
        uint256 a = t0 + n * cfg.period;
        uint256 b = a + cfg.period;
        for (uint256 j = 0; j < oAmount.length; j++) {
            for (uint256 s = oStart[j] + (cfg.adv ? 0 : oPeriod[j]); s <= b; s += oPeriod[j]) {
                // in advance a unit is due at the first second of its own period, in arrears at the end of it
                if (cfg.adv ? (s >= a && s < b) : (s > a && s <= b)) v += oAmount[j];
            }
        }
    }

    function _cost(uint256 a, uint256 b) internal view returns (uint256 v) {
        for (uint256 n = a; n <= b; n++) v += _cost(n);
    }

    // ---- amendments ----

    /// The next link: the base dues moved by `delta`, an own-period item, a one-time sum, each where nonzero.
    function _linkOf(int256 delta, uint256 ownAmount, uint32 ownPeriod, int256 once, uint64 onceAt) internal view returns (Amendment memory a) {
        uint256 n = (delta != 0 ? 1 : 0) + (ownAmount != 0 ? 1 : 0) + (once != 0 ? 1 : 0);
        a.items = new Item[](n);
        n = 0;
        if (delta != 0) a.items[n++] = Item(delta, 1, 0, 0);
        if (ownAmount != 0) a.items[n++] = Item(int256(ownAmount), 2, ownPeriod, 0);
        if (once != 0) a.items[n++] = Item(once, 0, 0, onceAt);
        a.prev = headH;
        a.seq = seq + 1;
        a.depositPeriods = cfg.depositPeriods;
        a.depositExtra = cfg.depositExtra;
        a.bond = cfg.bond;
        a.notice = 1;
        a.amendmentHash = keccak256(abi.encode("SEC a4", inst, seq + 1));
    }

    function _slots(Amendment memory a) internal view returns (bytes memory x, bytes memory y) {
        bytes32 dg = verifier.digest(address(inst), verifier.hashAmendment(a));
        return (sign(sPk, dg), sign(pPk, dg));
    }

    function _register(Amendment memory a) internal {
        (bytes memory x, bytes memory y) = _slots(a);
        vm.prank(STRANGER);
        term(inst).register(a, x, y);
        _count(a);
    }

    /// The count after a link that was taken.
    function _count(Amendment memory a) internal {
        (headH, seq) = (a.amendmentHash, a.seq);
        uint256 v = cDues[cDues.length - 1];
        uint256 from = _running() + 1;
        for (uint256 i = 0; i < a.items.length; i++) {
            if (a.items[i].form == 1) v = uint256(int256(v) + a.items[i].amount);
            if (a.items[i].form == 2) {
                oAmount.push(uint256(a.items[i].amount));
                oPeriod.push(a.items[i].period);
                oStart.push(t0 + from * cfg.period);
            }
        }
        if (v != cDues[cDues.length - 1]) {
            cFrom.push(from);
            cDues.push(v);
        }
    }

    function _link(int256 delta) internal {
        _register(_linkOf(delta, 0, 0, 0, 0));
    }

    function _own(uint256 amount, uint32 p) internal {
        _register(_linkOf(0, amount, p, 0, 0));
    }

    // ---- acts ----

    function _file(uint8 ctype, uint8 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ctype, r);
        vm.prank(ctype == 0 ? vm.addr(sPk) : vm.addr(pPk));
        term(inst).fileClaim(ty, rg, sg);
    }

    function _pay(uint64 n) internal {
        vm.prank(vm.addr(pPk));
        term(inst).pay(n);
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(inst)).status();
    }

    function _es() internal view returns (MiknahStore.Escrow memory) {
        return MiknahBench(address(inst)).escrow();
    }

    function _cl(uint64 c) internal view returns (MiknahStore.Claim memory) {
        return MiknahBench(address(inst)).claimOf(c);
    }

    function _claimable() internal view returns (uint256 c) {
        (, c) = inst.accountOf(JUDGE_A, address(tok));
    }

    /// What the instance holds is what its ledger says.
    function _solvent() internal view {
        MiknahStore.Escrow memory e = _es();
        assertEq(
            tok.balanceOf(address(inst)),
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid,
            "the balance is the ledger"
        );
    }

    /// The last log of one event the instance emitted since the recording began.
    function _last(bytes32 topic) internal returns (bytes memory data) {
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] == topic && l[i].emitter == address(inst)) data = l[i].data;
        }
    }

    // ---- the two arrays, read slot by slot ----

    uint256 internal constant STEPS = 26;
    uint256 internal constant SUMS = 65;

    function _w(uint256 slot) internal view returns (uint256) {
        return uint256(vm.load(address(inst), bytes32(slot)));
    }

    function _step(uint256 i) internal view returns (uint256 from, uint256 dues) {
        uint256 b = uint256(keccak256(abi.encode(STEPS))) + 2 * i;
        return (uint64(_w(b)), _w(b + 1));
    }

    function _sum(uint256 i) internal view returns (uint256 lo, uint256 hi) {
        uint256 b = uint256(keccak256(abi.encode(SUMS))) + 2 * i;
        return (_w(b), _w(b + 1));
    }
}
