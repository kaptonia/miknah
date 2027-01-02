// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Rung} from "../src/interfaces.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";

/// Every address, word and size a forged account's storage is drawn from. `who` are the addresses the fuzzer
/// mixes into every address field (victims, parties of real contracts, attackers, zero), `ids` the words mixed into
/// `caseId`, `logics` and `tokens` the addresses mixed into `_logic` and `_token`.
struct A2Pools {
    address[] who;
    address[] logics;
    address[] tokens;
    bytes32[] ids;
    uint256 big; // the size most amounts are drawn up to
}

/// Where the layout keeps what the tests read by slot, by the compiler's own word.
contract A2Slots is MiknahStore {
    function taken() external pure returns (uint256 s) {
        assembly {
            s := _taken.slot
        }
    }

    function opened() external pure returns (uint256 s) {
        assembly {
            s := _opened.slot
        }
    }

    function entered() external pure returns (uint256 s) {
        assembly {
            s := _entered.slot
        }
    }

    function caseWord() external pure returns (uint256 s) {
        assembly {
            s := caseId.slot
        }
    }

    function seats() external pure returns (uint256 s) {
        assembly {
            s := _seats.slot
        }
    }
}

/// Writes an instance's storage under the layout's own names, every field from a seed, and some raw slots besides.
/// It runs by `delegatecall` from a constructor, so what it writes is the storage of the account being created.
/// Half of the plans are a contract that can act (live, its payer an address the attacker holds, its fund another's),
/// the rest are free.
contract A2Writer is MiknahStore {
    function _r(uint256 s, uint256 i) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(s, i)));
    }

    function _a(A2Pools calldata p, uint256 r) internal pure returns (address) {
        if (r % 23 == 0) return address(uint160(r >> 8));
        return p.who[(r >> 8) % p.who.length];
    }

    function _n(A2Pools calldata p, uint256 r) internal pure returns (uint256) {
        uint256 k = r % 8;
        if (k == 0) return 0;
        if (k == 1) return r >> 8;
        if (k == 2) return p.big;
        return (r >> 8) % (p.big + 1);
    }

    function write(uint256 seed, A2Pools calldata p, address actor, address target) external {
        // raw noise first, over the head of the layout and past it; the named fields are written over it
        uint256 noise = _r(seed, 0) % 3 == 0 ? _r(seed, 1) % 12 : 0;
        for (uint256 i = 0; i < noise; i++) {
            uint256 slot = _r(seed, 100 + i) % 70;
            uint256 v = _r(seed, 200 + i);
            if (v % 2 == 0) v = (v >> 1) % 5;
            assembly {
                sstore(slot, v)
            }
        }
        _ids(seed, p);
        _keys(seed, p, actor, target);
        _clocks(seed);
        _escrow(seed, p);
        _lists(seed, p, actor);
        _entered = _r(seed, 7) % 16 == 0 ? 1 : 0;
    }

    function _ids(uint256 seed, A2Pools calldata p) internal {
        uint256 r = _r(seed, 10);
        _phase = r % 6 == 0 ? uint8((r >> 8) % 4) : 2;
        _terminal = uint8((r >> 16) % 3);
        _noJudge = (r >> 24) % 4 == 0;
        _logic = (r >> 32) % 6 == 0 ? p.logics[(r >> 40) % p.logics.length] : p.logics[0];
        _token = (r >> 48) % 6 == 0 ? _a(p, r >> 56) : p.tokens[(r >> 56) % p.tokens.length];
        uint256 q = _r(seed, 11);
        caseId = q % 5 == 0 ? bytes32(_r(seed, 12)) : p.ids[(q >> 8) % p.ids.length];
        _termsHash = bytes32(_r(seed, 13));
        headHash = _r(seed, 14) % 2 == 0 ? bytes32(0) : bytes32(_r(seed, 14)); // zero is what the crafted link names
    }

    function _keys(uint256 seed, A2Pools calldata p, address actor, address target) internal {
        bool aimed = _r(seed, 20) % 8 != 0; // seven in eight: the actor pays (or serves) from the target's fund
        bool pays = _r(seed, 21) % 4 != 0;
        if (aimed) {
            (payingKey, servingKey) = pays ? (actor, _a(p, _r(seed, 22))) : (_a(p, _r(seed, 22)), actor);
            (payingFund, servingFund) = pays ? (target, _a(p, _r(seed, 23))) : (_a(p, _r(seed, 23)), target);
            if (_r(seed, 24) % 3 == 0) (servingKey, payingKey) = (actor, actor);
            if (_r(seed, 25) % 3 == 0) (servingFund, payingFund) = (target, target);
        } else {
            (servingKey, payingKey) = (_a(p, _r(seed, 22)), _a(p, _r(seed, 26)));
            (servingFund, payingFund) = (_a(p, _r(seed, 23)), _a(p, _r(seed, 27)));
        }
        servingPayout = _r(seed, 28) % 3 == 0 ? _a(p, _r(seed, 29)) : actor;
        guild = _r(seed, 30) % 2 == 0 ? address(0) : _a(p, _r(seed, 31));
        _router = _r(seed, 32) % 4 == 0 ? _a(p, _r(seed, 33)) : address(0);
        _routerHash = _router.codehash;
    }

    function _clocks(uint256 seed) internal {
        uint256 r = _r(seed, 40);
        period = uint32(r % 5 == 0 ? (r >> 8) % 3 : 1 + (r >> 8) % 40 days);
        t0 = r % 7 == 0 ? uint64(r >> 40) : uint64(block.timestamp - (r >> 40) % 100 days);
        dueOffset = uint32((r >> 104) % 10 days);
        responseWindow = uint32((r >> 136) % 60 days);
        followUpWindow = uint32((r >> 168) % 60 days);
        inAdvance = (r >> 200) % 2 == 0;
        servingRowBy = uint8((r >> 208) % 2);
        uint256 q = _r(seed, 41);
        lastSet = q % 3 == 0;
        lastPeriod = uint64((q >> 8) % 6);
        tStop = lastSet ? uint64(block.timestamp - (q >> 16) % 30 days) : 0;
        settled = uint64((q >> 48) % 3 == 0 ? (q >> 56) % 4 : 0);
        notice = uint32(1 + (q >> 64) % 3);
        (premiumBps, feeBps) = (uint16((q >> 72) % 10001), uint16((q >> 88) % 10001));
        (rulingWindow, offerWindow) = (uint32((q >> 104) % 30 days), uint32((q >> 136) % 30 days));
        autoAccept = (q >> 168) % 2 == 0;
        pendingDraw = (q >> 176) % 4 == 0;
        drawBlock = uint64(block.number - ((q >> 184) % 4 < block.number ? (q >> 184) % 4 : 0));
        drawDeadline = (q >> 192) % 2 == 0 ? uint64(block.timestamp + 1 days) : 0;
        panelSize = (q >> 200) % 5;
    }

    function _escrow(uint256 seed, A2Pools calldata p) internal {
        // two in three: the parts are nothing, so that no arithmetic of the forged ledger stands in the way
        if (_r(seed, 50) % 3 == 0) {
            (deposit, reserve, bond) = (_n(p, _r(seed, 51)), _n(p, _r(seed, 52)), _n(p, _r(seed, 53)));
            (rowPaying, rowServing) = (_n(p, _r(seed, 54)), _n(p, _r(seed, 55)));
            (locked, onceHeld, unpaid) = (_n(p, _r(seed, 56)), _n(p, _r(seed, 57)), _n(p, _r(seed, 58)));
            (standbyHeld, heldPeriod) = (_n(p, _r(seed, 59)), uint64(_r(seed, 60) % 4));
            _lf = _n(p, _r(seed, 61));
        }
        (depositTarget, bondTarget) = (_n(p, _r(seed, 62)), _n(p, _r(seed, 63)));
        (feeFixed, feeMin, feeMax) = (_n(p, _r(seed, 64)), _n(p, _r(seed, 65)), _n(p, _r(seed, 66)));
        _cap = 0;
        dues = _n(p, _r(seed, 67));
        if (_r(seed, 68) % 4 == 0) ownSum = _n(p, _r(seed, 69));
    }

    function _lists(uint256 seed, A2Pools calldata p, address actor) internal {
        uint256 n = 1 + _r(seed, 70) % 2;
        // the array lengths the noise may have touched are set back to what is written here
        _clear();
        for (uint256 i = 0; i < n; i++) {
            _steps.push(Step({from: uint64(i * 2), dues: _r(seed, 71 + i) % 4 == 0 ? _n(p, _r(seed, 73 + i)) : p.big}));
        }
        n = _r(seed, 75) % 3;
        for (uint256 i = 0; i < n; i++) {
            _once.push(Once({amount: _n(p, _r(seed, 76 + i)), at: uint64(block.timestamp - _r(seed, 78 + i) % 2), toServing: _r(seed, 80 + i) % 2 == 0}));
        }
        n = _r(seed, 82) % 2;
        for (uint256 i = 0; i < n; i++) {
            _own.push(Own({amount: _n(p, _r(seed, 83)), period: uint32(1 + _r(seed, 84) % 30 days), start: t0}));
        }
        for (uint8 i = 0; i < 2; i++) {
            TypeRec storage t = _types.push();
            (t.claimant, t.claimWindow, t.noJudgeRung) = (uint8(_r(seed, 85 + i) % 2), 30 days, uint8(_r(seed, 87 + i) % 3));
            t.filed = _r(seed, 89 + i) % 3 == 0;
            t.ladder.push(Rung(0, 0, 0, 0, 0, 0, 0));
            t.ladder.push(Rung(10000, 0, 1, 0, 0, _n(p, _r(seed, 91 + i)), 1));
            t.ladder.push(Rung(0, 0, 0, 10000, 0, p.big, 0));
        }
        n = _r(seed, 93) % 4 == 0 ? 0 : 1 + _r(seed, 93) % 2;
        for (uint256 i = 0; i < n; i++) {
            Claim storage c = _claims.push();
            (c.ctype, c.rung, c.step) = (uint8(_r(seed, 94 + i) % 2), uint8(1 + _r(seed, 96 + i) % 2), uint8(1 + _r(seed, 98 + i) % 3));
            (c.respondBy, c.followBy) = (uint64(block.timestamp + 5 days), uint64(block.timestamp + 6 days));
            c.demand = _r(seed, 300 + i) % 2 == 0 ? p.big : _n(p, _r(seed, 302 + i));
            c.seat = _r(seed, 304 + i) % 3 == 0 ? uint32(i + 1) : 0;
            openClaims++;
        }
        n = _r(seed, 306) % 3;
        for (uint256 i = 0; i < n; i++) {
            SeatRec storage s = _seats.push();
            s.judge = _r(seed, 307 + i) % 2 == 0 ? actor : _a(p, _r(seed, 309 + i));
            s.accepted = _r(seed, 311 + i) % 2 == 0 ? uint64(block.timestamp - 1) : 0;
            s.state = uint8(_r(seed, 313 + i) % 2);
            (s.windowStart, s.windowEnd) = (uint64(block.timestamp - 1), uint64(block.timestamp + _r(seed, 315 + i) % 3 days));
            s.claim = _claims.length > i && _r(seed, 317 + i) % 2 == 0 ? uint32(i + 1) : 0;
        }
        standing = n != 0 && _r(seed, 319) % 2 == 0 ? uint32(n) : 0;
        for (uint256 i = 0; i < 3; i++) {
            address a = i == 0 ? actor : _a(p, _r(seed, 320 + i));
            _owed[a][_token] = _n(p, _r(seed, 324 + i));
            _claimable[a][_token] = _n(p, _r(seed, 328 + i));
            if (_r(seed, 332 + i) % 2 == 0) _payoutOf[a] = actor;
        }
        // the registries of the logic, written on an account that is not the logic
        bytes32 any = p.ids[_r(seed, 340) % p.ids.length];
        _consented[payingKey][any] = true;
        _funds[payingKey][payingFund] = true;
        _funds[servingKey][servingFund] = true;
        _taken[any] = _r(seed, 341) % 2 == 0;
        // the forged account's own copy of the record of instances, which nobody but the logic's own code reads
        _opened[address(this)] = _r(seed, 342) % 2 == 0;
        _opened[actor] = _r(seed, 343) % 2 == 0;
    }

    function _clear() internal {
        assembly {
            sstore(_steps.slot, 0)
            sstore(_once.slot, 0)
            sstore(_own.slot, 0)
            sstore(_types.slot, 0)
            sstore(_claims.slot, 0)
            sstore(_seats.slot, 0)
            sstore(_eligible.slot, 0)
            sstore(_drawn.slot, 0)
        }
        openClaims = 0;
    }
}

