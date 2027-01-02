// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, Rung, Offer, Item, Amendment} from "../src/interfaces.sol";

/// One contract's life written a second time from the text of docs/miknah-standard-v1.md (s2, s3, s4, s5, s6, s7, s8,
/// s10): the dues period by period, an own-period item unit by unit, every sum a plain loop, and none of the contract's
/// code. Each act either happens here as the text says or reverts; the driver sends the same act to the instance and
/// holds the two together after it. It stands on a plain token whose only turn is a receiver that is refused.
contract A3Model {
    struct Quote {
        uint256 premium;
        uint256 feeBps;
        uint256 feeFixed;
        uint256 feeMin;
        uint256 feeMax;
        uint256 cap;
        uint256 ruling;
        uint256 offer;
        bool carried; // consent carried by the quote
    }

    struct Seat {
        address judge;
        uint64 accepted;
        uint8 state;
        uint64 from;
        uint64 to;
        uint256 claim; // plus one; zero on a standing seat
        uint256 standby;
        uint256 ruling;
    }

    struct Own {
        uint256 amount;
        uint256 every;
        uint256 start;
    }

    struct Base {
        uint256 from;
        uint256 dues;
    }

    struct Held {
        uint256 amount;
        uint256 at;
        bool toServing;
    }

    // the terms
    uint256 public period;
    uint256 internal offset;
    bool internal advance_;
    uint8 internal rowBy;
    uint256 internal respondIn;
    uint256 internal followIn;
    Quote internal q;
    bool internal named;
    bool internal routed;
    ClaimType[] internal types;
    bool[] internal filed;

    // the chain's head
    bytes32 public head;
    uint256 public dues;
    uint256 public ownSum;
    uint256 public notice;
    uint32 public seq;
    Base[] internal bases;
    Own[] internal own;
    Held[] internal held;

    // the record, in the shapes the instance's views answer
    MiknahStore.Status internal s;
    MiknahStore.Escrow internal e;
    MiknahStore.Claim[] internal c;
    Seat[] internal seats;
    uint256[3] internal paid;
    bool internal prepaidDone;

    // the pool: places of the frozen panel, in order, and those drawn
    address[] internal members;
    bool[] internal inPool;
    bool[] internal drawn;

    // the ends as the book reads them now, set by the driver before every act
    address internal toServing;
    address internal servingFund;
    address internal payingFund;

    // what the last act was to bring in from each side's fund
    uint256 public fromServing;
    uint256 public fromPaying;

    // the contract's own words (s11), said here at the same turns
    event Seated(address indexed judge, bytes32 indexed caseId, uint64 seat);
    event DrawArmed(uint64 drawBlock, uint64 deadline);
    event Activated(uint64 at);
    event PeriodPaid(uint64 indexed period, uint256 dues, uint256 standby, bool byCredit);
    event StandbySettled(uint64 indexed period, uint256 amount, bool toJudge);
    event Registered(uint32 indexed seq, bytes32 amendmentHash, uint256 dues, uint256 counted);
    event OnceCredited(uint256 indexed index, uint256 amount, bool toServing);
    event Noticed(uint8 by, uint64 lastPeriod);
    event TermStopped(uint64 at, uint64 lastPeriod, uint8 cause);
    event ClaimFiled(uint64 indexed claim, uint8 claimType, uint8 rung, uint256 demand);
    event ClaimContested(uint64 indexed claim, uint256 fee);
    event ClaimFollowedUp(uint64 indexed claim, uint256 fee);
    event ClaimEnded(uint64 indexed claim, uint8 outcome, uint8 rung, uint256 executed);
    event OverduePaid(uint64 through, uint256 amount);
    event JudgeLeft(address indexed judge, uint64 seat);
    event NoJudge();
    event Closed(uint8 terminal, uint256 servingPaid, uint256 payingPaid, uint256 judgePaid);
    event Swept(address indexed who, address token, uint256 amount);

    address internal immutable token;
    bytes32 internal immutable caseId;

    mapping(address => uint256) public owed;
    mapping(address => uint256) public claimable;
    mapping(address => address) public payoutOf;
    mapping(address => uint256) public got; // what the instance has sent to an address
    mapping(address => bool) public blocked; // the token refuses to pay it
    mapping(address => bool) public dry; // it grants the logic no allowance
    uint256 public balance;
    uint256 public strays; // sent past the ledger and not yet taken in

    constructor(address token_, bytes32 caseId_) {
        (token, caseId) = (token_, caseId_);
    }

    // ------------------------------------------------------------------ the driver's side

    function ends(address payout_, address sf, address pf) external {
        (toServing, servingFund, payingFund, fromServing, fromPaying) = (payout_, sf, pf, 0, 0);
    }

    function block_(address a, bool b) external {
        blocked[a] = b;
    }

    function dry_(address a, bool b) external {
        dry[a] = b;
    }

    function gift(uint256 v) external {
        balance += v;
        strays += v;
    }

    function status() external view returns (MiknahStore.Status memory) {
        return s;
    }

    function escrow() external view returns (MiknahStore.Escrow memory) {
        return e;
    }

    function claim(uint256 i) external view returns (MiknahStore.Claim memory) {
        return c[i];
    }

    function seat(uint256 i) external view returns (Seat memory) {
        return seats[i];
    }

    function paidOut() external view returns (uint256, uint256, uint256) {
        return (paid[0], paid[1], paid[2]);
    }

    function ladderOf(uint256 t) external view returns (Rung[] memory) {
        return types[t].ladder;
    }

    function claimantOf(uint256 i) public view returns (uint8) {
        return types[c[i].ctype].claimant;
    }

    function heldCount() external view returns (uint256) {
        return held.length;
    }

    function heldAt(uint256 i) external view returns (uint256 amount, uint256 at) {
        return (held[i].amount, held[i].at);
    }

    function ledger() public view returns (uint256) {
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// The seconds at which something turns, and what: 1 a period begins, 2 a period falls due, 3 the term stops, 4 a draw's
    /// deadline, 5 a claim window's last second, 6 a response's, 7 a follow-up's, 8 a seat's, 9 a held sum's second. The
    /// driver sends its clock to one of them, or one to either side.
    function instants() external view returns (uint256[] memory at, uint8[] memory what) {
        uint256 n = 6 + types.length + c.length + seats.length + held.length;
        (at, what) = (new uint256[](n), new uint8[](n));
        if (s.phase >= 2) {
            (at[0], what[0]) = (_begins((block.timestamp - s.t0) / period + 1), 1);
            for (n = 1; n < 4; n++) (at[n], what[n]) = (_dueAt(s.settled + n - 1), 2);
        }
        (at[4], what[4]) = (s.tStop, 3);
        (at[5], what[5]) = (s.drawDeadline, 4);
        n = 6;
        for (uint256 i = 0; i < types.length; i++) (at[n], what[n++]) = (s.lastSet ? uint256(s.tStop) + types[i].claimWindow : 0, 5);
        for (uint256 i = 0; i < c.length; i++) {
            (at[n], what[n]) = c[i].step == 1 ? (c[i].respondBy, 6) : c[i].step == 2 ? (c[i].followBy, 7) : (0, 0);
            n++;
        }
        for (uint256 i = 0; i < seats.length; i++) (at[n], what[n++]) = (seats[i].state <= 1 ? seats[i].to : 0, 8);
        for (uint256 i = 0; i < held.length; i++) (at[n], what[n++]) = (held[i].amount != 0 ? held[i].at : 0, 9);
    }

    // ------------------------------------------------------------------ s5: the opening

    function open(
        Offer calldata o,
        Quote calldata q_,
        address judge,
        bool routed_,
        address[] calldata members_,
        bool[] calldata ofAParty
    ) external {
        (period, offset, advance_, rowBy) = (o.period, o.dueOffset, o.inAdvance, o.servingRowBy);
        (respondIn, followIn, q) = (o.responseWindow, o.followUpWindow, q_);
        (named, routed) = (judge != address(0), routed_);
        for (uint256 i = 0; i < o.claimTypes.length; i++) {
            types.push(o.claimTypes[i]);
            filed.push(false);
        }
        (head, dues, notice) = (o.termsHash, o.fee, o.notice);
        bases.push(Base(0, o.fee));
        uint256 part = o.depositPeriods * o.fee;
        e.deposit = uint256(int256(part) + o.depositExtra);
        e.depositTarget = e.deposit;
        e.reserve = _share(part, q.premium);
        (e.bond, e.bondTarget) = (o.bond, o.bond);
        e.lf = feeOf(e.deposit > o.bond ? e.deposit : o.bond);
        (e.rowPaying, e.rowServing) = (e.lf, e.lf);
        _bring(1, e.deposit + e.reserve + e.lf + (rowBy == 0 ? e.lf : 0));
        _bring(0, e.bond + (rowBy == 1 ? e.lf : 0));
        s.phase = 1;
        if (named) return _offerSeat(judge);
        uint256 pool;
        for (uint256 i = 0; i < members_.length; i++) {
            bool seen;
            for (uint256 j = 0; j < i; j++) if (members_[j] == members_[i]) seen = true;
            members.push(members_[i]);
            inPool.push(members_[i] != address(0) && !seen && !ofAParty[i]);
            if (inPool[i]) pool++;
            drawn.push(false);
        }
        require(pool != 0 || routed, "nobody to seat");
        _arm();
    }

    // ------------------------------------------------------------------ figures

    function _share(uint256 x, uint256 bps) internal pure returns (uint256) {
        return x * bps / 10000;
    }

    /// terms/1 s6.1: fixed and a share, raised to the least and then lowered to the most.
    function feeOf(uint256 x) public view returns (uint256 f) {
        f = q.feeFixed + _share(x, q.feeBps);
        if (q.feeMin != 0 && f < q.feeMin) f = q.feeMin;
        if (q.feeMax != 0 && f > q.feeMax) f = q.feeMax;
    }

    function _begins(uint256 n) internal view returns (uint256) {
        return s.t0 + n * period;
    }

    function _dueAt(uint256 n) internal view returns (uint256) {
        return _begins(advance_ ? n : n + 1) + offset;
    }

    /// The dues of one period (s7): the base dues in force in it, and an own-period item's amount for each of its units
    /// that falls due in it: in arrears a unit ends with the last second of its own period, so that one ending with the
    /// period's last second is this period's; in advance it begins inside the period.
    function duesOf(uint256 n) public view returns (uint256 d) {
        for (uint256 i = 0; i < bases.length; i++) if (bases[i].from <= n) d = bases[i].dues;
        (uint256 first, uint256 last) = (_begins(n), _begins(n + 1) - 1);
        for (uint256 i = 0; i < own.length; i++) {
            uint256 at = advance_ ? own[i].start : own[i].start + own[i].every - 1;
            if (at < first) at += (first - at + own[i].every - 1) / own[i].every * own[i].every;
            for (; at <= last; at += own[i].every) d += own[i].amount;
        }
    }

    function dueOf(uint256 n) external view returns (uint256 d, uint256 standby, uint256 at) {
        d = duesOf(n);
        return (d, _share(d, q.premium), _dueAt(n));
    }

    function _unsettled() internal view returns (uint256 sum) {
        for (uint256 n = s.settled; n <= s.lastPeriod; n++) sum += duesOf(n);
    }

    function _stopped() internal view returns (bool) {
        return s.lastSet && block.timestamp >= s.tStop;
    }

    function _stands() internal view returns (bool) {
        return s.standing != 0 && seats[s.standing - 1].accepted != 0;
    }

    // ------------------------------------------------------------------ money

    function _bring(uint8 side, uint256 v) internal {
        require(v == 0 || !dry[side == 0 ? servingFund : payingFund], "no allowance");
        if (side == 0) fromServing += v;
        else fromPaying += v;
        balance += v;
    }

    function _credit(uint8 side, address to, uint256 v) internal {
        owed[to] += v;
        e.unpaid += v;
        paid[side] += v;
    }

    function _push(address to) internal {
        if (blocked[to]) return;
        uint256 v = owed[to];
        owed[to] = 0;
        e.unpaid -= v;
        balance -= v;
        got[to] += v;
        if (v != 0) emit Swept(to, token, v);
    }

    function _creditJudge(uint256 i, uint256 v, bool ruling) internal {
        if (ruling) seats[i].ruling += v;
        else seats[i].standby += v;
        claimable[seats[i].judge] += v;
        e.unpaid += v;
        paid[2] += v;
    }

    function _payee(uint8 side) internal view returns (address) {
        return side == 0 ? toServing : payingFund;
    }

    // ------------------------------------------------------------------ what a call finds fallen due

    /// s6, step 3: on a contract with no judge, every period whose due second has passed, out of the deposit.
    function _overdue() internal {
        if (!s.noJudge || s.phase != 2) return;
        uint256 n = s.settled;
        uint256 sum;
        for (; n <= s.lastPeriod && _dueAt(n) < block.timestamp; n++) sum += duesOf(n);
        if (n == s.settled) return;
        s.settled = uint64(n);
        if (sum <= e.deposit) s.paidThrough = uint64(n);
        else sum = e.deposit;
        emit OverduePaid(uint64(n - 1), sum);
        if (sum == 0) return;
        e.deposit -= sum;
        _credit(0, toServing, sum);
        _push(toServing);
    }

    /// s7: a held standby fee, once its period has run out or the term has stopped.
    function _standby() internal {
        uint256 v = e.standbyHeld;
        if (v == 0 || (block.timestamp < _begins(uint256(s.heldPeriod) + 1) && !_stopped())) return;
        e.standbyHeld = 0;
        if (_stands()) _creditJudge(s.standing - 1, v, false);
        else _credit(1, payingFund, v);
        emit StandbySettled(s.heldPeriod, v, _stands());
    }

    function _live() internal {
        require(s.phase == 2, "not live");
        _overdue();
        _standby();
    }

    // ------------------------------------------------------------------ s7: dues, amendments, notice

    function pay(uint256 n) external {
        _live();
        (uint256 d, uint256 b) = _settlePeriod(n);
        _bring(1, d + b);
        _paidPeriod(n, d, b);
        emit PeriodPaid(uint64(n), d, b, false);
    }

    function credit(uint256 n) external {
        _live();
        (uint256 d, uint256 b) = _settlePeriod(n);
        require(strays >= d + b, "short");
        strays -= d + b;
        _paidPeriod(n, d, b);
        emit PeriodPaid(uint64(n), d, b, true);
    }

    function _settlePeriod(uint256 n) internal view returns (uint256 d, uint256 b) {
        require(n == s.settled && _begins(n) <= block.timestamp && (!s.lastSet || n <= s.lastPeriod), "period");
        d = duesOf(n);
        if (_stands()) b = _share(d, q.premium);
    }

    function _paidPeriod(uint256 n, uint256 d, uint256 b) internal {
        (s.settled, s.paidThrough) = (uint64(n + 1), uint64(n + 1));
        _credit(0, toServing, d);
        if (b != 0) {
            if (_begins(n + 1) <= block.timestamp || _stopped()) _creditJudge(s.standing - 1, b, false);
            else (e.standbyHeld, s.heldPeriod) = (b, uint64(n));
        }
        _push(toServing);
    }

    struct Net {
        int256 base;
        int256 once;
        uint256 at;
        uint256 ownSum;
        uint256 deposit;
        uint256 reserve;
        uint256 lf;
    }

    function register(Amendment calldata a) external {
        _live();
        require(!_stopped() && a.seq == seq + 1 && a.prev == head && a.notice != 0 && a.amendmentHash != 0, "link");
        Net memory k = _net(a);
        _items(a);
        int256 pay_ = int256(k.deposit + k.reserve + (rowBy == 0 ? 2 : 1) * k.lf) - int256(e.deposit + e.reserve + e.rowPaying)
            - (rowBy == 0 ? int256(e.rowServing) : int256(0)) + (k.once > 0 ? k.once : int256(0));
        int256 serve = int256(a.bond) - int256(e.bond) + (rowBy == 1 ? int256(k.lf) - int256(e.rowServing) : int256(0))
            - (k.once < 0 ? k.once : int256(0));
        _bring(1, pay_ > 0 ? uint256(pay_) : 0);
        _bring(0, serve > 0 ? uint256(serve) : 0);
        (e.deposit, e.depositTarget, e.reserve) = (k.deposit, k.deposit, k.reserve);
        (e.bond, e.bondTarget, e.lf, e.rowPaying, e.rowServing) = (a.bond, a.bond, k.lf, k.lf, k.lf);
        (head, seq, notice, dues, ownSum) = (a.amendmentHash, a.seq, a.notice, uint256(k.base), k.ownSum);
        emit Registered(seq, head, dues, dues + ownSum);
        _credit(1, payingFund, pay_ < 0 ? uint256(-pay_) : 0);
        _credit(0, servingFund, serve < 0 ? uint256(-serve) : 0);
        if (k.once != 0) {
            uint256 v = uint256(k.once > 0 ? k.once : -k.once);
            if (k.at <= block.timestamp) {
                _credit(k.once > 0 ? 0 : 1, _payee(k.once > 0 ? 0 : 1), v);
            } else {
                held.push(Held(v, k.at, k.once > 0));
                e.onceHeld += v;
            }
        }
        _push(payingFund);
        _push(servingFund);
        _push(toServing);
    }

    /// The link's figures (amendment/1 s5), or a refusal.
    function _net(Amendment calldata a) internal view returns (Net memory k) {
        k.base = int256(dues);
        k.ownSum = ownSum;
        uint256 n = own.length;
        for (uint256 i = 0; i < a.items.length; i++) {
            Item calldata it = a.items[i];
            require(it.amount != 0 && it.form < 3 && (it.form == 2) == (it.period != 0) && (it.form == 0 || it.at == 0), "item");
            if (it.form == 0) {
                k.once += it.amount;
                if (it.at > k.at) k.at = it.at;
            } else if (it.form == 1) {
                k.base += it.amount;
            } else {
                require(it.amount > 0 && ++n <= 16, "own");
                uint256 x = uint256(it.amount) * period;
                k.ownSum += x / it.period + (x % it.period == 0 ? 0 : 1);
            }
        }
        require(k.base >= 0, "dues");
        uint256 counted = uint256(k.base) + k.ownSum;
        int256 dep = int256(a.depositPeriods * counted) + a.depositExtra;
        require(dep >= int256(counted), "deposit");
        k.deposit = uint256(dep);
        require(!advance_ || a.bond != 0, "bond");
        require(q.cap == 0 || uint256(k.base) <= q.cap, "cap");
        k.reserve = _share(a.depositPeriods * counted, q.premium);
        k.lf = feeOf(k.deposit > a.bond ? k.deposit : a.bond);
    }

    /// Items count from the period after the one running.
    function _items(Amendment calldata a) internal {
        uint256 from = (block.timestamp - s.t0) / period + 1;
        int256 d = int256(dues);
        for (uint256 i = 0; i < a.items.length; i++) {
            Item calldata it = a.items[i];
            if (it.form == 1) d += it.amount;
            if (it.form == 2) own.push(Own(uint256(it.amount), it.period, _begins(from)));
        }
        bases.push(Base(from, uint256(d)));
    }

    function claimOnce(uint256 i) external {
        Held storage h = held[i];
        require(h.amount != 0 && block.timestamp >= h.at, "not yet");
        uint8 side = h.toServing ? 0 : 1;
        e.onceHeld -= h.amount;
        _credit(side, _payee(side), h.amount);
        emit OnceCredited(i, h.amount, h.toServing);
        h.amount = 0;
        _push(_payee(side));
    }

    function terminate(uint8 by) external {
        _live();
        require(!s.lastSet, "stopped or noticed");
        s.lastSet = true;
        s.lastPeriod = uint64((block.timestamp - s.t0) / period + notice);
        s.tStop = uint64(_begins(uint256(s.lastPeriod) + 1));
        emit Noticed(by, s.lastPeriod);
    }

    /// `cause`: 1 a claim, 2 the loss of the judge.
    function _stop(uint8 cause) internal {
        if (_stopped()) return;
        (s.lastSet, s.lastPeriod, s.tStop) = (true, uint64((block.timestamp - s.t0) / period), uint64(block.timestamp));
        emit TermStopped(s.tStop, s.lastPeriod, cause);
    }

    // ------------------------------------------------------------------ s8: claims

    function file(uint8[] calldata ts, uint8[] calldata rs) external {
        _live();
        require(ts.length != 0, "none");
        for (uint256 k = 0; k < ts.length; k++) {
            require(ts[k] < types.length && !filed[ts[k]], "type");
            ClaimType storage t = types[ts[k]];
            require(rs[k] != 0 && rs[k] < t.ladder.length, "rung");
            require(!_stopped() || block.timestamp <= uint256(s.tStop) + t.claimWindow, "window");
            _stop(1);
            filed[ts[k]] = true;
            MiknahStore.Claim storage x = c.push();
            (x.ctype, x.rung, x.step, x.respondBy) = (ts[k], rs[k], 1, uint64(block.timestamp + respondIn));
            x.demand = _amount(ts[k], rs[k]);
            (s.claims, s.openClaims) = (s.claims + 1, s.openClaims + 1);
            emit ClaimFiled(uint64(c.length - 1), ts[k], rs[k], x.demand);
            if (_stands()) _claimSeat(c.length - 1);
        }
    }

    /// s8's table: the six parts of a rung on the state the call finds.
    function _amount(uint256 t, uint256 r) internal view returns (uint256 v) {
        Rung storage g = types[t].ladder[r];
        uint256 counted = dues + ownSum;
        v = _share(_unsettled(), g.unpaidBps) + _share(notice * counted, g.noticeBps) + g.periods * counted;
        v += _share(types[t].claimant == 0 ? e.depositTarget : e.bondTarget, g.escrowBps) + g.fixed_;
        // the last period, where it was paid in full ahead and the term stopped before it ran out, once
        bool ahead = advance_ && !prepaidDone && s.paidThrough > s.lastPeriod && s.tStop < _begins(uint256(s.lastPeriod) + 1);
        if (ahead) v += _share(duesOf(s.lastPeriod), g.prepaidBps);
    }

    function _least(uint256 a, uint256 b) internal pure returns (uint256) {
        return a < b ? a : b;
    }

    /// An execution: the rung's amount, the demand, what the respondent's part holds, whichever is least.
    function _executes(uint256 i, uint256 v) internal view returns (uint256) {
        return _least(_least(v, c[i].demand), claimantOf(i) == 0 ? e.deposit : e.bond);
    }

    /// The standby fee over the periods a claim's end writes off, by the rung filed.
    function _over(uint256 i) internal view returns (uint256) {
        if (c[i].seat == 0 || types[c[i].ctype].ladder[c[i].rung].unpaidBps == 0) return 0;
        return _least(_share(_unsettled(), q.premium), e.reserve);
    }

    function _lock(uint8 side, uint256 demand) internal returns (uint256 fee) {
        fee = feeOf(demand);
        uint256 row = side == 0 ? e.rowServing : e.rowPaying;
        uint256 more = fee > row ? fee - row : 0;
        _bring(side, more);
        if (side == 0) e.rowServing = row + more - fee;
        else e.rowPaying = row + more - fee;
        e.locked += fee;
    }

    function _unlock(uint8 side, uint256 fee) internal {
        e.locked -= fee;
        if (side == 0) e.rowServing += fee;
        else e.rowPaying += fee;
    }

    /// A claim's end. `bearer`: 0 nobody, 1 the claimant, 2 the respondent pays its locked fee to the judge.
    function _end(uint256 i, uint8 outcome, uint8 rung, uint256 v, uint256 over, uint8 bearer) internal {
        MiknahStore.Claim storage x = c[i];
        uint8 side = claimantOf(i);
        uint256 fee;
        if (x.seat != 0) {
            e.reserve -= over;
            if (over != 0) _creditJudge(s.standing - 1, over, false);
            if (bearer == 1) (fee, x.lfClaimant) = (x.lfClaimant, 0);
            if (bearer == 2) (fee, x.lfRespondent) = (x.lfRespondent, 0);
            e.locked -= fee;
            _creditJudge(x.seat - 1, fee, true);
        }
        _unlock(side, x.lfClaimant);
        _unlock(1 - side, x.lfRespondent);
        (x.lfClaimant, x.lfRespondent) = (0, 0);
        if (side == 0) e.deposit -= v;
        else e.bond -= v;
        _credit(side, _payee(side), v);
        _collected(x.ctype, rung, v);
        ClaimType storage t = types[x.ctype];
        if ((t.ladder[x.rung].unpaidBps != 0 || t.ladder[rung].unpaidBps != 0) && s.settled <= s.lastPeriod) s.settled = s.lastPeriod + 1;
        if (t.ladder[x.rung].prepaidBps != 0 || t.ladder[rung].prepaidBps != 0) prepaidDone = true;
        (x.step, x.outcome, x.ruledRung, x.executed, x.standby, x.ruling) = (4, outcome, rung, v, over, fee);
        if (x.seat != 0 && seats[x.seat - 1].state <= 1) seats[x.seat - 1].state = 5;
        x.seat = 0;
        s.openClaims--;
        emit ClaimEnded(uint64(i), outcome, rung, v);
        _push(_payee(side));
    }

    /// "Paid ahead only where its dues were paid in full": the whole of the unpaid dues, and no less than all of them.
    function _collected(uint256 t, uint256 rung, uint256 v) internal {
        if (types[t].ladder[rung].unpaidBps != 10000 || v == 0 || s.settled > s.lastPeriod) return;
        if (v >= _unsettled()) s.paidThrough = s.lastPeriod + 1;
    }

    function _at(uint256 i, uint8 step) internal view returns (MiknahStore.Claim storage x) {
        require(i < c.length && c[i].step == step, "step");
        return c[i];
    }

    function respondPay(uint256 i) external {
        _live();
        MiknahStore.Claim storage x = _at(i, 1);
        require(block.timestamp <= x.respondBy, "late");
        uint256 v = _least(_amount(x.ctype, x.rung), x.demand);
        uint256 over = _over(i);
        _bring(1 - claimantOf(i), v);
        _credit(claimantOf(i), _payee(claimantOf(i)), v);
        _collected(x.ctype, x.rung, v);
        _end(i, 1, x.rung, 0, over, 0);
    }

    function _default(uint256 i) internal {
        uint8 r = types[c[i].ctype].noJudgeRung;
        if (r > c[i].rung) r = c[i].rung;
        _end(i, 6, r, _executes(i, _amount(c[i].ctype, r)), 0, 0);
    }

    function contest(uint256 i) external {
        _live();
        MiknahStore.Claim storage x = _at(i, 1);
        require(block.timestamp <= x.respondBy, "late");
        if (s.noJudge) return _default(i);
        x.lfRespondent = _lock(1 - claimantOf(i), x.demand);
        (x.step, x.followBy) = (2, uint64(block.timestamp + followIn));
        emit ClaimContested(uint64(i), x.lfRespondent);
        if (x.seat != 0) (seats[x.seat - 1].from, seats[x.seat - 1].to) = (uint64(block.timestamp), x.followBy);
    }

    function followUp(uint256 i) external {
        _live();
        MiknahStore.Claim storage x = _at(i, 2);
        require(block.timestamp <= x.followBy, "late");
        if (s.noJudge) return _default(i);
        x.lfClaimant = _lock(claimantOf(i), x.demand);
        x.step = 3;
        emit ClaimFollowedUp(uint64(i), x.lfClaimant);
        if (x.seat != 0) _disputed(x.seat - 1);
    }

    function _disputed(uint256 i) internal {
        (seats[i].state, seats[i].from, seats[i].to) = (1, uint64(block.timestamp), uint64(block.timestamp + q.ruling));
    }

    function settle(uint256 i, uint256 v, uint256 expiry) external {
        _live();
        require(i < c.length && c[i].step < 4 && block.timestamp <= expiry && v <= c[i].demand, "settle");
        _end(i, 4, c[i].rung, _executes(i, _least(v, _amount(c[i].ctype, c[i].rung))), _over(i), 0);
    }

    function advanceClaim(uint256 i) external {
        _live();
        require(_clock(i), "nothing due");
    }

    function _clock(uint256 i) internal returns (bool) {
        MiknahStore.Claim storage x = c[i];
        if (x.step == 1 && block.timestamp > x.respondBy) _end(i, 2, x.rung, _executes(i, _amount(x.ctype, x.rung)), _over(i), 0);
        else if (x.step == 2 && block.timestamp > x.followBy) _end(i, 5, 0, 0, _over(i), 0);
        else if (s.noJudge && (x.step == 2 || x.step == 3)) _default(i);
        else return false;
        return true;
    }

    // ------------------------------------------------------------------ s3, s4, s6: the judge

    function _offerSeat(address judge) internal {
        Seat storage x = seats.push();
        x.judge = judge;
        (s.seats, s.standing) = (seats.length, uint32(seats.length));
        emit Seated(judge, caseId, uint64(seats.length - 1));
        if (q.carried) _seated(seats.length - 1);
        else (x.from, x.to) = (uint64(block.timestamp), uint64(block.timestamp + q.offer));
    }

    function _seated(uint256 i) internal {
        if (s.phase == 2) _standby(); // nobody stands yet: it is the paying side's
        (seats[i].accepted, seats[i].from, seats[i].to) = (uint64(block.timestamp), 0, 0);
        if (s.phase == 1) {
            (s.phase, s.t0, s.drawDeadline) = (2, uint64(block.timestamp), 0);
            emit Activated(s.t0);
            return;
        }
        for (uint256 k = 0; k < c.length; k++) if (c[k].step < 4) _claimSeat(k);
    }

    function _claimSeat(uint256 i) internal {
        address judge = seats[s.standing - 1].judge;
        Seat storage x = seats.push();
        (x.judge, x.accepted, x.claim, x.from) = (judge, uint64(block.timestamp), i + 1, uint64(block.timestamp));
        x.to = c[i].step == 1 ? c[i].respondBy : c[i].followBy;
        s.seats = seats.length;
        emit Seated(judge, caseId, uint64(seats.length - 1));
        c[i].seat = uint32(seats.length);
        if (c[i].step == 3) _disputed(seats.length - 1);
    }

    function accept(uint256 i) external {
        require(i < seats.length && seats[i].state == 0 && seats[i].accepted == 0 && block.timestamp <= seats[i].to, "offer");
        _seated(i);
    }

    function resign(uint256 i) external {
        require(i < seats.length && seats[i].state <= 1, "flight");
        require(seats[i].accepted == 0 || seats[i].to == 0 || block.timestamp <= seats[i].to, "late");
        seats[i].state = 3;
        _ended(i);
    }

    function rule(uint256 i, uint8 rung) external {
        require(i < seats.length && seats[i].state == 1 && block.timestamp <= seats[i].to, "disputed");
        uint256 k = seats[i].claim - 1;
        require(rung <= c[k].rung, "rung");
        seats[i].state = 2;
        uint8 bearer = types[c[k].ctype].ladder[rung].feeBearer == 0 ? 1 : 2;
        _end(k, 3, rung, _executes(k, _amount(c[k].ctype, rung)), _over(k), bearer);
    }

    /// What the named seat's own clock does now: 0 nothing, 1 the offer closes, 2 the rung filed is executed, 3 the
    /// claim ends with nothing, 4 the ruling window has run out.
    function _due(uint256 i) internal view returns (uint8) {
        Seat storage x = seats[i];
        if (x.state > 1 || x.to == 0 || block.timestamp <= x.to) return 0;
        if (x.claim == 0) return 1;
        return x.state == 1 ? 4 : c[x.claim - 1].step == 1 ? 2 : 3;
    }

    function advance(uint256 i) external {
        require(s.phase != 0);
        if (i < seats.length) {
            uint8 k = _due(i);
            if (k == 2 || k == 3) require(_clock(seats[i].claim - 1));
            if (k == 1 || k == 4) {
                seats[i].state = k == 1 ? 5 : 4;
                _ended(i);
            }
        }
        if (s.phase != 1 || !s.pendingDraw || block.number <= uint256(s.drawBlock) + 1) return;
        if (block.timestamp > s.drawDeadline || block.number > uint256(s.drawBlock) + 256) _void();
    }

    /// A seat left by its judge: while activating, the next draw or the end; after, the judge leaves every seat.
    function _ended(uint256 i) internal {
        if (s.phase == 1) {
            s.standing = 0;
            uint256 places;
            for (uint256 k = 0; k < inPool.length; k++) if (inPool[k]) places++;
            if (named || seats.length == 3 || (!routed && seats.length == places)) _void();
            else _arm();
            return;
        }
        _standby();
        for (uint256 k = 0; k < seats.length; k++) {
            Seat storage x = seats[k];
            if (k != i && x.state <= 1) x.state = x.state == 1 && block.timestamp > x.to ? 4 : 5;
        }
        for (uint256 k = 0; k < c.length; k++) c[k].seat = 0;
        s.standing = 0;
        emit JudgeLeft(seats[i].judge, uint64(i));
        if (named) _lose();
        else _arm();
    }

    function _lose() internal {
        (s.noJudge, s.pendingDraw) = (true, false);
        emit NoJudge();
        _stop(2);
    }

    function _arm() internal {
        (s.pendingDraw, s.drawBlock) = (true, uint64(block.number));
        s.drawDeadline = s.phase == 1 ? uint64(block.timestamp + q.offer) : 0;
        emit DrawArmed(s.drawBlock, s.drawDeadline);
    }

    /// s4. `index`: the router's answer, or 2^256 - 1 where it gave none.
    function redraw(uint256 index) external {
        require(s.pendingDraw && block.number > s.drawBlock, "draw");
        bool first = s.phase == 1;
        require(!first || block.timestamp <= s.drawDeadline || block.number == uint256(s.drawBlock) + 1, "deadline");
        if (block.number > uint256(s.drawBlock) + 256) return first ? _void() : _arm();
        s.pendingDraw = false;
        uint256 place = routed ? _routed(index) : _pick();
        if (place != type(uint256).max) {
            drawn[place] = true;
            return _offerSeat(members[place]);
        }
        if (first) _void();
        else _lose();
    }

    function _pick() internal view returns (uint256) {
        uint256 n;
        for (uint256 i = 0; i < members.length; i++) if (inPool[i] && !drawn[i]) n++;
        if (n == 0) return type(uint256).max;
        uint256 at = uint256(keccak256(bytes.concat(caseId, blockhash(s.drawBlock), bytes8(uint64(seats.length))))) % n;
        for (uint256 i = 0; i < members.length; i++) {
            if (!inPool[i] || drawn[i]) continue;
            if (at == 0) return i;
            at--;
        }
        revert("unreachable");
    }

    function _routed(uint256 index) internal view returns (uint256) {
        if (index >= members.length) return type(uint256).max;
        for (uint256 i = 0; i < members.length; i++) {
            if (members[i] == members[index]) return inPool[i] && !drawn[i] ? i : type(uint256).max;
        }
        revert("unreachable");
    }

    // ------------------------------------------------------------------ s10: the ends

    function _clear() internal {
        (e.deposit, e.reserve, e.bond, e.rowPaying, e.rowServing, e.standbyHeld) = (0, 0, 0, 0, 0, 0);
        (s.phase, s.standing, s.pendingDraw) = (3, 0, false);
    }

    function _void() internal {
        uint256 back = e.deposit + e.reserve + e.rowPaying + (rowBy == 0 ? e.rowServing : 0);
        uint256 toBond = e.bond + (rowBy == 1 ? e.rowServing : 0);
        _clear();
        s.terminal = 2;
        _credit(1, payingFund, back);
        _credit(0, servingFund, toBond);
        emit Closed(2, paid[0], paid[1], paid[2]);
        _push(payingFund);
        _push(servingFund);
    }

    /// Whether anyone may release now.
    function releasable() public view returns (bool) {
        if (s.openClaims != 0 || !_stopped()) return false;
        for (uint256 i = 0; i < types.length; i++) {
            if (!filed[i] && block.timestamp <= uint256(s.tStop) + types[i].claimWindow) return false;
        }
        return true;
    }

    /// `side`: whose call it is under both consents; 2 where it is anyone's and there is none.
    function release(uint8 side) external {
        _live();
        if (!releasable()) {
            require(side < 2, "nobody's");
            for (uint256 i = 0; i < c.length; i++) {
                if (c[i].step == 4) continue;
                require(claimantOf(i) == side, "the other side's claim");
                _end(i, 4, c[i].rung, 0, _over(i), 0);
            }
        }
        _standby();
        uint256 back = e.deposit + e.reserve + e.rowPaying + e.standbyHeld;
        uint256 toBond = e.bond;
        uint256 out;
        if (rowBy == 1) toBond += e.rowServing;
        else {
            // the paying side funded one fee of it; what is beyond came from the serving side's fund
            out = _least(e.rowServing, e.lf);
            toBond += e.rowServing - out;
        }
        if (s.standing != 0) seats[s.standing - 1].state = 5;
        _clear();
        s.terminal = s.noJudge ? 1 : 0;
        _credit(1, payingFund, back);
        _credit(0, servingFund, toBond);
        _credit(0, toServing, out);
        emit Closed(s.terminal, paid[0], paid[1], paid[2]);
        _push(payingFund);
        _push(servingFund);
        _push(toServing);
    }

    // ------------------------------------------------------------------ s9: money out

    function sweep(address who, bool foreign) external {
        require(s.phase != 0);
        _overdue();
        _standby();
        if (foreign) return;
        if (s.phase == 3) {
            _credit(1, payingFund, strays);
            strays = 0;
        }
        _push(who);
        if (payoutOf[who] != address(0)) _pushJudge(who);
    }

    function _pushJudge(address judge) internal returns (bool) {
        address to = payoutOf[judge];
        if (blocked[to]) return false;
        uint256 v = claimable[judge];
        claimable[judge] = 0;
        e.unpaid -= v;
        balance -= v;
        got[to] += v;
        if (v != 0) emit Swept(judge, token, v);
        return true;
    }

    function setPayout(address judge, address to) external {
        require(payoutOf[judge] == address(0) && to != address(0), "payout");
        payoutOf[judge] = to;
    }

    function withdraw(address judge, address to) external {
        if (payoutOf[judge] == address(0)) payoutOf[judge] = to;
        require(payoutOf[judge] != address(0) && (to == address(0) || to == payoutOf[judge]), "payout");
        if (claimable[judge] != 0) require(_pushJudge(judge), "refused");
    }

    // ------------------------------------------------------------------ s9: the two outcome views

    struct Outcome {
        bool answers;
        uint8 state;
        uint8 claimant;
        uint256 share;
        uint8 bearer; // the role that bears the fee
        uint256 fee;
    }

    function outcome(uint256 i, uint256 rung) external view returns (Outcome memory o) {
        Seat storage x = seats[i];
        if (x.claim == 0) return o;
        MiknahStore.Claim storage k = c[x.claim - 1];
        if (rung > k.rung || (x.state != 2 ? x.state > 1 : rung != k.ruledRung)) return o;
        o.claimant = claimantOf(x.claim - 1);
        o.bearer = types[k.ctype].ladder[rung].feeBearer == 0 ? o.claimant : 1 - o.claimant;
        (o.answers, o.state) = (true, 2);
        if (x.state == 2) (o.share, o.fee) = (k.executed, k.ruling);
        else (o.share, o.fee) = (_executes(x.claim - 1, _amount(k.ctype, rung)), feeOf(k.demand));
    }

    function advanceOf(uint256 i) external view returns (Outcome memory o) {
        uint8 k = _due(i);
        (o.answers, o.state) = (true, k == 0 ? seats[i].state : k == 4 ? 4 : 5);
        if (seats[i].claim != 0) o.claimant = claimantOf(seats[i].claim - 1);
        if (k == 2) {
            MiknahStore.Claim storage x = c[seats[i].claim - 1];
            o.share = _executes(seats[i].claim - 1, _amount(x.ctype, x.rung));
        }
    }
}
