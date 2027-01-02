// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

/// A plain token that remembers what passed from whom to whom, and that can refuse to pay an address.
contract A5Coin {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => mapping(address => uint256)) public moved;
    mapping(address => bool) public refused;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function refuse(address who, bool b) external {
        refused[who] = b;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        _move(msg.sender, to, v);
        return true;
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        require(allowance[from][msg.sender] >= v, "allowance");
        _move(from, to, v);
        return true;
    }

    function _move(address from, address to, uint256 v) internal {
        require(!refused[to], "refused");
        balanceOf[from] -= v;
        balanceOf[to] += v;
        moved[from][to] += v;
    }
}

/// What the token and the contract show after an act, taken from outside: what came in from each side's addresses, what
/// went out to them or is owed there, what stands to each judge or went to its payout, the balance, the seven parts.
struct A5Seen {
    uint256[2] in_;
    uint256[2] out;
    uint256[4] judge;
    uint256 balance;
    uint256 unpaid;
    uint256[8] parts; // deposit, reserve, bond, the two rows, locked, one-time sums, the standby fee held
    bool ended;
}

/// The totals of one contract, kept beside it from its papers (the terms, the links registered, the messages both sides
/// signed) and from what it says it did. The dues of a period are written down once, at its first second, from the links
/// registered until then; every later sum is measured by which periods, which claims and which one-time sums have been
/// collected already, whoever sent the act and whatever was signed when. Nothing here knows a state of the contract other
/// than by that count. The first total that does not hold is named in `why`.
contract A5Books {
    string public why;

    // the terms
    uint256 internal period;
    uint256 internal offset;
    uint256 internal premium;
    uint256[4] internal fee; // fixed, share, least, most
    bool internal adv;
    uint8 internal rowBy;
    bool internal carried;
    ClaimType[] internal types;
    address[4] internal judges;

    // the chain's head
    uint256 public base;
    uint256 public ownSum;
    uint256 internal notice;
    uint256[2] internal target; // deposit, bond
    uint256 internal lf;

    struct Own {
        uint256 amount;
        uint256 every;
        uint256 next; // the second its next unit falls due
    }

    Own[] internal own;

    // the link both sides signed, as the next `Registered` will find it
    struct Link {
        uint256 base;
        uint256 ownSum;
        uint256 deposit;
        uint256 reserve;
        uint256 bond;
        uint256 lf;
        uint256 notice;
        int256 once;
        uint256 at;
    }

    Link internal link;
    Own[] internal linkOwn;

    struct Once {
        uint256 amount;
        bool toServing;
    }

    Once[] internal once;

    // the term
    uint256 public t0;
    uint256[] public dues; // of every period begun
    mapping(uint256 => uint8) public shut; // 1 paid whole, 2 shut by a claim or by an empty deposit
    mapping(uint256 => bool) internal stoodFor; // its standby fee was taken
    bool internal back; // the prepaid period was given back
    bool internal lastSet;
    uint256 internal last;
    uint256 internal stop;
    bool internal noJudge;
    address public standing;
    address internal offered;

    // the standby fee held
    uint256 internal heldN;
    bool internal heldDue;
    address internal heldFor;

    struct C {
        uint8 t;
        uint8 rung;
        uint8 step;
        uint256 demand;
        uint256 lfRespondent;
        uint256 lfClaimant;
        uint256 agreed; // the sum both sides signed for the settlement now sent
    }

    C[] internal cs;

    // each part: what came into it over its life and what left it
    uint256[8] public into;
    uint256[8] public outof;

    // the money
    uint256[2] public brought;
    uint256[2] public got;
    mapping(address => uint256) public earned;
    uint256 public strays;
    uint256 internal given;

    // what the papers allow besides the dues: by the claims of each side and its one-time sums; the ruling fees each bore
    uint256[2] internal cap;
    uint256[2] internal bore;
    uint256[2] internal pulled; // by this act, from each side
    MiknahBench internal inst;

    // counts for the reader of a run
    string public sums; // the first of the five sums on the papers alone that did not hold
    uint256[12] internal n_; // claims ended by each of the six ends (1 to 6); settlements at a sum past the rung (0); periods
        // paid by hand and by credit (7, 8), out of the deposit (9); prepaid periods given back (10); one-time sums (11)
    uint256 public settledAsWritten; // what the last settlement would have moved with the sum signed for its only bound

    function _no(string memory what) internal {
        if (bytes(why).length == 0) why = what;
    }

    function fail(string calldata what) external {
        _no(what);
    }

    // ------------------------------------------------------------------ the terms

    struct Terms {
        uint256 period;
        uint256 offset;
        uint256 premium;
        uint256[4] fee;
        bool adv;
        uint8 rowBy;
        bool carried;
        uint256 fee_;
        uint256 notice;
        uint256 depositPeriods;
        int256 depositExtra;
        uint256 bond;
    }

    function begin(address inst_, Terms calldata t, ClaimType[] calldata ts, address[4] calldata js) external {
        inst = MiknahBench(inst_);
        (period, offset, premium, fee, adv, rowBy, carried) = (t.period, t.offset, t.premium, t.fee, t.adv, t.rowBy, t.carried);
        for (uint256 i = 0; i < ts.length; i++) types.push(ts[i]);
        judges = js;
        (base, notice) = (t.fee_, t.notice);
        uint256 dep = uint256(int256(t.depositPeriods * t.fee_) + t.depositExtra);
        target = [dep, t.bond];
        lf = feeOf(dep > t.bond ? dep : t.bond);
        (into[0], into[1], into[2], into[3], into[4]) = (dep, _share(t.depositPeriods * t.fee_, premium), t.bond, lf, lf);
        brought[1] = into[0] + into[1] + lf + (rowBy == 0 ? lf : 0);
        brought[0] = into[2] + (rowBy == 1 ? lf : 0);
    }

    function _share(uint256 x, uint256 bps) internal pure returns (uint256) {
        return x * bps / 10000;
    }

    function feeOf(uint256 x) public view returns (uint256 f) {
        f = fee[0] + _share(x, fee[1]);
        if (fee[2] != 0 && f < fee[2]) f = fee[2];
        if (fee[3] != 0 && f > fee[3]) f = fee[3];
    }

    function now_(uint256 i) public view returns (uint256) {
        return into[i] - outof[i];
    }

    // ------------------------------------------------------------------ the clock

    function _begins(uint256 n) internal view returns (uint256) {
        return t0 + n * period;
    }

    function _stopped() internal view returns (bool) {
        return lastSet && block.timestamp >= stop;
    }

    /// After the clock has moved, before any act: the periods begun since are written down at what the links registered
    /// until then make them, unit by unit; and a standby fee held falls due to whoever stands by now.
    function tick() public {
        if (t0 == 0) return;
        while (_begins(dues.length) <= block.timestamp) {
            uint256 end = _begins(dues.length + 1);
            uint256 d = base;
            for (uint256 i = 0; i < own.length; i++) {
                Own storage o = own[i];
                while (adv ? o.next < end : o.next <= end) {
                    d += o.amount;
                    o.next += o.every;
                }
            }
            dues.push(d);
        }
        _heldFallsDue();
    }

    function _heldFallsDue() internal {
        if (now_(7) == 0 || heldDue || (block.timestamp < _begins(heldN + 1) && !_stopped())) return;
        (heldDue, heldFor) = (true, standing);
    }

    /// The last period anything can be collected for now.
    function _through() internal view returns (uint256) {
        uint256 n = dues.length - 1;
        return lastSet && last < n ? last : n;
    }

    /// The dues of the periods nobody has collected and no claim has shut, through the term's last.
    function open() public view returns (uint256 sum) {
        for (uint256 n = 0; n < dues.length && n <= last; n++) if (shut[n] == 0) sum += dues[n];
    }

    // ------------------------------------------------------------------ what was signed

    function agreed(uint256 claim, uint256 v) external {
        if (claim < cs.length) cs[claim].agreed = v;
    }

    function stands(address judge) external {
        (standing, offered) = (judge, address(0));
    }

    function gift(uint256 v) external {
        strays += v;
        given += v;
    }

    /// After the end a sweep credits what lies beyond the parts to the paying side.
    function straysGone() external {
        got[1] += strays;
        strays = 0;
    }

    function signedLink(Amendment calldata a) external {
        delete link;
        delete linkOwn;
        int256 b = int256(base);
        link.ownSum = ownSum;
        for (uint256 i = 0; i < a.items.length; i++) {
            Item calldata it = a.items[i];
            if (it.form == 1) b += it.amount;
            if (it.form == 0) {
                link.once += it.amount;
                if (it.at > link.at) link.at = it.at;
            }
            if (it.form == 2) {
                uint256 x = uint256(it.amount) * period;
                link.ownSum += (x + it.period - 1) / it.period;
                linkOwn.push(Own(uint256(it.amount), it.period, 0));
            }
        }
        link.base = b < 0 ? 0 : uint256(b);
        uint256 part = a.depositPeriods * (link.base + link.ownSum);
        int256 dep = int256(part) + a.depositExtra;
        link.deposit = dep < 0 ? 0 : uint256(dep);
        (link.reserve, link.bond, link.notice) = (_share(part, premium), a.bond, a.notice);
        link.lf = feeOf(link.deposit > a.bond ? link.deposit : a.bond);
    }

    // ------------------------------------------------------------------ what the contract says it did

    function read(Vm.Log[] calldata logs, uint256 fromServing, uint256 fromPaying) external {
        pulled = [fromServing, fromPaying];
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter == address(inst)) _word(logs[i].topics[0], logs[i].topics, logs[i].data);
        }
    }

    function _word(bytes32 w, bytes32[] calldata t, bytes calldata d) internal {
        if (w == MiknahStore.PeriodPaid.selector) {
            (uint256 a, uint256 b, bool c) = abi.decode(d, (uint256, uint256, bool));
            _paid(uint256(t[1]), a, b, c);
        } else if (w == MiknahStore.OverduePaid.selector) {
            (uint64 a, uint256 b) = abi.decode(d, (uint64, uint256));
            _overdue(a, b);
        } else if (w == MiknahStore.StandbySettled.selector) {
            (uint256 a, bool b) = abi.decode(d, (uint256, bool));
            _standby(uint256(t[1]), a, b);
        } else if (w == MiknahStore.Registered.selector) {
            _linked();
        } else if (w == MiknahStore.OnceCredited.selector) {
            (uint256 a, bool b) = abi.decode(d, (uint256, bool));
            _onceTaken(uint256(t[1]), a, b);
        } else if (w == MiknahStore.ClaimFiled.selector) {
            (uint8 a, uint8 b, uint256 c) = abi.decode(d, (uint8, uint8, uint256));
            _filed(uint256(t[1]), a, b, c);
        } else if (w == MiknahStore.ClaimContested.selector || w == MiknahStore.ClaimFollowedUp.selector) {
            _locked(uint256(t[1]), abi.decode(d, (uint256)), w == MiknahStore.ClaimFollowedUp.selector);
        } else if (w == MiknahStore.ClaimEnded.selector) {
            (uint8 a, uint8 b, uint256 c) = abi.decode(d, (uint8, uint8, uint256));
            _ended(uint256(t[1]), a, b, c);
        } else {
            _termWord(w, t, d);
        }
    }

    function _termWord(bytes32 w, bytes32[] calldata t, bytes calldata d) internal {
        if (w == MiknahStore.Activated.selector) {
            t0 = block.timestamp;
            tick();
        } else if (w == MiknahStore.TermStopped.selector) {
            if (_stopped()) _no("the term stopped twice");
            (lastSet, last, stop) = (true, (block.timestamp - t0) / period, block.timestamp);
            _heldFallsDue();
        } else if (w == MiknahStore.Noticed.selector) {
            if (lastSet) _no("a notice after the term's last period was fixed");
            (lastSet, last) = (true, (block.timestamp - t0) / period + notice);
            stop = _begins(last + 1);
        } else if (w == MiknahStore.JudgeLeft.selector) {
            (standing, offered) = (address(0), address(0));
        } else if (w == MiknahStore.NoJudge.selector) {
            noJudge = true;
        } else if (w == IGaleedVenue.Seated.selector) {
            address j = address(uint160(uint256(t[1])));
            if (standing != address(0)) return; // a claim's seat
            if (carried) standing = j;
            else offered = j;
        } else if (w == MiknahStore.Closed.selector) {
            _closed(abi.decode(d[:32], (uint8)));
        }
    }

    // ------------------------------------------------------------------ the dues

    /// One period's dues, by the paying side's own hand or out of tokens sent before.
    function _paid(uint256 n, uint256 d, uint256 s, bool byCredit) internal {
        if (n >= dues.length || (lastSet && n > last)) return _no("a period outside the term was paid");
        if (shut[n] != 0) _no("a period's dues collected twice");
        if (d > dues[n]) _no("a period's dues are more than the links make them");
        shut[n] = 1;
        got[0] += d;
        n_[byCredit ? 8 : 7]++;
        if (byCredit) strays -= d + s;
        else brought[1] += d + s;
        if (standing != address(0) && s < _share(dues[n], premium)) _no("a judge's standby fee kept from it");
        if (s == 0) return;
        _stoodFor(n);
        if (s > _share(dues[n], premium)) _no("a standby fee above the quote's");
        if (standing == address(0)) return _no("a standby fee with nobody standing by");
        if (block.timestamp >= _begins(n + 1) || _stopped()) {
            earned[standing] += s;
        } else {
            if (now_(7) != 0) _no("two standby fees held at once");
            into[7] += s;
            (heldN, heldDue) = (n, false);
        }
    }

    function _stoodFor(uint256 n) internal {
        if (stoodFor[n]) _no("a period's standby fee taken twice");
        stoodFor[n] = true;
    }

    /// Out of the deposit, on a contract with no judge: every period whose due second has passed, as far as it reaches.
    function _overdue(uint256 through, uint256 v) internal {
        if (!noJudge || through > _through()) _no("the deposit paid what had not fallen due");
        if (_begins(adv ? through : through + 1) + offset >= block.timestamp) _no("the deposit paid what had not fallen due");
        uint256 sum;
        for (uint256 n = 0; n <= through && n < dues.length; n++) if (shut[n] == 0) sum += dues[n];
        if (v > sum) _no("a period's dues collected twice");
        for (uint256 n = 0; n <= through; n++) if (shut[n] == 0) shut[n] = v == sum ? 1 : 2;
        outof[0] += v;
        got[0] += v;
        n_[9]++;
    }

    function _standby(uint256 n, uint256 v, bool toJudge) internal {
        if (v != now_(7) || n != heldN) _no("a standby fee settled that was not held");
        if (!heldDue) _no("a standby fee settled before its period ran out");
        if (toJudge != (heldFor != address(0))) _no(toJudge ? "a standby fee to nobody" : "a judge's standby fee taken back");
        outof[7] += v;
        if (toJudge) earned[heldFor] += v;
        else got[1] += v;
    }

    // ------------------------------------------------------------------ the links

    function _restate(uint256 i, uint256 v) internal returns (int256 more) {
        more = int256(v) - int256(now_(i));
        if (more > 0) into[i] += uint256(more);
        else outof[i] += uint256(-more);
    }

    function _net(uint8 side, int256 v) internal {
        if (v > 0) brought[side] += uint256(v);
        else got[side] += uint256(-v);
    }

    function _linked() internal {
        if (_stopped()) _no("a link after the term stopped");
        int256 p = _restate(0, link.deposit) + _restate(1, link.reserve) + _restate(3, link.lf);
        int256 s = _restate(2, link.bond);
        if (rowBy == 0) p += _restate(4, link.lf);
        else s += _restate(4, link.lf);
        int256 o = link.once;
        _net(1, p + (o > 0 ? o : int256(0)));
        _net(0, s - (o < 0 ? o : int256(0)));
        if (o != 0) _onceIn(uint256(o > 0 ? o : -o), o > 0);
        (base, ownSum, notice, lf) = (link.base, link.ownSum, link.notice, link.lf);
        target = [link.deposit, link.bond];
        uint256 from = _begins((block.timestamp - t0) / period + 1);
        for (uint256 i = 0; i < linkOwn.length; i++) {
            own.push(Own(linkOwn[i].amount, linkOwn[i].every, adv ? from : from + linkOwn[i].every));
        }
    }

    function _onceIn(uint256 v, bool toServing) internal {
        cap[toServing ? 0 : 1] += v;
        if (link.at <= block.timestamp) {
            got[toServing ? 0 : 1] += v;
        } else {
            into[6] += v;
            once.push(Once(v, toServing));
        }
    }

    function _onceTaken(uint256 i, uint256 v, bool toServing) internal {
        if (once[i].amount != v || once[i].toServing != toServing) _no("a one-time sum credited twice, or to the other side");
        once[i].amount = 0;
        n_[11]++;
        outof[6] += v;
        got[toServing ? 0 : 1] += v;
    }

    // ------------------------------------------------------------------ the claims

    /// What a rung carries that no act collects before: the notice, the periods, the escrow's share, the fixed sum.
    function _apart(uint8 t, uint256 r) internal view returns (uint256 v) {
        Rung storage g = types[t].ladder[r];
        uint256 counted = base + ownSum;
        v = _share(notice * counted, g.noticeBps) + g.periods * counted + g.fixed_;
        v += _share(target[types[t].claimant], g.escrowBps);
    }

    /// The prepaid period's dues, where it was paid whole ahead, the term stopped inside it, and they were not given back.
    function _ahead() internal view returns (uint256) {
        return adv && !back && shut[last] == 1 && stop < _begins(last + 1) ? dues[last] : 0;
    }

    function _filed(uint256 i, uint8 t, uint8 r, uint256 demand) internal {
        if (i != cs.length) _no("a claim's number");
        Rung storage g = types[t].ladder[r];
        if (demand != _apart(t, r) + _share(open(), g.unpaidBps) + _share(_ahead(), g.prepaidBps)) _no("a demand other than the rung filed");
        C storage c = cs.push();
        (c.t, c.rung, c.step, c.demand) = (t, r, 1, demand);
        // the most any rung a judge could rule carries apart from the dues
        uint256 most;
        for (uint256 j = 0; j <= r; j++) if (_apart(t, j) > most) most = _apart(t, j);
        cap[types[t].claimant] += most;
    }

    function _locked(uint256 i, uint256 f, bool byClaimant) internal {
        C storage c = cs[i];
        uint8 side = byClaimant ? types[c.t].claimant : 1 - types[c.t].claimant;
        uint256 row = side == 0 ? 4 : 3;
        if (f != feeOf(c.demand)) _no("a claim's fee");
        uint256 has = now_(row);
        if (has < f) {
            brought[side] += f - has;
            into[row] += f - has;
        }
        outof[row] += f;
        into[5] += f;
        if (byClaimant) (c.lfClaimant, c.step) = (f, 3);
        else (c.lfRespondent, c.step) = (f, 2);
    }

    /// A claim's end, whichever of the six: it moved no more than the rung taken comes to on what is still open, and
    /// nothing any act had collected before.
    function _ended(uint256 i, uint8 outcome, uint8 r, uint256 v) internal {
        C storage c = cs[i];
        if (c.step == 4) _no("a claim ended twice");
        uint8 side = types[c.t].claimant;
        uint256 moved = outcome == 1 ? pulled[1 - side] : v;
        if (outcome == 4) _settlement(c, v);
        _bounded(c, outcome, r, moved);
        if (outcome == 1) brought[1 - side] += moved;
        outof[side == 0 ? 0 : 2] += v;
        got[side] += moved;
        _writtenOff(i, r, moved);
        _unlocked(c, outcome, r);
        c.step = 4;
    }

    function _settlement(C storage c, uint256 v) internal {
        if (v > c.agreed) _no("a settlement above the sum both sides signed");
        Rung storage g = types[c.t].ladder[c.rung];
        uint256 has = now_(types[c.t].claimant == 0 ? 0 : 2);
        uint256 worth = _apart(c.t, c.rung) + _share(open(), g.unpaidBps) + _share(_ahead(), g.prepaidBps);
        if (c.agreed > worth) n_[0]++;
        settledAsWritten = c.agreed < has ? c.agreed : has;
        if (worth > has) worth = has;
        if (v < worth && v < c.agreed) _no("a settlement below the sum signed, the rung and what is there");
        c.agreed = 0;
    }

    function _bounded(C storage c, uint8 outcome, uint8 r, uint256 moved) internal {
        Rung storage g = types[c.t].ladder[r];
        uint256 v = _apart(c.t, r);
        n_[outcome]++;
        if (types[c.t].claimant == 1 && moved > v) n_[10]++;
        if (moved > c.demand) _no("a claim moved more than its demand");
        if (types[c.t].claimant == 0 && moved > v + open()) return _no("a period's dues collected twice");
        if (types[c.t].claimant == 1 && moved > v + _ahead()) return _no("the prepaid period given back twice, or never paid");
        if (moved > v + _share(open(), g.unpaidBps) + _share(_ahead(), g.prepaidBps)) _no("a claim moved more than the rung taken");
    }

    /// The periods this end shuts, each once and with its standby fee once; the prepaid period, given back once.
    function _writtenOff(uint256 i, uint8 r, uint256 moved) internal {
        C storage c = cs[i];
        (Rung storage f, Rung storage x) = (types[c.t].ladder[c.rung], types[c.t].ladder[r]);
        uint256 sum = open();
        uint256 over = inst.claimOf(uint64(i)).standby;
        // the judge standing by has the fee over every period this end writes off, as far as the reserve reaches
        uint256 fee_ = standing != address(0) && f.unpaidBps != 0 ? _share(sum, premium) : 0;
        if (over < fee_ && over < now_(1)) _no("a judge's standby fee kept from it");
        if (over != 0) {
            if (over > fee_) _no("a standby fee over what a claim did not write off");
            outof[1] += over;
            if (standing == address(0)) _no("a standby fee with nobody standing by");
            earned[standing] += over;
        }
        if (f.unpaidBps != 0 || x.unpaidBps != 0) {
            bool whole = x.unpaidBps == 10000 && moved != 0 && moved >= sum;
            for (uint256 n = 0; n <= last; n++) {
                if (shut[n] != 0) continue;
                shut[n] = whole ? 1 : 2;
                if (over != 0) _stoodFor(n);
            }
        }
        if (f.prepaidBps != 0 || x.prepaidBps != 0) back = true;
    }

    function _unlocked(C storage c, uint8 outcome, uint8 r) internal {
        uint8 side = types[c.t].claimant;
        if (outcome == 3) {
            bool byClaimant = types[c.t].ladder[r].feeBearer == 0;
            uint256 f = byClaimant ? c.lfClaimant : c.lfRespondent;
            if (byClaimant) c.lfClaimant = 0;
            else c.lfRespondent = 0;
            outof[5] += f;
            if (standing == address(0)) _no("a ruling by nobody");
            earned[standing] += f;
            bore[byClaimant ? side : 1 - side] += f;
        }
        outof[5] += c.lfClaimant + c.lfRespondent;
        into[side == 0 ? 4 : 3] += c.lfClaimant;
        into[side == 0 ? 3 : 4] += c.lfRespondent;
        (c.lfClaimant, c.lfRespondent) = (0, 0);
    }

    // ------------------------------------------------------------------ the end

    function _closed(uint8 terminal) internal {
        if (t0 == 0) return _void(terminal);
        if (terminal != (noJudge ? 1 : 0)) _no("the terminal");
        if (heldDue && now_(7) != 0) _no("a judge's standby fee taken back");
        if (now_(5) != 0) _no("a fee still locked at the end");
        got[1] += now_(0) + now_(1) + now_(3) + now_(7);
        got[0] += now_(2) + now_(4);
        for (uint256 i = 0; i < 8; i++) if (i < 5 || i == 7) outof[i] = into[i];
    }

    /// It never began: everything back to where it came from.
    function _void(uint8 terminal) internal {
        if (terminal != 2) _no("the terminal");
        got[1] += now_(0) + now_(1) + now_(3) + (rowBy == 0 ? now_(4) : 0);
        got[0] += now_(2) + (rowBy == 1 ? now_(4) : 0);
        for (uint256 i = 0; i < 5; i++) outof[i] = into[i];
    }

    // ------------------------------------------------------------------ the totals

    /// The totals against what the token and the contract show.
    function check(A5Seen calldata s) external {
        // every part: what came in is what went out and what is there
        for (uint256 i = 0; i < 8; i++) if (into[i] != outof[i] + s.parts[i]) _no(_partName(i));
        for (uint256 k = 0; k < 2; k++) {
            if (s.in_[k] != brought[k]) _no("a side brought in other than its papers call for");
            if (s.out[k] != got[k]) _no("a side received other than the acts come to");
        }
        for (uint256 j = 0; j < 4; j++) if (s.judge[j] != earned[judges[j]]) _no("a judge has other than it earned");
        uint256 all = s.unpaid + strays;
        for (uint256 i = 0; i < 8; i++) all += s.parts[i];
        if (s.balance != all) _no("the balance is not the parts and what was sent past them");
        if (t0 != 0) _papers(s);
    }

    function _sum(bool holds, string memory what) internal {
        if (holds) return;
        if (bytes(sums).length == 0) sums = what;
        _no(what);
    }

    function _partName(uint256 i) internal pure returns (string memory) {
        string[8] memory n = ["deposit", "reserve", "bond", "the paying side's row", "the serving side's row", "fees locked", "one-time sums", "standby fee held"];
        return string.concat(n[i], ": what came in is not what went out and what is there");
    }

    /// The five sums that hold whatever the contract says it did: what each side has gained from the other and lost to
    /// it, and what the judges have, against the term's dues counted once, the claims filed, the one-time sums, the fees.
    function _papers(A5Seen calldata s) internal {
        uint256 d;
        uint256 stood;
        for (uint256 n = 0; n <= _through(); n++) (d, stood) = (d + dues[n], stood + _share(dues[n], premium) + 1);
        uint256 kept = s.ended && rowBy == 0 ? lf : 0;
        uint256 ahead = back && dues.length > last ? dues[last] : 0;
        (uint256 a, uint256 b) = _lockedBy();
        uint256 mine = s.out[0] + s.parts[2] + (rowBy == 1 ? s.parts[4] + a : 0);
        // the serving side's row where the other funded it: what stands there may come to the serving side at the end
        uint256 may = rowBy == 0 ? s.parts[4] + a : 0;
        uint256 theirs = s.out[1] + s.parts[0] + s.parts[1] + s.parts[3] + s.parts[7] + b;
        // of the serving side's row it funded, one fee is its money; what the serving side added is not
        theirs += may < lf ? may : lf;
        _sum(mine <= s.in_[0] + d + cap[0] + kept, "the serving side has more than the papers allow");
        _sum(theirs <= s.in_[1] + cap[1] + ahead + given, "the paying side has more than the papers allow");
        _sum(s.in_[1] <= theirs + d + stood + cap[0] + kept + bore[0] + bore[1], "the paying side lost more than it signed for");
        _sum(s.in_[0] <= mine + may + cap[1] + ahead + bore[0], "the serving side lost more than it signed for");
        _sum(s.judge[0] + s.judge[1] + s.judge[2] + s.judge[3] <= stood + bore[0] + bore[1], "the judges have more than the quote allows");
    }

    function _lockedBy() internal view returns (uint256 serving, uint256 paying) {
        for (uint256 i = 0; i < cs.length; i++) {
            bool s = types[cs[i].t].claimant == 0;
            serving += s ? cs[i].lfClaimant : cs[i].lfRespondent;
            paying += s ? cs[i].lfRespondent : cs[i].lfClaimant;
        }
    }

    function counts() external view returns (uint256[12] memory) {
        return n_;
    }
}