/// An account that carries the proxy's runtime over `logic_` and was created by no instance's creation code: its
/// constructor hands `data` to `writer` by `delegatecall`, then returns the forty-five bytes.
contract A2Forged {
    constructor(address logic_, address writer, bytes memory data) payable {
        if (writer != address(0)) {
            (bool ok, bytes memory ret) = writer.delegatecall(data);
            if (!ok) {
                assembly {
                    revert(add(ret, 32), mload(ret))
                }
            }
        }
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// The same, calling out from inside its own constructor, before it has any code: `data` to `target`; `ok` is kept in
/// slot 0 of `probe` (the caller reads it after).
contract A2InConstructor {
    event Tried(bool ok, bytes ret);

    constructor(address target, bytes[] memory calls) {
        for (uint256 i = 0; i < calls.length; i++) {
            (bool ok, bytes memory ret) = target.call(calls[i]);
            emit Tried(ok, ret);
            require(!ok, "landed from a constructor");
        }
    }
}

/// Stands where a forged account's `_logic` may point: hands whatever it is sent on to the real logic, under its own
/// address, and answers `true` whatever came back.
contract A2Forwarder {
    address public immutable to;

    constructor(address to_) {
        to = to_;
    }

    fallback() external {
        (bool ok,) = to.call(msg.data);
        ok;
        assembly {
            mstore(0, 1)
            return(0, 32)
        }
    }
}

/// A token whose every transfer calls back out: into the logic's `pull` and `take`, for a victim's money and any
/// offer. Its balances are its own bookkeeping.
contract A2EvilToken {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    address public target;
    bytes[] internal calls;
    uint256 public tried;
    uint256 public landed;
    bool internal inside;

    function decimals() external pure returns (uint8) {
        return 18;
    }

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function arm(address t, bytes[] calldata c) external {
        target = t;
        delete calls;
        for (uint256 i = 0; i < c.length; i++) calls.push(c[i]);
    }

    function _out() internal {
        if (inside || target == address(0)) return;
        inside = true;
        for (uint256 i = 0; i < calls.length; i++) {
            tried++;
            (bool ok,) = target.call{gas: gasleft() / 2}(calls[i]);
            if (ok) landed++;
        }
        inside = false;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        _out();
        return true;
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        balanceOf[from] -= v;
        balanceOf[to] += v;
        _out();
        return true;
    }
}

/// One call to any member an instance answers, its arguments drawn from a seed around the state a forged account may
/// carry. Free function: used by the stateless properties and by the stateful handler alike.
struct A2Call {
    bytes data;
    string name;
}

library A2Calls {
    function r(uint256 s, uint256 i) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(s, i)));
    }

    uint256 internal constant KINDS = 26;

    /// The number an entry of kind `k` would find open on `f`, read from its own views: the period to pay next, a
    /// claim at the step the entry takes. Falls back on `n`.
    function aim(address f, uint256 k, uint64 n) internal view returns (uint64) {
        if (f.code.length == 0) return n;
        (bool ok, bytes memory ret) = f.staticcall{gas: 2_000_000}(abi.encodeCall(MiknahBench.status, ()));
        if (!ok || ret.length != 17 * 32) return n;
        MiknahStore.Status memory st = abi.decode(ret, (MiknahStore.Status));
        if (k <= 1) return st.settled;
        uint8 step = k == 6 ? 2 : 1;
        for (uint64 i = 0; i < st.claims && i < 4; i++) {
            (ok, ret) = f.staticcall{gas: 2_000_000}(abi.encodeCall(MiknahBench.claimOf, (i)));
            if (ok && ret.length == 14 * 32 && abi.decode(ret, (MiknahStore.Claim)).step == step) return i;
        }
        return n;
    }

    /// `f`: the account called; `who`: the pool of addresses; `ids`: the pool of words; `init_`: the calldata of a
    /// real pending contract's `init`.
    function make(address f, uint256 s, address[] memory who, address[] memory tokens, bytes32[] memory ids, bytes memory init_)
        internal
        view
        returns (A2Call memory c)
    {
        uint256 k = r(s, 0) % (KINDS + 16);
        // the entries that pull are drawn more often
        if (k >= KINDS) {
            uint8[16] memory more = [0, 0, 0, 0, 0, 0, 4, 4, 4, 5, 5, 6, 6, 2, 2, 2];
            k = more[k - KINDS];
        }
        return _one(f, k, s, who, tokens, ids, init_);
    }

    function _one(address f, uint256 k, uint256 s, address[] memory who, address[] memory tokens, bytes32[] memory ids, bytes memory init_)
        private
        view
        returns (A2Call memory c)
    {
        address a = who[r(s, 1) % who.length];
        address b = who[r(s, 2) % who.length];
        address t = tokens[r(s, 3) % tokens.length];
        bytes32 id = ids[r(s, 4) % ids.length];
        uint64 n = uint64(r(s, 5) % 3);
        if (r(s, 13) % 5 != 0 && (k <= 1 || (k >= 4 && k <= 6))) n = aim(f, k, n);
        uint256 v = r(s, 6) % 5 == 0 ? r(s, 7) : r(s, 7) % 1e24;
        if (k == 0) return A2Call(abi.encodeCall(MiknahTerm.pay, (n)), "pay");
        if (k == 1) return A2Call(abi.encodeCall(MiknahTerm.credit, (n)), "credit");
        if (k == 2) return A2Call(abi.encodeCall(MiknahTerm.register, (_amendment(s), "", "")), "register");
        if (k == 3) return A2Call(abi.encodeCall(MiknahTerm.claimOnce, (n)), "claimOnce");
        if (k == 4) return A2Call(abi.encodeCall(MiknahTerm.respondPay, (n, "")), "respondPay");
        if (k == 5) return A2Call(abi.encodeCall(MiknahTerm.contest, (n, "")), "contest");
        if (k == 6) return A2Call(abi.encodeCall(MiknahTerm.followUp, (n, "")), "followUp");
        if (k == 7) return A2Call(abi.encodeCall(MiknahTerm.settle, (n, v, type(uint256).max, "", "")), "settle");
        if (k == 8) return A2Call(abi.encodeCall(MiknahTerm.advanceClaim, (n)), "advanceClaim");
        if (k == 9) return A2Call(abi.encodeCall(MiknahTerm.terminate, (uint8(n % 2), "")), "terminate");
        if (k == 10) return A2Call(abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        if (k == 11) return A2Call(_file(s), "fileClaim");
        if (k == 12) return A2Call(init_, "init");
        if (k == 13) return A2Call(abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0))), "redraw");
        if (k == 14) return A2Call(abi.encodeCall(Miknah.accept, (id, n)), "accept");
        if (k == 15) return A2Call(abi.encodeCall(Miknah.rule, (id, n, sha256("e"), n, "e", "")), "rule");
        if (k == 16) return A2Call(abi.encodeCall(Miknah.resign, (id, n, sha256("e"), "e")), "resign");
        if (k == 17) return A2Call(abi.encodeCall(Miknah.advance, (id, n)), "advance");
        if (k == 18) return A2Call(abi.encodeCall(Miknah.sweep, (a, t)), "sweep");
        if (k == 19) return A2Call(abi.encodeCall(Miknah.withdraw, (t, a, b)), "withdraw");
        if (k == 20) return A2Call(abi.encodeCall(Miknah.setPayout, (a, b)), "setPayout");
        if (k == 21) return A2Call(abi.encodeCall(Miknah.pull, (a, b, t, v)), "pull");
        if (k == 22) return A2Call(abi.encodeCall(Miknah.take, (id, ids[r(s, 8) % ids.length])), "take");
        if (k == 23) return A2Call(abi.encodeCall(Miknah.consent, (a, id)), "consent");
        if (k == 24) return A2Call(abi.encodeCall(Miknah.acceptFunding, (a)), "acceptFunding");
        // anything under the bench's view tag, or any four bytes
        return r(s, 9) % 2 == 0
            ? A2Call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(Miknah.sweep, (a, t))), "tagged")
            : A2Call(abi.encodePacked(bytes4(uint32(r(s, 10))), r(s, 11), r(s, 12)), "noise");
    }

    function _file(uint256 s) private pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (uint8(r(s, 20) % 2), uint8(1 + r(s, 21) % 2));
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg));
    }

    function _amendment(uint256 s) private pure returns (Amendment memory a) {
        a.seq = 1;
        a.items = new Item[](0);
        a.depositPeriods = 3;
        a.bond = r(s, 22) % 1e24;
        a.notice = 1;
        a.amendmentHash = bytes32(r(s, 23) | 1);
    }
}

