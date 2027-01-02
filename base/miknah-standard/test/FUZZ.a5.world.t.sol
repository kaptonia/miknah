// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {A5Coin, A5Books, A5Seen} from "./FUZZ.a5.books.t.sol";
import {A3Model} from "./FUZZ.a3.model.t.sol";
import {ProgRouter} from "./Fuzz.Support.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// One contract played by its two sides, its judges and anyone, in any order, with a drawer of papers: messages a side
/// signed or recorded (settlements above all, and releases, links, answers, filings, notices) which lie with the other
/// side until it likes to send them. Every act passes through `_go`, which the runs built on this world fill in; what
/// stands here chooses the acts. Each act carries beside its call the same act for the model of `A3Model`.
abstract contract A5World is MiknahBase {
    address internal constant ANYONE = address(0x5000000000000000000000000000000000000a50);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000A50);
    uint256 internal constant FOREVER = type(uint256).max;

    // what a run leans on
    uint8 internal constant MIXED = 0;
    uint8 internal constant SETTLE = 1;

    struct Paper {
        uint8 kind; // 0 settle, 1 release, 2 a link, 3 file, 4 pay the claim, 5 contest, 6 follow up, 7 notice
        uint8 from; // whose word it carries, where it is one side's
        uint64 claim;
        uint256 amount;
        bytes data;
        bytes model;
        bytes extra;
        uint256[2] key; // which of a side's keys signed it, counted from one; zero where the side recorded it, or said nothing
    }

    uint8 internal mode;
    A5Coin internal coin;
    Miknah internal inst;
    MiknahBench internal bn;
    bytes32 internal id;
    uint256[][2] internal line; // each side's private keys, the one in office last
    address[2] internal recorded;
    address[2] internal fund;
    address internal payTo;
    address[][2] internal purse;
    address[4] internal judges;
    address[] internal members;
    bytes32[] internal words;
    ProgRouter internal router;
    bool internal onGuild;
    uint256 internal nTypes;
    uint32 internal period;
    uint256 internal fee0;
    bytes32 internal headH;
    uint32 internal seq;
    int256 internal duesNow;
    uint256 internal onces;
    uint256 internal turns;
    Paper[] internal papers;
    uint256[2] internal signedBy;
    A5Books.Terms internal tm;

    function _setUpWorld() internal {
        setUpBase();
        coin = new A5Coin();
        router = new ProgRouter();
        for (uint256 i = 0; i < 4; i++) judges[i] = address(uint160(0x7A5000 + i));
    }

    // ------------------------------------------------------------------ the hooks

    /// One act, by `who`; `model` is the same act for the model.
    function _go(string memory name, address who, bytes memory data, bytes memory model) internal virtual returns (bool ok);

    function _opened(ContractTerms memory t, Q memory q, bool[] memory outOf) internal virtual;

    /// The clock has moved.
    function _ticked() internal virtual {}

    /// A settlement at `v` is about to be sent, or did not land.
    function _agreed(uint64 claim, uint256 v) internal virtual {}

    function _link(Amendment memory a) internal virtual {}

    function _gifted(uint256 v) internal virtual {}

    function _stood(address judge) internal virtual {}

    function _refused(address a, bool b) internal virtual {}

    // ------------------------------------------------------------------ small things

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _in(uint256 x, uint256 lo, uint256 hi) internal pure returns (uint256) {
        return lo + x % (hi - lo + 1);
    }

    function _pk(uint8 side) internal view returns (uint256) {
        return line[side][line[side].length - 1];
    }

    function _cur(uint8 side) internal view returns (address) {
        return vm.addr(_pk(side));
    }

    function _fundNow(uint8 side) internal view returns (address) {
        return fund[side] == recorded[side] ? _cur(side) : fund[side];
    }

    function _payToNow() internal view returns (address) {
        return payTo == recorded[0] ? _cur(0) : payTo;
    }

    function _judgePayout(uint256 i) internal pure returns (address) {
        return address(uint160(0x9A5000 + i));
    }

    function _purse(uint8 side, address a) internal {
        purse[side].push(a);
        coin.mint(a, 1e30);
        vm.prank(a);
        coin.approve(address(logic), type(uint256).max);
    }

    function _status() internal view returns (MiknahStore.Status memory) {
        return bn.status();
    }

    function _t() internal view returns (uint256) {
        return vm.getBlockTimestamp();
    }

    // ------------------------------------------------------------------ the opening

    function _ladder(uint256 r, uint8 claimant, bool adv) internal pure returns (Rung[] memory l) {
        l = new Rung[](2 + r % 3);
        for (uint256 j = 1; j < l.length; j++) {
            uint256 x = _r(r, j);
            Rung memory g = l[j];
            if (claimant == 0 && x % 8 != 0) g.unpaidBps = uint16((x >> 8) % 4 == 0 ? _in(x >> 16, 1, 9999) : 10000);
            if (claimant == 0 && (x >> 3) % 4 == 0) g.noticeBps = uint16(_in(x >> 32, 1, 10000));
            if (claimant == 1 && adv && (x >> 3) % 4 != 0) g.prepaidBps = uint16((x >> 80) % 3 == 0 ? _in(x >> 88, 1, 9999) : 10000);
            if ((x >> 5) % 6 == 0) g.periods = uint32(_in(x >> 48, 1, 3));
            if ((x >> 8) % 6 == 0) g.escrowBps = uint16(_in(x >> 64, 1, 10000));
            if ((x >> 11) % 5 == 0) g.fixed_ = _in(x >> 96, 1, 300);
            if (g.unpaidBps == 0 && g.noticeBps == 0 && g.periods == 0 && g.escrowBps == 0 && g.prepaidBps == 0 && g.fixed_ == 0) g.fixed_ = 1 + (x >> 200) % 90;
            g.feeBearer = uint8((x >> 250) % 2);
        }
    }

    function _claimTypes(uint256 r, bool adv) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](_in(r, 2, 5));
        for (uint256 i = 0; i < cts.length; i++) {
            uint256 x = _r(r, i);
            // two of the serving side's, so that one batch of dues can be claimed twice; then either's
            uint8 claimant = i < 2 ? 0 : i == 2 ? 1 : uint8(x % 2);
            Rung[] memory l = _ladder(x, claimant, adv);
            cts[i] = ClaimType(claimant, uint32(_in(x >> 16, 1, 50 days)), keccak256(abi.encode("a5 class", i)), uint8((x >> 64) % l.length), l);
        }
    }

    function _quote(uint256 r) internal view returns (Q memory q) {
        q.token = address(coin);
        q.premiumBps = uint16(_r(r, 1) % 5 == 0 ? 0 : _in(_r(r, 2), 1, 2500));
        q.feeBps = uint16(_in(_r(r, 3), 0, 2000));
        q.feeFixed = _r(r, 4) % 2 == 0 ? 0 : _in(_r(r, 5), 1, 40);
        q.feeMin = _r(r, 6) % 2 == 0 ? 0 : _in(_r(r, 7), 1, 60);
        q.feeMax = _r(r, 8) % 2 == 0 ? 0 : _in(_r(r, 9), 1, 300);
        q.rulingWindow = uint32(_in(_r(r, 12), 1, 20 days));
        q.offerWindow = uint32(_in(_r(r, 13), 1 hours, 5 days));
        q.autoAccept = _r(r, 14) % 3 != 0;
    }

    function _terms(uint256 r, Q memory q) internal returns (ContractTerms memory ct) {
        ct = namedTerms(judges[_r(r, 41) % 4], encodeQuote(q));
        Offer memory o = ct.offer;
        o.token = address(coin);
        (o.servingKey, o.servingPayout, o.servingFund) = (recorded[0], payTo, fund[0]);
        (ct.payingKey, ct.payingFund) = (recorded[1], fund[1]);
        o.fee = _in(_r(r, 42), 1, 1000);
        o.period = uint32(_in(_r(r, 44), 5 days, 40 days));
        o.dueOffset = uint32(_r(r, 45) % 3 == 0 ? 0 : _in(_r(r, 46), 1, 30 days));
        o.inAdvance = _r(r, 47) % 2 == 0;
        o.depositPeriods = uint32(_in(_r(r, 48), 1, 9));
        o.depositExtra = _r(r, 49) % 3 == 0 ? -int256(_r(r, 50) % (o.depositPeriods * o.fee - o.fee + 1)) : int256(_r(r, 50) % 2000);
        o.bond = !o.inAdvance && _r(r, 51) % 8 == 0 ? 0 : _in(_r(r, 52), 1, 4000);
        o.notice = uint32(_in(_r(r, 53), 1, 3));
        o.servingRowBy = uint8(_r(r, 54) % 2);
        o.responseWindow = uint32(_in(_r(r, 56), 1, 20 days));
        o.followUpWindow = uint32(_in(_r(r, 58), 1, 20 days));
        o.claimTypes = _claimTypes(_r(r, 59), o.inAdvance);
        nTypes = o.claimTypes.length;
        (period, fee0, duesNow) = (o.period, o.fee, int256(o.fee));
        delete tm;
        (tm.period, tm.offset, tm.premium, tm.adv, tm.rowBy, tm.carried) = (o.period, o.dueOffset, q.premiumBps, o.inAdvance, o.servingRowBy, q.autoAccept);
        tm.fee = [q.feeFixed, q.feeBps, q.feeMin, q.feeMax];
        (tm.fee_, tm.notice, tm.depositPeriods, tm.depositExtra, tm.bond) = (o.fee, o.notice, o.depositPeriods, o.depositExtra, o.bond);
    }

    /// The two sides' records, their funds and the payout: the side's own key, or a place of its own.
    function _sides(uint256 r) internal {
        for (uint8 s = 0; s < 2; s++) {
            line[s].push(uint256(keccak256(abi.encode("a5 key", s, r))) >> 4);
            recorded[s] = _cur(s);
            _purse(s, recorded[s]);
            address place = address(uint160(0x5A5000 + s));
            fund[s] = _r(r, 5 + s) % 2 == 0 ? recorded[s] : place;
            if (fund[s] == recorded[s]) continue;
            _purse(s, place);
            vm.prank(place);
            logic.acceptFunding(recorded[s]);
        }
        uint256 x = _r(r, 8) % 4;
        payTo = x == 0 ? recorded[0] : x == 1 ? fund[0] : address(0x5A50F0);
        if (x > 1) _purse(0, payTo);
    }

    function _panel(uint256 r, ContractTerms memory ct) internal returns (bool[] memory outOf) {
        onGuild = _r(r, 9) % 2 == 0;
        if (!onGuild) return outOf;
        (ct.offer.candidates[0].judge, ct.offer.candidates[0].guild) = (address(0), GUILD);
        uint256 n = _in(_r(r, 10), 1, 4);
        outOf = new bool[](n);
        for (uint256 j = 0; j < n; j++) {
            members.push(judges[(j + _r(r, 11) % 4) % 4]);
            words.push(WORD);
        }
        address by = _r(r, 12) % 3 == 0 ? address(router) : address(0);
        if (by == address(0)) router = ProgRouter(address(0));
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, bytes32(0), uint64(_t() + 1 days), by);
        vm.roll(vm.getBlockNumber() + 1);
    }

    /// Opens the contract and brings it to its first period, or leaves it void.
    function _open(uint256 r) internal returns (bool) {
        _sides(r);
        Q memory q = _quote(_r(r, 40));
        ContractTerms memory ct = _terms(r, q);
        bool[] memory outOf = _panel(r, ct);
        if (!onGuild) router = ProgRouter(address(0));
        (id,) = contractIdOf(ct);
        inst = deployProxy(ct);
        bn = MiknahBench(address(inst));
        (headH, seq) = (ct.offer.termsHash, 0);
        _opened(ct, q, outOf);
        bytes32 oh;
        (, oh) = contractIdOf(ct);
        bytes memory data = abi.encodeCall(
            Miknah.init, (ct, encodeQuote(q), sign(_pk(0), verifier.digest(address(logic), oh)), sign(_pk(1), verifier.digest(address(inst), id)), members, words)
        );
        A3Model.Quote memory mq = A3Model.Quote(q.premiumBps, q.feeBps, q.feeFixed, q.feeMin, q.feeMax, 0, q.rulingWindow, q.offerWindow, q.autoAccept);
        bytes memory model = abi.encodeCall(A3Model.open, (ct.offer, mq, onGuild ? address(0) : ct.offer.candidates[0].judge, address(router) != address(0), members, outOf));
        require(_go("open", ANYONE, data, model), "opens");
        for (uint256 i = 0; i < 6 && _status().phase == 1; i++) _toAJudge(_r(r, 100 + i));
        return _status().phase == 2;
    }

    /// The draw, and the word of the judge it seats.
    function _toAJudge(uint256 r) internal {
        if (_status().pendingDraw) {
            vm.roll(vm.getBlockNumber() + 1);
            this.redraw(r);
        }
        if (_status().standing != 0) this.accept(r >> 8);
    }

    // ------------------------------------------------------------------ the clock

    /// Mostly to a second where something turns, or one to either side of it.
    function warp(uint256 r) external {
        uint256 to = r % 4 == 0 ? 0 : _turn(r >> 8);
        if (to <= _t()) to = _t() + ((r >> 40) % 3 == 0 ? _in(r >> 48, 1, 45 days) : _in(r >> 48, 0, 6 days));
        vm.warp(to);
        vm.roll(vm.getBlockNumber() + 1 + ((r >> 128) % 24 == 0 ? 300 : (r >> 136) % 3));
        _ticked();
    }

    function _turn(uint256 r) internal view returns (uint256) {
        MiknahStore.Status memory s = _status();
        uint256 k = r % 8;
        uint256 to;
        uint256 now_ = _t();
        if (k < 3 && s.phase == 2) to = uint256(s.t0) + ((now_ - s.t0) / period + 1) * period;
        else if (k == 3 && s.phase == 2) (,, to) = bn.dueOf(s.settled + uint64((r >> 8) % 2));
        else if (k < 6 && s.claims != 0) {
            MiknahStore.Claim memory c = bn.claimOf(uint64((r >> 8) % s.claims));
            if (c.step == 1) to = c.respondBy;
            else if (c.step == 2) to = c.followBy;
            else if (c.step == 3 && c.seat != 0) to = inst.seatOf(id, c.seat - 1).windowEnd;
        } else if (s.lastSet) {
            (, uint32 w,,,,) = bn.typeOf(uint8((r >> 8) % nTypes));
            to = uint256(s.tStop) + (k == 6 ? 0 : w);
        }
        if (to > now_ + 90 days || to == 0) return 0;
        return to + (r >> 16) % 3 - 1;
    }

    // ------------------------------------------------------------------ consents and papers

    /// One side's word: a signature of its key in office, or a record on the logic under the key the terms name.
    function _say(uint8 side, bytes32 structHash, uint256 form) internal returns (bytes memory) {
        bytes32 d = verifier.digest(address(inst), structHash);
        signedBy[side] = form % 3 == 0 ? 0 : line[side].length;
        if (form % 3 != 0) return sign(_pk(side), d);
        vm.prank(_cur(side));
        logic.consent(recorded[side], d);
        return "";
    }

    function _claimAt(uint8 step, uint256 r) internal view returns (bool any, uint64 n) {
        uint256 m = _status().claims;
        if (m == 0) return (false, 0);
        n = uint64(r % m);
        for (uint256 j = 0; j < m; j++) {
            uint64 x = uint64((n + j) % m);
            uint8 at = bn.claimOf(x).step;
            if (step == 0 ? at < 4 : at == step) return (true, x);
        }
        // now and then a claim the act cannot take
        return ((r >> 32) % 8 == 0, n);
    }

    function _claimantOf(uint64 n) internal view returns (uint8 side) {
        (side,,,,,) = bn.typeOf(bn.claimOf(n).ctype);
    }

    /// The sum of a settlement of claim `n`: all of the demand, a part of it, or, for a claim still to come, some dues.
    function _sum(uint64 n, uint256 r) internal view returns (uint256) {
        if (n >= _status().claims) return _in(r >> 8, 1, 3 * fee0 + 50);
        uint256 d = bn.claimOf(n).demand;
        return r % 4 == 0 ? d : _in(r >> 8, d == 0 ? 0 : 1, d);
    }

    function _settlement(uint64 n, uint256 v, uint256 expiry, uint256 forms) internal returns (bytes memory data, bytes memory model) {
        bytes32 h = settleHash(n, v, expiry);
        bytes memory ss = _say(0, h, forms);
        bytes memory ps = _say(1, h, forms >> 8);
        return (abi.encodeCall(MiknahTerm.settle, (n, v, expiry, ss, ps)), abi.encodeCall(A3Model.settle, (n, v, expiry)));
    }

    /// A paper is signed now and put in the drawer.
    function paper(uint256 r) external {
        uint256 k = r % 100;
        Paper storage p = papers.push();
        signedBy = [uint256(0), 0];
        if (k < (mode == SETTLE ? 82 : 52)) {
            uint256 m = _status().claims;
            p.claim = m == 0 || (r >> 8) % 4 == 0 ? uint64((r >> 16) % nTypes) : uint64((r >> 16) % m);
            p.amount = _sum(p.claim, r >> 24);
            uint256 until = (r >> 200) % 4 == 0 ? _t() + (r >> 208) % 20 days : FOREVER;
            (p.data, p.model) = _settlement(p.claim, p.amount, until, r >> 180);
        } else if (k < (mode == SETTLE ? 90 : 72)) {
            p.kind = 2;
            Amendment memory a = _amendment(r >> 8);
            (p.data, p.model) = _linkCalls(a, r >> 200);
            p.extra = abi.encode(a);
        } else {
            _word(p, r >> 8);
        }
        p.key = signedBy;
    }

    /// One side's own message, given to the other.
    function _word(Paper storage p, uint256 r) internal {
        uint256 k = r % 12;
        p.from = uint8((r >> 8) % 2);
        p.claim = uint64((r >> 16) % nTypes);
        if (k == 0) {
            bytes32 h = keccak256(abi.encode(keccak256("Release()")));
            p.kind = 1;
            p.data = abi.encodeCall(MiknahTerm.release, (_say(0, h, r >> 24), _say(1, h, r >> 32)));
        } else if (k == 1) {
            p.kind = 7;
            p.data = abi.encodeCall(MiknahTerm.terminate, (p.from, _say(p.from, keccak256(abi.encode(keccak256("Terminate()"))), r >> 24)));
            p.model = abi.encodeCall(A3Model.terminate, (p.from));
        } else if (k < 6) {
            p.kind = 3;
            (p.data, p.model,) = _filing(uint8(p.claim), r >> 24);
        } else {
            p.kind = uint8(4 + k % 3);
            (p.data, p.model) = _answerCalls(p.kind, p.claim, p.from, r >> 24);
        }
    }

    /// A paper is sent, by either side, or by anyone where it is a link.
    function deliver(uint256 r) external {
        if (papers.length == 0) return;
        uint256 at = (r >> 16) % papers.length;
        // a settlement for a claim still open, where there is one
        if (r % 4 != 0) {
            for (uint256 j = 0; j < papers.length; j++) {
                Paper storage x = papers[(at + j) % papers.length];
                if (x.kind == 0 && x.claim < _status().claims && bn.claimOf(x.claim).step < 4 && x.amount <= bn.claimOf(x.claim).demand) {
                    at = (at + j) % papers.length;
                    break;
                }
            }
        }
        Paper memory p = papers[at];
        if (_stale(p)) {
            // a release that is due is anyone's, and reads no signature
            if (p.kind == 1) return _release("release, a paper", 2, p.data);
            _go("a paper of a key handed on", _cur(uint8((r >> 8) % 2)), p.data, "");
            return;
        }
        if (p.kind > 3 && p.kind < 7 && p.claim < _status().claims && p.from != (p.kind == 6 ? _claimantOf(p.claim) : 1 - _claimantOf(p.claim))) {
            // the word of the side that has no say in it, sent by that side: the other's own call would be its own word
            _go("a paper of the wrong side", _cur(p.from), p.data, "");
            return;
        }
        address who = _cur(uint8((r >> 8) % 2));
        if (p.kind == 0) {
            _sendSettlement("settle, a paper", who, p.claim, p.amount, p.data, p.model);
        } else if (p.kind == 1) {
            _release("release, a paper", uint8((r >> 8) % 2), p.data);
        } else if (p.kind == 2) {
            Amendment memory a = abi.decode(p.extra, (Amendment));
            _sendLink("register, a paper", (r >> 12) % 3 == 0 ? ANYONE : who, a, p.data, p.model);
        } else {
            string[8] memory names = ["", "", "", "fileClaim, a paper", "RespondPay, a paper", "Contest, a paper", "FollowUp, a paper", "terminate, a paper"];
            _go(names[p.kind], who, p.data, p.model);
        }
    }

    // ------------------------------------------------------------------ the parties' acts

    function pay(uint256 r) external {
        uint64 n = _status().settled;
        if (r % 8 != 1) _toPeriod(n);
        if (r % 12 == 0 && n != 0) n--;
        _go("pay", _cur(1), abi.encodeCall(MiknahTerm.pay, (n)), abi.encodeCall(A3Model.pay, (n)));
    }

    /// To the first second of a period that has not begun, or a little into it, where it is the next.
    function _toPeriod(uint64 n) internal {
        uint256 at = uint256(_status().t0) + uint256(n) * period;
        if (at <= _t() || at > _t() + period) return;
        vm.warp(at + _r(at, n) % 3 * (period / 3));
        vm.roll(vm.getBlockNumber() + 1);
        _ticked();
    }

    function credit(uint256 r) external {
        uint64 n = _status().settled;
        if (r % 8 != 1) _toPeriod(n);
        (uint256 d, uint256 b,) = bn.dueOf(n);
        if (r % 5 != 0) _gift(d + b);
        _go("credit", ANYONE, abi.encodeCall(MiknahTerm.credit, (n)), abi.encodeCall(A3Model.credit, (n)));
    }

    function _gift(uint256 v) internal {
        coin.mint(address(inst), v);
        _gifted(v);
    }

    function gift(uint256 r) external {
        _gift(_in(r, 1, 900));
    }

    function _amendment(uint256 r) internal view returns (Amendment memory a) {
        (a.prev, a.seq) = (headH, seq + 1);
        int256 d = duesNow;
        a.items = new Item[]((r >> 8) % 4);
        for (uint256 j = 0; j < a.items.length; j++) {
            uint256 x = _r(r, j);
            int256 v = int256(_in(x >> 16, 1, 700));
            if (x % 5 < 2) {
                a.items[j] = Item((x >> 3) % 2 == 0 ? v : -v, 0, 0, (x >> 4) % 3 == 0 ? 0 : uint64(_t() + (x >> 200) % 40 days));
            } else if (x % 5 < 4) {
                if ((x >> 3) % 2 == 0 && v <= d) v = -v;
                d += v;
                a.items[j] = Item(v, 1, 0, 0);
            } else {
                uint32[4] memory every = [period, period / 2, period * 2, period / 3 + 1];
                a.items[j] = Item(v, 2, every[(x >> 4) % 4], 0);
            }
        }
        a.depositPeriods = uint32(_in(r >> 16, 1, 9));
        a.depositExtra = int256((r >> 24) % 1500);
        a.bond = _in(r >> 108, 1, 4000);
        a.notice = uint32(_in(r >> 180, 1, 3));
        a.amendmentHash = keccak256(abi.encode("a5 link", r));
    }

    function _linkCalls(Amendment memory a, uint256 forms) internal returns (bytes memory, bytes memory) {
        bytes32 h = verifier.hashAmendment(a);
        bytes memory ss = _say(0, h, forms);
        bytes memory ps = _say(1, h, forms >> 8);
        return (abi.encodeCall(MiknahTerm.register, (a, ss, ps)), abi.encodeCall(A3Model.register, (a)));
    }

    function _sendLink(string memory name, address who, Amendment memory a, bytes memory data, bytes memory model) internal {
        _link(a);
        if (!_go(name, who, data, model)) return;
        (headH, seq) = (a.amendmentHash, a.seq);
        (,, uint256 d,,) = bn.head();
        duesNow = int256(d);
        (,, MiknahStore.Once[] memory o) = bn.items();
        onces = o.length;
    }

    function register(uint256 r) external {
        Amendment memory a = _amendment(r);
        (bytes memory data, bytes memory model) = _linkCalls(a, r >> 200);
        _sendLink("register", ANYONE, a, data, model);
    }

    function claimOnce(uint256 r) external {
        if (onces == 0) return;
        _go("claimOnce", ANYONE, abi.encodeCall(MiknahTerm.claimOnce, (r % onces)), abi.encodeCall(A3Model.claimOnce, (r % onces)));
    }

    function _filing(uint8 t, uint256 r) internal returns (bytes memory data, bytes memory model, uint8 side) {
        uint8[] memory ts = new uint8[](1);
        uint8[] memory rs = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        Rung[] memory l;
        (side,,,,, l) = bn.typeOf(t);
        (ts[0], rs[0]) = (t, uint8(_in(r, 1, l.length - 1)));
        sg[0] = _say(side, fileHash(ts[0], rs[0]), r >> 8);
        data = abi.encodeCall(MiknahTerm.fileClaim, (ts, rs, sg));
        model = abi.encodeCall(A3Model.file, (ts, rs));
    }

    /// Every type not yet filed, by one call: all of them or none.
    function fileAll(uint256 r) external {
        uint256 n;
        for (uint8 t = 0; t < nTypes; t++) if (!_done(t)) n++;
        if (n == 0) return;
        uint8[] memory ts = new uint8[](n);
        uint8[] memory rs = new uint8[](n);
        bytes[] memory sg = new bytes[](n);
        for (uint8 t = uint8(nTypes); t > 0 && n > 0; t--) {
            if (_done(t - 1)) continue;
            ts[--n] = t - 1;
            (rs[n], sg[n]) = this.oneFiling(t - 1, _r(r, t));
        }
        _go("fileClaim, several", _cur(uint8(r % 2)), abi.encodeCall(MiknahTerm.fileClaim, (ts, rs, sg)), abi.encodeCall(A3Model.file, (ts, rs)));
    }

    function _done(uint8 t) internal view returns (bool done) {
        (,,, done,,) = bn.typeOf(t);
    }

    function oneFiling(uint8 t, uint256 r) external returns (uint8 rung_, bytes memory sig) {
        (uint8 side,,,,, Rung[] memory l) = bn.typeOf(t);
        rung_ = uint8(_in(r, 1, l.length - 1));
        sig = _say(side, fileHash(t, rung_), r >> 8);
    }

    function file(uint256 r) external {
        if ((r >> 120) % 6 == 0) return this.fileAll(r);
        uint8 t = uint8(r % nTypes);
        for (uint256 j = 0; j < nTypes; j++) {
            (,,, bool done,,) = bn.typeOf(uint8((r + j) % nTypes));
            if (done) continue;
            t = uint8((r + j) % nTypes);
            break;
        }
        (bytes memory data, bytes memory model, uint8 side) = _filing(t, r >> 16);
        _go("fileClaim", _cur(side), data, model);
        // now and then a settlement is signed at once and kept
        if (mode == SETTLE || (r >> 100) % 2 == 0) this.sealOne(_r(r, 1));
        // and now and then the contest, the follow-up and the ruling come on its heels
        if ((r >> 110) % 3 == 0) this.dispute(_r(r, 2));
    }

    function dispute(uint256 r) external {
        this.answer(5, _r(r, 1));
        if (r % 4 != 0) this.answer(6, _r(r, 2));
        if ((r >> 8) % 3 == 0) this.rule(_r(r, 3));
    }

    /// A settlement both sides sign now for the claim filed last.
    function sealOne(uint256 r) external {
        uint256 m = _status().claims;
        if (m == 0 || bn.claimOf(uint64(m - 1)).step == 4) return;
        Paper storage p = papers.push();
        p.claim = uint64(m - 1);
        p.amount = _sum(p.claim, r);
        (p.data, p.model) = _settlement(p.claim, p.amount, FOREVER, r >> 180);
        p.key = signedBy;
    }

    /// A paper signed by a key since handed on: the contract refuses it, and there is nothing for the model to do.
    function _stale(Paper memory p) internal view returns (bool) {
        for (uint256 s = 0; s < 2; s++) if (p.key[s] != 0 && p.key[s] != line[s].length) return true;
        return false;
    }

    function _answerCalls(uint8 kind, uint64 n, uint8 side, uint256 form) internal returns (bytes memory data, bytes memory model) {
        string memory word = kind == 4 ? "RespondPay" : kind == 5 ? "Contest" : "FollowUp";
        bytes memory sig = _say(side, claimHash(word, n), form);
        data = kind == 4
            ? abi.encodeCall(MiknahTerm.respondPay, (n, sig))
            : kind == 5 ? abi.encodeCall(MiknahTerm.contest, (n, sig)) : abi.encodeCall(MiknahTerm.followUp, (n, sig));
        model = kind == 4
            ? abi.encodeCall(A3Model.respondPay, (n))
            : kind == 5 ? abi.encodeCall(A3Model.contest, (n)) : abi.encodeCall(A3Model.followUp, (n));
    }

    /// 4 the respondent pays, 5 it contests, 6 the claimant follows up.
    function answer(uint8 kind, uint256 r) external {
        (bool any, uint64 n) = _claimAt(kind == 6 ? 2 : 1, r);
        if (!any) return;
        uint8 side = _claimantOf(n);
        if (kind != 6) side = 1 - side;
        (bytes memory data, bytes memory model) = _answerCalls(kind, n, side, r >> 48);
        _go(kind == 4 ? "RespondPay" : kind == 5 ? "Contest" : "FollowUp", _cur(uint8((r >> 40) % 2)), data, model);
    }

    function settle(uint256 r) external {
        (bool any, uint64 n) = _claimAt(0, r);
        if (!any) return;
        uint256 v = _sum(n, r >> 40);
        (bytes memory data, bytes memory model) = _settlement(n, v, _t() + (r >> 200) % 2, r >> 180);
        _sendSettlement("settle", _cur(uint8((r >> 8) % 2)), n, v, data, model);
    }

    function _sendSettlement(string memory name, address who, uint64 n, uint256 v, bytes memory data, bytes memory model) internal {
        _agreed(n, v);
        if (!_go(name, who, data, model)) _agreed(n, 0);
    }

    function advanceClaim(uint256 r) external {
        (bool any, uint64 n) = _claimAt(0, r);
        if (!any) return;
        _go("advanceClaim", ANYONE, abi.encodeCall(MiknahTerm.advanceClaim, (n)), abi.encodeCall(A3Model.advanceClaim, (n)));
    }

    function terminate(uint256 r) external {
        uint8 side = uint8(r % 2);
        bytes memory sig = _say(side, keccak256(abi.encode(keccak256("Terminate()"))), r >> 8);
        _go("terminate", _cur(uint8((r >> 4) % 2)), abi.encodeCall(MiknahTerm.terminate, (side, sig)), abi.encodeCall(A3Model.terminate, (side)));
    }

    function _release(string memory name, uint8 by, bytes memory data) internal {
        _go(name, by == 2 ? ANYONE : _cur(by), data, abi.encodeCall(A3Model.release, (by)));
    }

    function releaseBoth(uint256 r) external {
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        bytes memory ss = _say(0, h, r >> 8);
        bytes memory ps = _say(1, h, r >> 16);
        _release("release by both", uint8(r % 2), abi.encodeCall(MiknahTerm.release, (ss, ps)));
    }

    function releaseDue() external {
        _go("release", ANYONE, abi.encodeCall(MiknahTerm.release, ("", "")), abi.encodeCall(A3Model.release, (2)));
    }

    // ------------------------------------------------------------------ the judge's acts, and anyone's on its seats

    function _seat(uint8 kind, uint256 r) internal view returns (bool any, uint64 n) {
        uint256 m = _status().seats;
        if (m == 0) return (false, 0);
        for (uint256 j = 0; j < m; j++) {
            n = uint64((r + j) % m);
            IGaleedVenue.Seat memory s = inst.seatOf(id, n);
            if (kind == 0 ? s.state == 0 && s.accepted == 0 : kind == 1 ? s.state == 1 : s.state < 2) return (true, n);
        }
        return (false, 0);
    }

    function _judgeOf(uint64 n) internal view returns (address) {
        return inst.seatOf(id, n).judge;
    }

    function accept(uint256 r) external {
        (bool any, uint64 n) = _seat(0, r);
        if (!any) return;
        address j = _judgeOf(n);
        _stood(j);
        if (!_go("accept", sbook.current(j), abi.encodeCall(Miknah.accept, (id, n)), abi.encodeCall(A3Model.accept, (n)))) _stood(address(0));
    }

    function resign(uint256 r) external {
        (bool any, uint64 n) = _seat(2, r);
        if (!any) return;
        _go("resign", sbook.current(_judgeOf(n)), abi.encodeCall(Miknah.resign, (id, n, sha256(RESIGNATION), RESIGNATION)), abi.encodeCall(A3Model.resign, (n)));
    }

    function rule(uint256 r) external {
        (bool any, uint64 n) = _seat(1, r);
        if (!any) return;
        uint8 g = uint8(_in(r >> 40, 0, inst.seatOf(id, n).rungMax));
        if ((r >> 60) % 3 == 0) g = uint8(inst.seatOf(id, n).rungMax);
        _go("rule", sbook.current(_judgeOf(n)), abi.encodeCall(Miknah.rule, (id, n, sha256(ENTRY), g, ENTRY, "")), abi.encodeCall(A3Model.rule, (n, g)));
    }

    function advance(uint256 r) external {
        uint64 n = uint64(r % (_status().seats + 1));
        _go("advance", ANYONE, abi.encodeCall(Miknah.advance, (id, n)), abi.encodeCall(A3Model.advance, (n)));
    }

    function redraw(uint256 r) external {
        if (!onGuild) return;
        uint256 says = FOREVER;
        if (address(router) != address(0)) {
            says = r % members.length;
            router.set(uint8((r >> 16) % 24 == 0 ? 1 : 0), says);
            if ((r >> 16) % 24 == 0) says = FOREVER;
        }
        _go("redraw", ANYONE, abi.encodeCall(Miknah.redraw, (members, words)), abi.encodeCall(A3Model.redraw, (says)));
    }

    // ------------------------------------------------------------------ money out, the token, the keys

    function sweep(uint256 r) external {
        uint8 s = uint8(r % 3);
        _sweepTo(s == 2 ? judges[(r >> 8) % 4] : purse[s][(r >> 8) % purse[s].length]);
    }

    function _sweepTo(address who) internal {
        _go("sweep", ANYONE, abi.encodeCall(Miknah.sweep, (who, address(coin))), abi.encodeCall(A3Model.sweep, (who, false)));
    }

    function withdraw(uint256 r) external {
        uint256 j = r % 4;
        _go("withdraw", sbook.current(judges[j]), abi.encodeCall(Miknah.withdraw, (address(coin), judges[j], _judgePayout(j))), abi.encodeCall(A3Model.withdraw, (judges[j], _judgePayout(j))));
    }

    /// The token stops paying an address, or pays it again.
    function refusal(uint256 r) external {
        uint8 s = uint8(r % 3);
        address a = s == 2 ? _judgePayout((r >> 8) % 4) : purse[s][(r >> 8) % purse[s].length];
        bool b = !coin.refused(a);
        coin.refuse(a, b);
        _refused(a, b);
    }

    /// A side hands its record on: signatures given before are void from here, records stand.
    function rotate(uint256 r) external {
        uint8 s = uint8(r % 2);
        if (line[s].length > 3) return;
        uint256 next = uint256(keccak256(abi.encode("a5 next", s, ++turns))) >> 4;
        address from = _cur(s);
        vm.prank(from);
        sbook.declare(vm.addr(next));
        vm.prank(vm.addr(next));
        sbook.accede(from);
        line[s].push(next);
        _purse(s, vm.addr(next));
    }

    function rotateJudge(uint256 r) external {
        address from = sbook.current(judges[r % 4]);
        address to = address(uint160(uint256(keccak256(abi.encode("a5 judge", ++turns)))));
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    // ------------------------------------------------------------------ the run

    /// Weights out of 1000 over the twenty-seven acts below.
    function _weights() internal view returns (uint16[27] memory) {
        if (mode == SETTLE) {
            return [uint16(150), 110, 25, 40, 10, 110, 20, 60, 65, 15, 25, 25, 20, 45, 30, 30, 8, 1, 10, 15, 10, 8, 6, 3, 40, 112, 7];
        }
        return [uint16(150), 105, 35, 65, 15, 90, 40, 65, 70, 25, 30, 25, 14, 60, 35, 30, 10, 2, 12, 15, 12, 9, 10, 4, 30, 40, 7];
    }

    /// Whether an act has something to act on. In the first part of a play the term is left to run.
    function _ready(uint256 a, bool early, uint256 r) internal view returns (bool) {
        MiknahStore.Status memory s = _status();
        bool live = s.phase == 2;
        bool stopped = s.lastSet && _t() >= s.tStop;
        if (a == 0 || a == 19 || a == 21 || a == 22 || a == 23 || a == 24 || a == 26) return true;
        if (a == 1 || a == 2) return live && (!s.lastSet || s.settled <= s.lastPeriod);
        if (a == 3) return live && !stopped;
        if (a == 4) return onces != 0;
        if (a == 5) return live && s.claims < nTypes && (!early || r % 10 == 0);
        if (a < 9) return live && s.openClaims != 0 && _stepThere(a == 8 ? 2 : 1);
        if (a == 9 || a == 10) return live && s.openClaims != 0;
        if (a == 11) return s.standing != 0 && s.seats != 0 && !_accepted(s.standing - 1);
        if (a == 12 || a == 16) return live && (!early || r % 10 == 0) && (a == 12 || !s.lastSet);
        if (a == 13) return live && _stepThere(3);
        if (a == 15) return s.pendingDraw;
        if (a == 17) return live && !early && r % 3 == 0;
        if (a == 18) return live && stopped;
        if (a == 25) return live && papers.length != 0;
        return true;
    }

    function _accepted(uint64 n) internal view returns (bool) {
        return inst.seatOf(id, n).accepted != 0;
    }

    function _stepThere(uint8 step) internal view returns (bool) {
        for (uint64 j = 0; j < _status().claims; j++) if (bn.claimOf(j).step == step) return true;
        return false;
    }

    function _which(uint256 r) internal view returns (uint256 a) {
        uint16[27] memory w = _weights();
        uint256 x = r % 1000;
        while (a < 26 && x >= w[a]) x -= w[a++];
    }

    function step(uint256 r, bool early) external {
        uint256 a = _which(r);
        // an act with nothing to act on is drawn again, but one in twelve goes as it is
        for (uint256 j = 1; j < 6 && (r >> 16) % 12 != 0 && !_ready(a, early, r >> 24); j++) a = _which(_r(r, j));
        uint256 q = _r(r, 7);
        if (a == 0) this.warp(q);
        else if (a == 1) this.pay(q);
        else if (a == 2) this.credit(q);
        else if (a == 3) this.register(q);
        else if (a == 4) this.claimOnce(q);
        else if (a == 5) this.file(q);
        else if (a < 9) this.answer(uint8(a - 2), q);
        else if (a == 9) this.settle(q);
        else if (a == 10) this.advanceClaim(q);
        else if (a == 11) this.accept(q);
        else if (a == 12) this.resign(q);
        else if (a == 13) this.rule(q);
        else if (a == 14) this.advance(q);
        else if (a == 15) this.redraw(q);
        else if (a == 16) this.terminate(q);
        else _step2(a, q);
    }

    function _step2(uint256 a, uint256 q) internal {
        if (a == 17) this.releaseBoth(q);
        else if (a == 18) this.releaseDue();
        else if (a == 19) this.sweep(q);
        else if (a == 20) this.withdraw(q);
        else if (a == 21) this.refusal(q);
        else if (a == 22) this.rotate(q);
        else if (a == 23) this.rotateJudge(q);
        else if (a == 24) this.paper(q);
        else if (a == 25) this.deliver(q);
        else this.gift(q);
    }

    // ------------------------------------------------------------------ to the end, and everybody paid

    /// Every open claim is ended, by its own clock or by a paper; the contract is released when that is due; the held
    /// sums, the sides' and the judges' are taken.
    function windUp(uint256 r) external {
        for (uint8 s = 0; s < 2; s++) for (uint256 j = 0; j < purse[s].length; j++) _paidAgain(purse[s][j]);
        for (uint256 j = 0; j < 4; j++) _paidAgain(_judgePayout(j));
        for (uint256 n = 0; n < 40 && _status().phase == 2 && _status().openClaims != 0; n++) this.towards(_r(r, n));
        for (uint256 n = 0; n < 6 && _status().phase == 2; n++) this.towardsRelease(_r(r, 100 + n));
        if (_status().phase != 3) return;
        vm.warp(_t() + 45 days);
        _ticked();
        for (uint256 i = 0; i < onces; i++) this.claimOnce(i);
        for (uint8 s = 0; s < 2; s++) for (uint256 j = 0; j < purse[s].length; j++) _sweepTo(purse[s][j]);
        for (uint256 j = 0; j < 4; j++) this.withdraw(j);
    }

    function _paidAgain(address a) internal {
        if (!coin.refused(a)) return;
        coin.refuse(a, false);
        _refused(a, false);
    }

    function towards(uint256 r) external {
        uint256 k = r % 4;
        if (k == 0) this.settle(r >> 8);
        else if (k == 1) this.rule(r >> 8);
        else if (k == 2) this.deliver((r >> 8) << 2 | 1);
        else {
            vm.warp(_t() + _in(r >> 8, 1, 20 days));
            _ticked();
            this.advanceClaim(r >> 40);
        }
    }

    function towardsRelease(uint256 r) external {
        MiknahStore.Status memory s = _status();
        if (r % 3 == 0) return this.releaseBoth(r >> 8);
        if (!s.lastSet) this.terminate(r);
        s = _status();
        uint256 past = uint256(s.tStop) + 51 days;
        if (_t() < past) {
            vm.warp(past);
            _ticked();
        }
        this.releaseDue();
    }
}
