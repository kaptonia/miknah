// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Test.sol";
import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Item, Candidate} from "../src/interfaces.sol";

/// ADV seat, round A6, script 7: up to four contracts between three keys, each serving in one and paying in another,
/// with funds, payouts, the token, a guild and five judges in common, their records handed on along the way. Every
/// call is written down. Then the world is played again once for each contract, with its own calls and the moves of
/// the records and nothing else: every answer, every unit and every word of state must come out the same, so that no
/// contract gives another anything or takes anything from it.
contract AdvA6World is AdvA6Kit {
    address internal constant OUT = address(0xF00D); // a fund bound to two of the keys
    address internal constant PLACE = address(0x9ACE); // a payout two sides share
    bytes32 internal constant T_TRANSFER = keccak256("Transfer(address,address,uint256)");
    bytes32 internal constant T_PULLED = keccak256("Pulled(address,address,address,address,uint256)");
    uint8 internal constant ALL = 255;
    uint256 internal constant JAY = 0xC0DE0A6A;

    struct Call {
        uint8 on; // the contract it is done on; ALL for a move of a record or a panel
        address who;
        address to;
        bytes data;
        uint256 mint; // tokens a stranger brings in the same breath
        uint256 at;
        uint256 blk;
        bool ok;
        bytes32 ret;
    }

    Call[] internal log_;
    uint256 internal rnd;
    uint256[3] internal keys = [uint256(0xA6101), 0xA6102, 0xA6103];
    uint256[3] internal next = [uint256(0xA6201), 0xA6202, 0xA6203];
    bool[3] internal gone;
    bool internal jGone; // the named judge's record has moved
    address[2][4] internal ends; // the recorded keys of each contract
    mapping(uint256 => mapping(address => int256)) internal net; // by contract and address
    mapping(uint256 => mapping(address => uint256)) internal drawn; // what each contract has pulled from each fund
    uint256[24] internal reach;
    bool internal scarce;
    uint256 internal shorts;

    function setUp() public {
        _setUpKit(address(0));
        for (uint256 k = 0; k < 3; k++) {
            _purse(keys[k], 1e30);
            _purse(next[k], 1e30);
        }
        tok.mint(OUT, 1e30);
        vm.startPrank(OUT);
        tok.approve(address(logic), type(uint256).max);
        logic.acceptFunding(vm.addr(keys[0]));
        logic.acceptFunding(vm.addr(keys[1]));
        vm.stopPrank();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "world")));
        return n == 0 ? 0 : rnd % n;
    }

    function _pk(uint256 k) internal view returns (uint256) {
        return gone[k] ? next[k] : keys[k];
    }

    // ---- one call, written down ----

    function _do(uint8 on, address who, address to, bytes memory data, uint256 mint) internal returns (bool ok) {
        Call memory c = Call(on, who, to, data, mint, vm.getBlockTimestamp(), vm.getBlockNumber(), false, 0);
        (c.ok, c.ret) = this.callX(c);
        log_.push(c);
        return c.ok;
    }

    function callX(Call memory c) external returns (bool ok, bytes32 h) {
        if (vm.getBlockTimestamp() != c.at) vm.warp(c.at);
        if (vm.getBlockNumber() != c.blk) vm.roll(c.blk);
        if (c.mint != 0) {
            tok.mint(c.to, c.mint);
            net[c.on][address(0)] -= int256(c.mint);
        }
        vm.recordLogs();
        vm.prank(c.who, c.who);
        bytes memory ret;
        (ok, ret) = c.to.call(c.data);
        h = keccak256(ret);
        _flows(c.on, c.to);
        if (!ok && scarce && c.on != ALL) this.shortX(c, ret);
    }

    /// Every token that moved in a call on contract `on` moved into it or out of it, and every pull was its own.
    function _flows(uint8 on, address to) internal {
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] == T_TRANSFER) {
                address from = address(uint160(uint256(l[i].topics[1])));
                address into = address(uint160(uint256(l[i].topics[2])));
                uint256 v = abi.decode(l[i].data, (uint256));
                require(on != ALL && (from == to || into == to), "a unit moved past the contract in hand");
                net[on][from] -= int256(v);
                net[on][into] += int256(v);
            } else if (l[i].topics[0] == T_PULLED) {
                address key = address(uint160(uint256(l[i].topics[1])));
                address fund = address(uint160(uint256(l[i].topics[2])));
                (, address inst, uint256 v) = abi.decode(l[i].data, (address, address, uint256));
                require(inst == to && (key == ends[on][0] || key == ends[on][1]), "a key of the contract in hand");
                drawn[on][fund] += v;
            }
        }
    }

    /// Where money is short: the refusal is of the pull and of nothing else, and with money the act is taken.
    function shortX(Call memory c, bytes memory ret) external {
        bool pull = _err(ret) == MiknahStore.TransferFailed.selector;
        uint256 snap = vm.snapshotState();
        for (uint256 k = 0; k < 3; k++) {
            tok.mint(vm.addr(keys[k]), 1e30);
            tok.mint(vm.addr(next[k]), 1e30);
        }
        tok.mint(OUT, 1e30);
        vm.prank(c.who, c.who);
        (bool ok, bytes memory again) = c.to.call(c.data);
        vm.revertToStateAndDelete(snap);
        assertEq(ok, pull, "money turns a refused pull and no other refusal");
        if (!pull) assertEq(again, ret);
        else shorts++;
    }

    // ---- the contracts ----

    function _types() internal returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        for (uint256 i = 0; i < 4; i++) {
            Rung[] memory l = new Rung[](3);
            l[0].feeBearer = uint8(_r(2));
            for (uint256 k = 1; k < 3; k++) {
                (l[k].feeBearer, l[k].fixed_) = (uint8(_r(2)), 1 + _r(70 ether));
                if (i < 2 && _r(4) != 0) l[k].unpaidBps = _r(3) == 0 ? uint16(1 + _r(10000)) : 10000;
                if (i < 2 && _r(3) == 0) l[k].noticeBps = uint16(1 + _r(10000));
                if (_r(3) == 0) l[k].escrowBps = uint16(1 + _r(10000));
                if (_r(4) == 0) l[k].periods = uint32(1 + _r(3));
            }
            cts[i] = ClaimType(uint8(i / 2), uint32(1 + _r(30 days)), keccak256(abi.encode("type", i)), uint8(_r(3)), l);
        }
    }

    function openX(uint8 n) external {
        uint256 s = _r(3);
        uint256 p = (s + 1 + _r(2)) % 3;
        Q memory q = defaultQuote(_r(3) != 0);
        (q.premiumBps, q.rulingWindow) = (uint16([0, 100, 1000][_r(3)]), uint32(1 days + _r(9 days)));
        (q.feeBps, q.feeMin, q.feeMax) = (uint16(_r(3000)), _r(2) * 3 ether, _r(2) * 60 ether);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = _r(2) == 0 ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        (address sk, address pk) = (vm.addr(_pk(s)), vm.addr(_pk(p)));
        (t.offer.servingKey, t.payingKey) = (sk, pk);
        // the shared fund is bound to the first keys of the first two records alone
        t.offer.servingFund = s < 2 && !gone[s] && _r(2) == 0 ? OUT : sk;
        t.payingFund = p < 2 && !gone[p] && _r(2) == 0 ? OUT : pk;
        t.offer.servingPayout = _r(3) == 0 ? PLACE : sk;
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, uint32(_r(4 days)), _r(2) == 0);
        (t.offer.depositPeriods, t.offer.bond) = (uint32(1 + _r(5)), 1 + _r(400 ether));
        (t.offer.servingRowBy, t.offer.notice) = (uint8(_r(2)), uint32(1 + _r(2)));
        (t.offer.responseWindow, t.offer.followUpWindow) = (uint32(1 days + _r(9 days)), uint32(1 days + _r(9 days)));
        (t.offer.claimTypes, t.offer.fee) = (_types(), 1 + _r(200 ether));
        this.landX(n, t, quote, s, p);
    }

    function landX(uint8 n, ContractTerms memory t, bytes memory quote, uint256 s, uint256 p) external {
        (bytes32 cid,) = contractIdOf(t);
        address inst = instanceOf(t);
        ends[n] = [t.offer.servingKey, t.payingKey];
        cases.push(Case(Miknah(inst), cid, t.offer.termsHash, 0, s, p, t.offer.candidates[0].guild != address(0)));
        _do(n, STRANGER, DEPLOYER, abi.encodePacked(cid, proxyInitcode()), 0);
        bool ok = _do(n, STRANGER, inst, _initData(t, quote, _pk(s), _pk(p)), 0);
        require(ok || scarce, "init");
        if (!ok) cases[n].id = 0; // money was short: this one never opened
    }

    // in this world a case keeps the number of each side's record, not its key
    function _ks(uint256 i) internal view returns (uint256) {
        return _pk(cases[i].spk);
    }

    function _kp(uint256 i) internal view returns (uint256) {
        return _pk(cases[i].ppk);
    }

    function _on(uint8 i, address who, bytes memory data, uint256 slot) internal returns (bool ok) {
        ok = _do(i, who, address(cases[i].inst), data, 0);
        if (ok) reach[slot]++;
    }

    function _jcur(address j) internal view returns (address) {
        return jGone && j == JUDGE_A ? vm.addr(JAY) : j;
    }

    // ---- the acts ----

    function _step(uint8 i) internal {
        MiknahStore.Status memory s = _st(i);
        uint256 k = _r(28);
        (address S, address P) = (vm.addr(_ks(i)), vm.addr(_kp(i)));
        if (s.phase == 1 || s.pendingDraw || (s.standing != 0 && _standing(i) == address(0) && _r(2) == 0)) return _seating(i, s);
        if (s.openClaims != 0 && _r(2) == 0) k = 10;
        if (k < 5) _on(i, P, abi.encodeCall(MiknahTerm.pay, (s.settled)), 0);
        else if (k == 5) _credit(i, s.settled);
        else if (k < 9) this.linkX(i);
        else if (k == 9) {
            uint8 ty = uint8(_r(4));
            _on(i, ty < 2 ? S : P, _file(ty, uint8(1 + _r(2))), 3);
        } else if (k < 18) {
            for (uint64 x = 0; x < s.claims; x++) {
                if (_bn(i).claimOf(x).step == 4) continue;
                this.claimX(i, _r(10), x);
                return;
            }
        } else if (k < 22) _seatAct(i, s, k - 2);
        else this.endX(i, k - 22);
    }

    function _seating(uint8 i, MiknahStore.Status memory s) internal {
        if (s.pendingDraw) {
            if (vm.getBlockNumber() <= s.drawBlock) vm.roll(uint256(s.drawBlock) + 1);
            _on(i, STRANGER, abi.encodeCall(Miknah.redraw, (members, words)), 13);
        } else if (s.standing != 0) {
            address j = _jcur(_seatJudge(i, s.standing - 1));
            if (_r(5) == 0) _on(i, j, abi.encodeCall(Miknah.resign, (cases[i].id, s.standing - 1, sha256(RESIGNATION), RESIGNATION)), 10);
            else _on(i, j, abi.encodeCall(Miknah.accept, (cases[i].id, s.standing - 1)), 8);
        }
    }

    function _credit(uint8 i, uint64 n) internal {
        if (_st(i).phase != 2) return;
        (uint256 d, uint256 st,) = _bn(i).dueOf(n);
        if (d + st < 1e24 && _do(i, STRANGER, address(cases[i].inst), abi.encodeCall(MiknahTerm.credit, (n)), d + st)) reach[1]++;
    }

    function linkX(uint8 i) external {
        _newLink(i, uint32(1 + _r(5)), 0, 1 + _r(400 ether), uint32(1 + _r(3)));
        uint256 f = _r(4);
        int256 v = int256(1 + _r(50 ether));
        if (f == 0) lk.items.push(Item(_r(2) == 0 ? v : -v, 0, 0, uint64(_r(2) == 0 ? 0 : vm.getBlockTimestamp() + _r(40 days))));
        else if (f == 1) lk.items.push(Item(v, 2, uint32(1 days + _r(40 days)), 0));
        else lk.items.push(Item(_r(2) == 0 ? v : -v, 1, 0, 0));
        bytes32 d = verifier.digest(address(cases[i].inst), verifier.hashAmendment(lk));
        if (_on(i, STRANGER, abi.encodeCall(MiknahTerm.register, (lk, sign(_ks(i), d), sign(_kp(i), d))), 2)) {
            (cases[i].headH, cases[i].seq) = (lk.amendmentHash, lk.seq);
        }
    }

    function claimX(uint8 i, uint256 k, uint64 c) external {
        MiknahStore.Claim memory m = _bn(i).claimOf(c);
        bool byS = m.ctype < 2;
        (address a, address b) = (vm.addr(byS ? _ks(i) : _kp(i)), vm.addr(byS ? _kp(i) : _ks(i)));
        if (k < 5 && m.step == 1) _on(i, b, abi.encodeCall(MiknahTerm.contest, (c, "")), 4);
        else if (k < 7 && m.step == 1) _on(i, b, abi.encodeCall(MiknahTerm.respondPay, (c, "")), 6);
        else if (k < 7 && m.step == 2) _on(i, a, abi.encodeCall(MiknahTerm.followUp, (c, "")), 5);
        else if (k < 7) _ruleSeat(i, m.seat);
        else if (k == 7) {
            uint256 v = m.demand < 1e24 ? _r(m.demand + 1) : 0;
            bytes32 h = settleHash(c, v, type(uint256).max);
            _on(i, a, abi.encodeCall(MiknahTerm.settle, (c, v, type(uint256).max, _word(i, _ks(i), h), _word(i, _kp(i), h))), 7);
        } else _on(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)), 12);
    }

    function _ruleSeat(uint8 i, uint32 seat) internal {
        if (seat == 0) return;
        address j = _jcur(_seatJudge(i, seat - 1));
        _on(i, j, abi.encodeCall(Miknah.rule, (cases[i].id, seat - 1, sha256(ENTRY), uint64(_r(3)), ENTRY, "")), 9);
    }

    function _seatAct(uint8 i, MiknahStore.Status memory s, uint256 k) internal {
        if (s.seats == 0) return;
        uint64 seat = uint64(_r(s.seats));
        address j = _jcur(_seatJudge(i, seat));
        if (k < 18 && _r(6) == 0) _on(i, j, abi.encodeCall(Miknah.resign, (cases[i].id, seat, sha256(RESIGNATION), RESIGNATION)), 10);
        else if (k == 18) _on(i, STRANGER, abi.encodeCall(Miknah.advance, (cases[i].id, seat)), 11);
        else if (k == 19) _on(i, j, abi.encodeCall(Miknah.withdraw, (address(tok), _seatJudge(i, seat), _seatJudge(i, seat))), 19);
    }

    function endX(uint8 i, uint256 k) external {
        (address S, address P) = (vm.addr(_ks(i)), vm.addr(_kp(i)));
        if (k == 0 && _r(3) == 0) _on(i, _r(2) == 0 ? S : P, abi.encodeCall(MiknahTerm.terminate, (1, _word(i, _kp(i), H_TERMINATE))), 14);
        else if (k == 1 && _r(8) == 0) {
            _on(i, _r(2) == 0 ? S : P, abi.encodeCall(MiknahTerm.release, (_word(i, _ks(i), H_RELEASE), _word(i, _kp(i), H_RELEASE))), 15);
        } else if (k == 2) _on(i, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), 16);
        else if (k == 3) _on(i, STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (_r(2))), 17);
        else if (k > 3) _on(i, STRANGER, abi.encodeCall(Miknah.sweep, (k == 4 ? P : PLACE, address(tok))), 18);
    }

    /// A record handed on, or the guild's panel recorded anew: nobody's contract is named.
    function _abroad() internal {
        uint256 k = _r(5);
        if (k < 3 && !gone[k]) {
            _do(ALL, vm.addr(keys[k]), SUCCESSION, abi.encodeCall(sbook.declare, (vm.addr(next[k]))), 0);
            require(_do(ALL, vm.addr(next[k]), SUCCESSION, abi.encodeCall(sbook.accede, (vm.addr(keys[k]))), 0), "accede");
            gone[k] = true;
            reach[20]++;
        } else if (k == 3 && !jGone) {
            _do(ALL, JUDGE_A, SUCCESSION, abi.encodeCall(sbook.declare, (vm.addr(JAY))), 0);
            require(_do(ALL, vm.addr(JAY), SUCCESSION, abi.encodeCall(sbook.accede, (JUDGE_A)), 0), "accede");
            jGone = true;
            reach[21]++;
        } else if (k == 4) {
            bytes32 th = logic.PROXY_CODEHASH();
            _do(ALL, GUILD, address(pbook), abi.encodeCall(pbook.engage, (th, members, words, bytes32(_r(0)), type(uint64).max, address(0))), 0);
            vm.roll(vm.getBlockNumber() + 1);
        }
    }

    // ---- a world and its ends ----

    function stepX() external {
        uint256 n = cases.length;
        uint256 k = _r(12);
        if (n == 0 || (n < 4 && k == 0)) return this.openX(uint8(n));
        if (k == 1 && _r(3) == 0) return _abroad();
        if (k == 2 || k == 3) {
            vm.warp(vm.getBlockTimestamp() + 1 + _r(2 days));
            vm.roll(vm.getBlockNumber() + 1 + _r(3));
            return;
        }
        uint8 i = uint8(_r(n));
        if (cases[i].id != 0 && _st(i).phase != 3) _step(i);
    }

    function closeX() external {
        for (uint256 r = 0; r < 14; r++) {
            uint256 open;
            for (uint8 i = 0; i < cases.length; i++) {
                if (cases[i].id == 0 || _st(i).phase == 3) continue;
                open++;
                this.closeOneX(i);
            }
            if (open == 0) break;
            vm.warp(vm.getBlockTimestamp() + 45 days);
            vm.roll(vm.getBlockNumber() + 2);
        }
        for (uint8 i = 0; i < cases.length; i++) if (cases[i].id != 0) this.purseX(i);
    }

    function closeOneX(uint8 i) external {
        MiknahStore.Status memory s = _st(i);
        if (s.phase == 1 || s.pendingDraw) _seating(i, s);
        s = _st(i);
        // an offer that ran out, or a draw nobody made, is anybody's to end
        if (s.phase == 1) _on(i, STRANGER, abi.encodeCall(Miknah.advance, (cases[i].id, s.seats == 0 ? 0 : uint64(s.seats - 1))), 11);
        if (s.phase != 2) return;
        if (!s.lastSet) _on(i, vm.addr(_kp(i)), abi.encodeCall(MiknahTerm.terminate, (1, "")), 14);
        for (uint64 c = 0; c < s.claims; c++) _on(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)), 12);
        for (uint64 k = 0; k < s.seats; k++) _on(i, STRANGER, abi.encodeCall(Miknah.advance, (cases[i].id, k)), 11);
        _on(i, STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), 16);
    }

    function _who() internal view returns (address[11] memory a) {
        for (uint256 k = 0; k < 3; k++) (a[k], a[k + 3]) = (vm.addr(keys[k]), vm.addr(next[k]));
        (a[6], a[7], a[8], a[9], a[10]) = (OUT, PLACE, STRANGER, JUDGE_A, address(0));
    }

    function purseX(uint8 i) external {
        assertEq(_st(i).phase, 3, "every contract ends by the clock");
        (,, MiknahStore.Once[] memory o) = _bn(i).items();
        for (uint256 k = 0; k < o.length; k++) {
            if (o[k].amount == 0) continue;
            if (vm.getBlockTimestamp() < o[k].at) vm.warp(o[k].at);
            _on(i, STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (k)), 17);
        }
        address[11] memory w = _who();
        for (uint256 k = 0; k < 9; k++) _on(i, STRANGER, abi.encodeCall(Miknah.sweep, (w[k], address(tok))), 18);
        uint256 n = _st(i).seats;
        for (uint64 s = 0; s < n; s++) {
            address j = _seatJudge(i, s);
            (, uint256 c) = cases[i].inst.accountOf(j, address(tok));
            if (c != 0) _on(i, _jcur(j), abi.encodeCall(Miknah.withdraw, (address(tok), j, j)), 19);
        }
        assertEq(tok.balanceOf(address(cases[i].inst)), 0, "and holds nothing");
    }

    // ---- the world again, one contract at a time ----

    /// What contract `i` did to everybody, and everything it says of itself.
    function sayX(uint8 i, address inst, bytes32 cid) external view returns (bytes32) {
        address[11] memory w = _who();
        bytes32 h = keccak256(abi.encode(inst.code.length));
        for (uint256 k = 0; k < 11; k++) h = keccak256(abi.encode(h, net[i][w[k]], drawn[i][w[k]]));
        for (uint256 k = 0; k < 4; k++) h = keccak256(abi.encode(h, net[i][members[k]]));
        MiknahBench b = MiknahBench(inst);
        MiknahStore.Status memory s = b.status();
        h = keccak256(abi.encode(h, s, b.escrow()));
        (uint256 x, uint256 y, uint256 z) = b.paidOut();
        h = keccak256(abi.encode(h, x, y, z));
        for (uint64 k = 0; k < s.claims; k++) h = keccak256(abi.encode(h, b.claimOf(k)));
        for (uint64 k = 0; k < s.seats; k++) h = keccak256(abi.encode(h, Miknah(inst).seatOf(cid, k)));
        return h;
    }

    function againX(uint8 i, Call[] memory l, address[2] memory e) external returns (uint256 n) {
        ends[i] = e;
        for (uint256 k = 0; k < l.length; k++) {
            if (l[k].on != ALL && l[k].on != i) continue;
            (bool ok, bytes32 h) = this.callX(l[k]);
            assertTrue(ok == l[k].ok && h == l[k].ret, "the same answer without the others");
            n++;
        }
    }

    function _play(uint256 seed, uint256 steps) internal returns (uint256[24] memory r, uint256 again) {
        uint256 snap = vm.snapshotState();
        rnd = seed;
        for (uint256 k = 0; k < steps; k++) this.stepX();
        this.closeX();
        uint256 n = cases.length;
        bytes32[] memory said = new bytes32[](n);
        for (uint8 i = 0; i < n; i++) said[i] = this.sayX(i, address(cases[i].inst), cases[i].id);
        r = reach;
        r[22] = n;
        (Call[] memory l, Case[] memory cs, address[2][4] memory e) = (log_, cases, ends);
        for (uint8 i = 0; i < n; i++) {
            vm.revertToState(snap);
            again += this.againX(i, l, e[i]);
            assertEq(this.sayX(i, address(cs[i].inst), cs[i].id), said[i], "the same contract without the others");
        }
        vm.revertToStateAndDelete(snap);
    }

    /// forge-config: default.fuzz.runs = 24
    function testFuzz_A6_world_eachContractAlone(uint256 seed) public {
        _play(seed, 90);
    }

    function test_A6_world_reach() public {
        uint256[24] memory sum;
        uint256 again;
        for (uint256 i = 0; i < 20; i++) {
            (uint256[24] memory r, uint256 n) = _play(uint256(keccak256(abi.encode("world", i))), 200);
            for (uint256 k = 0; k < 24; k++) sum[k] += r[k];
            again += n;
        }
        string[23] memory n_ = [
            "pay", "credit", "register", "file", "contest", "followUp", "respondPay", "settle", "accept", "rule", "resign", "advance",
            "advanceClaim", "redraw", "notice", "release, both", "release, due", "claimOnce", "sweep", "withdraw", "a side's record moved",
            "the judge's record moved", "contracts"
        ];
        for (uint256 k = 0; k < 23; k++) emit log_named_uint(n_[k], sum[k]);
        emit log_named_uint("calls made again", again);
        assertTrue(sum[0] > 60 && sum[2] > 40 && sum[4] > 20 && sum[5] > 8 && sum[9] > 4 && sum[17] > 4 && sum[22] > 50 && sum[20] > 10);
    }

    /// The same world with little money: a fund that is short refuses a pull and nothing else.
    /// forge-config: default.fuzz.runs = 24
    function testFuzz_A6_world_shortOfMoney(uint256 seed) public {
        shorts = 0;
        _short(seed);
    }

    function _short(uint256 seed) internal {
        scarce = true;
        rnd = seed;
        for (uint256 k = 0; k < 3; k++) {
            _leave(vm.addr(keys[k]), _r(1500 ether));
            _leave(vm.addr(next[k]), _r(300 ether));
        }
        _leave(OUT, _r(1500 ether));
        for (uint256 k = 0; k < 90; k++) this.stepX();
        this.closeX();
    }

    function _leave(address a, uint256 v) internal {
        uint256 b = tok.balanceOf(a);
        vm.prank(a);
        tok.transfer(address(0x5AFE), b - v);
    }

    function test_A6_world_shortReach() public {
        uint256 n;
        for (uint256 i = 0; i < 16; i++) {
            uint256 snap = vm.snapshotState();
            _short(uint256(keccak256(abi.encode("short", i))));
            uint256 k = shorts;
            vm.revertToStateAndDelete(snap);
            n += k;
        }
        emit log_named_uint("pulls refused for want of money", n);
        assertGt(n, 20);
    }
}
