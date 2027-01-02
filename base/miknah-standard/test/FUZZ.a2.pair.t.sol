// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A plain token that keeps what left each address, in all and by receiver.
contract A2LedgerToken {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => uint256) public out;
    mapping(address => mapping(address => uint256)) public moved;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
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
        allowance[from][msg.sender] -= v;
        _move(from, to, v);
        return true;
    }

    function _move(address from, address to, uint256 v) internal {
        balanceOf[from] -= v;
        balanceOf[to] += v;
        out[from] += v;
        moved[from][to] += v;
    }
}

/// Up to three contracts alive at once under one logic, on one token, between four parties who meet on either side of
/// one another's contracts, share funds between contracts and hand their keys on: whatever the order of the acts, a
/// contract is paid from the fund its own terms record for the side that acts, or from that side's key in office where
/// the terms write the key itself; the sum is to the unit what standard s2 says the act pulls, computed here from the
/// terms, the quote and the amendments; every `Pulled` of the logic says just that; and what has left an address in
/// all is the sum of the acts its side took. Every act the model says is open lands.
contract FuzzA2Pair is MiknahBase {
    uint256 internal constant N = 3;

    struct C {
        Miknah m;
        bytes32 id;
        uint8 sp; // the parties, by number
        uint8 pp;
        address sKey; // the keys and funds the terms record
        address pKey;
        address sf;
        address pf;
        Q q;
        uint32 period;
        uint8 rowBy;
        // the head
        uint256 fee;
        uint256 deposit;
        uint256 reserve;
        uint256 lf;
        uint256 bond;
        uint32 notice;
        bytes32 head;
        uint32 seq;
        uint64 t0;
    }

    A2LedgerToken internal t;
    C[N] internal cs;
    uint256 internal live; // contracts opened
    uint256[4] internal pk; // the four parties' keys in office
    address[4] internal root; // and the first key of each record
    uint256 internal moves;
    uint64[][N] internal stepFrom;
    uint256[][N] internal stepDues;
    address[] internal purses; // every address any side's money has ever stood at
    mapping(address => uint256) internal want; // what each purse's sides' acts came to
    uint256 internal pulls;
    uint256 internal pullsAfterMove; // of them, drawn on a key that took the record up after the opening
    mapping(bytes32 => uint256) internal hit;
    string[] internal hitNames;
    bytes32 internal lastOffer; // the offer the contract opened last was opened under

    address internal constant OUTSIDER = address(0x3000000000000000000000000000000000000009);
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");

    function setUp() public {
        setUpBase();
        t = new A2LedgerToken();
        pk = [SERVING_PK, PAYING_PK, uint256(0x51), uint256(0x52)];
        for (uint256 i = 0; i < 4; i++) {
            root[i] = vm.addr(pk[i]);
            _purse(root[i]);
            address place = _place(i);
            _purse(place);
            vm.prank(place);
            logic.acceptFunding(root[i]);
        }
    }

    function _r(uint256 s, uint256 i) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(s, i)));
    }

    function _in(uint256 x, uint256 lo, uint256 hi) internal pure returns (uint256) {
        return lo + x % (hi - lo + 1);
    }

    function _note(string memory name) internal {
        bytes32 h = keccak256(bytes(name));
        if (hit[h] == 0) hitNames.push(name);
        hit[h]++;
    }

    function _floor(uint256 x, uint256 bps) internal pure returns (uint256) {
        return x * bps / 10000;
    }

    // ------------------------------------------------------------------ the parties

    function _place(uint256 i) internal pure returns (address) {
        return address(uint160(0x5F00 + i));
    }

    function _purse(address a) internal {
        t.mint(a, 1e30);
        vm.prank(a);
        t.approve(address(logic), type(uint256).max);
        purses.push(a);
    }

    function _cur(uint256 party) internal view returns (address) {
        return vm.addr(pk[party]);
    }

    /// A party hands its key on: from here on it acts, and what the terms write as its own key is drawn on, there.
    function _move(uint256 party) internal {
        address from = _cur(party);
        uint256 next = uint256(keccak256(abi.encode("next key", party, ++moves)));
        address to = vm.addr(next);
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        pk[party] = next;
        assertEq(sbook.current(root[party]), to);
        _purse(to);
        _note("a key handed on");
    }

    function _sNow(uint256 i) internal view returns (address) {
        return cs[i].sf == cs[i].sKey ? _cur(cs[i].sp) : cs[i].sf;
    }

    function _pNow(uint256 i) internal view returns (address) {
        return cs[i].pf == cs[i].pKey ? _cur(cs[i].pp) : cs[i].pf;
    }

    // ------------------------------------------------------------------ opening

    function _openOne(uint256 s) internal {
        uint256 i = live;
        C storage c = cs[i];
        c.sp = uint8(_r(s, 30) % 4);
        c.pp = uint8((c.sp + 1 + _r(s, 31) % 3) % 4);
        // the terms record the key in office, or the record's first key, whose holder then consents on the registry
        c.sKey = _r(s, 32) % 2 == 0 ? _cur(c.sp) : root[c.sp];
        c.pKey = _r(s, 33) % 2 == 0 ? _cur(c.pp) : root[c.pp];
        c.sf = _r(s, 0) % 2 == 0 ? c.sKey : _place(c.sp);
        c.pf = _r(s, 1) % 2 == 0 ? c.pKey : _place(c.pp);
        vm.prank(_place(c.sp));
        logic.acceptFunding(c.sKey);
        vm.prank(_place(c.pp));
        logic.acceptFunding(c.pKey);
        uint256[] memory b = _before();
        this.initExt(s);
        live++;
        c.t0 = uint64(vm.getBlockTimestamp());
        _took(i, b, c.bond + (c.rowBy == 1 ? c.lf : 0), c.deposit + c.reserve + (c.rowBy == 0 ? 2 : 1) * c.lf);
        assertTrue(logic.taken(lastOffer));
        assertTrue(logic.opened(address(c.m)));
        assertEq(MiknahBench(address(c.m)).status().phase, 2, "live at once");
        _note("open");
    }

    /// The opening itself, behind an external call of this contract's own (see `actExt`): the terms, the proxy, both
    /// consents and the `init`, whose arguments are the largest this contract encodes. The offer it opens under is
    /// left in `lastOffer`.
    function initExt(uint256 s) external {
        uint256 i = live;
        C storage c = cs[i];
        (ContractTerms memory ct, bytes memory quote) = _terms(c, i, s);
        (bytes32 id, bytes32 oh) = contractIdOf(ct);
        c.id = id;
        c.m = deployProxy(ct);
        lastOffer = oh;
        bytes memory ss = _consentTo(c.sKey, c.sp, verifier.digest(address(logic), oh));
        bytes memory ps = _consentTo(c.pKey, c.pp, verifier.digest(address(c.m), id));
        assertFalse(logic.opened(address(c.m)));
        vm.prank(OUTSIDER);
        c.m.init(ct, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// A signature by the recorded key while it is in office, else a record by the key in office.
    function _consentTo(address key, uint256 party, bytes32 d) internal returns (bytes memory sig) {
        if (key == _cur(party)) return sign(pk[party], d);
        vm.prank(_cur(party));
        logic.consent(key, d);
    }

    function _terms(C storage c, uint256 i, uint256 s) internal returns (ContractTerms memory ct, bytes memory quote) {
        Q memory q;
        q.token = address(t);
        q.premiumBps = uint16(_r(s, 2) % 3 == 0 ? 0 : _in(_r(s, 3), 1, 2000));
        q.feeBps = uint16(_in(_r(s, 4), 0, 3000));
        q.feeFixed = _r(s, 5) % 2 == 0 ? 0 : _in(_r(s, 6), 1, 5 ether);
        q.feeMin = _r(s, 7) % 2 == 0 ? 0 : _in(_r(s, 8), 1, 10 ether);
        q.feeMax = _r(s, 9) % 2 == 0 ? 0 : _in(_r(s, 10), 1, 100 ether);
        (q.rulingWindow, q.offerWindow, q.autoAccept) = (14 days, 3 days, true);
        quote = encodeQuote(q);
        ct = namedTerms(JUDGE_A, quote);
        ct.offer.token = address(t);
        (ct.offer.servingKey, ct.offer.servingFund, ct.payingKey, ct.payingFund) = (c.sKey, c.sf, c.pKey, c.pf);
        ct.offer.servingPayout = address(uint160(0x5E11E700 + i));
        ct.offer.fee = _in(_r(s, 11), 1, 300 ether);
        ct.offer.period = uint32(_in(_r(s, 12), 1 days, 40 days));
        ct.offer.inAdvance = _r(s, 13) % 2 == 0;
        ct.offer.depositPeriods = uint32(_r(s, 14) % 5);
        uint256 part = ct.offer.depositPeriods * ct.offer.fee;
        ct.offer.depositExtra = part == 0
            ? int256(ct.offer.fee + _r(s, 15) % 10 ether)
            : (_r(s, 15) % 3 == 0 ? -int256(_r(s, 16) % (part - ct.offer.fee + 1)) : int256(_r(s, 16) % 10 ether));
        ct.offer.bond = _in(_r(s, 17), 1, 200 ether);
        ct.offer.notice = uint32(_in(_r(s, 18), 1, 3));
        ct.offer.servingRowBy = uint8(_r(s, 19) % 2);
        c.q = q;
        (c.period, c.rowBy, c.fee, c.bond, c.notice, c.head, c.seq) =
            (ct.offer.period, ct.offer.servingRowBy, ct.offer.fee, ct.offer.bond, ct.offer.notice, ct.offer.termsHash, 0);
        c.deposit = uint256(int256(part) + ct.offer.depositExtra);
        c.reserve = _floor(part, q.premiumBps);
        c.lf = lfOf(q, c.deposit > c.bond ? c.deposit : c.bond);
        stepFrom[i].push(0);
        stepDues[i].push(c.fee);
    }

    // ------------------------------------------------------------------ the ledger of flows

    /// What each contract has had from each purse, purse by purse; and the logs of the act that follows, from here.
    function _before() internal returns (uint256[] memory b) {
        b = new uint256[](purses.length * N);
        for (uint256 k = 0; k < purses.length; k++) {
            for (uint256 i = 0; i < N; i++) if (address(cs[i].m) != address(0)) b[k * N + i] = t.moved(purses[k], address(cs[i].m));
        }
        vm.recordLogs();
    }

    /// Since `b`, contract `i` has had `s` from its serving side's fund and `p` from its paying side's, and nothing
    /// from any other purse; no other contract has had anything; the logic said so, sum by sum.
    function _took(uint256 i, uint256[] memory b, uint256 s, uint256 p) internal {
        (address sNow, address pNow) = (_sNow(i), _pNow(i));
        for (uint256 k = 0; k < purses.length; k++) {
            address a = purses[k];
            for (uint256 j = 0; j < N; j++) {
                if (address(cs[j].m) == address(0)) continue;
                uint256 due = j != i ? 0 : (a == sNow ? s : 0) + (a == pNow ? p : 0);
                assertEq(t.moved(a, address(cs[j].m)) - b[k * N + j], due, "a purse paid another sum than its side's act comes to");
            }
        }
        want[sNow] += s;
        want[pNow] += p;
        this.saidExt(i, sNow, s, pNow, p);
        if (s != 0 || p != 0) pulls++;
        if ((s != 0 && sNow == _cur(cs[i].sp) && sNow != cs[i].sKey) || (p != 0 && pNow == _cur(cs[i].pp) && pNow != cs[i].pKey)) pullsAfterMove++;
        for (uint256 k = 0; k < purses.length; k++) assertEq(t.out(purses[k]), want[purses[k]], "a purse's outflow is the sum of its sides' acts");
        assertEq(t.balanceOf(address(logic)), 0, "the logic holds nothing");
    }

    /// The `Pulled` events since `_before`: the paying side's sum and then the serving side's, each where there is one,
    /// and no other.
    function saidExt(uint256 i, address sNow, uint256 s, address pNow, uint256 p) external {
        _said(i, sNow, s, pNow, p);
    }

    function _said(uint256 i, address sNow, uint256 s, address pNow, uint256 p) internal {
        Vm.Log[] memory logs = vm.getRecordedLogs();
        uint256 n;
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].topics[0] != PULLED) continue;
            bool first = n++ == 0 && p != 0;
            assertEq(logs[k].emitter, address(logic), "the logic's word");
            assertEq(address(uint160(uint256(logs[k].topics[1]))), first ? cs[i].pKey : cs[i].sKey, "the side's recorded key");
            assertEq(address(uint160(uint256(logs[k].topics[2]))), first ? pNow : sNow, "the side's fund");
            (address token, address inst, uint256 v) = abi.decode(logs[k].data, (address, address, uint256));
            assertEq(token, address(t), "the contract's token");
            assertEq(inst, address(cs[i].m), "the contract that acts");
            assertEq(v, first ? p : s, "the act's sum");
        }
        assertEq(n, (s != 0 ? 1 : 0) + (p != 0 ? 1 : 0), "one word for each sum");
    }

    /// One contract's state in a word: its status, its escrow, what it paid out and what it holds. The views' raw
    /// answers are hashed as they come back: decoding the two structs and encoding them again puts a test contract of
    /// this size at the compiler's stack limit, on one side of it or the other by the set of sources compiled along.
    function _digest(uint256 i) internal view returns (bytes32) {
        address a = address(cs[i].m);
        if (a == address(0)) return 0;
        return keccak256(
            abi.encode(
                _answer(a, abi.encodeCall(MiknahBench.status, ())),
                _answer(a, abi.encodeCall(MiknahBench.escrow, ())),
                _answer(a, abi.encodeCall(MiknahBench.paidOut, ())),
                t.balanceOf(a)
            )
        );
    }

    /// How many one-time sums the contract holds: the length of the third array `items()` answers, read from the
    /// raw answer (decoding the three arrays of structs for one length is what put this contract past the compiler's
    /// stack limit under some sets of sources).
    function _onceCount(address a) internal view returns (uint256 n) {
        (bool ok, bytes memory ret) = a.staticcall(abi.encodeCall(MiknahBench.items, ()));
        require(ok && ret.length >= 0x80, "items");
        assembly ("memory-safe") {
            n := mload(add(add(ret, 0x20), mload(add(ret, 0x60))))
        }
    }

    function _answer(address a, bytes memory view_) internal view returns (bytes32) {
        (bool ok, bytes memory ret) = a.staticcall(view_);
        require(ok, "a view of the contract failed");
        return keccak256(ret);
    }

    // ------------------------------------------------------------------ the model's figures

    function _base(uint256 i, uint256 n) internal view returns (uint256 d) {
        uint64[] storage from = stepFrom[i];
        uint256[] storage dues = stepDues[i];
        uint256 len = from.length;
        for (uint256 k = 0; k < len; k++) {
            if (from[k] <= n) d = dues[k];
        }
    }

    function _unpaid(uint256 i, uint256 settled, uint256 last) internal view returns (uint256 sum) {
        for (uint256 n = settled; n <= last; n++) sum += this.baseExt(i, n);
    }

    function _stands(uint256 i, MiknahStore.Status memory s) internal view returns (bool) {
        return s.standing != 0 && cs[i].m.seatOf(cs[i].id, s.standing - 1).accepted != 0;
    }

    function _consentBoth(C storage c, bytes32 h) internal {
        bytes32 d = verifier.digest(address(c.m), h);
        vm.prank(_cur(c.sp));
        logic.consent(c.sKey, d);
        vm.prank(_cur(c.pp));
        logic.consent(c.pKey, d);
    }

    // ------------------------------------------------------------------ the acts

    function _act(uint256 i, uint256 r) internal {
        C storage c = cs[i];
        // what a call from the parties' side does first (overdue dues, a held standby fee) is done here, so that the
        // model reads the state the act finds; it pulls nothing
        uint256[] memory b = _before();
        c.m.sweep(OUTSIDER, address(t));
        _took(i, b, 0, 0);
        MiknahStore.Status memory s = _status(i);
        bool stopped = s.lastSet && vm.getBlockTimestamp() >= s.tStop;
        uint256 k = r % 100;
        r >>= 8;
        if (k < 26) return this.payExt(i, r);
        if (k < 38) return this.registerExt(i, stopped, r);
        if (k < 48) return this.fileExt(i, stopped, r);
        if (k < 74) return this.claimExt(i, k, r);
        if (k < 78) return this.trespassExt(i, r);
        b = _before();
        bool ok;
        string memory name;
        if (k < 81) {
            name = "terminate";
            vm.prank(_cur(r % 2 == 0 ? c.sp : c.pp));
            (ok,) = address(c.m).call(abi.encodeCall(MiknahTerm.terminate, (uint8(r % 2), "")));
        } else if (k < 84) {
            name = "release";
            bool both = r % 8 == 0;
            if (both) _consentBoth(c, keccak256(abi.encode(keccak256("Release()"))));
            vm.prank(both ? _cur(c.pp) : OUTSIDER);
            (ok,) = address(c.m).call(abi.encodeCall(MiknahTerm.release, ("", "")));
        } else if (k < 92) {
            name = "rule";
            bytes32 h = sha256(ENTRY);
            for (uint64 q = 0; q < s.seats && !ok; q++) {
                vm.prank(JUDGE_A, JUDGE_A);
                (ok,) = address(c.m).call(abi.encodeCall(Miknah.rule, (c.id, q, h, uint64(r % 3), ENTRY, "")));
            }
        } else if (k < 93) {
            name = "resign";
            bytes32 h = sha256(RESIGNATION);
            vm.prank(JUDGE_A, JUDGE_A);
            (ok,) = address(c.m).call(abi.encodeCall(Miknah.resign, (c.id, uint64(0), h, RESIGNATION)));
        } else if (k < 96) {
            name = "advance";
            for (uint64 q = 0; q < s.seats; q++) c.m.advance(c.id, q);
            ok = true;
        } else {
            name = "claimOnce";
            uint256 held = _onceCount(address(c.m));
            for (uint256 q = 0; q < held; q++) {
                (bool o1,) = address(c.m).call(abi.encodeCall(MiknahTerm.claimOnce, (q)));
                if (o1) ok = true;
            }
        }
        if (ok) _note(name);
        _took(i, b, 0, 0); // none of these brings money in
    }

    /// What paying the first unsettled period comes to: the period, its dues, the standby fee on them, and whether
    /// the period is payable now. Read behind an external call, which keeps these figures' working out of the
    /// payment's own stack.
    function payFigures(uint256 i) external view returns (uint256 n, uint256 d, uint256 standby, bool open_) {
        C storage c = cs[i];
        MiknahStore.Status memory s = _status(i);
        n = s.settled;
        d = this.baseExt(i, n);
        standby = this.standsExt(i) ? _floor(d, c.q.premiumBps) : 0;
        open_ = s.phase == 2 && vm.getBlockTimestamp() >= uint256(c.t0) + n * c.period && !(s.lastSet && n > s.lastPeriod);
    }

    function baseExt(uint256 i, uint256 n) external view returns (uint256) {
        return _base(i, n);
    }

    function standsExt(uint256 i) external view returns (bool) {
        return _stands(i, _status(i));
    }

    function _pay(uint256 i, uint256 r) internal {
        C storage c = cs[i];
        (uint256 n, uint256 d, uint256 standby, bool open_) = this.payFigures(i);
        if (r % 9 == 0) {
            // out of tokens sent ahead: nothing is pulled
            t.mint(address(c.m), d + standby);
            uint256[] memory b0 = _before();
            (bool ok2,) = address(c.m).call(abi.encodeCall(MiknahTerm.credit, (uint64(n))));
            assertEq(ok2, open_, "credit lands where the period is open");
            if (ok2) _note("credit");
            _took(i, b0, 0, 0);
            return;
        }
        uint256[] memory b = _before();
        if (_cur(c.pp) != c.pKey) {
            // the key that handed the record on pays nothing any more
            vm.prank(c.pKey);
            (bool old,) = address(c.m).call(abi.encodeCall(MiknahTerm.pay, (uint64(n))));
            assertFalse(old, "a key out of office paid");
        }
        vm.prank(_cur(c.pp));
        (bool ok,) = address(c.m).call(abi.encodeCall(MiknahTerm.pay, (uint64(n))));
        assertEq(ok, open_, "pay lands where the period is open");
        if (ok) _note("pay");
        _took(i, b, 0, ok ? d + standby : 0);
    }

    /// What the amendment at hand comes to, kept here between its making and its landing: the new head's figures and
    /// the two sums it pulls. In storage, so that none of it rides the stack across the encoding of the amendment.
    struct Pending {
        uint256 dues;
        uint256 deposit;
        uint256 reserve;
        uint256 lf;
        uint256 bond;
        uint32 notice;
        bytes32 head;
        uint32 seq;
        uint256 srv;
        uint256 pay;
    }

    Pending internal pend;

    /// An amendment of contract `i` drawn from `r`, its figures left in `pend`.
    function _amendment(uint256 i, uint256 r) internal returns (Amendment memory a) {
        C storage c = cs[i];
        (a.prev, a.seq) = (c.head, c.seq + 1);
        uint256 dues = c.fee;
        int256 once;
        uint256 n = r % 4;
        a.items = new Item[](n);
        for (uint256 j = 0; j < n; j++) {
            uint256 x = _r(r, j);
            int256 v = int256(_in(x >> 16, 1, 50 ether));
            if (x % 2 == 0) {
                if ((x >> 1) % 2 == 0 && uint256(v) < dues) v = -v;
                dues = uint256(int256(dues) + v);
                a.items[j] = Item(v, 1, 0, 0);
            } else {
                if ((x >> 1) % 2 == 0) v = -v;
                once += v;
                a.items[j] = Item(v, 0, 0, (x >> 2) % 2 == 0 ? 0 : uint64(vm.getBlockTimestamp() + (x >> 200) % 20 days));
            }
        }
        a.depositPeriods = uint32(1 + _r(r, 10) % 4);
        a.depositExtra = int256(_r(r, 11) % 5 ether);
        a.bond = _in(_r(r, 12), 1, 200 ether);
        a.notice = uint32(1 + _r(r, 13) % 3);
        a.amendmentHash = keccak256(abi.encode(r, i));
        uint256 part = a.depositPeriods * dues;
        uint256 deposit = part + uint256(a.depositExtra);
        uint256 reserve = _floor(part, c.q.premiumBps);
        uint256 lf = lfOf(c.q, deposit > a.bond ? deposit : a.bond);
        uint256 rows = c.rowBy == 0 ? 2 : 1;
        int256 pay_ = int256(deposit + reserve + rows * lf) - int256(c.deposit + c.reserve + rows * c.lf) + (once > 0 ? once : int256(0));
        int256 srv = int256(a.bond + (c.rowBy == 1 ? lf : 0)) - int256(c.bond + (c.rowBy == 1 ? c.lf : 0)) + (once < 0 ? -once : int256(0));
        (pend.dues, pend.deposit, pend.reserve, pend.lf) = (dues, deposit, reserve, lf);
        (pend.bond, pend.notice, pend.head, pend.seq) = (a.bond, a.notice, a.amendmentHash, a.seq);
        (pend.srv, pend.pay) = (srv > 0 ? uint256(srv) : 0, pay_ > 0 ? uint256(pay_) : 0);
    }

    /// The calldata that registers that amendment, both sides having consented to it; behind an external call (see
    /// `actExt`), the amendment being encoded twice on the way.
    function linkData(uint256 i, uint256 r) external returns (bytes memory) {
        Amendment memory a = _amendment(i, r);
        _consentBoth(cs[i], verifier.hashAmendment(a));
        return abi.encodeCall(MiknahTerm.register, (a, "", ""));
    }

    function _register(uint256 i, MiknahStore.Status memory s, bool stopped, uint256 r) internal {
        C storage c = cs[i];
        bytes memory data = this.linkData(i, r);
        uint256[] memory b = _before();
        (bool ok,) = address(c.m).call(data);
        assertEq(ok, s.phase == 2 && !stopped, "register lands on a running term");
        if (!ok) {
            _took(i, b, 0, 0);
            return;
        }
        _note("register");
        _took(i, b, pend.srv, pend.pay);
        if (pend.dues != c.fee) {
            stepFrom[i].push(uint64((vm.getBlockTimestamp() - c.t0) / c.period + 1));
            stepDues[i].push(pend.dues);
        }
        (c.fee, c.deposit, c.reserve, c.lf) = (pend.dues, pend.deposit, pend.reserve, pend.lf);
        (c.bond, c.notice, c.head, c.seq) = (pend.bond, pend.notice, pend.head, pend.seq);
    }

    function _file(uint256 i, MiknahStore.Status memory s, bool stopped, uint256 r) internal {
        C storage c = cs[i];
        uint8 ty = uint8(r % 2);
        bytes memory data = this.fileData(ty, uint8(1 + (r >> 1) % 2));
        (,,, bool filed,,) = MiknahBench(address(c.m)).typeOf(ty);
        uint256[] memory b = _before();
        vm.prank(_cur(ty == 0 ? c.sp : c.pp));
        (bool ok,) = address(c.m).call(data);
        assertEq(ok, s.phase == 2 && !filed && !(stopped && vm.getBlockTimestamp() > uint256(s.tStop) + 30 days), "filing");
        if (ok) _note("fileClaim");
        _took(i, b, 0, 0);
    }

    /// The calldata of the filing of one claim with no signature. It is built behind an external call of this
    /// contract's own, so that the encoding of the three arrays stays out of the caller's stack (inlined there it
    /// put this contract past the compiler's stack limit under some sets of sources).
    function fileData(uint8 ty, uint8 rg) external pure returns (bytes memory) {
        uint8[] memory t = new uint8[](1);
        uint8[] memory g = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (t[0], g[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (t, g, sg));
    }

    /// What a claim's act finds: read once, before it.
    struct Found {
        uint64 n;
        uint8 side; // the side the act is of
        bool live;
        bool noJudge;
        uint256 now_;
        uint256 due;
        MiknahStore.Claim cl;
        MiknahStore.Escrow e;
    }

    /// contest, followUp, respondPay, settle and the clocks of the claims.
    function _claimAct(uint256 i, MiknahStore.Status memory s, uint256 k, uint256 r) internal {
        if (s.claims == 0) return;
        MiknahBench v = MiknahBench(address(cs[i].m));
        Found memory f;
        f.n = uint64(r % s.claims);
        // a claim at the step the act takes, where one is; one pick in eight as it comes
        uint8 step = k < 57 || (k >= 65 && k < 69) ? 1 : (k < 65 ? 2 : 0);
        if ((r >> 64) % 8 != 0 && step != 0) {
            for (uint64 j = 0; j < s.claims; j++) if (v.claimOf(j).step == step) f.n = j;
        }
        (f.cl, f.e, f.now_, f.live, f.noJudge) = (v.claimOf(f.n), v.escrow(), vm.getBlockTimestamp(), s.phase == 2, s.noJudge);
        if (k < 57) _contest(i, f);
        else if (k < 65) _follow(i, f);
        else if (k < 69) _respond(i, f, s);
        else _otherwise(i, f, k, r);
    }

    function _by(uint256 i, uint8 side) internal view returns (address) {
        return _cur(side == 0 ? cs[i].sp : cs[i].pp);
    }

    /// What the side's row lacks of the claim's fee.
    function _lacks(uint256 i, Found memory f) internal view returns (uint256) {
        uint256 fee = lfOf(cs[i].q, f.cl.demand);
        uint256 row = f.side == 0 ? f.e.rowServing : f.e.rowPaying;
        return !f.noJudge && fee > row ? fee - row : 0;
    }

    // type 0 is the serving side's, type 1 the paying side's: a claim's type is its claimant
    function _contest(uint256 i, Found memory f) internal {
        f.side = 1 - f.cl.ctype;
        uint256[] memory b = _before();
        vm.prank(_by(i, f.side));
        (bool ok,) = address(cs[i].m).call(abi.encodeCall(MiknahTerm.contest, (f.n, "")));
        assertEq(ok, f.live && f.cl.step == 1 && f.now_ <= f.cl.respondBy, "contest");
        if (ok) f.due = _lacks(i, f);
        if (ok) _note(f.due != 0 ? "contest past the row" : "contest");
        _tookBy(i, b, f);
    }

    function _follow(uint256 i, Found memory f) internal {
        f.side = f.cl.ctype;
        uint256[] memory b = _before();
        vm.prank(_by(i, f.side));
        (bool ok,) = address(cs[i].m).call(abi.encodeCall(MiknahTerm.followUp, (f.n, "")));
        assertEq(ok, f.live && f.cl.step == 2 && f.now_ <= f.cl.followBy, "followUp");
        if (ok) f.due = _lacks(i, f);
        if (ok) _note(f.due != 0 ? "followUp past the row" : "followUp");
        _tookBy(i, b, f);
    }

    function _respond(uint256 i, Found memory f, MiknahStore.Status memory s) internal {
        f.side = 1 - f.cl.ctype;
        uint256[] memory b = _before();
        vm.prank(_by(i, f.side));
        (bool ok,) = address(cs[i].m).call(abi.encodeCall(MiknahTerm.respondPay, (f.n, "")));
        assertEq(ok, f.live && f.cl.step == 1 && f.now_ <= f.cl.respondBy, "respondPay");
        if (ok) {
            uint256 a = _answers(i, f, s.settled, s.lastPeriod);
            f.due = a > f.cl.demand ? f.cl.demand : a;
            _note(f.due != 0 ? "respondPay" : "respondPay of nothing");
        }
        _tookBy(i, b, f);
    }

    /// What the respondent of the claim owes on it: the paying side its unpaid periods (and the notice periods at the
    /// second rung), the serving side half its bond or all of it.
    function _answers(uint256 i, Found memory f, uint256 settled, uint256 last) internal view returns (uint256) {
        if (f.cl.ctype != 0) return _floor(cs[i].bond, f.cl.rung == 1 ? 5000 : 10000);
        uint256 a = settled > last ? 0 : this.unpaidExt(i, settled, last);
        if (f.cl.rung == 2) a += cs[i].fee * cs[i].notice;
        return a;
    }

    function _otherwise(uint256 i, Found memory f, uint256 k, uint256 r) internal {
        uint256 a = f.cl.demand == 0 ? 0 : (r >> 8) % (f.cl.demand + 1);
        if (k < 71) _consentBoth(cs[i], settleHash(f.n, a, f.now_));
        uint256[] memory b = _before();
        if (k < 71) vm.prank(_by(i, 0));
        (bool ok,) = address(cs[i].m).call(
            k < 71 ? abi.encodeCall(MiknahTerm.settle, (f.n, a, f.now_, "", "")) : abi.encodeCall(MiknahTerm.advanceClaim, (f.n))
        );
        if (ok) _note(k < 71 ? "settle" : "advanceClaim");
        _tookBy(i, b, f);
    }

    function _tookBy(uint256 i, uint256[] memory b, Found memory f) internal {
        _took(i, b, f.side == 0 ? f.due : 0, f.side == 1 ? f.due : 0);
    }

    /// Everybody else turned on this contract and on the logic: the parties of the other contracts who are none here, an
    /// outsider, the other contracts themselves under this one's salt. Refused, and nothing moves.
    function _trespass(uint256 i, MiknahStore.Status memory s, uint256 r) internal {
        C storage c = cs[i];
        uint256[] memory b = _before();
        for (uint256 p = 0; p < 5; p++) {
            if (p == c.sp || p == c.pp) continue;
            vm.startPrank(p == 4 ? OUTSIDER : _cur(p));
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.pull(c.pKey, _pNow(i), address(t), 1 + r % 1e18);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(c.id, bytes32(r));
            vm.expectRevert(s.phase == 2 ? MiknahStore.NotCurrent.selector : MiknahStore.WrongPhase.selector);
            term(c.m).pay(s.settled);
            vm.expectRevert(s.phase == 2 ? MiknahStore.NotParty.selector : MiknahStore.WrongPhase.selector);
            term(c.m).respondPay(0, "");
            vm.expectRevert(s.phase == 2 ? MiknahStore.NotParty.selector : MiknahStore.WrongPhase.selector);
            term(c.m).contest(0, "");
            vm.expectRevert(s.phase == 2 ? MiknahStore.NotParty.selector : MiknahStore.WrongPhase.selector);
            term(c.m).followUp(0, "");
            vm.stopPrank();
        }
        for (uint256 j = 0; j < live; j++) {
            if (j == i) continue;
            vm.prank(address(cs[j].m));
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(c.id, bytes32(r));
        }
        _note("trespass");
        _took(i, b, 0, 0);
    }

    // ------------------------------------------------------------------ the runs

    // Each act runs behind an external call of this contract's own. The compiler folds an internal function called
    // from one place into its caller: left internal, the run and every act were one function holding all their
    // locals, at the stack limit and past it under some sets of sources compiled along. An external call is a
    // boundary it does not fold across.
    function actExt(uint256 i, uint256 r) external {
        _act(i, r);
    }

    // The status goes to each act read afresh, the same words `_act` has just read: handed across the call it would
    // be decoded field by field on the callee's stack.
    function _status(uint256 i) internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(cs[i].m)).status();
    }

    function payExt(uint256 i, uint256 r) external {
        _pay(i, r);
    }

    function registerExt(uint256 i, bool stopped, uint256 r) external {
        _register(i, _status(i), stopped, r);
    }

    function fileExt(uint256 i, bool stopped, uint256 r) external {
        _file(i, _status(i), stopped, r);
    }

    function claimExt(uint256 i, uint256 k, uint256 r) external {
        _claimAct(i, _status(i), k, r);
    }

    function unpaidExt(uint256 i, uint256 settled, uint256 last) external view returns (uint256) {
        return _unpaid(i, settled, last);
    }

    function trespassExt(uint256 i, uint256 r) external {
        _trespass(i, _status(i), r);
    }

    function _run(uint256 seed, uint256 depth) internal {
        _openOne(_r(seed, 1));
        _openOne(_r(seed, 2));
        for (uint256 d = 0; d < depth; d++) {
            uint256 r = _r(seed, 1000 + d);
            if (r % 4 == 0) {
                vm.warp(vm.getBlockTimestamp() + _in(r >> 32, 1, r % 16 == 0 ? 25 days : 5 days));
                vm.roll(vm.getBlockNumber() + 1);
            }
            if ((r >> 100) % 24 == 0) _move((r >> 108) % 4);
            if (live < N && (r >> 120) % 16 == 0) _openOne(_r(seed, 3));
            uint256 i = (r >> 8) % live;
            bytes32[N] memory was;
            for (uint256 j = 0; j < N; j++) was[j] = _digest(j);
            this.actExt(i, r >> 16);
            for (uint256 j = 0; j < N; j++) if (j != i) assertEq(_digest(j), was[j], "an act on one contract changed another");
        }
    }

    function testFuzz_a2_eachContractIsPaidByItsOwnSides(uint256 seed) public {
        _run(seed, 40);
    }

    /// The same with its tallies.
    function test_a2_pairCampaign() public {
        uint256 seed = vm.envOr("A2_SEED", uint256(1));
        uint256 runs = vm.envOr("A2_RUNS", uint256(40));
        for (uint256 q = 0; q < runs; q++) {
            uint256 snap = vm.snapshotState();
            _run(uint256(keccak256(abi.encode("pair", seed, q))), vm.envOr("A2_DEPTH", uint256(60)));
            // the tallies live outside the snapshot
            uint256 n = hitNames.length;
            string[] memory names = new string[](n);
            uint256[] memory cnt = new uint256[](n);
            for (uint256 j = 0; j < n; j++) (names[j], cnt[j]) = (hitNames[j], hit[keccak256(bytes(hitNames[j]))]);
            (uint256 p, uint256 pm) = (pulls, pullsAfterMove);
            vm.revertToStateAndDelete(snap);
            (pulls, pullsAfterMove) = (p, pm);
            for (uint256 j = 0; j < n; j++) {
                bytes32 h = keccak256(bytes(names[j]));
                if (hit[h] == 0) hitNames.push(names[j]);
                hit[h] = cnt[j];
            }
        }
        for (uint256 j = 0; j < hitNames.length; j++) console2.log(hitNames[j], hit[keccak256(bytes(hitNames[j]))]);
        console2.log("acts that pulled, of them on a key handed on", pulls, pullsAfterMove);
        assertGt(pulls, 0);
        assertGt(pullsAfterMove, 0);
    }
}
