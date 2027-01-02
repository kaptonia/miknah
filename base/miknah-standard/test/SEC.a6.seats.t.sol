// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// Every short history of the seats (standard s3 to s6), from the opening and from a live contract, on both tracks,
/// with the judge's consent carried and without: twenty acts tried at every node, by whoever may take them, and after
/// each one the whole case read back against the text of s3 and s6 and against the node it came from. From every leaf
/// strangers, the clock and one side's notice alone bring the contract to its end and every coin out of it.
/// `SEC_A6_DEPTH` sets the depth (default 4).
contract SECa6Seats is SECa6Kit {
    uint256 internal constant ACTS = 20;

    /// What the walk has seen, kept over every step back.
    struct Tally {
        uint256 nodes;
        uint256 refusals;
        uint256 leaves;
        uint256[20] done; // each act, the times it moved something
        uint256[6] states; // seats read in each state
        uint256[3] terminals;
    }

    Tally internal tl;
    bool internal guild_;
    string internal path;

    struct Was {
        uint8 state;
        uint64 accepted;
        uint64 windowStart;
        uint64 windowEnd;
        address judge;
    }

    function setUp() public {
        setUpBase();
        fundBoth();
        _pool(3);
    }

    // ------------------------------------------------------------------ the acts

    function _openClaim(uint8 step) internal view returns (bool, uint64) {
        uint256 n = _st().claims;
        for (uint64 i = 0; i < n; i++) {
            if (bn.claimOf(i).step == step) return (true, i);
        }
        return (false, 0);
    }

    /// The first seat in flight of the kind asked for: an offer, an accepted standing seat, a claim's seat, a claim's
    /// seat with a ruling due.
    function _seat(uint256 kind) internal view returns (bool, uint64) {
        uint256 n = _st().seats;
        for (uint64 i = 0; i < n; i++) {
            IGaleedVenue.Seat memory s = inst.seatOf(id, i);
            if (s.state > 1) continue;
            uint256 k = s.rungs == 0 ? (s.accepted == 0 ? 0 : 1) : (s.state == 0 ? 2 : 3);
            if (k == kind) return (true, i);
        }
        return (false, 0);
    }

    function _try(address who, bytes memory data) internal returns (bool ok) {
        (ok,) = _as(who, data);
    }

    /// One act; false where it is refused or finds nothing to do.
    function _act(uint256 a) internal returns (bool) {
        if (a < 10) return _actOfTheBench(a);
        return _actOfTheSides(a);
    }

    function _actOfTheBench(uint256 a) internal returns (bool) {
        bool has;
        uint64 x;
        if (a < 2) return _draws(a == 1);
        if (a == 2) {
            (has, x) = _seat(0);
            uint256 due = _heldAndDue();
            uint256[2] memory was = _paid();
            if (!has || !_try(_judge(x), abi.encodeCall(Miknah.accept, (id, x)))) return false;
            require(_paid()[1] - was[1] == due, "a fee that fell due while nobody stood goes back");
            return true;
        }
        if (a == 3) (has, x) = _seat(0);
        if (a == 4) (has, x) = _seat(1);
        if (a == 5) (has, x) = _seat(2);
        if (a == 6 || a == 7 || a == 8) (has, x) = _seat(3);
        if (a < 7) return has && _try(_judge(x), _resignData(x));
        if (a < 9) return has && _ruled(x, a == 7 ? 0 : inst.seatOf(id, x).rungMax);
        return _advanceAll();
    }

    /// The next block's draw, or the one that finds its seed gone. A member is left: it is seated, or the live contract
    /// draws again and the other never began. None is left: no judge, or void.
    function _draws(bool late) internal returns (bool) {
        MiknahStore.Status memory s = _st();
        if (!s.pendingDraw) return false;
        uint256 left = members.length - _drawnSoFar();
        uint256 due = _heldAndDue();
        uint256[2] memory was = _paid();
        vm.roll(vm.getBlockNumber() + (late ? 258 : 1));
        if (!_try(STRANGER, _drawData())) return false;
        MiknahStore.Status memory t = _st();
        if (late) {
            require(s.phase == 2 ? t.pendingDraw && !t.noJudge && t.seats == s.seats : t.phase == 3, "a lost seed");
        } else if (left == 0) {
            require(s.phase == 2 && t.noJudge && t.seats == s.seats, "nobody is left");
        } else {
            require(t.seats > s.seats && t.standing == s.seats + 1, "a member is seated");
            bool taken = inst.seatOf(id, t.standing - 1).accepted != 0;
            require(s.phase == 1 || _paid()[1] - was[1] == (taken ? due : 0), "a fee that fell due while nobody stood");
        }
        return true;
    }

    function _drawnSoFar() internal view returns (uint256 n) {
        uint256 k = _st().seats;
        for (uint64 i = 0; i < k; i++) {
            if (inst.seatOf(id, i).rungs == 0) n++;
        }
    }

    /// The standby fee held for a period that has run out, or for a term that has stopped.
    function _heldAndDue() internal view returns (uint256) {
        MiknahStore.Status memory s = _st();
        bool due = (s.lastSet && vm.getBlockTimestamp() >= s.tStop)
            || vm.getBlockTimestamp() >= uint256(s.t0) + (uint256(s.heldPeriod) + 1) * P_;
        return due ? bn.escrow().standbyHeld : 0;
    }

    /// The ruling does what `outcomeOf` said of it (galeed.venue/1 s2.12): the seat's state, each side's share, the fee.
    function _ruled(uint64 x, uint64 r) internal returns (bool) {
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, x, r, "");
        uint256[2] memory was = _paid();
        if (!_try(_judge(x), _ruleData(x, r))) return false;
        uint256[2] memory now_ = _paid();
        IGaleedVenue.Seat memory s = inst.seatOf(id, x);
        require(s.state == o.state && s.rulingCredited == o.rulingFee, "the ruling reported");
        require(now_[0] - was[0] == o.shares[0] && now_[1] - was[1] == o.shares[1], "its shares");
        return true;
    }

    function _paid() internal view returns (uint256[2] memory v) {
        (v[0], v[1],) = bn.paidOut();
    }

    /// One seat's clock run by a stranger, never refused, and done as `advanceOf` said: the seat's state, and the share
    /// where one is reported (a contract that ends, and a held fee that goes back, are outside the report).
    function _advanceOne(uint64 i, bool seated) internal {
        IGaleedVenue.Outcome memory o;
        if (seated) o = inst.advanceOf(id, i);
        uint256[2] memory was = _paid();
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, i)), "advance never refuses");
        if (!seated) return;
        require(inst.seatOf(id, i).state == o.state, "the clock's end reported");
        uint256[2] memory now_ = _paid();
        for (uint256 k = 0; k < 2; k++) {
            require(o.shares[k] == 0 || now_[k] - was[k] == o.shares[k], "its shares");
        }
    }

    function _actOfTheSides(uint256 a) internal returns (bool) {
        bool has;
        uint64 x;
        if (a == 10) return _try(SERVING, _fileData(0, 2));
        if (a == 11) return _try(PAYING, _fileData(1, 2));
        if (a == 12) {
            (has, x) = _openClaim(1);
            return has && _try(_side(x == 0 ? _respondent(0) : _respondent(x)), abi.encodeCall(MiknahTerm.contest, (x, "")));
        }
        if (a == 13) {
            (has, x) = _openClaim(2);
            return has && _try(_side(1 - _respondent(x)), abi.encodeCall(MiknahTerm.followUp, (x, "")));
        }
        if (a == 14) {
            (has, x) = _openClaim(1);
            return has && _try(_side(_respondent(x)), abi.encodeCall(MiknahTerm.respondPay, (x, "")));
        }
        if (a == 15) return _advanceClaims();
        if (a == 16) return _try(PAYING, abi.encodeCall(MiknahTerm.pay, (_st().settled)));
        if (a == 17) return _pass();
        if (a == 18) return _st().phase == 2 && _try(SERVING, abi.encodeCall(MiknahTerm.release, ("", _word(1, _releaseHash()))));
        // the second the period running ends
        MiknahStore.Status memory s = _st();
        if (s.phase != 2) return false;
        vm.warp(uint256(s.t0) + ((vm.getBlockTimestamp() - s.t0) / P_ + 1) * P_);
        _next();
        return true;
    }

    function _respondent(uint64 c) internal view returns (uint8) {
        (uint8 claimant,,,,,) = bn.typeOf(bn.claimOf(c).ctype);
        return 1 - claimant;
    }

    /// Every seat's own clock and the draw's, by a stranger. `advance` never refuses.
    function _advanceAll() internal returns (bool moved) {
        bytes32 h = keccak256(abi.encode(_st()));
        uint256 n = _st().seats;
        for (uint64 i = 0; i < n || i == 0; i++) {
            _advanceOne(i, i < n);
        }
        moved = h != keccak256(abi.encode(_st()));
    }

    function _advanceClaims() internal returns (bool moved) {
        uint256 n = _st().claims;
        for (uint64 i = 0; i < n; i++) {
            if (_try(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)))) moved = true;
        }
    }

    /// The second after the nearest clock still running: a seat's window, a claim's, the draw's.
    function _pass() internal returns (bool) {
        uint256 t = type(uint256).max;
        uint256 now_ = vm.getBlockTimestamp();
        MiknahStore.Status memory s = _st();
        for (uint64 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory v = inst.seatOf(id, i);
            if (v.state <= 1 && v.windowEnd >= now_ && v.windowEnd < t) t = v.windowEnd;
        }
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            if (c.step == 1 && c.respondBy >= now_ && c.respondBy < t) t = c.respondBy;
            if (c.step == 2 && c.followBy >= now_ && c.followBy < t) t = c.followBy;
        }
        if (s.pendingDraw && s.phase == 1 && s.drawDeadline >= now_ && s.drawDeadline < t) t = s.drawDeadline;
        if (t == type(uint256).max) return false;
        vm.warp(t + 1);
        vm.roll(vm.getBlockNumber() + 2);
        return true;
    }

    // ------------------------------------------------------------------ what every state must be

    function _read() internal view returns (Was[] memory w) {
        w = new Was[](_st().seats);
        for (uint64 i = 0; i < w.length; i++) {
            IGaleedVenue.Seat memory s = inst.seatOf(id, i);
            w[i] = Was(s.state, s.accepted, s.windowStart, s.windowEnd, s.judge);
        }
    }

    /// s3's life of a seat: what may follow what, and nothing after a terminal value.
    function _follows(Was memory a, Was memory b) internal pure returns (bool) {
        if (a.judge != b.judge) return false;
        if (a.state > 1) return keccak256(abi.encode(a)) == keccak256(abi.encode(b));
        if (a.accepted != 0 && b.accepted != a.accepted) return false;
        if (a.accepted == 0 && b.accepted == 0 && b.state != 0 && b.state != 3 && b.state != 5) return false;
        if (a.state == 1 && b.state == 0) return false;
        return b.state != 2 || a.accepted != 0;
    }

    /// `lapsed` is a ruling window that ran out and nothing else, by whichever seat the judge left; a disputed seat
    /// whose window has run out closes only with its claim.
    function _silence(uint256 seat, uint64 windowEnd, uint8 state) internal view returns (bool) {
        bool ranOut = vm.getBlockTimestamp() > windowEnd;
        if (state == 4) return ranOut;
        if (state != 5 || !ranOut) return true;
        bytes32 class = inst.seatOf(id, uint64(seat)).termsHash;
        for (uint64 i = 0; i < _st().claims; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            (,,,, bytes32 h,) = bn.typeOf(c.ctype);
            if (h == class) return c.step == 4 && c.outcome == 4;
        }
        return false;
    }

    function _checkSeats(Was[] memory was) internal {
        MiknahStore.Status memory st = _st();
        Was[] memory is_ = _read();
        require(is_.length >= was.length, "a seat is never taken away");
        for (uint256 i = 0; i < was.length; i++) {
            require(_follows(was[i], is_[i]), string.concat("a seat's life ", path));
            if (was[i].state == 1) require(_silence(i, was[i].windowEnd, is_[i].state), string.concat("a judge's silence ", path));
        }
        uint256 standingInFlight;
        uint256 claimSeats;
        for (uint64 i = 0; i < is_.length; i++) {
            tl.states[is_[i].state]++;
            IGaleedVenue.Seat memory s = inst.seatOf(id, i);
            require(s.judge != SERVING && s.judge != PAYING, "no party sits");
            require(s.rulingCredited == 0 || s.state == 2, "a ruling fee is a ruled seat's");
            if (s.rungs == 0) {
                for (uint64 k = 0; k < i; k++) {
                    require(inst.seatOf(id, k).rungs != 0 || is_[k].judge != s.judge, "nobody is drawn twice");
                }
            }
            if (s.state > 1) continue;
            require(st.standing != 0 && is_[st.standing - 1].judge == s.judge, "every seat in flight is the standing judge's");
            if (s.rungs == 0) {
                standingInFlight++;
                require(uint256(st.standing) == uint256(i) + 1 && s.state == 0, "the standing seat");
                require(s.accepted == 0 ? s.windowEnd == s.windowStart + OFFER : (s.windowStart | s.windowEnd) == 0, "its window");
            } else {
                claimSeats++;
                require(s.accepted != 0 && is_[st.standing - 1].accepted != 0, "no claim's seat before the judge's word");
            }
        }
        require(standingInFlight == (st.standing != 0 ? 1 : 0), "one standing seat at most");
        _checkClaims(st, claimSeats);
    }

    function _checkClaims(MiknahStore.Status memory st, uint256 claimSeats) internal view {
        bool stands = st.standing != 0 && inst.seatOf(id, st.standing - 1).accepted != 0;
        uint256 open_;
        for (uint64 i = 0; i < st.claims; i++) {
            MiknahStore.Claim memory c = bn.claimOf(i);
            if (c.step == 4) {
                require(c.seat == 0 && c.outcome != 0 && c.lfClaimant + c.lfRespondent == 0, "an ended claim holds nothing");
                continue;
            }
            open_++;
            require((c.seat != 0) == stands, "an open claim has a seat exactly where a judge stands");
            if (c.seat == 0) continue;
            IGaleedVenue.Seat memory s = inst.seatOf(id, c.seat - 1);
            require(s.state == (c.step == 3 ? 1 : 0), "a ruling is due where it was followed up");
            require(s.amount == c.demand && s.rungMax == c.rung && s.rungMin == 0, "the claim's seat");
            if (c.step == 3) require(s.windowEnd == s.windowStart + RULING, "a whole ruling window");
            else require(s.windowEnd == (c.step == 1 ? c.respondBy : c.followBy), "the window it stands under");
        }
        require(open_ == st.openClaims && open_ == claimSeats + (stands ? 0 : open_), "the open claims");
    }

    function _checkCase() internal {
        MiknahStore.Status memory st = _st();
        _solvent(string.concat("the ledger ", path));
        require(st.phase != 0, "opened");
        if (st.phase == 1) require(st.seats <= 3 && st.t0 == 0 && st.claims == 0 && !st.lastSet, "activating");
        if (st.phase == 1 && st.pendingDraw) require(_drawnSoFar() < members.length, "a draw with nobody left to draw");
        if (st.phase == 3) {
            require(st.standing == 0 && st.openClaims == 0 && !st.pendingDraw, "ended");
            require(st.terminal == (st.t0 == 0 ? 2 : st.noJudge ? 1 : 0), "the terminal");
            MiknahStore.Escrow memory e = bn.escrow();
            require(_ledger() == e.unpaid, "nothing is held for the contract any more");
        } else if (st.noJudge) {
            require(st.phase == 2 && st.standing == 0 && !st.pendingDraw, "no judge and none to come");
            require(st.lastSet && st.tStop <= vm.getBlockTimestamp(), "the term stopped");
        } else {
            require((st.standing != 0) != st.pendingDraw, "a judge, or a draw that anyone makes");
        }
        require(!st.pendingDraw || (st.drawDeadline != 0) == (st.phase == 1), "the draw's deadline");
        require(st.openClaims == 0 || (st.lastSet && st.tStop <= vm.getBlockTimestamp()), "a claim stopped the term");
        if (st.lastSet) require(st.settled <= st.lastPeriod + 1 && st.paidThrough <= st.settled, "the periods");
    }

    /// Nobody whose seat has ended, no key that is not the judge's, and nobody for the judge.
    function _checkWhoMayNot() internal {
        MiknahStore.Status memory st = _st();
        for (uint64 i = 0; i < st.seats; i++) {
            IGaleedVenue.Seat memory s = inst.seatOf(id, i);
            address who = s.state > 1 ? s.judge : STRANGER;
            require(!_try(who, abi.encodeCall(Miknah.accept, (id, i))), "accept");
            require(!_try(who, _resignData(i)), "resign");
            require(!_try(who, _ruleData(i, 0)), "rule");
            require(!_try(SERVING, _resignData(i)) && !_try(PAYING, _ruleData(i, 0)), "a party");
            tl.refusals += 5;
        }
    }

    // ------------------------------------------------------------------ the way out

    /// Strangers and the clock; the one act of a side is the paying side's notice, where nothing stopped the term.
    function _out() internal {
        for (uint256 k = 0; k < 40 && _st().phase != 3; k++) {
            _next();
            if (_st().pendingDraw) _try(STRANGER, _drawData());
            _advanceAll();
            _advanceClaims();
            if (_st().phase == 2 && !_st().lastSet) _must(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
            if (_st().phase == 2 && _try(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")))) break;
            vm.warp(vm.getBlockTimestamp() + 31 days);
            if (_seatIsAnOfferWithNoWindow()) revert("a seat nobody can move");
        }
        require(_st().phase == 3, string.concat("never ended ", path));
        tl.terminals[_st().terminal]++;
        uint256 n = _st().seats;
        for (uint64 i = 0; i < n; i++) {
            address j = _judge(i);
            _must(j, abi.encodeCall(Miknah.withdraw, (address(tok), j, address(uint160(j) + 0x100000))), "the judge's money");
        }
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (PAYING, address(tok))), "sweep");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (SERVING, address(tok))), "sweep");
        require(tok.balanceOf(address(inst)) == 0, string.concat("the last coin ", path));
        (uint256 a, uint256 b, uint256 c) = bn.paidOut();
        (uint256 ps, uint256 ss) = (tok.received(address(inst)), a + b + c);
        require(ps == ss, "what came in was credited, once");
    }

    function _seatIsAnOfferWithNoWindow() internal view returns (bool) {
        (bool has, uint64 x) = _seat(0);
        return has && inst.seatOf(id, x).windowEnd == 0;
    }

    // ------------------------------------------------------------------ the tree

    function actX(uint256 a) external returns (bool) {
        return _act(a);
    }

    function checkX(Was[] memory was) external {
        _checkSeats(was);
        _checkCase();
        _checkWhoMayNot();
    }

    function outX() external {
        _out();
    }

    function _walk(uint256 depth) internal {
        tl.nodes++;
        uint256 snap = vm.snapshotState();
        if (depth == 0) {
            tl.leaves++;
            this.outX();
            _back(snap);
            return;
        }
        vm.deleteStateSnapshot(snap);
        Was[] memory was = _read();
        string memory p = path;
        uint256 went;
        for (uint256 a = 0; a < ACTS; a++) {
            snap = vm.snapshotState();
            if (this.actX(a)) {
                went++;
                tl.done[a]++;
                path = string.concat(p, " ", vm.toString(a));
                this.checkX(was);
                _walk(depth - 1);
            }
            _back(snap);
        }
        if (went != 0) return;
        // nothing moves any more: the contract has ended, and everything in it can be taken
        require(_st().phase == 3, string.concat("a state nothing leads out of", p));
        snap = vm.snapshotState();
        tl.leaves++;
        this.outX();
        _back(snap);
    }

    /// Back to the parent, the tally kept.
    function _back(uint256 snap) internal {
        Tally memory keep = tl;
        vm.revertToStateAndDelete(snap);
        tl = keep;
    }

    function _run(string memory name, uint256 depth) internal {
        this.checkX(new Was[](0));
        _walk(depth);
        console2.log(name);
        console2.log("  nodes, leaves, refused acts", tl.nodes, tl.leaves, tl.refusals);
        console2.log("  released, no judge, voided", tl.terminals[0], tl.terminals[1], tl.terminals[2]);
        string memory s = "  acts";
        for (uint256 a = 0; a < ACTS; a++) {
            s = string.concat(s, " ", vm.toString(tl.done[a]));
        }
        console2.log(s);
        s = "  seats by state";
        for (uint256 a = 0; a < 6; a++) {
            s = string.concat(s, " ", vm.toString(tl.states[a]));
        }
        console2.log(s);
    }

    function _depth() internal view returns (uint256) {
        return vm.envOr("SEC_A6_DEPTH", uint256(4));
    }

    /// The first judge stands, the first period is paid and its fee held, both claims are in and followed up.
    function _live(bool auto_) internal {
        if (guild_) {
            _next();
            _must(STRANGER, _drawData(), "draw");
        }
        if (!auto_) _must(_judge(0), abi.encodeCall(Miknah.accept, (id, 0)), "accept");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay");
        vm.warp(vm.getBlockTimestamp() + 1 days);
    }

    function _disputed() internal {
        _must(SERVING, _fileData(0, 2), "file");
        _must(PAYING, _fileData(1, 2), "file");
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
    }

    function test_a6_seats_fromTheOpening_offers() public {
        guild_ = true;
        _begin(true, false);
        _run("guild, offers, from the opening", _depth() + 1);
        assertGt(tl.terminals[2], 0, "some never began");
    }

    /// Two offers have been declined and two members more stand in the pool: the third is the last.
    function test_a6_seats_fromTheThirdOffer() public {
        guild_ = true;
        _pool(5);
        _begin(true, false);
        for (uint64 k = 0; k < 2; k++) {
            _next();
            _must(STRANGER, _drawData(), "draw");
            _must(_judge(k), _resignData(k), "decline");
        }
        _run("guild, offers, two declined", _depth());
        assertGt(tl.terminals[2], 0, "some never began");
    }

    /// One member in the pool: its offer's end is the contract's.
    function test_a6_seats_fromTheOpening_aPoolOfOne() public {
        guild_ = true;
        _pool(1);
        _begin(true, false);
        _run("guild, offers, a pool of one", _depth());
        assertGt(tl.terminals[1] * tl.terminals[2], 0, "some never began, some lost the one judge there was");
    }

    function test_a6_seats_fromTheOpening_consentCarried() public {
        guild_ = true;
        _begin(true, true);
        _run("guild, consent carried, from the opening", _depth());
    }

    function test_a6_seats_live_offers() public {
        guild_ = true;
        _begin(true, false);
        _live(false);
        _run("guild, offers, live", _depth());
    }

    function test_a6_seats_disputed_offers() public {
        guild_ = true;
        _begin(true, false);
        _live(false);
        _disputed();
        _run("guild, offers, two claims", _depth());
    }

    function test_a6_seats_disputed_consentCarried() public {
        guild_ = true;
        _begin(true, true);
        _live(true);
        _disputed();
        _run("guild, consent carried, two claims", _depth());
    }

    function test_a6_seats_named() public {
        _begin(false, false);
        _run("named, from the opening", _depth());
    }

    function test_a6_seats_namedDisputed() public {
        _begin(false, false);
        _live(false);
        _disputed();
        _run("named, two claims", _depth());
        assertGt(tl.terminals[1], 0, "some lost their judge");
    }
}