/// The seven members of `galeed.venue/1` that know a seat by its case and its number, and the bench's five of them
/// under the bench's view tag, a path open to any caller.
library A2Face {
    uint256 internal constant KINDS = 12;

    function name(uint256 k) internal pure returns (string memory) {
        return ["seatOf", "outcomeOf", "advanceOf", "accept", "rule", "resign", "advance", "tagged outcomeOf", "tagged advanceOf", "tagged rule", "tagged resign", "tagged advance"][k];
    }

    /// Whether the member runs under the reentry guard.
    function guarded(uint256 k) internal pure returns (bool) {
        return k >= 3 && k != 7 && k != 8;
    }

    function isAdvance(uint256 k) internal pure returns (bool) {
        return k == 6 || k == 11;
    }

    function make(uint256 k, bytes32 id, uint64 seat, uint256 s) internal pure returns (bytes memory) {
        uint64 rung = uint64(A2Calls.r(s, 1) % 3);
        bytes memory entry = abi.encode(s);
        if (k == 0) return abi.encodeCall(Miknah.seatOf, (id, seat));
        if (k == 1) return abi.encodeCall(Miknah.outcomeOf, (id, seat, rung, ""));
        if (k == 2) return abi.encodeCall(Miknah.advanceOf, (id, seat));
        if (k == 3) return abi.encodeCall(Miknah.accept, (id, seat));
        if (k == 4) return abi.encodeCall(Miknah.rule, (id, seat, sha256(entry), rung, entry, ""));
        if (k == 5) return abi.encodeCall(Miknah.resign, (id, seat, sha256(entry), entry));
        if (k == 6) return abi.encodeCall(Miknah.advance, (id, seat));
        uint8[5] memory at = [1, 2, 4, 5, 6];
        return abi.encodePacked(bytes4(0xffffffff), make(at[k - 7], id, seat, s));
    }
}
