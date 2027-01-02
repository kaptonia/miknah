// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V6Kit} from "./VULN.a6.kit.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A plain token that will not pay an address on its list.
contract V6DenyToken {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public denied;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function deny(address who, bool on) external {
        denied[who] = on;
    }

    function approve(address who, uint256 v) external returns (bool) {
        allowance[msg.sender][who] = v;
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
        require(!denied[to], "denied");
        balanceOf[from] -= v;
        balanceOf[to] += v;
        return true;
    }
}

/// Names the first member that is nobody's key here and has not been offered a seat; none left, it fails.
contract V6FirstRouter is IGaleedRouter {
    function route(RouteView calldata v) external pure returns (uint256) {
        for (uint256 i = 0; i < v.members.length; i++) {
            bool taken = v.members[i] == address(0);
            for (uint256 j = 0; j < v.seated.length; j++) {
                if (v.seated[j] == v.members[i]) taken = true;
            }
            if (!taken) return i;
        }
        revert("none left");
    }
}

/// Classes 7 and 9, on the roads out: whatever the two sides, the judges and the guild did before, one side alone brings
/// the contract to an end. The other side, every judge and every member have gone; no allowance stands; the absent side
/// cannot even be paid. What the side left sends is its own notice; the rest anybody may send.
contract VulnA6Alone is V6Kit {
    uint256 internal rnd;
    uint256[2] internal pk;
    uint256 internal fresh;
    uint256 internal pool;
    uint256 internal waitFor; // the longest the side can be kept waiting, by the terms alone
    uint32 internal maxClaim;
    V6DenyToken internal tk;
    address internal router;
    uint256 internal seq;
    bytes32 internal headH;
    ContractTerms internal T;
    mapping(uint256 => uint256) internal hits;

    function setUp() public {
        setUpBase();
        tk = new V6DenyToken();
        tok = MockERC20(address(tk));
        router = address(new V6FirstRouter());
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd)));
        return rnd % n;
    }

    function _allow(address who, uint256 v) internal {
        tk.mint(who, v == 0 ? 0 : 1_000_000 ether);
        vm.prank(who);
        tk.approve(address(logic), v);
    }

    // ---- a contract of some shape

    function openExt() external {
        uint256 kind = _r(3); // a named judge; a guild; a guild whose router names the member
        Q memory q = defaultQuote(_r(2) == 0);
        q.offerWindow = 2 days;
        q.rulingWindow = uint32(_r(6) * 1 days);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = kind == 0 ? namedTerms(JUDGE_A, quote) : guildTerms(_guild(), WORD, quote);
        t.offer.period = uint32(1 days * (1 + _r(20)));
        t.offer.dueOffset = uint32(_r(3) * 4 days);
        t.offer.inAdvance = _r(2) == 0;
        t.offer.servingRowBy = uint8(_r(2));
        t.offer.notice = uint32(1 + _r(3));
        t.offer.responseWindow = uint32(_r(3) * 3 days);
        t.offer.followUpWindow = uint32(_r(3) * 3 days);
        t.offer.claimTypes[0].claimWindow = uint32(_r(3) * 10 days);
        t.offer.claimTypes[1].claimWindow = uint32(_r(3) * 10 days);
        T = t;
        maxClaim = uint32(_max(t.offer.claimTypes[0].claimWindow, t.offer.claimTypes[1].claimWindow));
        (headH, seq) = (t.offer.termsHash, 0);
        if (kind != 0) {
            pool = 1 + _r(4);
            _fill(pool);
            _engage(kind == 2 ? router : address(0));
        } else {
            pool = 1;
        }
        waitFor = uint256(q.offerWindow + q.rulingWindow + 1 days) * pool + t.offer.responseWindow + t.offer.followUpWindow + maxClaim
            + (uint256(t.offer.notice) + 4) * t.offer.period;
        _begin(t, quote, kind != 0);
    }

    function _max(uint256 a, uint256 b) internal pure returns (uint256) {
        return a > b ? a : b;
    }

    // ---- what anybody did before

    function _who(uint8 side) internal view returns (address) {
        return vm.addr(pk[side]);
    }

    function _try(address who, bytes memory data, uint256 k) internal {
        (bool ok,) = _send(who, data);
        if (ok) hits[k]++;
    }

    function _claimAct(string memory f, uint64 c, uint8 side) internal {
        _try(_who(side), abi.encodeWithSelector(bytes4(keccak256(bytes(string.concat(f, "(uint64,bytes)")))), c, ""), 100);
    }

    /// The seat's judge, by the key now in office (a member's key never moves here).
    function _judgeOf(uint64 seat) internal view returns (address) {
        return inst.seatOf(id, seat).judge;
    }

    /// The step an open claim waits for, by the side it waits for.
    function aimExt(uint256 k, uint8 side) external returns (uint256, uint8, uint64) {
        uint64 c = uint64(_r(_st().claims));
        uint8 step = _bn().claimOf(c).step;
        (uint8 claimant,,,,,) = _bn().typeOf(_bn().claimOf(c).ctype);
        if (step == 1) return (4, 1 - claimant, c);
        if (step == 2) return (5, claimant, c);
        return (k, side, c);
    }

    function partyExt() external {
        uint256 k = _r(9);
        uint8 side = uint8(_r(2));
        uint64 c = uint64(_r(2));
        if (_r(3) != 0 && _st().claims != 0) (k, side, c) = this.aimExt(k, side);
        if (k == 0) {
            _try(_who(1), abi.encodeCall(MiknahTerm.pay, (_st().settled)), k);
        } else if (k == 1) {
            tk.mint(address(inst), 150 ether);
            _try(STRANGER, abi.encodeCall(MiknahTerm.credit, (_st().settled)), k);
        } else if (k == 2) {
            _try(_who(side), _file(side, uint8(1 + _r(2))), k);
        } else if (k == 3) {
            _claimAct("respondPay", c, side);
        } else if (k == 4) {
            _claimAct("contest", c, side);
        } else if (k == 5) {
            _claimAct("followUp", c, side);
        } else if (k == 6) {
            uint256 v = _r(100) * 1 ether;
            bytes32 h = settleHash(c, v, MAX);
            _try(_who(side), abi.encodeCall(MiknahTerm.settle, (c, v, MAX, _word(pk[0], h), _word(pk[1], h))), k);
        } else if (k == 7) {
            if (_r(3) == 0) _try(_who(side), abi.encodeCall(MiknahTerm.terminate, (side, "")), k);
        } else {
            uint256 to = 0xF0000 + ++fresh;
            _allow(vm.addr(to), MAX);
            vm.prank(_who(side));
            sbook.declare(vm.addr(to));
            address old = _who(side);
            pk[side] = to;
            vm.prank(vm.addr(to));
            sbook.accede(old);
        }
    }

    function linkExt() external {
        Amendment memory a;
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice) = (headH, uint32(seq + 1), uint32(2 + _r(3)), (1 + _r(90)) * 1 ether, 1);
        a.items = new Item[](2);
        a.items[0] = Item(int256(1 + _r(20)) * 1 ether, 1, 0, 0);
        a.items[1] = Item(int256(_r(2) == 0 ? int256(3 ether) : -3 ether), 0, 0, uint64(vm.getBlockTimestamp() + _r(3) * 20 days));
        a.amendmentHash = keccak256(abi.encode("a6", seq + 1));
        bytes32 h = verifier.hashAmendment(a);
        (bool ok,) = _send(STRANGER, abi.encodeCall(MiknahTerm.register, (a, _word(pk[0], h), _word(pk[1], h))));
        if (ok) (headH, seq) = (a.amendmentHash, seq + 1);
    }

    /// A seat in dispute gets its ruling, one time in two.
    function ruleExt() external returns (bool) {
        uint256 n = _st().seats;
        for (uint64 i = 0; i < n; i++) {
            if (inst.seatOf(id, i).state == 1 && _r(2) == 0) {
                _try(_judgeOf(i), _rule(i, uint64(_r(3))), 23);
                return true;
            }
        }
        return false;
    }

    function otherExt() external {
        uint256 k = _r(7);
        MiknahStore.Status memory s = _st();
        if (s.seats == 0) k = 0;
        uint64 seat = s.seats == 0 ? 0 : uint64(s.seats - 1 - _r(s.seats));
        if (k < 2) {
            if (s.pendingDraw) {
                _next(_r(20) == 0 ? 300 : 1, 12);
                _try(STRANGER, _redraw(), 20);
            }
        } else if (k == 2) {
            _try(_judgeOf(uint64(s.seats - 1)), _accept(uint64(s.seats - 1)), 21);
        } else if (k == 3) {
            if (_r(3) == 0) _try(_judgeOf(seat), _resign(seat), 22);
        } else if (k == 4) {
            _try(_judgeOf(seat), _rule(seat, uint64(_r(3))), 23);
        } else if (k == 5) {
            _try(STRANGER, _advance(seat), 24);
        } else {
            _try(STRANGER, abi.encodeWithSignature("sweep(address,address)", _who(1), address(tok)), 25);
        }
    }

    // ---- one side alone

    function _step(uint8 side) internal {
        MiknahStore.Status memory s = _st();
        if (s.pendingDraw) {
            if (s.phase == 1 && vm.getBlockTimestamp() > s.drawDeadline && vm.getBlockNumber() > s.drawBlock + 1) {
                _must(STRANGER, _advance(0), "a draw nobody made ends the opening");
            } else {
                if (vm.getBlockNumber() <= s.drawBlock) _next(1, 12);
                _must(STRANGER, _redraw(), "a draw is anybody's");
            }
            return;
        }
        if (s.standing != 0 && inst.seatOf(id, s.standing - 1).accepted == 0) {
            _wait(inst.seatOf(id, s.standing - 1).windowEnd);
            _must(STRANGER, _advance(s.standing - 1), "a silent offer runs out");
            return;
        }
        for (uint64 i = 0; i < s.claims; i++) {
            if (_bn().claimOf(i).step < 4) return _claim(i);
        }
        if (!s.lastSet) {
            _must(_who(side), abi.encodeCall(MiknahTerm.terminate, (side, "")), "notice is one side's own");
            return;
        }
        _wait(uint256(s.tStop) + maxClaim);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "a release that is due is anybody's");
    }

    function _claim(uint64 i) internal {
        MiknahStore.Claim memory c = _bn().claimOf(i);
        if (c.step == 3 && c.seat != 0) {
            _wait(inst.seatOf(id, c.seat - 1).windowEnd);
            _must(STRANGER, _advance(c.seat - 1), "a judge's silence takes it out");
            return;
        }
        if (c.step == 1) _wait(c.respondBy);
        if (c.step == 2 && !_st().noJudge) _wait(c.followBy);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)), "a claim's clock is anybody's");
    }

    function _wait(uint256 t) internal {
        if (vm.getBlockTimestamp() <= t) vm.warp(t + 1);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _runAlone(uint8 side) internal {
        address absent = _who(1 - side);
        tk.deny(absent, true);
        tk.deny(SERVING_PAYOUT, side == 1);
        _allow(_who(0), 0);
        _allow(_who(1), 0);
        uint256 begun = vm.getBlockTimestamp();
        uint256 steps;
        while (_st().phase != 3) {
            _step(side);
            assertLt(++steps, 3 * pool + 12, "no end in sight");
        }
        assertLe(vm.getBlockTimestamp() - begun, waitFor, "longer than the terms allow");
        // the sums a link holds until their second, and then every unit is out or owed to an address that would not take it
        vm.warp(vm.getBlockTimestamp() + 61 days);
        for (uint256 i = 0; i < 40; i++) {
            (bool ok,) = _send(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (i)));
            if (!ok && i >= seq) break;
        }
        MiknahStore.Escrow memory e = _bn().escrow();
        assertEq(e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld, 0, "an ended contract holds no escrow");
        tk.deny(absent, false);
        tk.deny(SERVING_PAYOUT, false);
        address[4] memory ends = [_who(0), _who(1), SERVING_PAYOUT, absent];
        for (uint256 i = 0; i < 4; i++) {
            _must(STRANGER, abi.encodeWithSignature("sweep(address,address)", ends[i], address(tok)), "what waited is anybody's to send");
        }
        for (uint256 i = 0; i <= fresh; i++) {
            _must(STRANGER, abi.encodeWithSignature("sweep(address,address)", vm.addr(i == 0 ? SERVING_PK : 0xF0000 + i), address(tok)), "and where a former key was owed");
        }
        _must(STRANGER, abi.encodeWithSignature("sweep(address,address)", PAYING, address(tok)), "the first key of the paying side");
        uint256 judges;
        for (uint64 i = 0; i < _st().seats; i++) {
            address j = _judgeOf(i);
            (, uint256 c) = inst.accountOf(j, address(tok));
            if (c != 0) {
                judges += c;
                vm.prank(j, j);
                inst.withdraw(address(tok), j, j);
            }
        }
        assertEq(tk.balanceOf(address(inst)), 0, "the last unit is out");
    }

    function _play(uint256 seed, uint8 side) internal {
        rnd = seed;
        pk = [SERVING_PK, PAYING_PK];
        _allow(SERVING, MAX);
        _allow(PAYING, MAX);
        this.openExt();
        uint256 n = _r(40);
        for (uint256 i = 0; i < n; i++) {
            uint256 k = _r(12);
            if (k < 2) _next(1, _r(6) * 1 days);
            else if (k < 6) this.partyExt();
            else if (k < 7) this.linkExt();
            else if (!this.ruleExt()) this.otherExt();
        }
        MiknahStore.Status memory s = _st();
        hits[40 + s.phase]++;
        if (s.openClaims != 0) hits[50]++;
        if (s.pendingDraw) hits[51]++;
        if (s.noJudge) hits[52]++;
        if (s.phase == 2 && s.standing != 0 && inst.seatOf(id, s.standing - 1).accepted == 0) hits[53]++;
        _runAlone(side);
    }

    function testFuzz_c9_safe_oneSideAloneBringsItToAnEnd(uint256 seed) public {
        _play(seed, uint8(seed >> 255));
    }

    /// The same over a fixed set of plays, with a count of the states the side was left in, so that none of them is empty.
    function test_c9_safe_oneSideAlone_theStatesItWasLeftIn() public {
        for (uint256 g = 0; g < 160; g++) {
            uint256 snap = vm.snapshotState();
            _play(uint256(keccak256(abi.encode("a6 alone", g))), uint8(g & 1));
            uint256[8] memory h = [hits[41], hits[42], hits[43], hits[50], hits[51], hits[52], hits[53], hits[23]];
            vm.revertToStateAndDelete(snap);
            for (uint256 i = 0; i < 8; i++) {
                left[i] += h[i];
            }
        }
        for (uint256 i = 0; i < 8; i++) {
            emit log_named_uint("left so", left[i]);
            assertGt(left[i], 0, "a state no play reached");
        }
    }

    uint256[8] internal left;
}
