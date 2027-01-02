// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Test.sol";
import {AdvA5Kit} from "./ADV.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Item} from "../src/interfaces.sol";

/// ADV seat, round A5, script 6: where every unit of a contract goes. Everybody plays for himself or with anybody:
/// the two sides, the judges of a named track or a guild's, strangers. Links with items of every kind, claims of
/// four random ladders, settlements at any sum, keys handed on, the judge leaving or silent, the draw. Each pull is
/// held against the paper consented to for that act; the whole against the papers at the end (`_audit`).
contract AdvA5Money is AdvA5Kit {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    address internal constant J3 = address(uint160(0x001000000000000000000000000000000000000A03));
    uint256 internal rnd;
    bool internal guild_;
    address[] internal members;
    bytes32[] internal words;
    bytes32 internal constant T_PULLED = keccak256("Pulled(address,address,address,address,uint256)");
    uint256 internal pulledS;
    uint256 internal pulledP;
    // what the act at hand may pull
    uint256 internal mayS;
    uint256 internal mayP;
    bool internal exact;
    uint256[30] internal reach;

    function setUp() public {
        setUpBase();
        members.push(J1);
        members.push(J2);
        members.push(J3);
        for (uint256 i = 0; i < 3; i++) words.push(WORD);
        bytes32 th = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(th, members, words, keccak256("roster"), type(uint64).max, address(0));
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "money")));
        return n == 0 ? 0 : rnd % n;
    }

    function _wealthJ() internal view override returns (uint256) {
        return tok.balanceOf(JUDGE_A) + tok.balanceOf(J1) + tok.balanceOf(J2) + tok.balanceOf(J3);
    }

    function _draws() internal override {
        address[4] memory js = [JUDGE_A, J1, J2, J3];
        for (uint256 i = 0; i < 4; i++) {
            (, uint256 c) = inst.accountOf(js[i], address(tok));
            if (c != 0) _must(js[i], abi.encodeCall(Miknah.withdraw, (address(tok), js[i], js[i])), "a judge draws");
        }
    }

    // ---- the contract ----

    function _rungOf(uint8 side) internal returns (Rung memory g) {
        g.feeBearer = uint8(_r(2));
        if (_r(3) == 0) g.fixed_ = 1 + _r(50 ether);
        if (_r(4) == 0) g.periods = uint32(1 + _r(2));
        if (_r(4) == 0) g.escrowBps = uint16(1 + _r(10000));
        if (side == 0) {
            if (_r(3) != 0) g.unpaidBps = _r(3) == 0 ? uint16(1 + _r(10000)) : 10000;
            if (_r(3) == 0) g.noticeBps = uint16(1 + _r(10000));
        } else if (adv_ && _r(2) == 0) {
            g.prepaidBps = _r(3) == 0 ? uint16(1 + _r(10000)) : 10000;
        }
        if (g.fixed_ == 0 && g.periods == 0 && g.escrowBps == 0 && g.unpaidBps == 0 && g.noticeBps == 0 && g.prepaidBps == 0) {
            g.fixed_ = 1 + _r(3 ether);
        }
    }

    function _types() internal returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        for (uint256 i = 0; i < 4; i++) {
            Rung[] memory l = new Rung[](2 + _r(3));
            l[0].feeBearer = uint8(_r(2));
            for (uint256 k = 1; k < l.length; k++) l[k] = _rungOf(uint8(i / 2));
            cts[i] = ClaimType(uint8(i / 2), uint32(1 + _r(40 days)), keccak256(abi.encode("class", i)), uint8(_r(l.length)), l);
        }
    }

    function _open() internal {
        fundBoth();
        guild_ = _r(2) == 0;
        adv_ = _r(2) == 0;
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.rulingWindow) = (uint16([0, 100, 1000, 9999][_r(4)]), uint32(1 days + _r(9 days)));
        (q.feeFixed, q.feeBps) = (_r(5 ether), uint16(_r(3000)));
        (q.feeMin, q.feeMax) = (_r(2) * 3 ether, _r(2) * 60 ether);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guild_ ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, uint32(_r(4 days)), adv_);
        (t.offer.depositPeriods, t.offer.bond) = (uint32(1 + _r(6)), 1 + _r(500 ether));
        (t.offer.servingRowBy, t.offer.notice) = (uint8(_r(2)), uint32(1 + _r(3)));
        (t.offer.responseWindow, t.offer.followUpWindow) = (uint32(1 days + _r(9 days)), uint32(1 days + _r(9 days)));
        (t.offer.claimTypes, t.offer.fee) = (_types(), 1 + _r(200 ether));
        _papers(t, q);
        _count0();
        this.openX(t, quote);
        if (guild_) _draw();
    }

    function openX(ContractTerms memory t, bytes memory quote) external {
        if (!guild_) {
            _begin(t, quote);
            return;
        }
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        (tm, bn) = (MiknahTerm(address(inst)), MiknahBench(address(inst)));
        (headH, seq) = (t.offer.termsHash, 0);
        (pk[0], pk[1]) = (SERVING_PK, PAYING_PK);
    }

    function _draw() internal {
        vm.roll(vm.getBlockNumber() + 1);
        _as(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
    }

    function _drawIfAny() internal override {
        if (bn.status().pendingDraw) _draw();
    }

    // ---- the pulls of one act against its paper ----

    function _readPulls() internal {
        (pulledS, pulledP) = (0, 0);
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].emitter != address(logic) || l[i].topics[0] != T_PULLED) continue;
            address fund = address(uint160(uint256(l[i].topics[2])));
            (, address to, uint256 v) = abi.decode(l[i].data, (address, address, uint256));
            require(to == address(inst), "to the instance alone");
            if (fund == _s()) pulledS += v;
            else if (fund == _p()) pulledP += v;
            else revert("a fund the papers do not name");
        }
    }

    function _judgeStands() internal view returns (bool) {
        MiknahStore.Status memory s = bn.status();
        return s.standing != 0 && inst.seatOf(id, s.standing - 1).accepted != 0;
    }

    // ---- the moves ----

    function _link() internal {
        uint256 keep = bn.escrow().deposit + bn.escrow().reserve + (rowBy == 0 ? 2 : 1) * bn.escrow().lf;
        uint256 keepS = bn.escrow().bond + (rowBy == 1 ? bn.escrow().lf : 0);
        _newLink(uint32(1 + _r(6)), int256(_r(3) * 7 ether), 1 + _r(500 ether), uint32(1 + _r(4)));
        uint256 k = 1 + _r(3);
        for (uint256 i = 0; i < k; i++) {
            uint256 f = _r(4);
            int256 v = int256(1 + _r(90 ether));
            if (f == 0) _item(_r(2) == 0 ? v : -v, 0, 0, uint64(_r(2) == 0 ? 0 : vm.getBlockTimestamp() + _r(60 days)));
            else if (f == 1) _item(v, 2, uint32(1 days + _r(40 days)), 0);
            else _item(_r(2) == 0 ? v : -v, 1, 0, 0);
        }
        int256 before = onceNet;
        (bool ok,) = _register();
        if (!ok) return;
        reach[2]++;
        _linkLanded();
        this.linkMayX(keep, keepS, onceNet - before);
    }

    function linkMayX(uint256 keep, uint256 keepS, int256 once) external {
        uint256 lf = _paperFee(depNow > bondNow ? depNow : bondNow);
        uint256 res = lk.depositPeriods * _countedNow() * qt.premiumBps / 10000;
        int256 inP = int256(depNow + res + (rowBy == 0 ? 2 : 1) * lf) - int256(keep) + (once > 0 ? once : int256(0));
        int256 inS = int256(bondNow + (rowBy == 1 ? lf : 0)) - int256(keepS) - (once < 0 ? once : int256(0));
        (mayP, mayS, exact) = (inP > 0 ? uint256(inP) : 0, inS > 0 ? uint256(inS) : 0, true);
    }

    function _demand(uint64 c) internal view returns (uint256) {
        return c < bn.status().claims ? bn.claimOf(c).demand : 0;
    }

    function _side(uint64 c) internal view returns (uint8) {
        return c < bn.status().claims ? ladders[bn.claimOf(c).ctype].claimant : 0;
    }

    function _payNow() internal {
        uint64 n = bn.status().settled;
        uint256 d = _paperDues(n);
        bool j = _judgeStands();
        (bool ok,) = _as(_p(), abi.encodeCall(MiknahTerm.pay, (n)));
        if (!ok) return;
        reach[0]++;
        (mayP, exact) = (d + (j ? d * qt.premiumBps / 10000 : 0), true);
    }

    function _claimMove(uint256 k, uint64 c) internal {
        uint8 side = _side(c);
        uint256 dem = _demand(c);
        bool ok;
        if (k == 0) (ok,) = _as(side == 0 ? _p() : _s(), abi.encodeCall(MiknahTerm.contest, (c, "")));
        else if (k == 1) (ok,) = _as(side == 0 ? _s() : _p(), abi.encodeCall(MiknahTerm.followUp, (c, "")));
        else (ok,) = _as(side == 0 ? _p() : _s(), abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        if (!ok) return;
        reach[3 + k]++;
        uint256 v = k == 2 ? dem : _paperFee(dem);
        if ((k == 1) == (side == 0)) mayS = v;
        else mayP = v;
    }

    function _seatMove(uint256 k) internal {
        MiknahStore.Status memory s = bn.status();
        if (s.seats == 0) return;
        uint64 seat = uint64(_r(s.seats));
        // a ruling looks for a seat that waits for one
        for (uint64 i = 0; k == 0 && i < s.seats && inst.seatOf(id, seat).state != 1; i++) seat = uint64((seat + 1) % s.seats);
        address j = inst.seatOf(id, seat).judge;
        bool ok;
        if (k == 0) ok = _ruleOn(j, seat, uint64(_r(3)));
        else if (k == 1) (ok,) = _resign(j, seat);
        else (ok,) = _as(STRANGER, abi.encodeCall(Miknah.advance, (id, seat)));
        if (ok) reach[6 + k]++;
    }

    function _endMove(uint256 k) internal {
        bool ok;
        if (k == 0) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.terminate, (0, "")));
        if (k == 1) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")));
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        if (k == 2) (ok,) = _as(_r(2) == 0 ? _s() : _p(), abi.encodeCall(MiknahTerm.release, (_word(0, h), _word(1, h))));
        if (k > 2) (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        if (ok) reach[9 + (k > 3 ? 3 : k)]++;
    }

    function _file() internal {
        uint8 ty = uint8(_r(4));
        (bool ok,) = _as(ty < 2 ? _s() : _p(), _fileData(ty, uint8(1 + _r(3))));
        if (ok) reach[13]++;
    }

    function _someClaim() internal returns (uint64) {
        return uint64(_r(bn.status().claims));
    }

    function _step() internal {
        (mayS, mayP, exact) = (0, 0, false);
        vm.recordLogs();
        uint256 k = _r(24);
        if (k < 4) _payNow();
        else if (k == 4) reach[1] += _creditBy(STRANGER) ? 1 : 0;
        else if (k == 5) _link();
        else if (k == 6) _claimMove(0, _someClaim());
        else if (k == 7 || k == 8) _file();
        else if (k < 13) _claimMove(k == 12 ? 1 : k - 9, _someClaim());
        else if (k == 13) _settleSome();
        else if (k == 14 || k == 15) _seatMove(0);
        else if (k == 16 && _r(5) == 0) _seatMove(1);
        else if (k == 17) _seatMove(2);
        else if (k == 18 && _r(4) == 0) _endMove(_r(4));
        else if (k == 19) _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (uint64(_r(4)))));
        else if (k == 20 && _r(3) == 0 && _move(uint8(_r(2)))) reach[14]++;
        else if (k == 21) _draw();
        else if (k > 21) vm.warp(vm.getBlockTimestamp() + 1 + _r(4 days));
        _readPulls();
        if (exact) {
            assertEq(pulledP, mayP, "the paying side's money, to the unit");
            assertEq(pulledS, mayS, "the serving side's money, to the unit");
        } else {
            assertLe(pulledP, mayP, "the paying side's fund is asked for no more than its paper");
            assertLe(pulledS, mayS, "the serving side's fund is asked for no more than its paper");
        }
    }

    function _settleSome() internal {
        uint64 c = _someClaim();
        uint256 dem = _demand(c);
        if (_settleAt(c, dem < 1e40 ? _r(dem + 1) : 0, _r(2) == 0 ? _s() : _p())) reach[15]++;
    }

    function _play(uint256 seed) internal {
        rnd = seed;
        _open();
        for (uint256 i = 0; i < 80 && bn.status().phase == 2; i++) this.stepX();
        if (bn.status().pendingDraw) _draw();
        this.finishX();
        this.auditX();
    }

    function stepX() external {
        _step();
    }

    function finishX() external {
        if (bn.status().phase == 2) _finish();
        else _drain();
    }

    function auditX() external view {
        _audit();
    }

    function testFuzz_A5_whereTheMoneyGoes(uint256 seed) public {
        _play(seed);
    }

    function test_A5_moneyReach() public {
        uint256[30] memory sum;
        for (uint256 i = 0; i < 80; i++) {
            uint256 snap = vm.snapshotState();
            delete reach;
            _play(uint256(keccak256(abi.encode("money", i))));
            uint256[30] memory r = reach;
            vm.revertToStateAndDelete(snap);
            for (uint256 k = 0; k < 16; k++) sum[k] += r[k];
        }
        string[16] memory n = [
            "pay", "credit", "register", "contest", "followUp", "respondPay", "rule", "resign", "advance", "notice S",
            "notice P", "release, both", "release, due", "file", "key moved", "settle"
        ];
        for (uint256 k = 0; k < 16; k++) emit log_named_uint(n[k], sum[k]);
        assertTrue(sum[0] > 50 && sum[2] > 20 && sum[6] > 5 && sum[15] > 10 && sum[7] > 5);
    }
}
