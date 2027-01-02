// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA5Kit} from "./ADV.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A6, script 6: two acts, and three, in one block in every order, on the states the claims never
/// reach: papers signed and nothing opened, an offer open, at its last second and past it, a draw armed, open and
/// lost, a held sum and a link in the drawer, a notice at its last second and past it, the windows at their last
/// second and past it, a judge gone with a claim waiting for the next, a second judge offered, no judge at all. Every
/// run is taken to its end by strangers and the clock and held against the papers. `ORDER=1` prints the lines
/// (`ORDER_K` one state, `ORDER_FROM` and `ORDER_TO` a range of the first act).
contract AdvA6Order is AdvA5Kit {
    uint256 internal constant ACTS = 25;
    uint256 internal constant STATES = 16;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    uint256 internal constant NEW_J = 0xC0DE0A63;

    bool internal arrears_;
    bool internal guild_;
    address[] internal members;
    bytes32[] internal words;
    uint256[4] internal jpk = [uint256(0xA6001), 0xA6002, 0xA6003, 0xA6004];
    address internal movedJ; // the seated address whose record went to NEW_J
    bytes internal opening; // the papers of the opening, in the drawer
    address internal here;
    bytes internal link; // a link both sides signed, in the drawer
    bytes internal relS; // each side's word to `Release()`, in the other's hand
    bytes internal relP;
    uint256 internal mask;
    int256[3] internal base;

    function setUp() public {
        setUpBase();
        for (uint256 i = 0; i < 4; i++) {
            members.push(vm.addr(jpk[i]));
            words.push(WORD);
        }
        _engage();
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _engage() internal {
        bytes32 th = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(th, members, words, keccak256("roster"), type(uint64).max, address(0));
    }

    function _claimTypes() internal view returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        Rung[] memory a = new Rung[](3);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 12 days, keccak256("unpaid"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 1);
        b[2] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[1] = ClaimType(1, 12 days, keccak256("failure"), 1, b);
        Rung[] memory c = new Rung[](2);
        c[1] = rung(0, 0, 0, 0, arrears_ ? 0 : 10000, 60 ether, 1);
        cts[2] = ClaimType(1, 12 days, keccak256("prepaid"), 0, c);
    }

    /// The papers, signed; nothing deployed, nothing opened.
    function _sign(bool g, bool auto_) internal {
        fundBoth();
        guild_ = g;
        Q memory q = defaultQuote(auto_);
        (q.feeMin, q.feeMax, q.premiumBps, q.offerWindow) = (10 ether, 10 ether, 1000, 1 days);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = g ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, 2 days, !arrears_);
        (t.offer.bond, t.offer.depositPeriods, t.offer.notice) = (200 ether, 5, 1);
        t.offer.claimTypes = _claimTypes();
        _papers(t, q);
        _count0();
        this.signX(t, quote);
    }

    function signX(ContractTerms memory t, bytes memory quote) external {
        (id,) = contractIdOf(t);
        here = instanceOf(t);
        (inst, tm, bn) = (Miknah(here), MiknahTerm(here), MiknahBench(here));
        (headH, seq) = (t.offer.termsHash, 0);
        (pk[0], pk[1]) = (SERVING_PK, PAYING_PK);
        opening = abi.encodeCall(
            Miknah.init,
            (t, quote, servingSig(t), payingSig(t), guild_ ? members : new address[](0), guild_ ? words : new bytes32[](0))
        );
        _raise();
        link = _linkData();
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        (relS, relP) = (_word(0, h), _word(1, h));
    }

    /// More dues, a larger bond, and a sum for the serving side at once.
    function _raise() internal {
        _newLink(5, 0, 260 ether, 2);
        _item(50 ether, 1, 0, 0);
        _item(7 ether, 0, 0, 0);
    }

    function _init() internal returns (bool ok) {
        if (here.code.length == 0) deployThrough(id, proxyInitcode());
        vm.prank(STRANGER, STRANGER);
        (ok,) = here.call(opening);
    }

    function _phase() internal view returns (uint8) {
        return here.code.length == 0 ? 0 : bn.status().phase;
    }

    function _roll(uint256 n) internal {
        vm.roll(vm.getBlockNumber() + n);
    }

    function _redraw() internal returns (bool ok) {
        (ok,) = _as(STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
    }

    function _live(bool g, bool auto_) internal {
        _sign(g, auto_);
        require(_init(), "init");
        if (g) {
            _roll(1);
            require(_redraw(), "draw");
        }
        if (!auto_) require(_acceptIt(), "accept");
    }

    function _pay() internal {
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)), "pay");
    }

    function _to(uint256 n, uint256 past) internal {
        vm.warp(uint256(bn.status().t0) + n * P_ + past);
    }

    function _held() internal {
        _newLink(5, 0, 200 ether, 1);
        _item(33 ether, 0, 0, uint64(vm.getBlockTimestamp() + 4 days));
        (bool ok,) = _register();
        require(ok, "a link with a held sum");
        _linkLanded();
        _raise(); // the drawer's link follows it
        link = _linkData();
    }

    // ---- the states ----

    function _state(uint256 k) internal {
        if (k < 7) return _stateOpening(k);
        bool g = k == 12 || k == 13 || k == 15;
        _live(g, k != 13);
        if (k == 7) _held();
        _pay();
        if (k == 7) return _to(0, 4 days); // a held sum due this second, the link in the drawer
        _to(1, 0);
        _pay();
        if (k <= 11) return _stateEnding(k);
        _to(2, 1 days);
        // the third period unpaid; a claim followed up; the judge gone
        _must(_s(), _fileData(0, 2), "file");
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        if (k != 15) _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        (bool ok,) = _resign(_judge(0), 0);
        require(ok, "resign");
        if (k == 14 || k == 15) vm.warp(vm.getBlockTimestamp() + 1 days);
        _roll(1);
        if (k == 13) require(_redraw(), "the second offer");
    }

    /// 0 signed; 1 the named judge's offer open, 2 at its last second, 3 past it; 4 the draw armed in this block, 5
    /// open, 6 lost.
    function _stateOpening(uint256 k) internal {
        _sign(k > 3, k == 5);
        if (k == 0) return;
        require(_init(), "init");
        if (k == 2 || k == 3) vm.warp(vm.getBlockTimestamp() + 1 days + (k - 2));
        if (k == 5) _roll(1);
        if (k == 6) _roll(257);
    }

    /// 8 notice given, the term's last second; 9 the stop; 10 the windows' last second; 11 the next.
    function _stateEnding(uint256 k) internal {
        _must(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
        uint256 stop = bn.status().tStop;
        vm.warp(k == 8 ? stop - 1 : (k == 9 ? stop : stop + 12 days + (k - 10)));
    }

    // ---- the acts ----

    function _judge(uint64 seat) internal view returns (address) {
        return inst.seatOf(id, seat).judge;
    }

    function _actor(address j) internal view returns (address) {
        return j == movedJ ? vm.addr(NEW_J) : j;
    }

    function _seat() internal view returns (uint64) {
        return bn.status().standing - 1;
    }

    function _acceptIt() internal returns (bool ok) {
        if (bn.status().standing == 0) return false;
        (ok,) = _as(_actor(_judge(_seat())), abi.encodeCall(Miknah.accept, (id, _seat())));
    }

    function _act(uint256 a) internal returns (bool ok) {
        if (a == 0) return _init();
        if (here.code.length == 0) return a > 16 && a < 20 && _moves(a);
        if (a == 1) return _redraw();
        if (a == 2) return _acceptIt();
        if (a == 3) {
            if (bn.status().standing == 0) return false;
            (ok,) = _resign(_actor(_judge(_seat())), _seat());
        } else if (a == 4) ok = _advance();
        else if (a == 5) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        else if (a == 6) ok = _phase() == 2 && _creditBy(STRANGER);
        else if (a == 7) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.terminate, (0, "")));
        else if (a == 8) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")));
        else if (a == 9) (ok,) = _as(_s(), _fileData(0, 2));
        else if (a == 10) (ok,) = _as(_p(), _fileData(2, 1));
        else if (a == 11) (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        else if (a == 12) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.release, ("", relP)));
        else if (a == 13) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.release, (relS, "")));
        else ok = _more(a);
    }

    function _more(uint256 a) internal returns (bool ok) {
        if (a == 14) (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)));
        else if (a == 15) ok = _sweeps();
        else if (a == 16) {
            (ok,) = _as(STRANGER, link);
            if (!ok) return false;
            _raise();
            _linkLanded();
        } else if (a < 21) ok = _moves(a);
        else if (a == 21) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")));
        else if (a == 22) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")));
        else if (a == 23) ok = _ruling();
        else (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
    }

    function _sweeps() internal returns (bool) {
        bytes32 h = keccak256(abi.encode(bn.escrow()));
        _as(STRANGER, abi.encodeCall(Miknah.sweep, (_p(), address(tok))));
        return h != keccak256(abi.encode(bn.escrow()));
    }

    function _moves(uint256 a) internal returns (bool ok) {
        if (a == 17 || a == 18) return _move(uint8(a - 17));
        if (a == 20) {
            // the guild records another panel: the contract that is open knows only its own
            vm.prank(GUILD, GUILD);
            pbook.engage(logicHash(), members, words, keccak256("another roster"), type(uint64).max, address(0));
            return true;
        }
        if (movedJ != address(0)) return false;
        address j = guild_ ? (_phase() != 0 && bn.status().seats != 0 ? _judge(uint64(bn.status().seats - 1)) : members[0]) : JUDGE_A;
        vm.prank(j);
        sbook.declare(vm.addr(NEW_J));
        vm.prank(vm.addr(NEW_J));
        sbook.accede(j);
        movedJ = j;
        return true;
    }

    function logicHash() public view returns (bytes32) {
        return logic.PROXY_CODEHASH();
    }

    function _ruling() internal returns (bool ok) {
        if (bn.status().claims == 0 || bn.claimOf(0).seat == 0) return false;
        uint64 seat = bn.claimOf(0).seat - 1;
        ok = _ruleOn(_actor(_judge(seat)), seat, 1);
    }

    /// `advance` never refuses: it counts as done where it changed the seat or the phase.
    function _advance() internal returns (bool) {
        uint256 n = bn.status().seats;
        bytes32 h = keccak256(abi.encode(bn.status()));
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, n == 0 ? 0 : uint64(n - 1))), "advance");
        return h != keccak256(abi.encode(bn.status()));
    }

    // ---- the end ----

    function _wealthJ() internal view override returns (uint256 w) {
        w = tok.balanceOf(JUDGE_A) + tok.balanceOf(vm.addr(NEW_J));
        for (uint256 i = 0; i < 4; i++) w += tok.balanceOf(members[i]);
    }

    function _draws() internal override {
        uint256 n = bn.status().seats;
        for (uint64 s = 0; s < n; s++) {
            address j = _judge(s);
            (, uint256 c) = inst.accountOf(j, address(tok));
            if (c != 0) _must(_actor(j), abi.encodeCall(Miknah.withdraw, (address(tok), j, j)), "the judge draws");
        }
    }

    function _drawIfAny() internal override {
        _open();
        MiknahStore.Status memory s = bn.status();
        if (s.pendingDraw) {
            if (vm.getBlockNumber() == s.drawBlock) _roll(1);
            _redraw();
        }
        if (bn.status().standing != 0) _acceptIt();
    }

    /// The opening papers, where nobody has landed them, are landed; an opening contract is taken to its first period
    /// or its void.
    function _open() internal {
        if (_phase() == 0) _init();
        if (_phase() == 0) {
            // refused for good: the sides start again another day, and nothing of this one moved
            return;
        }
        for (uint256 i = 0; i < 8 && bn.status().phase == 1; i++) {
            if (bn.status().pendingDraw) {
                if (vm.getBlockNumber() == bn.status().drawBlock) _roll(1);
                if (!_redraw()) _advance();
            } else if (!_acceptIt()) {
                _advance();
            }
        }
    }

    function _toTheEnd() internal {
        if (_phase() < 2) _open();
        if (_phase() == 0) {
            assertTrue(_wealthS() == s0 && _wealthP() == p0, "nothing opened, nothing moved");
            return;
        }
        if (_phase() == 2) _finish();
        else _drain();
        if (bn.status().terminal == 2) {
            assertTrue(_wealthS() == s0 && _wealthP() == p0 && _wealthJ() == j0, "void, and every unit home");
        } else {
            _audit();
        }
    }

    // ---- the runs ----

    function runX(uint256 a, uint256 b, uint256 c) external {
        uint256 m = _act(a) ? 1 : 0;
        if (b < ACTS && _act(b)) m |= 2;
        if (c < ACTS && _act(c)) m |= 4;
        mask = m;
        _toTheEnd();
    }

    function _run(uint256 k, uint256 a, uint256 b, uint256 c, bool say) internal {
        uint256 snap = vm.snapshotState();
        this.runX(a, b, c);
        if (say) this.sayX(k, a, b, c);
        vm.revertToStateAndDelete(snap);
    }

    function sayX(uint256 k, uint256 a, uint256 b, uint256 c) external view {
        string memory l = string.concat("L,", vm.toString(k), arrears_ ? ",0," : ",1,", vm.toString(a), ",", vm.toString(b));
        l = string.concat(l, ",", vm.toString(c), ",", vm.toString(mask), ",", _d(_wealthS(), s0, 0));
        console2.log(string.concat(l, ",", _d(_wealthP(), p0, 1), ",", _d(_wealthJ(), j0, 2)));
    }

    function _d(uint256 a, uint256 b, uint256 i) internal view returns (string memory) {
        return vm.toString((int256(a) - int256(b) - base[i]) / 1e15);
    }

    function stateX(uint256 k) external {
        _state(k);
    }

    function baseX() external returns (int256[3] memory w) {
        _toTheEnd();
        w = [int256(_wealthS()) - int256(s0), int256(_wealthP()) - int256(p0), int256(_wealthJ()) - int256(j0)];
    }

    function _table(uint256 k, bool arr, bool three) internal {
        bool say = vm.envOr("ORDER", uint256(0)) != 0;
        uint256 every = say ? 1 : (three ? 397 : 17); // a part of the table unless the whole of it is asked for
        arrears_ = arr;
        this.stateX(k);
        uint256 snap = vm.snapshotState();
        int256[3] memory w = this.baseX();
        vm.revertToState(snap);
        base = w;
        uint256 to = say ? vm.envOr("ORDER_TO", ACTS) : ACTS;
        for (uint256 a = say ? vm.envOr("ORDER_FROM", uint256(0)) : 0; a < to; a++) {
            for (uint256 b = 0; b <= ACTS; b++) {
                if (!three && (a * 26 + b + k) % every == 0) _run(k, a, b, ACTS, say);
                for (uint256 c = 0; three && c < ACTS && b < ACTS; c++) {
                    if (a != b && b != c && a != c && (a * 676 + b * 26 + c + k) % every == 0) _run(k, a, b, c, say);
                }
            }
        }
    }

    function gridX(uint8 k, bool arr, bool three) external {
        _table(k, arr, three);
    }

    function _tables(bool arr, bool three) internal {
        uint256 only = vm.envOr("ORDER_K", STATES); // the whole table is asked for a state at a time
        for (uint8 k = 0; k < STATES; k++) {
            if (only < STATES && k != only) continue;
            uint256 snap = vm.snapshotState();
            this.gridX(k, arr, three);
            vm.revertToStateAndDelete(snap);
        }
    }

    function test_A6_order_pairs_arrears() public {
        _tables(true, false);
    }

    function test_A6_order_pairs_advance() public {
        _tables(false, false);
    }

    function test_A6_order_triples_arrears() public {
        _tables(true, true);
    }

    function test_A6_order_triples_advance() public {
        _tables(false, true);
    }
}
