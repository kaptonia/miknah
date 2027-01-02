// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {A3Model} from "./FUZZ.a3.model.t.sol";
import {ProgRouter} from "./Fuzz.Support.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A plain token that remembers what passed from whom to whom, and that can refuse to pay an address.
contract A3Token {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => uint256) public out;
    mapping(address => mapping(address => uint256)) public moved;
    mapping(address => bool) public refused;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function refuse(address to, bool b) external {
        refused[to] = b;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        return _move(msg.sender, to, v);
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        allowance[from][msg.sender] -= v;
        return _move(from, to, v);
    }

    function _move(address from, address to, uint256 v) internal returns (bool) {
        require(!refused[to], "refused");
        balanceOf[from] -= v;
        balanceOf[to] += v;
        out[from] += v;
        moved[from][to] += v;
        return true;
    }
}

/// Where the layout keeps what the tests read by slot, by the compiler's own word: the terms `init` froze, from `_logic`
/// to `caseId`, one slot after another; and the logic's guard and its four books.
contract A3Slots is MiknahStore {
    function frozen() external pure returns (uint256 a, uint256 b) {
        assembly ("memory-safe") {
            a := _logic.slot
            b := caseId.slot
        }
    }

    function books() external pure returns (uint256[5] memory s) {
        assembly ("memory-safe") {
            mstore(s, _entered.slot)
            mstore(add(s, 32), _consented.slot)
            mstore(add(s, 64), _funds.slot)
            mstore(add(s, 96), _taken.slot)
            mstore(add(s, 128), _opened.slot)
        }
    }
}

/// Up to six contracts under one logic between three parties, each party a record of keys on the succession book that
/// it hands on at any moment, with four judges and guilds of them; every act of the standard under each form of
/// consent, at the seconds where something turns; and beside every contract the model of `A3Model`. After every act the
/// instance and the model agree in full, no other contract has moved, and each address has paid exactly what the acts
/// its side consented to come to.
contract A3World is MiknahBase {
    /// What a run leans on, and what it adds after every step.
    uint8 public constant KEYS = 0;
    uint8 public constant AMEND = 1;
    uint8 public constant CONSERVE = 2;
    uint8 public constant REGISTRY = 3;
    uint8 public constant VIEWS = 4;
    uint8 internal immutable mode;

    uint256 internal constant MOST = 6;
    uint256 internal constant NP = 3;
    uint256 internal constant NJ = 4;
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");
    address internal constant NOBODY = address(0x3000000000000000000000000000000000000a3A);

    struct K {
        Miknah m;
        A3Model g;
        bytes32 id;
        bytes32 offerHash;
        uint8 sp; // the parties, by number
        uint8 pp;
        address sKey; // as the terms record them
        address pKey;
        address payout;
        address sFund;
        address pFund;
        ProgRouter router;
    }

    K[] internal ks;
    mapping(uint256 => address[]) internal panelOf;
    mapping(uint256 => bytes) internal openedBy; // the call of `init`, as it was sent
    A3Token internal t;
    A3Token internal other;

    uint256[][NP] internal line; // each party's private keys, the one in office last
    uint256[NP] internal declared; // a key the party declared and that has not acceded
    address[NJ] internal judge;
    address[] internal purses; // every address any money may stand at
    mapping(address => bool) internal known;
    mapping(address => uint256) internal due; // what each address was to pay, act by act
    mapping(address => bool) internal dry; // no allowance to the logic
    uint256 internal turns;
    uint256 internal logicBalance;

    // what the runs of one kind keep
    uint256 internal first; // the slots of the terms `init` froze
    uint256 internal last;
    mapping(address => bytes32) internal frozen;
    uint256[5] internal book; // the logic's guard, consents, bonds, offers, instances
    bytes32[] internal entries; // entries of the books seen true
    mapping(bytes32 => bool) internal seen;
    uint256 internal openings; // of them, in the book of instances
    uint256 internal offers;
    uint256 internal answered; // views that answered, and that refused
    uint256 internal refusedN;

    // tallies
    mapping(bytes32 => uint256) internal tally;
    string[] internal names;
    uint256 internal pullsN;
    uint256 internal pullsMoved; // of them, from a key that took the record up after the opening

    constructor(uint8 mode_) {
        mode = mode_;
        setUpBase();
        t = new A3Token();
        other = new A3Token();
        for (uint256 i = 0; i < NP; i++) {
            line[i].push(uint256(keccak256(abi.encode("a3 party", i))) >> 4);
            _purse(_now(i));
            for (uint256 j = 0; j < 2; j++) _purse(_place(i, j));
        }
        for (uint256 i = 0; i < NJ; i++) judge[i] = address(uint160(0x7A3000 + i));
        for (uint256 i = 0; i < NJ; i++) _purse(_judgePayout(i));
        // what the logic holds is what somebody sent it, before and beside the standard
        logicBalance = 1234567;
        t.mint(address(logic), logicBalance);
        A3Slots s = new A3Slots();
        (first, last) = s.frozen();
        book = s.books();
    }

    // ------------------------------------------------------------------ small things

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _in(uint256 x, uint256 lo, uint256 hi) internal pure returns (uint256) {
        return lo + x % (hi - lo + 1);
    }

    function _clockNow() internal view returns (uint256) {
        return vm.getBlockTimestamp();
    }

    function _note(string memory name) internal {
        bytes32 h = keccak256(bytes(name));
        if (tally[h]++ == 0) names.push(name);
    }

    function _pk(uint256 p) internal view returns (uint256) {
        return line[p][line[p].length - 1];
    }

    function _now(uint256 p) internal view returns (address) {
        return vm.addr(_pk(p));
    }

    function _root(uint256 p) internal view returns (address) {
        return vm.addr(line[p][0]);
    }

    function _place(uint256 p, uint256 j) internal pure returns (address) {
        return address(uint160(0x5A3000 + 16 * p + j));
    }

    function _judgePayout(uint256 i) internal pure returns (address) {
        return address(uint160(0x9A3000 + i));
    }

    function _purse(address a) internal {
        if (known[a]) return;
        known[a] = true;
        purses.push(a);
        t.mint(a, 1e40);
        vm.prank(a);
        t.approve(address(logic), type(uint256).max);
    }

    /// An end as the standard reads it now: the side's own key is the key in office.
    function _end(address a, address key, uint256 p) internal view returns (address) {
        return a == key ? _now(p) : a;
    }

    function _sFund(K storage k) internal view returns (address) {
        return _end(k.sFund, k.sKey, k.sp);
    }

    function _pFund(K storage k) internal view returns (address) {
        return _end(k.pFund, k.pKey, k.pp);
    }

    function _payout(K storage k) internal view returns (address) {
        return _end(k.payout, k.sKey, k.sp);
    }

    function _party(K storage k, uint8 side) internal view returns (uint256) {
        return side == 0 ? k.sp : k.pp;
    }

    function _recorded(K storage k, uint8 side) internal view returns (address) {
        return side == 0 ? k.sKey : k.pKey;
    }

    // ------------------------------------------------------------------ the act, on both

    struct Act {
        uint256 at; // which contract
        string name;
        address by;
        bytes real;
        bytes model;
    }

    /// The model first, then the instance; they take the act or refuse it together, and agree in everything after.
    function _do(Act memory a) internal returns (bool ok) {
        K storage k = ks[a.at];
        bytes32[] memory was = _others(a.at);
        k.g.ends(_payout(k), _sFund(k), _pFund(k));
        vm.recordLogs();
        (ok,) = address(k.g).call(a.model);
        bytes32 words = ok ? _words(vm.getRecordedLogs(), address(k.g)) : bytes32(0);
        (uint256 s, uint256 p) = (k.g.fromServing(), k.g.fromPaying()); // zero where it refused
        vm.recordLogs();
        vm.prank(a.by, a.by);
        (bool real, bytes memory why) = address(k.m).call(a.real);
        if (real != ok) {
            console2.log(a.name, real ? "taken by the instance, refused by the model" : "refused by the instance, taken by the model");
            console2.logBytes(why);
            assertEq(real, ok, a.name);
        }
        _note(string.concat(a.name, ok ? "" : " refused"));
        Vm.Log[] memory logs = vm.getRecordedLogs();
        if (!ok) logs = new Vm.Log[](0); // the recorder keeps what a frame said before it was undone
        if (ok) assertEq(_words(logs, address(k.m)), words, string.concat(a.name, ": the events"));
        _paidBy(a.at, s, p, logs);
        _agree(a.at);
        _apart(a.at, was);
    }

    /// What an account said in the act, each word once and in no order; but what the act itself carries: the opening's three
    /// words, a judge's entry, and the sweep of a token that is not the contract's.
    function _words(Vm.Log[] memory logs, address by) internal view returns (bytes32 all) {
        for (uint256 j = 0; j < logs.length; j++) {
            bytes32 w = logs[j].topics[0];
            if (logs[j].emitter != by || w == MiknahStore.Opened.selector || w == MiknahStore.PanelFrozen.selector) continue;
            if (w == MiknahStore.Priced.selector || w == IGaleedVenue.Anchored.selector) continue;
            if (w == MiknahStore.Swept.selector) {
                (address token,) = abi.decode(logs[j].data, (address, uint256));
                if (token != address(t)) continue;
            }
            unchecked {
                all = bytes32(uint256(all) + uint256(keccak256(abi.encode(logs[j].topics, logs[j].data))));
            }
        }
    }

    /// What each address has paid since the act: its side's part of the act, from the end the terms write for that side,
    /// and the logic said so in one `Pulled` for each sum, the paying side's first.
    function _paidBy(uint256 i, uint256 s, uint256 p, Vm.Log[] memory logs) internal {
        K storage k = ks[i];
        (address sf, address pf) = (_sFund(k), _pFund(k));
        due[sf] += s;
        due[pf] += p;
        if (s != 0) pullsN++;
        if (p != 0) pullsN++;
        if ((s != 0 && sf != k.sFund) || (p != 0 && pf != k.pFund)) pullsMoved++;
        for (uint256 j = 0; j < purses.length; j++) assertEq(t.out(purses[j]), due[purses[j]], "an address paid what its side's acts come to");
        uint256 n;
        for (uint256 j = 0; j < logs.length; j++) {
            if (logs[j].topics[0] != PULLED) continue;
            bool first = n++ == 0 && p != 0;
            _said(k, logs[j], first ? 1 : 0, first ? pf : sf, first ? p : s);
        }
        assertEq(n, (s == 0 ? 0 : 1) + (p == 0 ? 0 : 1), "one word for each sum");
    }

    function _said(K storage k, Vm.Log memory l, uint8 side, address fund, uint256 v) internal view {
        assertEq(l.emitter, address(logic), "said by the logic");
        assertEq(address(uint160(uint256(l.topics[1]))), _recorded(k, side), "under the key the terms record");
        assertEq(address(uint160(uint256(l.topics[2]))), fund, "from the fund the terms record, or its key in office");
        (address token, address inst, uint256 x) = abi.decode(l.data, (address, address, uint256));
        assertEq(token, address(t));
        assertEq(inst, address(k.m));
        assertEq(x, v, "the sum the act comes to");
    }

    // ------------------------------------------------------------------ the agreement

    function _agree(uint256 i) internal view {
        K storage k = ks[i];
        MiknahBench b = MiknahBench(address(k.m));
        if (keccak256(abi.encode(b.status())) != keccak256(abi.encode(k.g.status()))) _showStatus(b.status(), k.g.status());
        if (keccak256(abi.encode(b.escrow())) != keccak256(abi.encode(k.g.escrow()))) _showEscrow(b.escrow(), k.g.escrow());
        _agreeMoney(k, b);
        _agreeClaims(k, b);
        _agreeSeats(k);
    }

    function _agreeMoney(K storage k, MiknahBench b) internal view {
        {
            (uint256 a0, uint256 a1, uint256 a2) = b.paidOut();
            (uint256 g0, uint256 g1, uint256 g2) = k.g.paidOut();
            assertEq(a0, g0, "credited to the serving side");
            assertEq(a1, g1, "credited to the paying side");
            assertEq(a2, g2, "credited to judges");
        }
        uint256 has = t.balanceOf(address(b));
        assertEq(has, k.g.balance(), "what the instance holds");
        assertGe(has, _ledger(b), "no less than its ledger");
        assertEq(t.balanceOf(address(logic)), logicBalance, "the logic's balance");
        for (uint256 j = 0; j < purses.length; j++) {
            address a = purses[j];
            assertEq(k.m.owed(a, address(t)), k.g.owed(a), "owed");
            assertEq(t.moved(address(b), a), k.g.got(a), "sent");
        }
        for (uint256 j = 0; j < NJ; j++) {
            (address po, uint256 v) = k.m.accountOf(judge[j], address(t));
            assertEq(po, k.g.payoutOf(judge[j]), "a judge's payout");
            assertEq(v, k.g.claimable(judge[j]), "a judge's claimable");
        }
    }

    function _ledger(MiknahBench b) internal view returns (uint256) {
        MiknahStore.Escrow memory e = b.escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    function _agreeClaims(K storage k, MiknahBench b) internal view {
        MiknahStore.Status memory s = b.status();
        for (uint64 j = 0; j < s.claims; j++) {
            MiknahStore.Claim memory x = b.claimOf(j);
            if (keccak256(abi.encode(x)) != keccak256(abi.encode(k.g.claim(j)))) _showClaim(x, k.g.claim(j));
        }
        (bytes32 h, uint32 q, uint256 d, uint256 counted, uint32 n) = b.head();
        assertEq(h, k.g.head(), "head");
        assertEq(q, k.g.seq(), "seq");
        assertEq(d, k.g.dues(), "dues");
        assertEq(counted, k.g.dues() + k.g.ownSum(), "counted");
        assertEq(n, k.g.notice(), "notice");
        if (s.phase < 2) return;
        for (uint64 j = 0; j < 3; j++) _agreeDue(k, b, s.settled + j * j);
    }

    function _agreeDue(K storage k, MiknahBench b, uint64 n) internal view {
        (uint256 d, uint256 f, uint256 at) = b.dueOf(n);
        (uint256 gd, uint256 gf, uint256 gat) = k.g.dueOf(n);
        assertEq(d, gd, "a period's dues");
        assertEq(f, gf, "its standby fee");
        assertEq(at, gat, "its due second");
    }

    function _agreeSeats(K storage k) internal view {
        uint256 n = k.g.status().seats;
        for (uint64 j = 0; j < n; j++) {
            A3Model.Seat memory g = k.g.seat(j);
            IGaleedVenue.Seat memory x = k.m.seatOf(k.id, j);
            assertEq(x.judge, g.judge, "judge");
            assertEq(x.accepted, g.accepted, "accepted");
            assertEq(x.state, g.state, "state");
            assertEq(x.windowStart, g.from, "window start");
            assertEq(x.windowEnd, g.to, "window end");
            assertEq(x.standbyCredited, g.standby, "standby credited");
            assertEq(x.rulingCredited, g.ruling, "ruling credited");
            _agreeSeatFace(k, x, g);
            _agreeOutcomes(k, j, g);
        }
    }

    function _agreeSeatFace(K storage k, IGaleedVenue.Seat memory x, A3Model.Seat memory g) internal view {
        assertEq(x.token, address(t));
        address[5] memory p = [k.sKey, k.pKey, k.payout, k.sFund, k.pFund];
        for (uint256 j = 0; j < 5; j++) assertEq(x.parties[j], p[j], "the parties as recorded");
        assertEq(x.rungMin, 0);
        if (g.claim == 0) {
            MiknahStore.Escrow memory e = k.g.escrow();
            assertEq(x.amount, e.deposit + e.bond, "a standing seat's amount");
            assertEq(uint256(x.rungs) + x.rungMax, 0, "a standing seat's ladder");
            assertEq(x.termsHash, keccak256("terms document"), "a standing seat's document");
        } else {
            MiknahStore.Claim memory c = k.g.claim(g.claim - 1);
            assertEq(x.amount, c.demand, "a claim seat's amount");
            assertEq(x.rungMax, c.rung, "a claim seat's last rung");
            assertEq(x.rungs, k.g.ladderOf(c.ctype).length, "a claim seat's ladder");
            assertEq(x.termsHash, keccak256(abi.encode("a3 class", uint256(c.ctype))), "a claim seat's class");
        }
    }

    function _agreeOutcomes(K storage k, uint64 j, A3Model.Seat memory g) internal view {
        A3Model.Outcome memory a = k.g.advanceOf(j);
        IGaleedVenue.Outcome memory o = k.m.advanceOf(k.id, j);
        assertEq(o.state, a.state, "advanceOf's state");
        assertEq(o.shares[a.claimant], a.share, "advanceOf's share");
        assertEq(o.shares[1 - a.claimant] + o.standbyFee + o.rulingFee + o.rulingFeeFrom[0] + o.rulingFeeFrom[1], 0);
        uint256 last = g.claim == 0 ? 0 : k.g.claim(g.claim - 1).rung;
        for (uint64 r = 0; r <= last + 1; r++) {
            a = k.g.outcome(j, r);
            try k.m.outcomeOf(k.id, j, r, "") returns (IGaleedVenue.Outcome memory x) {
                assertTrue(a.answers, "outcomeOf answers");
                assertEq(x.state, 2);
                assertEq(x.shares[a.claimant], a.share, "outcomeOf's share");
                assertEq(x.shares[1 - a.claimant], 0);
                assertEq(x.rulingFee, a.fee, "outcomeOf's fee");
                assertEq(x.rulingFeeFrom[a.bearer], a.fee, "and who bears it");
                assertEq(x.rulingFeeFrom[1 - a.bearer], 0);
                assertEq(x.standbyFee, 0);
            } catch {
                assertFalse(a.answers, "outcomeOf refuses");
            }
        }
    }

    function _showStatus(MiknahStore.Status memory a, MiknahStore.Status memory b) internal pure {
        assertEq(a.phase, b.phase, "phase");
        assertEq(a.terminal, b.terminal, "terminal");
        assertEq(a.noJudge, b.noJudge, "noJudge");
        assertEq(a.t0, b.t0, "t0");
        assertEq(a.lastSet, b.lastSet, "lastSet");
        assertEq(a.lastPeriod, b.lastPeriod, "lastPeriod");
        assertEq(a.tStop, b.tStop, "tStop");
        assertEq(a.settled, b.settled, "settled");
        assertEq(a.openClaims, b.openClaims, "openClaims");
        assertEq(a.standing, b.standing, "standing");
        assertEq(a.seats, b.seats, "seats");
        assertEq(a.claims, b.claims, "claims");
        assertEq(a.pendingDraw, b.pendingDraw, "pendingDraw");
        assertEq(a.drawBlock, b.drawBlock, "drawBlock");
        assertEq(a.drawDeadline, b.drawDeadline, "drawDeadline");
        assertEq(a.paidThrough, b.paidThrough, "paidThrough");
        assertEq(a.heldPeriod, b.heldPeriod, "heldPeriod");
    }

    function _showEscrow(MiknahStore.Escrow memory a, MiknahStore.Escrow memory b) internal pure {
        assertEq(a.deposit, b.deposit, "deposit");
        assertEq(a.reserve, b.reserve, "reserve");
        assertEq(a.bond, b.bond, "bond");
        assertEq(a.rowPaying, b.rowPaying, "rowPaying");
        assertEq(a.rowServing, b.rowServing, "rowServing");
        assertEq(a.lf, b.lf, "lf");
        assertEq(a.depositTarget, b.depositTarget, "depositTarget");
        assertEq(a.bondTarget, b.bondTarget, "bondTarget");
        assertEq(a.locked, b.locked, "locked");
        assertEq(a.onceHeld, b.onceHeld, "onceHeld");
        assertEq(a.standbyHeld, b.standbyHeld, "standbyHeld");
        assertEq(a.unpaid, b.unpaid, "unpaid");
    }

    function _showClaim(MiknahStore.Claim memory a, MiknahStore.Claim memory b) internal pure {
        assertEq(a.ctype, b.ctype, "ctype");
        assertEq(a.rung, b.rung, "rung");
        assertEq(a.step, b.step, "step");
        assertEq(a.outcome, b.outcome, "outcome");
        assertEq(a.ruledRung, b.ruledRung, "ruledRung");
        assertEq(a.seat, b.seat, "seat");
        assertEq(a.respondBy, b.respondBy, "respondBy");
        assertEq(a.followBy, b.followBy, "followBy");
        assertEq(a.demand, b.demand, "demand");
        assertEq(a.lfRespondent, b.lfRespondent, "lfRespondent");
        assertEq(a.lfClaimant, b.lfClaimant, "lfClaimant");
        assertEq(a.executed, b.executed, "executed");
        assertEq(a.standby, b.standby, "a claim's standby");
        assertEq(a.ruling, b.ruling, "a claim's ruling fee");
    }

    /// One contract's state in a word, and the balances of the logic's allowances from every purse.
    function _word(uint256 i) internal view returns (bytes32 h) {
        MiknahBench b = MiknahBench(address(ks[i].m));
        h = keccak256(abi.encode(b.status()));
        h = keccak256(abi.encode(h, b.escrow()));
        (uint256 p0, uint256 p1, uint256 p2) = b.paidOut();
        h = keccak256(abi.encode(h, p0, p1, p2, t.balanceOf(address(b))));
    }

    function _others(uint256 i) internal view returns (bytes32[] memory was) {
        was = new bytes32[](ks.length);
        for (uint256 j = 0; j < ks.length; j++) if (j != i) was[j] = _word(j);
    }

    function _apart(uint256 i, bytes32[] memory was) internal view {
        for (uint256 j = 0; j < was.length; j++) if (j != i) assertEq(_word(j), was[j], "an act on one contract moved another");
    }

    // ------------------------------------------------------------------ consents

    /// One side's consent to a digest for a call `by` one side sends: that side's own by its call, by a signature of its
    /// key in office or by a record; the other's by a signature or a record.
    function _say(K storage k, uint8 side, uint8 by, bytes32 structHash, uint256 form) internal returns (bytes memory sig) {
        bytes32 d = verifier.digest(address(k.m), structHash);
        uint256 p = _party(k, side);
        uint256 f = side == by ? form % 3 : form % 2;
        if (f == 0) return sign(_pk(p), d);
        if (f == 1) {
            vm.prank(_now(p));
            logic.consent(_recorded(k, side), d);
        }
    }

    function _by(K storage k, uint8 side) internal view returns (address) {
        return _now(_party(k, side));
    }

    // ------------------------------------------------------------------ opening

    function _ladder(uint256 r, uint8 claimant, bool adv) internal pure returns (Rung[] memory l) {
        l = new Rung[](2 + r % 3);
        for (uint256 j = 1; j < l.length; j++) {
            uint256 x = _r(r, j);
            Rung memory g = l[j];
            uint256 parts = x % 64;
            if (claimant == 0 && parts & 1 != 0) g.unpaidBps = uint16((x >> 8) % 3 == 0 ? _in(x >> 16, 1, 9999) : 10000);
            if (claimant == 0 && parts & 2 != 0) g.noticeBps = uint16(_in(x >> 32, 1, 10000));
            if (parts & 12 == 12) g.periods = uint32(_in(x >> 48, 1, 4));
            if (parts & 16 != 0) g.escrowBps = uint16(_in(x >> 64, 1, 10000));
            if (claimant == 1 && adv && parts & 3 != 0) g.prepaidBps = uint16(_in(x >> 80, 1, 10000));
            if (parts & 32 != 0) g.fixed_ = _in(x >> 96, 1, 90 ether);
            if (g.unpaidBps == 0 && g.noticeBps == 0 && g.periods == 0 && g.escrowBps == 0 && g.prepaidBps == 0 && g.fixed_ == 0) g.fixed_ = 1 + (x >> 200) % 5 ether;
            g.feeBearer = uint8((x >> 250) % 2);
        }
    }

    function _claimTypes(uint256 r, bool adv) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](_in(r, 1, 4));
        for (uint256 i = 0; i < cts.length; i++) {
            uint256 x = _r(r, i);
            uint8 claimant = uint8(i < 2 ? (i + (r >> 8)) % 2 : x % 2);
            Rung[] memory l = _ladder(x, claimant, adv);
            cts[i] = ClaimType(claimant, uint32((x >> 8) % 5 == 0 ? 0 : _in(x >> 16, 1, 30 days)), keccak256(abi.encode("a3 class", i)), uint8((x >> 64) % l.length), l);
        }
    }

    function _quote(uint256 r) internal view returns (Q memory q) {
        q.token = address(t);
        q.premiumBps = uint16(_r(r, 1) % 4 == 0 ? 0 : _in(_r(r, 2), 1, 2500));
        q.feeBps = uint16(_in(_r(r, 3), 0, 3000));
        q.feeFixed = _r(r, 4) % 2 == 0 ? 0 : _in(_r(r, 5), 1, 5 ether);
        q.feeMin = _r(r, 6) % 2 == 0 ? 0 : _in(_r(r, 7), 1, 20 ether);
        q.feeMax = _r(r, 8) % 2 == 0 ? 0 : _in(_r(r, 9), 1, 60 ether);
        q.amountCap = _r(r, 10) % 4 == 0 ? _in(_r(r, 11), 300 ether, 500 ether) : 0;
        q.rulingWindow = uint32(_in(_r(r, 12), 1, 14 days));
        q.offerWindow = uint32(_in(_r(r, 13), 1, 5 days));
        q.autoAccept = _r(r, 14) % 3 != 0;
    }

    function _keyFor(uint256 p, uint256 r) internal view returns (address) {
        return r % 3 == 0 ? _root(p) : _now(p);
    }

    /// An end: the recorded key, one of the side's places, the key in office where it is another, or the other side's place.
    function _endFor(address key, uint256 p, uint256 otherP, uint256 r) internal view returns (address) {
        uint256 x = r % 12;
        if (x < 6) return key;
        if (x < 10) return _place(p, x % 2);
        return x == 10 ? _now(p) : _place(otherP, 0);
    }

    function _drawTerms(K storage k, uint256 r) internal returns (ContractTerms memory ct, Q memory q) {
        q = _quote(_r(r, 40));
        ct = namedTerms(judge[_r(r, 41) % NJ], encodeQuote(q));
        Offer memory o = ct.offer;
        o.token = address(t);
        (o.servingKey, o.servingPayout, o.servingFund) = (k.sKey, k.payout, k.sFund);
        (ct.payingKey, ct.payingFund) = (k.pKey, k.pFund);
        o.fee = _in(_r(r, 42), 1, 300 ether);
        o.period = uint32(_r(r, 43) % 2 == 0 ? _in(_r(r, 44), 8, 40) * 1 days : _in(_r(r, 44), 8 days, 40 days));
        o.dueOffset = uint32(_r(r, 45) % 3 == 0 ? 0 : _in(_r(r, 46), 1, 50 days));
        o.inAdvance = _r(r, 47) % 2 == 0;
        o.depositPeriods = uint32(_r(r, 48) % 5);
        uint256 part = o.depositPeriods * o.fee;
        o.depositExtra = part == 0
            ? int256(o.fee + _r(r, 49) % 300 ether)
            : (_r(r, 49) % 3 == 0 ? -int256(_r(r, 50) % (part - o.fee + 1)) : int256(_r(r, 50) % 100 ether));
        o.bond = !o.inAdvance && _r(r, 51) % 6 == 0 ? 0 : _in(_r(r, 52), 1, 400 ether);
        o.notice = uint32(_in(_r(r, 53), 1, 3));
        o.servingRowBy = uint8(_r(r, 54) % 2);
        o.responseWindow = uint32(_r(r, 55) % 8 == 0 ? 0 : _in(_r(r, 56), 1, 12 days));
        o.followUpWindow = uint32(_r(r, 57) % 8 == 0 ? 0 : _in(_r(r, 58), 1, 12 days));
        o.claimTypes = _claimTypes(_r(r, 59), o.inAdvance);
    }

    /// A panel of judges, with now and then a party's key (in office or handed on), zero, a repeat.
    function _panel(uint256 i, uint256 r, address guild) internal returns (bool[] memory out) {
        K storage k = ks[i];
        uint256 n = _in(_r(r, 70), 1, 6);
        out = new bool[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 j = 0; j < n; j++) {
            uint256 x = _r(r, 71 + j);
            uint256 odd = (x >> 8) % 12;
            address m = odd == 0 ? address(0) : odd == 1 ? _keyFor(k.sp, x >> 16) : odd == 2 ? _keyFor(k.pp, x >> 16) : judge[x % NJ];
            out[j] = odd == 1 || odd == 2;
            panelOf[i].push(m);
            words[j] = WORD;
        }
        if (_r(r, 80) % 3 == 0) {
            k.router = new ProgRouter();
            k.router.set(0, _r(r, 81) % n);
        }
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(guild, guild);
        pbook.engage(key, panelOf[i], words, bytes32(0), uint64(_clockNow() + 1 days), address(k.router));
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _open(uint256 r) internal returns (bool) {
        uint256 i = ks.length;
        K storage k = ks.push();
        k.sp = uint8(_r(r, 1) % NP);
        k.pp = uint8((k.sp + 1 + _r(r, 2) % (NP - 1)) % NP);
        (k.sKey, k.pKey) = (_keyFor(k.sp, _r(r, 3)), _keyFor(k.pp, _r(r, 4)));
        k.sFund = _endFor(k.sKey, k.sp, k.pp, _r(r, 5));
        k.pFund = _endFor(k.pKey, k.pp, k.sp, _r(r, 6));
        k.payout = _r(r, 7) % 4 == 0 ? k.sFund : _endFor(k.sKey, k.sp, k.pp, _r(r, 8));
        _bind(k.sFund, k.sKey);
        _bind(k.pFund, k.pKey);
        (ContractTerms memory ct, Q memory q) = _drawTerms(k, r);
        bool[] memory outOf;
        if (_r(r, 9) % 2 == 0) {
            address guild = address(uint160(0x6A3000 + turns++));
            ct.offer.candidates[0].judge = address(0);
            ct.offer.candidates[0].guild = guild;
            outOf = _panel(i, r, guild);
        }
        (k.id, k.offerHash) = contractIdOf(ct);
        k.g = new A3Model(address(t), k.id);
        for (uint256 j = 0; j < purses.length; j++) {
            if (t.refused(purses[j])) k.g.block_(purses[j], true);
            if (dry[purses[j]]) k.g.dry_(purses[j], true);
        }
        k.m = deployProxy(ct);
        return _init(i, r, ct, q, outOf);
    }

    function _bind(address fund, address key) internal {
        if (fund == key) return;
        vm.prank(fund);
        logic.acceptFunding(key);
    }

    function _init(uint256 i, uint256 r, ContractTerms memory ct, Q memory q, bool[] memory outOf) internal returns (bool ok) {
        K storage k = ks[i];
        Act memory a;
        (a.at, a.name) = (i, "open");
        a.model = abi.encodeCall(
            A3Model.open, (ct.offer, _modelQuote(q), ct.offer.candidates[0].judge, address(k.router) != address(0), panelOf[i], outOf)
        );
        bytes32[] memory words = new bytes32[](panelOf[i].length);
        for (uint256 j = 0; j < words.length; j++) words[j] = WORD;
        uint8 by = uint8(_r(r, 90) % 3); // either side, or anyone
        bytes memory ss = _openSlot(k, 0, by, _r(r, 91));
        bytes memory ps = _openSlot(k, 1, by, _r(r, 92));
        a.by = by == 2 ? NOBODY : _by(k, by);
        a.real = abi.encodeCall(Miknah.init, (ct, encodeQuote(q), ss, ps, panelOf[i], words));
        openedBy[i] = a.real;
        ok = _do(a);
        assertEq(logic.opened(address(k.m)), ok, "recorded where it opened, and nowhere else");
        assertEq(logic.taken(k.offerHash), ok, "and so its offer");
        if (ok) return true;
        // a panel with nobody to seat, or a fund with no allowance
        delete panelOf[i];
        ks.pop();
    }

    function _openSlot(K storage k, uint8 side, uint8 by, uint256 form) internal returns (bytes memory) {
        address key = _recorded(k, side);
        uint256 p = _party(k, side);
        bytes32 d = side == 0 ? verifier.digest(address(logic), k.offerHash) : verifier.digest(address(k.m), k.id);
        uint256 f = side == by ? form % 3 : form % 2;
        if (f == 2) return "";
        if (f == 0 && key == _now(p)) return sign(_pk(p), d); // a signature is the recorded key's, in office
        vm.prank(_now(p));
        logic.consent(key, d);
        return "";
    }

    function _modelQuote(Q memory q) internal pure returns (A3Model.Quote memory) {
        return A3Model.Quote(q.premiumBps, q.feeBps, q.feeFixed, q.feeMin, q.feeMax, q.amountCap, q.rulingWindow, q.offerWindow, q.autoAccept);
    }

    // ------------------------------------------------------------------ the clock

    /// To a second where something turns on one of the contracts, or one to either side of it, and mostly straight into an
    /// act that second decides; or anywhere near.
    function _warp(uint256 r) internal {
        uint256 i = (r >> 8) % ks.length;
        (uint256 to, uint8 what) = r % 5 == 0 ? (0, 0) : _turn(i, r >> 16);
        if (to == 0) to = _clockNow() + ((r >> 40) % 3 == 0 ? _in(r >> 48, 1, 20 days) : _in(r >> 48, 0, 2 days));
        vm.warp(to);
        uint256 b = (r >> 128) % 16;
        // now and then the last block whose hash is still served, or the first past it
        vm.roll(vm.getBlockNumber() + (b == 0 ? 256 : b == 1 ? 257 : b == 2 ? 0 : 1 + b % 3));
        _note("warp");
        if (what != 0 && (r >> 136) % 4 != 0) _onTheSecond(i, what, _r(r, 3));
    }

    function _turn(uint256 i, uint256 r) internal view returns (uint256 to, uint8 what) {
        uint256 now_ = _clockNow();
        (uint256[] memory at, uint8[] memory k) = ks[i].g.instants();
        for (uint256 j = 0; j < at.length; j++) {
            uint256 q = (r + j) % at.length;
            if (at[q] == 0) continue;
            to = at[q] + (r >> 16) % 3 - 1;
            if (to >= now_ && to <= now_ + 45 days) return (to, k[q]);
        }
        return (0, 0);
    }

    function _onTheSecond(uint256 i, uint8 what, uint256 r) internal {
        uint256 q = r % 4;
        uint256 x = _r(r, 1);
        if (what == 1) q < 3 ? _pay(i, 2 + 16 * (x >> 8)) : _sweep(i, x);
        else if (what == 2) _sweep(i, x);
        else if (what == 3) q == 0 ? _pay(i, x) : q == 1 ? _file(i, x) : q == 2 ? _register(i, x) : _sweep(i, x);
        else if (what == 4) q < 2 ? _redraw(i, x) : _advance(i, x);
        else if (what == 5) q < 2 ? _releaseDue(i) : _file(i, x);
        else if (what == 6) q == 0 ? _advanceClaim(i, x) : q == 1 ? _advance(i, x) : _answer(i, q - 2, x);
        else if (what == 7) q == 0 ? _advanceClaim(i, x) : q == 1 ? _advance(i, x) : _answer(i, 2, x);
        else if (what == 8) q == 0 ? _advance(i, x) : q == 1 ? _accept(i, x) : q == 2 ? _rule(i, x) : _resign(i, x);
        else _claimOnce(i, x);
    }

    // ------------------------------------------------------------------ the parties' acts

    function _status(uint256 i) internal view returns (MiknahStore.Status memory) {
        return ks[i].g.status();
    }

    function _act(uint256 i, string memory name, address by, bytes memory real, bytes memory model) internal returns (bool) {
        return _do(Act(i, name, by, real, model));
    }

    function _pay(uint256 i, uint256 r) internal {
        uint64 n = _status(i).settled;
        if (r % 16 > 4) _toPeriod(i, n);
        if (r % 16 == 0) n = uint64(n + 1);
        else if (r % 16 == 1 && n != 0) n = n - 1;
        _act(i, "pay", _by(ks[i], 1), abi.encodeCall(MiknahTerm.pay, (n)), abi.encodeCall(A3Model.pay, (n)));
    }

    /// To the first second of a period not yet begun, where it is near.
    function _toPeriod(uint256 i, uint64 n) internal {
        MiknahStore.Status memory s = _status(i);
        uint256 at = s.t0 + n * ks[i].g.period();
        if (s.phase != 2 || at <= _clockNow() || at > _clockNow() + 41 days) return;
        vm.warp(at);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _creditPeriod(uint256 i, uint256 r) internal {
        if (r % 8 > 2) _toPeriod(i, _status(i).settled);
        MiknahStore.Status memory s = _status(i);
        if (s.phase == 2 && r % 8 != 0) {
            (uint256 d, uint256 b,) = ks[i].g.dueOf(s.settled);
            uint256 v = d + b;
            if (r % 8 == 1 && v != 0) v--; // one short, unless something was there
            _gift(i, v);
        }
        _act(i, "credit", NOBODY, abi.encodeCall(MiknahTerm.credit, (s.settled)), abi.encodeCall(A3Model.credit, (s.settled)));
    }

    function _gift(uint256 i, uint256 v) internal {
        t.mint(address(ks[i].m), v);
        ks[i].g.gift(v);
    }

    function _amendment(uint256 i, uint256 r) internal view returns (Amendment memory a) {
        A3Model g = ks[i].g;
        (a.prev, a.seq) = (g.head(), g.seq() + 1);
        if (r % 40 == 0) a.prev = bytes32(r);
        if (r % 40 == 1) a.seq++;
        int256 d = int256(g.dues());
        a.items = new Item[]((r >> 8) % 4);
        for (uint256 j = 0; j < a.items.length; j++) {
            uint256 x = _r(r, j);
            int256 v = int256(_in(x >> 16, 1, 60 ether));
            if (x % 3 == 0) {
                a.items[j] = Item(x % 2 == 0 ? v : -v, 0, 0, (x >> 4) % 3 == 0 ? 0 : uint64(_clockNow() + (x >> 200) % 40 days));
            } else if (x % 3 == 1) {
                if (x % 2 == 0 && v <= d) v = -v;
                d += v;
                a.items[j] = Item(v, 1, 0, 0);
            } else {
                uint256 p = g.period();
                uint256[5] memory every = [p, p / 2, p * 2, 7 days, p / 3 + 1];
                a.items[j] = Item(v, 2, uint32(every[(x >> 4) % 5]), 0);
            }
        }
        a.depositPeriods = uint32(_in(r >> 16, 0, 4));
        a.depositExtra = int256((r >> 24) % 80 ether) - ((r >> 100) % 4 == 0 ? int256(60 ether) : int256(0));
        if (a.depositPeriods == 0) a.depositExtra += int256((g.dues() + g.ownSum()) * 2);
        a.bond = (r >> 104) % 10 == 0 ? 0 : _in(r >> 108, 1, 400 ether);
        a.notice = uint32(_in(r >> 180, 1, 3));
        a.amendmentHash = keccak256(abi.encode("a3 link", r));
    }

    function _register(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        Amendment memory a = _amendment(i, r);
        uint8 by = uint8((r >> 240) % 3);
        bytes32 h = verifier.hashAmendment(a);
        bytes memory ss = _say(k, 0, by, h, r >> 242);
        bytes memory ps = _say(k, 1, by, h, r >> 246);
        _act(i, "register", by == 2 ? NOBODY : _by(k, by), abi.encodeCall(MiknahTerm.register, (a, ss, ps)), abi.encodeCall(A3Model.register, (a)));
    }

    function _claimOnce(uint256 i, uint256 r) internal {
        uint256 n = ks[i].g.heldCount();
        if (n == 0) return;
        _act(i, "claimOnce", NOBODY, abi.encodeCall(MiknahTerm.claimOnce, (r % n)), abi.encodeCall(A3Model.claimOnce, (r % n)));
    }

    function _file(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        uint256 nt = _types(i);
        uint256 n = r % 4 == 0 ? _in(r >> 8, 1, nt) : 1;
        uint8 by = uint8((r >> 4) % 2);
        uint8[] memory ts = new uint8[](n);
        uint8[] memory rs = new uint8[](n);
        bytes[] memory sg = new bytes[](n);
        for (uint256 j = 0; j < n; j++) {
            uint256 x = _r(r, j);
            ts[j] = n == 1 ? _unfiled(i, nt, x) : uint8((j + (r >> 16)) % nt);
            Rung[] memory l = k.g.ladderOf(ts[j]);
            rs[j] = uint8(_in(x >> 8, (x >> 16) % 20 == 0 ? 0 : 1, l.length - ((x >> 24) % 20 == 0 ? 0 : 1)));
            (uint8 side,,,,,) = MiknahBench(address(k.m)).typeOf(ts[j]);
            sg[j] = _say(k, side, by, fileHash(ts[j], rs[j]), x >> 32);
        }
        _act(i, "fileClaim", _by(k, by), abi.encodeCall(MiknahTerm.fileClaim, (ts, rs, sg)), abi.encodeCall(A3Model.file, (ts, rs)));
    }

    /// A type not yet filed, where there is one; now and then any.
    function _unfiled(uint256 i, uint256 nt, uint256 x) internal view returns (uint8) {
        for (uint256 j = 0; j < nt; j++) {
            (,,, bool filed,,) = MiknahBench(address(ks[i].m)).typeOf(uint8((x + j) % nt));
            if (!filed || (x >> 40) % 12 == 0) return uint8((x + j) % nt);
        }
        return uint8(x % nt);
    }

    function _types(uint256 i) internal view returns (uint256 n) {
        while (true) {
            try ks[i].g.ladderOf(n) {
                n++;
            } catch {
                return n;
            }
        }
    }

    /// A claim at the step the act takes, where there is one; now and then any.
    function _pick(uint256 i, uint8 step, uint256 r) internal view returns (bool any, uint64 n) {
        uint256 m = _status(i).claims;
        if (m == 0) return (false, 0);
        n = uint64(r % m);
        if ((r >> 32) % 12 == 0) return (true, n);
        for (uint256 j = 0; j < m; j++) {
            uint64 x = uint64((n + j) % m);
            uint8 at = ks[i].g.claim(x).step;
            if (step == 0 ? at < 4 : at == step) return (true, x);
        }
        return (true, n);
    }

    /// respondPay, contest (the respondent's) and followUp (the claimant's), sent by either side.
    function _answer(uint256 i, uint256 which, uint256 r) internal {
        K storage k = ks[i];
        (bool any, uint64 n) = _pick(i, which == 2 ? 2 : 1, r);
        if (!any) return;
        uint8 side = k.g.claimantOf(n);
        if (which != 2) side = 1 - side;
        uint8 by = uint8((r >> 40) % 2);
        string memory msg_ = which == 0 ? "RespondPay" : which == 1 ? "Contest" : "FollowUp";
        bytes memory sig = _say(k, side, by, claimHash(msg_, n), r >> 48);
        bytes memory real = which == 0
            ? abi.encodeCall(MiknahTerm.respondPay, (n, sig))
            : which == 1 ? abi.encodeCall(MiknahTerm.contest, (n, sig)) : abi.encodeCall(MiknahTerm.followUp, (n, sig));
        bytes memory model = which == 0
            ? abi.encodeCall(A3Model.respondPay, (n))
            : which == 1 ? abi.encodeCall(A3Model.contest, (n)) : abi.encodeCall(A3Model.followUp, (n));
        _act(i, msg_, _by(k, by), real, model);
    }

    function _settle(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        (bool any, uint64 n) = _pick(i, 0, r);
        if (!any) return;
        uint256 demand = k.g.claim(n).demand;
        uint256 v = (r >> 40) % 6 == 0 ? demand + (r >> 44) % 2 : _in(r >> 48, 0, demand);
        uint256 expiry = _clockNow() + ((r >> 200) % 8 == 0 ? 0 : 1) - ((r >> 204) % 12 == 0 ? 1 : 0);
        uint8 by = uint8((r >> 208) % 2);
        bytes32 h = settleHash(n, v, expiry);
        bytes memory ss = _say(k, 0, by, h, r >> 212);
        bytes memory ps = _say(k, 1, by, h, r >> 216);
        _act(i, "settle", _by(k, by), abi.encodeCall(MiknahTerm.settle, (n, v, expiry, ss, ps)), abi.encodeCall(A3Model.settle, (n, v, expiry)));
    }

    function _advanceClaim(uint256 i, uint256 r) internal {
        (bool any, uint64 n) = _pick(i, 0, r);
        if (!any) return;
        _act(i, "advanceClaim", NOBODY, abi.encodeCall(MiknahTerm.advanceClaim, (n)), abi.encodeCall(A3Model.advanceClaim, (n)));
    }

    function _terminate(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        (uint8 side, uint8 by) = (uint8(r % 2), uint8((r >> 1) % 2));
        bytes memory sig = _say(k, side, by, keccak256(abi.encode(keccak256("Terminate()"))), r >> 8);
        _act(i, "terminate", _by(k, by), abi.encodeCall(MiknahTerm.terminate, (side, sig)), abi.encodeCall(A3Model.terminate, (side)));
    }

    function _releaseBy(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        uint8 by = uint8(r % 2);
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        bytes memory ss = _say(k, 0, by, h, r >> 8);
        bytes memory ps = _say(k, 1, by, h, r >> 12);
        _act(i, "release by both", _by(k, by), abi.encodeCall(MiknahTerm.release, (ss, ps)), abi.encodeCall(A3Model.release, (by)));
    }

    function _releaseDue(uint256 i) internal {
        _act(i, "release", NOBODY, abi.encodeCall(MiknahTerm.release, ("", "")), abi.encodeCall(A3Model.release, (2)));
    }

    // ------------------------------------------------------------------ the judge's acts

    /// A seat the act may take, where there is one: 0 an open offer, 1 a disputed seat, 2 any in flight, 3 any.
    function _seatFor(uint256 i, uint256 kind, uint256 r) internal view returns (bool any, uint64 n) {
        uint256 m = _status(i).seats;
        if (m == 0) return (false, 0);
        n = uint64(r % m);
        if ((r >> 32) % 12 == 0 || kind == 3) return (true, n);
        for (uint256 j = 0; j < m; j++) {
            uint64 x = uint64((n + j) % m);
            A3Model.Seat memory s = ks[i].g.seat(x);
            if (kind == 0 ? s.accepted == 0 && s.state == 0 : kind == 1 ? s.state == 1 : s.state < 2) return (true, x);
        }
        return (true, n);
    }

    function _judgeOf(uint256 i, uint64 n) internal view returns (address) {
        return sbook.current(ks[i].g.seat(n).judge);
    }

    function _accept(uint256 i, uint256 r) internal {
        (bool any, uint64 n) = _seatFor(i, 0, r);
        if (!any) return;
        _act(i, "accept", _judgeOf(i, n), abi.encodeCall(Miknah.accept, (ks[i].id, n)), abi.encodeCall(A3Model.accept, (n)));
    }

    function _resign(uint256 i, uint256 r) internal {
        (bool any, uint64 n) = _seatFor(i, 2, r);
        if (!any) return;
        bytes memory real = abi.encodeCall(Miknah.resign, (ks[i].id, n, sha256(RESIGNATION), RESIGNATION));
        _act(i, "resign", _judgeOf(i, n), real, abi.encodeCall(A3Model.resign, (n)));
    }

    function _rule(uint256 i, uint256 r) internal {
        (bool any, uint64 n) = _seatFor(i, 1, r);
        if (!any) return;
        uint256 at = ks[i].g.seat(n).claim;
        uint8 rung = at == 0 ? 0 : uint8((r >> 40) % (uint256(ks[i].g.claim(at - 1).rung) + ((r >> 48) % 16 == 0 ? 2 : 1)));
        bytes memory real = abi.encodeCall(Miknah.rule, (ks[i].id, n, sha256(ENTRY), rung, ENTRY, ""));
        _act(i, "rule", _judgeOf(i, n), real, abi.encodeCall(A3Model.rule, (n, rung)));
    }

    function _advance(uint256 i, uint256 r) internal {
        uint64 n = uint64(r % (_status(i).seats + 1));
        _act(i, "advance", NOBODY, abi.encodeCall(Miknah.advance, (ks[i].id, n)), abi.encodeCall(A3Model.advance, (n)));
    }

    function _redraw(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        if (panelOf[i].length == 0) return;
        bytes32[] memory words = new bytes32[](panelOf[i].length);
        for (uint256 j = 0; j < words.length; j++) words[j] = WORD;
        uint256 answer = type(uint256).max;
        if (address(k.router) != address(0)) {
            uint256 says = r % 8;
            uint256 at = (r >> 8) % (words.length + (says == 7 ? 1 : 0));
            k.router.set(uint8(says == 5 || says == 6 ? says - 4 : 0), at);
            if (says != 5 && says != 6) answer = at;
        }
        if (_status(i).pendingDraw && r % 5 != 0 && vm.getBlockNumber() == _status(i).drawBlock) vm.roll(vm.getBlockNumber() + 1);
        _act(i, "redraw", NOBODY, abi.encodeCall(Miknah.redraw, (panelOf[i], words)), abi.encodeCall(A3Model.redraw, (answer)));
    }

    // ------------------------------------------------------------------ money out, and the token

    function _sweep(uint256 i, uint256 r) internal {
        address who = r % 5 == 0 ? judge[(r >> 8) % NJ] : purses[(r >> 8) % purses.length];
        if (r % 9 == 1) {
            // a token that is not the contract's goes to the paying side's fund whole
            other.mint(address(ks[i].m), 77);
            uint256 had = other.balanceOf(_pFund(ks[i]));
            _act(i, "sweep of a foreign token", NOBODY, abi.encodeCall(Miknah.sweep, (who, address(other))), abi.encodeCall(A3Model.sweep, (who, true)));
            assertEq(other.balanceOf(_pFund(ks[i])), had + 77);
            return;
        }
        _act(i, "sweep", NOBODY, abi.encodeCall(Miknah.sweep, (who, address(t))), abi.encodeCall(A3Model.sweep, (who, false)));
    }

    function _judgeMoney(uint256 i, uint256 r) internal {
        uint256 j = r % NJ;
        address to = (r >> 8) % 6 == 0 ? address(0) : _judgePayout((r >> 12) % 8 == 0 ? (j + 1) % NJ : j);
        address by = sbook.current(judge[j]);
        if ((r >> 16) % 5 == 0) {
            _act(i, "setPayout", by, abi.encodeCall(Miknah.setPayout, (judge[j], to)), abi.encodeCall(A3Model.setPayout, (judge[j], to)));
        } else {
            _act(i, "withdraw", by, abi.encodeCall(Miknah.withdraw, (address(t), judge[j], to)), abi.encodeCall(A3Model.withdraw, (judge[j], to)));
        }
    }

    /// The token stops paying an address, or pays it again; a fund takes its allowance away, or gives it back.
    function _token(uint256 i, uint256 r) internal {
        uint256 w = (r >> 4) % 8;
        address a = purses[(r >> 8) % purses.length];
        if (w < 2) a = _judgePayout((r >> 8) % NJ);
        else if (w < 5) a = w == 2 ? _payout(ks[i]) : w == 3 ? _sFund(ks[i]) : _pFund(ks[i]);
        if (r % 3 != 0) {
            bool b = !t.refused(a);
            t.refuse(a, b);
            for (uint256 j = 0; j < ks.length; j++) ks[j].g.block_(a, b);
            _note(b ? "an address refused" : "an address paid again");
        } else {
            dry[a] = !dry[a];
            vm.prank(a);
            t.approve(address(logic), dry[a] ? 0 : type(uint256).max);
            for (uint256 j = 0; j < ks.length; j++) ks[j].g.dry_(a, dry[a]);
            _note(dry[a] ? "an allowance withdrawn" : "an allowance granted again");
        }
    }

    // ------------------------------------------------------------------ keys

    function _declare(uint256 p) internal {
        uint256 next = uint256(keccak256(abi.encode("a3 next", p, ++turns))) >> 4;
        vm.prank(_now(p));
        sbook.declare(vm.addr(next));
        declared[p] = next;
        assertEq(sbook.current(_root(p)), _now(p), "a declare moves nothing");
        _note("declare");
    }

    function _accede(uint256 p) internal {
        uint256 next = declared[p];
        if (next == 0) return;
        address from = _now(p);
        vm.prank(vm.addr(next));
        sbook.accede(from);
        line[p].push(next);
        declared[p] = 0;
        assertEq(sbook.current(_root(p)), vm.addr(next), "the record moved");
        _purse(vm.addr(next));
        _note("accede");
    }

    /// The other party's address is no key a side can move to by itself: the book refuses it, or waits for that party's own
    /// word; and the side goes on at its own key.
    function _declareOther(uint256 p) internal {
        uint256 o = (p + 1) % NP;
        address me = _now(p);
        vm.prank(me);
        try sbook.declare(_now(o)) {
            // its own declaration of another key is gone with it
            if (declared[p] != 0) declared[p] = 0;
            vm.prank(me);
            vm.expectRevert();
            sbook.accede(me);
            _note("the other side's address declared");
        } catch {
            _note("the other side's address refused");
        }
        assertEq(sbook.current(_root(p)), me);
        assertEq(sbook.current(_root(o)), _now(o));
    }

    function _moveJudge(uint256 r) internal {
        address from = sbook.current(judge[r % NJ]);
        address to = address(uint160(uint256(keccak256(abi.encode("a3 judge", ++turns)))));
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        _note("a judge's key handed on");
    }

    /// A key that handed the record on, or one declared and not yet acceded, at every entry that takes a party: refused,
    /// and nothing anywhere has moved.
    function _former(uint256 i, uint256 r) internal {
        K storage k = ks[i];
        uint8 side = uint8(r % 2);
        uint256 p = _party(k, side);
        uint256 pk;
        bool pending = declared[p] != 0 && (r >> 1) % 2 == 0;
        if (pending) pk = declared[p];
        else if (line[p].length > 1) pk = line[p][(r >> 8) % (line[p].length - 1)];
        else return;
        bytes32[] memory was = _others(type(uint256).max);
        for (uint256 q = 0; q < 5; q++) _formerTry(k, side, vm.addr(pk), pk, _r(r, q));
        _apart(type(uint256).max, was);
        for (uint256 j = 0; j < purses.length; j++) assertEq(t.out(purses[j]), due[purses[j]], "a key out of office moved money");
        _note(pending ? "a key not yet in office tried" : "a key out of office tried");
    }

    function _formerTry(K storage k, uint8 side, address a, uint256 pk, uint256 r) internal {
        uint256 f = r % 9;
        MiknahStore.Status memory s = k.g.status();
        uint64 n = uint64(s.claims == 0 ? 0 : (r >> 8) % s.claims);
        bytes memory data;
        address by = _by(k, 1 - side);
        bytes32 h;
        if (f == 0) (by, data) = (a, abi.encodeCall(MiknahTerm.pay, (s.settled)));
        else if (f == 1) (by, data) = (a, abi.encodeCall(MiknahTerm.respondPay, (n, "")));
        else if (f == 2) (by, data) = (a, abi.encodeCall(MiknahTerm.contest, (n, "")));
        else if (f == 3) (by, data) = (a, abi.encodeCall(MiknahTerm.terminate, (side, "")));
        else if (f == 8) {
            // its record on the logic, under the key the terms name
            vm.prank(a);
            (bool rec,) = address(logic).call(abi.encodeCall(Miknah.consent, (_recorded(k, side), bytes32(r))));
            assertFalse(rec || logic.consented(_recorded(k, side), bytes32(r)), "a key out of office recorded");
            return;
        } else {
            h = f == 4 ? claimHash("RespondPay", n) : f == 5 ? claimHash("Contest", n) : f == 6 ? claimHash("FollowUp", n) : keccak256(abi.encode(keccak256("Terminate()")));
            bytes memory sig = sign(pk, verifier.digest(address(k.m), h));
            data = f == 4
                ? abi.encodeCall(MiknahTerm.respondPay, (n, sig))
                : f == 5 ? abi.encodeCall(MiknahTerm.contest, (n, sig)) : f == 6 ? abi.encodeCall(MiknahTerm.followUp, (n, sig)) : abi.encodeCall(MiknahTerm.terminate, (side, sig));
        }
        vm.prank(by, by);
        (bool ok,) = address(k.m).call(data);
        assertFalse(ok, "a key out of office acted");
    }

    // ------------------------------------------------------------------ the run

    /// Weights out of 1000 over the thirty acts below.
    function _weights() internal view returns (uint16[30] memory) {
        if (mode == KEYS) {
            return [uint16(110), 95, 20, 60, 15, 60, 25, 45, 35, 15, 20, 25, 6, 30, 35, 35, 12, 6, 15, 30, 15, 12, 60, 70, 55, 14, 10, 55, 10, 5];
        }
        if (mode == AMEND) {
            return [uint16(120), 190, 40, 230, 50, 25, 20, 20, 15, 5, 15, 25, 5, 10, 20, 30, 10, 4, 10, 30, 12, 12, 15, 15, 20, 2, 5, 15, 20, 15];
        }
        if (mode == CONSERVE) {
            return [uint16(120), 90, 40, 45, 20, 90, 40, 80, 70, 25, 40, 35, 14, 55, 45, 45, 14, 8, 20, 25, 20, 22, 6, 6, 6, 1, 3, 3, 6, 6];
        }
        if (mode == REGISTRY) {
            return [uint16(90), 60, 15, 50, 10, 60, 30, 50, 40, 20, 20, 30, 10, 30, 30, 45, 12, 10, 20, 15, 10, 45, 20, 20, 25, 8, 10, 40, 160, 15];
        }
        return [uint16(110), 85, 20, 70, 15, 90, 35, 75, 65, 15, 20, 35, 8, 35, 30, 45, 14, 6, 15, 20, 15, 15, 15, 15, 20, 2, 5, 5, 60, 40];
    }

    function _which(uint256 r) internal view returns (uint256) {
        uint16[30] memory w = _weights();
        uint256 x = r % 1000;
        for (uint256 a = 0; a < 30; a++) {
            if (x < w[a]) return a;
            x -= w[a];
        }
        return 0;
    }

    /// Whether the act has something to act on at a contract.
    function _ready(uint256 i, uint256 a) internal view returns (bool) {
        MiknahStore.Status memory z = _status(i);
        bool live = z.phase == 2;
        bool stopped = z.lastSet && _clockNow() >= z.tStop;
        if (a == 1 || a == 2) return live && (!z.lastSet || z.settled <= z.lastPeriod);
        if (a == 3) return live && !stopped;
        if (a == 4) return ks[i].g.heldCount() != 0;
        if (a == 5) return live && z.claims < _types(i);
        if (a >= 6 && a <= 8) return live && _claimAt(i, a == 8 ? 2 : 1);
        if (a == 9 || a == 10) return live && z.openClaims != 0;
        if (a == 11 || a == 13) return _seatAt(i, a == 11);
        if (a == 15) return z.pendingDraw;
        if (a == 16) return live && !z.lastSet;
        if (a == 17) return live;
        if (a == 18) return live && stopped;
        return z.phase != 3;
    }

    function _claimAt(uint256 i, uint8 step) internal view returns (bool) {
        for (uint256 j = 0; j < _status(i).claims; j++) if (ks[i].g.claim(j).step == step) return true;
        return false;
    }

    function _seatAt(uint256 i, bool offered) internal view returns (bool) {
        for (uint256 j = 0; j < _status(i).seats; j++) {
            A3Model.Seat memory x = ks[i].g.seat(j);
            if (offered ? x.state == 0 && x.accepted == 0 : x.state == 1) return true;
        }
        return false;
    }

    /// The act itself on a contract that has something for it, where one is; else the act that leads to it; one pick in
    /// eight as it comes.
    function _fit(uint256 a, uint256 r) internal view returns (uint256, uint256) {
        if (r % 8 == 0) return (a, (r >> 8) % ks.length);
        uint8[30] memory first_ = [0, 28, 28, 28, 3, 28, 5, 5, 7, 5, 5, 0, 0, 8, 0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for (uint256 q = 0; q < 5; q++) {
            for (uint256 j = 0; j < ks.length; j++) if (_ready(((r >> 8) + j) % ks.length, a)) return (a, ((r >> 8) + j) % ks.length);
            if (a == 0) break;
            a = first_[a];
        }
        return (a, (r >> 8) % ks.length);
    }

    function _step(uint256 r) internal {
        uint256 x = _r(r, 7);
        (uint256 a, uint256 i) = _fit(_which(r), r >> 16);
        if (a == 0) _warp(x);
        else if (a == 1) _pay(i, x);
        else if (a == 2) _creditPeriod(i, x);
        else if (a == 3) _register(i, x);
        else if (a == 4) _claimOnce(i, x);
        else if (a == 5) _dispute(i, x);
        else if (a < 9) _answer(i, a - 6, x);
        else if (a == 9) _settle(i, x);
        else if (a == 10) _advanceClaim(i, x);
        else if (a == 11) _accept(i, x);
        else if (a == 12) _succeed(i, x);
        else if (a == 13) _rule(i, x);
        else if (a == 14) _advance(i, x);
        else if (a == 15) _redraw(i, x);
        else if (a == 16) _terminate(i, x);
        else if (a == 17) _releaseBy(i, x);
        else if (a == 18) _releaseDue(i);
        else if (a == 19) _sweep(i, x);
        else if (a == 20) _judgeMoney(i, x);
        else if (a == 21) _token(i, x);
        else _stepKeys(a, i, x);
    }

    /// A filing, and now and then the contest, the follow-up and the ruling on its heels.
    function _dispute(uint256 i, uint256 r) internal {
        _file(i, r);
        if ((r >> 200) % 3 != 0) return;
        _answer(i, 1, _r(r, 1));
        if ((r >> 204) % 3 != 0) _answer(i, 2, _r(r, 2));
        if ((r >> 208) % 2 == 0) _rule(i, _r(r, 3));
    }

    /// A resignation, and now and then the draw that follows it and the next judge's word.
    function _succeed(uint256 i, uint256 r) internal {
        _resign(i, r);
        if ((r >> 200) % 2 != 0) return;
        vm.roll(vm.getBlockNumber() + 1);
        _redraw(i, _r(r, 1));
        if ((r >> 204) % 2 == 0) _accept(i, _r(r, 2));
    }

    function _stepKeys(uint256 a, uint256 i, uint256 x) internal {
        // a side of the contract at hand, so that the move is felt
        uint256 p = x % 4 == 0 ? (x >> 8) % NP : _party(ks[i], uint8((x >> 8) % 2));
        if (a == 22) _declare(p);
        else if (a == 23) _accede(p);
        else if (a == 24) {
            // once, or twice running
            for (uint256 j = 0; j <= (x >> 16) % 2; j++) {
                _declare(p);
                _accede(p);
            }
        } else if (a == 25) _declareOther(p);
        else if (a == 26) _moveJudge(x >> 16);
        else if (a == 27) _former(i, x);
        else if (a == 28) {
            if (ks.length < MOST) _open(x);
            else _warp(x);
        } else {
            _gift(i, _in(x, 1, 50 ether));
            _note("a stray sent");
        }
    }

    function _begin(uint256 seed) internal {
        for (uint256 j = 0; ks.length < 2; j++) _open(_r(seed, j));
    }

    function _run(uint256 seed, uint256 depth) internal {
        if (mode == REGISTRY) {
            vm.startMappingRecording();
            vm.record();
        }
        _begin(seed);
        for (uint256 d = 0; d < depth; d++) {
            this.turn(_r(seed, 1000 + d));
        }
        if (mode == CONSERVE) this.windUp();
        if (mode == VIEWS) assertTrue(answered != 0 && refusedN != 0);
    }

    /// One act and what the kind of run adds: a frame of its own, which spares the compiler's stack.
    function turn(uint256 r) external {
        _step(r);
        this.look(r >> 8);
    }

    function look(uint256 r) external {
        _after(r);
    }

    function run(uint256 seed, uint256 depth) external {
        _run(seed, depth);
    }

    /// What a run of one kind adds after every step.
    function _after(uint256 r) internal {
        if (mode == AMEND) _termsStand();
        if (mode == REGISTRY) _booksGrow();
        if (mode == VIEWS && r % 3 == 0) _askAll(_r(r, 5));
    }

    // ------------------------------------------------------------------ AMEND: no link moves a word the terms froze

    function _termsStand() internal {
        for (uint256 i = 0; i < ks.length; i++) {
            address m = address(ks[i].m);
            bytes32 h;
            for (uint256 s = first; s <= last; s++) h = keccak256(abi.encode(h, vm.load(m, bytes32(s))));
            if (frozen[m] == 0) frozen[m] = h;
            assertEq(h, frozen[m], "a word the terms froze moved");
        }
    }

    // ------------------------------------------------------------------ REGISTRY: the logic's storage, word by word

    /// Every word the logic's storage was written since the last step, whoever's act wrote it: the guard, and the four
    /// books, whose entries are written true and never anything else. The two books of openings gain an entry each at an
    /// opening that lands, the instance's and its offer's, and at no other act.
    function _booksGrow() internal {
        address a = address(logic);
        (, bytes32[] memory w) = vm.accesses(a);
        vm.record();
        for (uint256 i = 0; i < w.length; i++) {
            if (w[i] == bytes32(book[0])) continue;
            uint256 b = _bookOf(a, w[i]);
            if (vm.load(a, w[i]) == 0) continue; // an opening undone after its record
            assertEq(uint256(vm.load(a, w[i])), 1, "an entry is true");
            if (seen[w[i]]) continue;
            seen[w[i]] = true;
            entries.push(w[i]);
            if (b == book[4]) openings++;
            if (b == book[3]) offers++;
        }
        assertEq(uint256(vm.load(a, bytes32(book[0]))), 0, "the guard is down");
        for (uint256 i = 0; i < entries.length; i++) assertEq(uint256(vm.load(a, entries[i])), 1, "an entry once true stays true");
        // the contracts standing are the ones whose opening landed, and each is there by name
        assertEq(openings, ks.length, "one instance recorded for each opening that landed");
        assertEq(offers, ks.length, "and one offer");
        for (uint256 i = 0; i < ks.length; i++) {
            assertTrue(seen[keccak256(abi.encode(address(ks[i].m), book[4]))] && logic.opened(address(ks[i].m)));
            assertTrue(seen[keccak256(abi.encode(ks[i].offerHash, book[3]))] && logic.taken(ks[i].offerHash));
        }
    }

    /// The book an entry's slot belongs to: its parent in the layout, two steps up for the two books of two keys.
    function _bookOf(address a, bytes32 slot) internal returns (uint256) {
        (bool found,, bytes32 up) = vm.getMappingKeyAndParentOf(a, slot);
        assertTrue(found, "a word of no book");
        if (up == bytes32(book[3]) || up == bytes32(book[4])) return uint256(up);
        (found,, up) = vm.getMappingKeyAndParentOf(a, up);
        assertTrue(found && (up == bytes32(book[1]) || up == bytes32(book[2])), "a word of no book");
        return uint256(up);
    }

    // ------------------------------------------------------------------ CONSERVE: to the end, and everybody paid

    function finish(uint256 i) external {
        A3Model g = ks[i].g;
        // while activating: the offers run out and the draws go unmade, until it is void
        for (uint256 n = 0; n < 12 && _status(i).phase == 1; n++) {
            vm.warp(_clockNow() + 6 days);
            vm.roll(vm.getBlockNumber() + 300);
            _advance(i, _status(i).seats - (_status(i).seats == 0 ? 0 : 1));
        }
        for (uint256 n = 0; n < _status(i).claims; n++) if (_status(i).phase == 2 && g.claim(n).step < 4) _settleFor(i, uint64(n));
        if (_status(i).phase == 2) {
            if (_r(i, _clockNow()) % 2 == 0) {
                _releaseBy(i, 0);
            } else {
                // to its due end: a notice where the term has not stopped, and every window past
                if (!_status(i).lastSet) _terminate(i, 1);
                uint256 past = uint256(_status(i).tStop) + 31 days;
                if (_clockNow() < past) vm.warp(past);
                _releaseDue(i);
            }
        }
        assertEq(_status(i).phase, 3, "ended");
        for (uint256 n = 0; n < g.heldCount(); n++) {
            (uint256 v, uint256 at) = g.heldAt(n);
            if (v == 0) continue;
            if (_clockNow() < at) vm.warp(at);
            _act(i, "claimOnce", NOBODY, abi.encodeCall(MiknahTerm.claimOnce, (n)), abi.encodeCall(A3Model.claimOnce, (n)));
        }
    }

    function _settleFor(uint256 i, uint64 n) internal {
        uint256 v = _r(n, _clockNow()) % (ks[i].g.claim(n).demand + 1);
        bytes32 h = settleHash(n, v, _clockNow());
        bytes memory ss = _say(ks[i], 0, 0, h, 0);
        bytes memory ps = _say(ks[i], 1, 0, h, 1);
        bool ok = _act(
            i, "settle", _by(ks[i], 0), abi.encodeCall(MiknahTerm.settle, (n, v, _clockNow(), ss, ps)), abi.encodeCall(A3Model.settle, (n, v, _clockNow()))
        );
        assertTrue(ok, "both sides may always settle an open claim");
    }

    function drain(uint256 i) external {
        A3Model g = ks[i].g;
        address m = address(ks[i].m);
        MiknahStore.Escrow memory e = g.escrow();
        assertEq(e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld, 0, "no part is left");
        assertEq(t.balanceOf(m), e.unpaid + g.strays(), "what is left is owed to somebody, or was sent past the ledger");
        for (uint256 j = 0; j < NJ; j++) {
            address to = g.payoutOf(judge[j]) == address(0) ? _judgePayout(j) : address(0);
            _act(i, "withdraw", sbook.current(judge[j]), abi.encodeCall(Miknah.withdraw, (address(t), judge[j], to)), abi.encodeCall(A3Model.withdraw, (judge[j], to)));
        }
        for (uint256 q = 0; q < 2; q++) {
            for (uint256 j = 0; j < purses.length; j++) {
                _act(i, "sweep", NOBODY, abi.encodeCall(Miknah.sweep, (purses[j], address(t))), abi.encodeCall(A3Model.sweep, (purses[j], false)));
            }
        }
        assertEq(t.balanceOf(m), 0, "nothing stays behind");
        uint256 out;
        for (uint256 j = 0; j < purses.length; j++) out += t.moved(m, purses[j]);
        assertEq(out, t.out(m), "and it went to the two sides and their judges alone");
    }

    /// Every address pays and is paid again; then each contract is brought to its end and drained.
    function windUp() external {
        for (uint256 j = 0; j < purses.length; j++) {
            address a = purses[j];
            if (!t.refused(a) && !dry[a]) continue;
            t.refuse(a, false);
            if (dry[a]) {
                vm.prank(a);
                t.approve(address(logic), type(uint256).max);
                dry[a] = false;
            }
            for (uint256 i = 0; i < ks.length; i++) {
                ks[i].g.block_(a, false);
                ks[i].g.dry_(a, false);
            }
        }
        for (uint256 i = 0; i < ks.length; i++) this.finish(i);
        for (uint256 i = 0; i < ks.length; i++) this.drain(i);
        assertEq(t.balanceOf(address(logic)), logicBalance, "the logic holds what it was sent, and nothing of anybody's");
    }

    // ------------------------------------------------------------------ VIEWS: every member that writes nothing

    /// Asked by `staticcall`, at an instance, at the logic, at the bench, at the verifier and at the panel book: it
    /// answers, or refuses by a word of its own; never by running into a write, which would answer nothing at all; and
    /// asked twice it says the same.
    function _ask(address a, bytes memory data, string memory name) internal {
        (bool ok, bytes memory r1) = a.staticcall(data);
        (bool ok2, bytes memory r2) = a.staticcall(data);
        assertTrue(ok == ok2 && keccak256(r1) == keccak256(r2), string.concat(name, ": asked twice, two answers"));
        if (ok) answered++;
        else {
            assertGe(r1.length, 4, string.concat(name, ": refused with nothing"));
            assertTrue(_ownWord(bytes4(r1)), string.concat(name, ": refused by no word of its own"));
            refusedN++;
        }
    }

    /// The words a view refuses by. The last is Solidity's own, for an index past the end (`claimOf`, `typeOf`).
    function _ownWord(bytes4 w) internal pure returns (bool) {
        return w == MiknahStore.UnknownSeat.selector || w == MiknahStore.NotOpen.selector || w == MiknahStore.RungOutOfRange.selector
            || w == MiknahStore.ExtraNotEmpty.selector || w == MiknahStore.WrongPhase.selector || w == MiknahStore.NoPanelFace.selector
            || w == MiknahVerifier.WrongAddress.selector || w == MiknahVerifier.BadServingSig.selector
            || w == MiknahVerifier.BadPayingSig.selector || w == MiknahVerifier.BadAmendment.selector
            || w == MiknahVerifier.PanelMismatch.selector || w == MiknahVerifier.NoPanel.selector
            || w == bytes4(keccak256("NoSuchIndex()")) || w == bytes4(keccak256("Panic(uint256)"));
    }

    function _askVenue(address a, bytes32 id, uint256 seats, uint256 r) internal {
        uint64 n = uint64(r % (seats + 2));
        _ask(a, abi.encodeCall(IGaleedVenue.seatOf, (id, n)), "seatOf");
        _ask(a, abi.encodeCall(IGaleedVenue.outcomeOf, (id, n, uint64((r >> 8) % 5), (r >> 16) % 9 == 0 ? bytes("x") : bytes(""))), "outcomeOf");
        _ask(a, abi.encodeCall(IGaleedVenue.advanceOf, (id, n)), "advanceOf");
        _ask(a, abi.encodeCall(IGaleedVenue.quoteType, ()), "quoteType");
        _ask(a, abi.encodeCall(IGaleedVenue.extraType, ()), "extraType");
        _ask(a, abi.encodeCall(IGaleedVenue.partyRoles, ()), "partyRoles");
        _ask(a, abi.encodeCall(IGaleedVenue.successionBook, ()), "successionBook");
        _ask(a, abi.encodeCall(IGaleedVenue.routeGas, ()), "routeGas");
        _ask(a, abi.encodeCall(IGaleedVenue.accountOf, (judge[(r >> 24) % NJ], address(t))), "accountOf");
        _ask(a, abi.encodeWithSelector(IGaleedVenue.engage.selector, id, new address[](1), new bytes32[](1), id, uint64(r), a), "engage");
    }

    function _askLogic(address a, uint256 i, uint256 r) internal {
        address p = purses[r % purses.length];
        _ask(a, abi.encodeWithSignature("LOGIC()"), "LOGIC");
        _ask(a, abi.encodeWithSignature("PROXY_CODEHASH()"), "PROXY_CODEHASH");
        _ask(a, abi.encodeCall(Miknah.funds, (ks[i].sKey, p)), "funds");
        _ask(a, abi.encodeCall(Miknah.opened, (address(ks[i].m))), "opened");
        _ask(a, abi.encodeCall(Miknah.taken, (ks[i].offerHash)), "taken");
        _ask(a, abi.encodeCall(Miknah.consented, (ks[i].pKey, bytes32(r))), "consented");
        _ask(a, abi.encodeCall(Miknah.owed, (p, address(t))), "owed");
        _ask(a, abi.encodeCall(Miknah.panelBook, ()), "panelBook");
        _ask(a, abi.encodeCall(Miknah.modules, ()), "modules");
    }

    function _askBench(address a, uint256 r) internal {
        _ask(a, abi.encodeCall(MiknahBench.dueOf, (uint64(r % 200))), "dueOf");
        _ask(a, abi.encodeCall(MiknahBench.status, ()), "status");
        _ask(a, abi.encodeCall(MiknahBench.escrow, ()), "escrow");
        _ask(a, abi.encodeCall(MiknahBench.head, ()), "head");
        _ask(a, abi.encodeCall(MiknahBench.claimOf, (uint64((r >> 8) % 5))), "claimOf");
        _ask(a, abi.encodeCall(MiknahBench.typeOf, (uint8((r >> 16) % 5))), "typeOf");
        _ask(a, abi.encodeCall(MiknahBench.items, ()), "items");
        _ask(a, abi.encodeCall(MiknahBench.panel, ()), "panel");
        _ask(a, abi.encodeCall(MiknahBench.paidOut, ()), "paidOut");
    }

    function _askVerifier(uint256 i, uint256 r) internal {
        address v = address(verifier);
        K storage k = ks[i];
        Amendment memory a = _amendment(i, r);
        _ask(v, abi.encodeCall(MiknahVerifier.hashAmendment, (a)), "hashAmendment");
        MiknahVerifier.Head memory h;
        (h.hash, h.seq, h.dues, h.period, h.feeMin) = (k.g.head(), k.g.seq(), k.g.dues(), uint32(k.g.period()), r % 1e18);
        _ask(v, abi.encodeCall(MiknahVerifier.amend, (h, a)), "amend");
        _ask(v, abi.encodeCall(MiknahVerifier.digest, (address(k.m), bytes32(r))), "digest");
        _ask(v, abi.encodeCall(MiknahVerifier.fee, (r % 1e30, r % 10001, 0, r % 7, r >> 1)), "fee");
        bytes memory sig = sign(_pk(k.sp), bytes32(r));
        _ask(v, abi.encodeCall(MiknahVerifier.consents, (address(logic), NOBODY, k.sKey, bytes32(r), sig)), "consents");
        _ask(v, abi.encodeWithSelector(MiknahVerifier.consents2.selector, address(logic), NOBODY, k.sKey, bytes32(r), sig, k.pKey, bytes32(r), sig), "consents2");
        _ask(v, abi.encodeWithSelector(MiknahVerifier.opens2.selector, address(logic), NOBODY, k.sKey, bytes32(r), sig, k.pKey, bytes32(r), sig), "opens2");
        _askTerms(i, v, r);
        _askPanel(i, v, r);
    }

    /// The terms as `init` had them; `check` from the instance itself, and from anybody else.
    function _askTerms(uint256 i, address v, uint256 r) internal {
        bytes memory all = openedBy[i];
        bytes memory args = new bytes(all.length - 4);
        for (uint256 j = 0; j < args.length; j++) args[j] = all[j + 4];
        (ContractTerms memory ct,,,,,) = abi.decode(args, (ContractTerms, bytes, bytes, bytes, address[], bytes32[]));
        _ask(v, abi.encodeCall(MiknahVerifier.contractId, (ct)), "contractId");
        _ask(v, abi.encodeCall(MiknahVerifier.hashOffer, (ct.offer)), "hashOffer");
        bytes memory data = abi.encodePacked(MiknahVerifier.check.selector, args);
        if (r % 2 == 0) vm.startPrank(address(ks[i].m));
        _ask(v, data, "check");
        if (r % 2 == 0) vm.stopPrank();
    }

    function _askPanel(uint256 i, address v, uint256 r) internal {
        address[] memory m = panelOf[i];
        if (m.length != 0) _ask(v, abi.encodeCall(MiknahVerifier.placeOf, (m, r % m.length)), "placeOf");
        bytes32[] memory w = new bytes32[](m.length);
        uint256[9] memory x;
        if (r % 2 == 0) x[6] = uint256(keccak256(abi.encode(m, w)));
        (x[5], x[7]) = (r, 1);
        address[5] memory p;
        uint256[] memory el = new uint256[]((m.length + 255) / 256);
        if (el.length != 0) el[0] = (1 << m.length) - 1;
        _ask(v, abi.encodeWithSelector(MiknahVerifier.draw.selector, x, p, m, w, new address[](0), el, new uint256[](el.length)), "draw");
        bytes32 key = logic.PROXY_CODEHASH();
        bytes32 bookInit = keccak256(vm.getCode("MiknahPanelBook.sol:MiknahPanelBook"));
        address guild = address(uint160(0x6A3000 + r % 8));
        _ask(v, abi.encodeWithSelector(MiknahVerifier.panel.selector, guild, [key, bookInit, address(pbook).codehash], m, w, WORD, ks[i].sKey, ks[i].pKey), "panel");
        _ask(address(pbook), abi.encodeWithSignature("count(address,bytes32)", guild, key), "count");
        _ask(address(pbook), abi.encodeWithSignature("panelAt(address,bytes32,uint256)", guild, key, r % 2), "panelAt");
        _ask(address(pbook), abi.encodeWithSignature("successionBook()"), "successionBook");
        _ask(address(pbook), abi.encodeWithSignature("routeGas()"), "routeGas");
    }

    function _askAll(uint256 r) internal {
        uint256 i = r % ks.length;
        address m = address(ks[i].m);
        bytes32 id = (r >> 8) % 7 == 0 ? bytes32(r) : ks[i].id;
        uint256 seats = _status(i).seats;
        _askVenue(m, id, seats, r >> 16);
        _askLogic(m, i, r >> 24);
        _askBench(m, r >> 32);
        // the two views the bench answers, by the path the logic itself takes to it
        _ask(m, abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(IGaleedVenue.advanceOf, (id, uint64(0)))), "advanceOf under the tag");
        // the logic and the bench at their own addresses, over storage that holds no contract
        _askVenue(address(logic), id, seats, r >> 40);
        _askLogic(address(logic), i, r >> 48);
        _askBench(address(logic), r >> 56);
        _askBench(address(benchModule), r >> 64);
        _ask(address(benchModule), abi.encodeCall(IGaleedVenue.outcomeOf, (id, uint64(0), uint64(0), "")), "outcomeOf at the bench");
        _ask(address(benchModule), abi.encodeCall(IGaleedVenue.advanceOf, (id, uint64(0))), "advanceOf at the bench");
        _askVerifier(i, r);
    }

    /// `runs` runs from the seed, each in a fresh world, with the tallies of all of them.
    function campaign(uint256 seed, uint256 runs, uint256 depth) external {
        for (uint256 q = 0; q < runs; q++) {
            uint256 snap = vm.snapshotState();
            _run(uint256(keccak256(abi.encode("a3 campaign", mode, seed, q))), depth);
            _carry(snap);
        }
        for (uint256 j = 0; j < names.length; j++) console2.log(names[j], tally[keccak256(bytes(names[j]))]);
        console2.log("sums pulled, and acts that pulled from a key that took the record up later", pullsN, pullsMoved);
        if (mode == VIEWS) console2.log("views that answered, that refused", answered, refusedN);
    }

    function tallyOf(string memory name) external view returns (uint256) {
        return tally[keccak256(bytes(name))];
    }

    function pulledAfterAMove() external view returns (uint256) {
        return pullsMoved;
    }

    /// The tallies outlive the snapshot.
    function _carry(uint256 snap) internal {
        string[] memory n = names;
        uint256[] memory v = new uint256[](n.length);
        for (uint256 j = 0; j < n.length; j++) v[j] = tally[keccak256(bytes(n[j]))];
        (uint256 a, uint256 b, uint256 x, uint256 y) = (pullsN, pullsMoved, answered, refusedN);
        vm.revertToStateAndDelete(snap);
        (pullsN, pullsMoved, answered, refusedN) = (a, b, x, y);
        for (uint256 j = 0; j < n.length; j++) {
            bytes32 h = keccak256(bytes(n[j]));
            if (tally[h] == 0) names.push(n[j]);
            tally[h] = v[j];
        }
    }
}
