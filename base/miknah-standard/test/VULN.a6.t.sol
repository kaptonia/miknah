// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {V6Kit} from "./VULN.a6.kit.sol";
import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// A feed whose answer its owner sets; without one it fails.
contract V6Feed {
    int256 public price;
    uint256 public at;
    uint8 public dec;
    bool public dead;

    function set(int256 p, uint256 t, uint8 d, bool dead_) external {
        (price, at, dec, dead) = (p, t, d, dead_);
    }

    function decimals() external view returns (uint8) {
        require(!dead);
        return dec;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        require(!dead);
        return (1, price, 0, at, 1);
    }
}

/// A router that answers the bytes it was told to answer, whatever they are.
contract V6Saying {
    bytes public said;

    function say(bytes calldata b) external {
        said = b;
    }

    fallback() external {
        bytes memory b = said;
        assembly {
            return(add(b, 32), mload(b))
        }
    }
}

/// The surface of the opening, the seats and the draw, class by class.
contract VulnA6 is V6Kit {
    V6Feed internal ft;
    V6Feed internal fu;
    V6Feed internal unit;
    V6Saying internal router;

    function setUp() public {
        setUpBase();
        ft = new V6Feed();
        fu = new V6Feed();
        unit = new V6Feed();
        router = new V6Saying();
        fundBoth();
    }

    function _guildLive(uint256 n, address router_, bool auto_) internal returns (ContractTerms memory t) {
        _fill(n);
        _engage(router_);
        bytes memory quote = encodeQuote(defaultQuote(auto_));
        t = guildTerms(_guild(), WORD, quote);
        _begin(t, quote, true);
        _next(1, 12);
    }

    // ------------------------------------------------------------------ class 0

    function lifeExt() external {
        _must(STRANGER, _redraw(), "drawn");
        address j = inst.seatOf(id, 0).judge;
        _must(j, _accept(0), "accepted");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "period 0");
        _next(1, 41 days);
        _must(SERVING, _file(0, 2), "filed");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        _must(j, _resign(0), "the first judge leaves");
        _next(1, 12);
        _must(STRANGER, _redraw(), "drawn again");
        j = inst.seatOf(id, 2).judge;
        _must(j, _accept(2), "accepted again");
        _must(j, _rule(3, 1), "ruled");
        _next(1, 31 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "released");
    }

    function _worldTurns() internal {
        ft.set(1, 0, 0, true);
        fu.set(1, 0, 0, true);
        unit.set(1, 0, 36, true);
        vm.mockCallRevert(address(tok), abi.encodeWithSignature("decimals()"), "gone");
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (address(0xBAD), keccak256("another word"));
        bytes32 key = logic.PROXY_CODEHASH();
        vm.startPrank(_guild());
        pbook.engage(key, m, w, 0, uint64(vm.getBlockTimestamp() + 1), address(router));
        sbook.declare(address(0xBAD2));
        vm.stopPrank();
        vm.prank(address(0xBAD2));
        sbook.accede(_guild());
        vm.prank(address(0xBAD2));
        pbook.engage(key, m, w, 0, uint64(vm.getBlockTimestamp() + 9999 days), address(router));
    }

    /// Everything `init` took from outside (two prices and three `decimals`, the guild's record, the guild's key) is turned
    /// about right after it; the contract's whole course, fees and draws and all, comes to the same words and the same money.
    function test_c0_safe_nothingInitReadIsReadAgain() public {
        ft.set(2e8, vm.getBlockTimestamp(), 8, false);
        fu.set(3e18, vm.getBlockTimestamp(), 18, false);
        unit.set(0, 0, 6, false);
        _fill(5);
        _engage(address(0));
        Q memory q = defaultQuote(false);
        (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) = (address(unit), address(ft), address(fu), 1 days);
        (q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (1e6 + 1, 7e6, 90e6, 1000e6);
        bytes memory quote = encodeQuote(q);
        _begin(guildTerms(_guild(), WORD, quote), quote, true);
        // the unit at 3, the token at 2: ten million and one parts of six decimals, brought to eighteen
        assertEq(_bn().escrow().lf, 1.5000015 ether + 30 ether, "the fee by the prices of that second");
        _next(1, 12);
        uint256 snap = vm.snapshotState();
        this.lifeExt();
        bytes32 h = keccak256(abi.encode(_digestOf(inst, id), tok.balanceOf(SERVING), tok.balanceOf(PAYING), tok.balanceOf(SERVING_PAYOUT)));
        vm.revertToState(snap);
        _worldTurns();
        this.lifeExt();
        assertEq(keccak256(abi.encode(_digestOf(inst, id), tok.balanceOf(SERVING), tok.balanceOf(PAYING), tok.balanceOf(SERVING_PAYOUT))), h, "the world turned and the contract with it");
    }

    // ------------------------------------------------------------------ class 1 and 3: one pair of keys, two contracts

    Miknah[2] internal two;
    bytes32[2] internal ids;
    uint256 internal traceH;

    function actExt(uint256 which, uint256 w) external {
        (inst, id) = (two[which], ids[which]);
        uint256 k = w % 13;
        uint64 c = uint64((w >> 8) % 2);
        address who = (w >> 16) % 2 == 0 ? SERVING : PAYING;
        bytes memory d;
        if (k < 3) (who, d) = (PAYING, abi.encodeCall(MiknahTerm.pay, (_st().settled)));
        else if (k == 3) d = _file(who == SERVING ? 0 : 1, uint8(1 + (w >> 24) % 2));
        else if (k == 4) d = abi.encodeWithSignature("contest(uint64,bytes)", c, "");
        else if (k == 5) d = abi.encodeWithSignature("followUp(uint64,bytes)", c, "");
        else if (k == 6) d = abi.encodeWithSignature("respondPay(uint64,bytes)", c, "");
        else if (k == 7) (who, d) = (JUDGE_A, _rule(uint64(1 + c), uint64((w >> 24) % 3)));
        else if (k == 8) (who, d) = (JUDGE_A, abi.encodeCall(IGaleedVenue.withdraw, (address(tok), JUDGE_A, JUDGE_A)));
        else if (k == 9) d = abi.encodeWithSignature("sweep(address,address)", who, address(tok));
        else if (k == 10) d = _advance(1 + c);
        else if (k == 11) d = abi.encodeCall(MiknahTerm.release, ("", ""));
        else d = abi.encodeCall(MiknahTerm.terminate, (who == SERVING ? 0 : 1, ""));
        (bool ok, bytes memory r) = _send(who, d);
        traceH = uint256(keccak256(abi.encode(traceH, ok, bytes4(r))));
    }

    /// One course of `which` alone, or of both, by the same clock; what `watched` came to.
    function _course(uint256 seed, bool a, bool b, uint256 watched) internal returns (bytes32 h) {
        uint256 snap = vm.snapshotState();
        uint256[2] memory tr;
        for (uint256 i = 0; i < 30; i++) {
            uint256 w = uint256(keccak256(abi.encode(seed, i)));
            vm.warp(vm.getBlockTimestamp() + ((w >> 200) % 4) * ((w >> 210) % 12) * 1 days);
            for (uint256 k = 0; k < 2; k++) {
                if (k == 0 ? !a : !b) continue;
                traceH = tr[k];
                this.actExt(k, uint256(keccak256(abi.encode(w, k))));
                tr[k] = traceH;
            }
        }
        h = keccak256(abi.encode(tr[watched], _digestOf(two[watched], ids[watched]), tok.balanceOf(address(two[watched]))));
        vm.revertToStateAndDelete(snap);
    }

    /// Two contracts of the same two keys, the same funds, the same judge and the same token, their acts mixed on one clock:
    /// each goes exactly as it goes alone.
    function testFuzz_c3_safe_twoContractsOfOnePairNeverMeet(uint256 seed) public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        for (uint256 k = 0; k < 2; k++) {
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            if (k == 1) (t.offer.inAdvance, t.offer.servingRowBy, t.offer.servingPayout) = (true, 1, SERVING);
            _begin(t, quote, false);
            (two[k], ids[k]) = (inst, id);
        }
        assertEq(_course(seed, true, false, 0), _course(seed, true, true, 0), "the first, beside the second");
        assertEq(_course(seed, false, true, 1), _course(seed, true, true, 1), "the second, beside the first");
    }

    // ------------------------------------------------------------------ class 2

    /// x * y in two words, by the four products of their halves.
    function _mul(uint256 x, uint256 y) internal pure returns (uint256 hi, uint256 lo) {
        unchecked {
            uint256 h = type(uint128).max;
            uint256 ll = (x & h) * (y & h);
            uint256 lh = (x & h) * (y >> 128);
            uint256 hl = (x >> 128) * (y & h);
            uint256 mid = (ll >> 128) + (lh & h) + (hl & h);
            lo = (mid << 128) | (ll & h);
            hi = (x >> 128) * (y >> 128) + (lh >> 128) + (hl >> 128) + (mid >> 128);
        }
    }

    function _less(uint256 a, uint256 b, uint256 c, uint256 d) internal pure returns (bool) {
        (uint256 h1, uint256 l1) = _mul(a, b);
        (uint256 h2, uint256 l2) = _mul(c, d);
        return h1 < h2 || (h1 == h2 && l1 < l2);
    }

    uint256[4] internal xs;
    uint256 internal num;
    uint256 internal den;
    bool internal wide;

    function _times10(uint256 v, uint256 k) internal returns (uint256) {
        for (uint256 i = 0; i < k; i++) {
            if (v > MAX / 10) wide = true;
            unchecked {
                v *= 10;
            }
        }
        return v;
    }

    function _spread(uint256 w, uint256 top) internal pure returns (uint256) {
        uint256 k = w % 8;
        if (k == 0) return 0;
        if (k == 1) return top - (w >> 8) % 3;
        return (w >> 16) % top >> (w >> 8) % 256;
    }

    function priceExt(uint256 seed) external {
        uint256[7] memory w;
        for (uint256 i = 0; i < 7; i++) {
            w[i] = uint256(keccak256(abi.encode(seed, i)));
        }
        for (uint256 i = 0; i < 4; i++) {
            xs[i] = _spread(w[i], MAX);
        }
        uint256 pt = 1 + _spread(w[4], type(uint128).max - 1);
        uint256 pu = 1 + _spread(w[5], type(uint128).max - 1);
        uint8[4] memory d = [uint8(w[6] % 37), uint8((w[6] >> 8) % 37), uint8((w[6] >> 16) % 37), uint8((w[6] >> 24) % 37)];
        ft.set(int256(pt), vm.getBlockTimestamp(), d[0], false);
        fu.set(int256(pu), vm.getBlockTimestamp(), d[1], false);
        unit.set(0, 0, d[2], false);
        vm.mockCall(address(tok), abi.encodeWithSignature("decimals()"), abi.encode(uint256(d[3])));
        uint256 up = uint256(d[0]) + d[3];
        uint256 dn = uint256(d[1]) + d[2];
        num = _times10(pu, up > dn ? up - dn : 0);
        den = _times10(pt, dn > up ? dn - up : 0);
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.feedUnit) = (address(unit), address(ft), address(fu));
        (q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (xs[0], xs[1], xs[2], xs[3]);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        vm.prank(address(inst));
        MiknahVerifier.Checked memory c = verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
        assertFalse(c.quoteBad || c.stale || c.fault != 0, "the quote reads");
        if (c.deposit == 0) {
            assertTrue(c.overflow, "no amounts, and why");
            bool past = wide && xs[0] | xs[1] | xs[2] | xs[3] != 0;
            for (uint256 i = 0; i < 4 && !past; i++) {
                past = _less(MAX, den, xs[i], num);
            }
            assertTrue(past, "an amount within the word was refused");
            return;
        }
        assertTrue(!wide || xs[0] | xs[1] | xs[2] | xs[3] == 0, "a price past the word was used");
        _ceil(xs[0], c.feeFixed);
        _ceil(xs[1], c.feeMin);
        _ceil(xs[2], c.feeMax);
        _ceil(xs[3], c.cap);
    }

    /// y = ceil(x * num / den), by what the word means: y * den is no less than x * num and (y - 1) * den is less.
    function _ceil(uint256 x, uint256 y) internal view {
        if (x == 0) return assertEq(y, 0, "nothing stays nothing");
        assertGt(y, 0, "something never becomes nothing");
        assertFalse(_less(y, den, x, num), "rounded down");
        assertTrue(_less(y - 1, den, x, num), "rounded up by more than one");
    }

    function testFuzz_c2_safe_aPriceIsBroughtOverByItsCeiling(uint256 seed) public {
        this.priceExt(seed);
    }

    // ------------------------------------------------------------------ class 3

    function _handOver(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    /// A seat is offered to a record, not to a key: whoever holds the record at the call takes it, leaves it, rules and is
    /// paid; the key that handed it on does none of these at any step.
    function test_c3_safe_aSeatIsItsJudgesRecord() public {
        _guildLive(3, address(0), false);
        _must(STRANGER, _redraw(), "drawn");
        address k0 = inst.seatOf(id, 0).judge;
        (address k1, address k2, address k3) = (address(0x7001), address(0x7002), address(0x7003));
        _handOver(k0, k1);
        _not(k0, _accept(0), MiknahStore.NotDirect.selector, "a former key takes no offer");
        _must(k1, _accept(0), "the record takes it");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "period 0");
        _next(1, 31 days);
        _must(SERVING, _file(0, 1), "filed");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        _handOver(k1, k2);
        _not(k1, _rule(1, 1), MiknahStore.NotDirect.selector, "nor rules");
        _not(k1, _resign(0), MiknahStore.NotDirect.selector, "nor leaves");
        assertEq(inst.seatOf(id, 0).judge, k0, "the seat names the address drawn");
        _must(k2, _rule(1, 1), "the record rules");
        _handOver(k2, k3);
        bytes memory w = abi.encodeCall(IGaleedVenue.withdraw, (address(tok), k0, k3));
        _not(k0, w, MiknahStore.NotCurrent.selector, "nor is paid");
        _not(k2, w, MiknahStore.NotCurrent.selector, "nor is paid");
        _must(k3, w, "the record is paid");
        assertEq(tok.balanceOf(k3), 1 ether + 1 ether + 10 ether, "the period's fee, the fee over the period written off, and the ruling's");
    }

    // ------------------------------------------------------------------ class 4

    /// What the call leaves behind on a copy of the state: the contract's words, its money and the logs.
    function leavesExt(address who, bytes calldata data) external returns (bytes32 h) {
        uint256 snap = vm.snapshotState();
        vm.recordLogs();
        _must(who, data, "the call is taken");
        h = this.logsExt();
        h = keccak256(abi.encode(h, _digestOf(inst, id), tok.balanceOf(address(inst))));
        vm.revertToStateAndDelete(snap);
    }

    function _both(address who, bytes memory data, string memory why) internal {
        bytes32 plain = this.leavesExt(who, data);
        assertEq(this.leavesExt(who, abi.encodePacked(hex"ffffffff", data)), plain, why);
        _must(who, data, why);
    }

    function logsExt() external returns (bytes32 h) {
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            h = keccak256(abi.encode(h, l[i].emitter, l[i].topics, l[i].data));
        }
    }

    /// The four members of the bench module that write, asked for by their name and under the views' prefix: the same words, the
    /// same money, the same logs.
    function test_c4_safe_thePrefixIsTheMember_whereItWrites() public {
        _guildLive(4, address(0), true);
        _must(STRANGER, _redraw(), "drawn");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "period 0");
        _next(1, 31 days);
        _both(STRANGER, abi.encodeWithSignature("sweep(address,address)", PAYING, address(tok)), "sweep");
        _must(SERVING, _file(0, 1), "filed");
        _must(PAYING, _file(1, 1), "filed");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        address j = inst.seatOf(id, 0).judge;
        _both(j, _rule(1, 1), "rule");
        _next(1, 8 days);
        _both(STRANGER, _advance(2), "advance");
        _both(j, _resign(0), "resign");
        _not(STRANGER, abi.encodePacked(hex"ffffffff", _accept(0)), bytes4(0), "accept is no member of the module");
    }

    // ------------------------------------------------------------------ class 5

    function _answer(bytes memory said, address want) internal {
        uint256 snap = vm.snapshotState();
        router.say(said);
        _must(STRANGER, _redraw(), "a draw is made whatever the router says");
        MiknahStore.Status memory s = _st();
        if (want == address(0)) {
            assertTrue(s.noJudge && s.standing == 0 && s.lastSet, "nobody was seated");
        } else {
            assertEq(inst.seatOf(id, s.standing - 1).judge, want, "the member it named");
            assertTrue(!s.noJudge && !s.pendingDraw, "and the contract goes on");
        }
        vm.revertToStateAndDelete(snap);
    }

    /// Three hundred places with a hole, repeats, the two sides' keys and an older address of one of them among them; the
    /// router answers every index there is and those past the end, then words of every other length. A place of the pool not yet
    /// drawn seats its member; every other answer seats nobody.
    function test_c5_safe_whateverARouterAnswers() public {
        _handOver(address(0x7100), PAYING);
        _fill(300);
        (mem[0], mem[1], mem[255], mem[256], mem[257], mem[299]) = (address(0), SERVING, PAYING, address(0x7100), mem[2], mem[254]);
        _engage(address(router));
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(guildTerms(_guild(), WORD, quote), quote, true);
        _next(1, 12);
        router.say(abi.encode(uint256(298)));
        _must(STRANGER, _redraw(), "the first draw");
        _must(inst.seatOf(id, 0).judge, _resign(0), "and its judge leaves");
        _next(1, 12);
        uint256[19] memory at = [uint256(0), 1, 2, 3, 100, 253, 254, 255, 256, 257, 258, 297, 298, 299, 300, 556, 1 << 64, (1 << 255) + 2, MAX];
        for (uint256 i = 0; i < at.length; i++) {
            uint256 x = at[i];
            bool out = x == 0 || x == 1 || x == 255 || x == 256 || x == 298 || x > 299;
            _answer(abi.encode(x), out ? address(0) : mem[x]);
        }
        _answer("", address(0));
        _answer(hex"02", address(0));
        _answer(new bytes(31), address(0));
        _answer(abi.encode(uint256(2), uint256(2)), address(0));
        _answer(abi.encodePacked(uint256(2), uint8(0)), address(0));
        _answer(new bytes(200_000), address(0));
    }

    /// The pool's last place lies in the panel's second word. Every draw is the one section 4 writes, worked out here over a list;
    /// each place is drawn once; when none is left the contract has no judge.
    function test_c5_safe_aPoolAcrossTwoWordsIsDrawnToItsLast() public {
        _fill(300);
        for (uint256 i = 0; i < 300; i++) {
            if (i != 3 && i != 255 && i != 256 && i != 257 && i != 299) mem[i] = i % 2 == 0 ? address(0) : SERVING;
        }
        _engage(address(0));
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(guildTerms(_guild(), WORD, quote), quote, true);
        address[] memory left = new address[](5);
        (left[0], left[1], left[2], left[3], left[4]) = (mem[3], mem[255], mem[256], mem[257], mem[299]);
        for (uint64 seat = 0; seat < 5; seat++) {
            bytes32 seed = blockhash(_st().drawBlock);
            _next(1, 12);
            seed = blockhash(_st().drawBlock);
            assertTrue(seed != 0, "the chain serves the hash");
            uint256 n = 5 - seat;
            uint256 p = uint256(keccak256(abi.encodePacked(id, seed, seat))) % n;
            address want = left[p];
            for (uint256 i = p; i + 1 < n; i++) {
                left[i] = left[i + 1];
            }
            _must(STRANGER, _redraw(), "drawn");
            assertEq(inst.seatOf(id, seat).judge, want, "the member the section names");
            _must(want, _resign(seat), "leaves");
        }
        _next(1, 12);
        _must(STRANGER, _redraw(), "nobody is left");
        assertTrue(_st().noJudge, "and the contract has no judge");
    }

    // ------------------------------------------------------------------ class 6

    /// Four roads to a contract that never began, on each of which one side's fund will not take its money: the other side has
    /// its own at once, and what the first is owed waits for it.
    function test_c6_safe_aVoidPaysEachSideByItself() public {
        for (uint256 road = 0; road < 4; road++) {
            for (uint256 side = 0; side < 2; side++) {
                uint256 snap = vm.snapshotState();
                (uint256 a, uint256 b) = (tok.balanceOf(SERVING), tok.balanceOf(PAYING));
                bool guild = road > 1;
                if (guild) {
                    _fill(1);
                    if (road == 3) mem[0] = address(0x7200);
                    _engage(road == 3 ? address(router) : address(0));
                }
                bytes memory quote = encodeQuote(defaultQuote(false));
                _begin(guild ? guildTerms(_guild(), WORD, quote) : namedTerms(JUDGE_A, quote), quote, guild);
                address shut = side == 0 ? SERVING : PAYING;
                vm.mockCallRevert(address(tok), abi.encodeWithSignature("transfer(address,uint256)", shut), "shut");
                if (road == 0) {
                    _must(JUDGE_A, _resign(0), "declined");
                } else if (road == 1) {
                    _next(1, 3 days + 1);
                    _must(STRANGER, _advance(0), "silent");
                } else if (road == 2) {
                    _next(257, 12);
                    _must(STRANGER, _redraw(), "the seed is gone");
                } else {
                    _next(1, 12);
                    _must(STRANGER, _redraw(), "the router names nobody");
                }
                assertTrue(_st().phase == 3 && _st().terminal == 2, "void");
                assertEq(side == 0 ? tok.balanceOf(PAYING) : tok.balanceOf(SERVING), side == 0 ? b : a, "the other side is whole");
                assertEq(inst.owed(shut, address(tok)), tok.balanceOf(address(inst)), "what is left is owed to this one");
                vm.clearMockedCalls();
                _must(STRANGER, abi.encodeWithSignature("sweep(address,address)", shut, address(tok)), "swept");
                assertTrue(tok.balanceOf(SERVING) == a && tok.balanceOf(PAYING) == b, "both are whole");
                vm.revertToStateAndDelete(snap);
            }
        }
    }

    function _sweep(address who) internal view returns (bytes memory) {
        return abi.encodeWithSignature("sweep(address,address)", who, address(tok));
    }

    /// Where each part goes at the end, on a contract whose paying side brought both rows: the fee of one row to the serving side's
    /// payout; what the serving side had to add to that row from its own fund, and the bond, back to that fund; and what somebody left
    /// lying in the instance stays there while the contract lives, for the dues, and goes to the paying side's fund after it.
    function test_c6_safe_eachPartGoesHome() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote, false);
        uint256 s0 = tok.balanceOf(SERVING);
        _next(1, 4 * uint256(PERIOD));
        _must(SERVING, _file(0, 2), "five periods and the notice");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        assertEq(s0 - tok.balanceOf(SERVING), 30 ether, "a fee of sixty, thirty of it from its own fund");
        tok.mint(address(inst), 7 ether);
        _must(STRANGER, _sweep(PAYING), "a sweep");
        assertEq(tok.balanceOf(address(inst)) - _bn().escrow().unpaid, 300 ether + 3 ether + 50 ether + 120 ether + 7 ether, "what lies loose is not swept");
        _must(JUDGE_A, _rule(1, 0), "nothing awarded, at the claimant's cost or the respondent's as the rung says");
        // rung 0 bears its fee on the claimant: sixty to the judge, the respondent's sixty back in its row
        _next(1, 31 days);
        uint256 p0 = tok.balanceOf(PAYING);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "released");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 0, "the row went to the judge");
        assertEq(tok.balanceOf(SERVING), s0 + 50 ether - 30 ether, "the bond");
        assertEq(tok.balanceOf(PAYING) - p0, 300 ether + 60 ether, "the deposit and its own row, the reserve having paid the judge's standing by");
        _must(STRANGER, _sweep(PAYING), "a sweep");
        assertEq(tok.balanceOf(PAYING) - p0, 367 ether, "and what lay loose");
    }

    /// The same where the ruling's fee is the other side's: the row comes back whole and is cut where the two sides' money meets.
    function test_c6_safe_theServingRowIsCutWhereTheMoneyMeets() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote, false);
        uint256 s0 = tok.balanceOf(SERVING);
        _next(1, 4 * uint256(PERIOD));
        _must(SERVING, _file(0, 2), "filed");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        _must(JUDGE_A, _rule(1, 1), "the dues, at the respondent's cost");
        _next(1, 31 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "released");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether + 30 ether, "the deposit, as far as it reached, and the row the other side brought");
        assertEq(tok.balanceOf(SERVING), s0 + 50 ether, "its own thirty and the bond");
    }

    // ------------------------------------------------------------------ class 7

    function _openWith(uint32 offerWindow, bool guild) internal {
        Q memory q = defaultQuote(false);
        q.offerWindow = offerWindow;
        bytes memory quote = encodeQuote(q);
        _begin(guild ? guildTerms(_guild(), WORD, quote) : namedTerms(JUDGE_A, quote), quote, guild);
    }

    /// The clocks of an opening at their ends: an offer window of nothing, and of all 32 bits; the draw's deadline second and the
    /// one after it, in the block after the arming and in the one after that; the third seat.
    function test_c7_safe_theOpeningsClocks() public {
        uint256 snap = vm.snapshotState();
        _openWith(0, false);
        _not(STRANGER, _accept(0), MiknahStore.NotDirect.selector, "not a stranger's");
        uint256 inner = vm.snapshotState();
        _must(JUDGE_A, _accept(0), "a window of nothing still holds its own second");
        vm.revertToState(inner);
        _must(STRANGER, _advance(0), "nothing due yet");
        assertEq(_st().phase, 1, "still open");
        _next(1, 1);
        _not(JUDGE_A, _accept(0), MiknahStore.WindowClosed.selector, "and no other");
        _must(STRANGER, _advance(0), "void");
        assertEq(_st().phase, 3, "void");
        vm.revertToState(snap);

        _openWith(type(uint32).max, false);
        _next(1, type(uint32).max);
        _must(STRANGER, _advance(0), "nothing due");
        inner = vm.snapshotState();
        _must(JUDGE_A, _accept(0), "the last second of the longest window");
        assertEq(_st().t0, vm.getBlockTimestamp(), "the first period begins there");
        vm.revertToState(inner);
        _next(1, 1);
        _not(JUDGE_A, _accept(0), MiknahStore.WindowClosed.selector, "past it");
        vm.revertToState(snap);

        _fill(4);
        _engage(address(0));
        _openWith(0, true);
        _not(STRANGER, _redraw(), MiknahVerifier.DrawPending.selector, "not in the arming block");
        _next(1, 1000);
        _must(STRANGER, _advance(0), "the block after the arming is the draw's own, however late");
        assertEq(_st().phase, 1, "still open");
        inner = vm.snapshotState();
        _must(STRANGER, _redraw(), "drawn past its deadline");
        assertEq(_st().seats, 1, "one seat");
        vm.revertToState(inner);
        _next(1, 0);
        _not(STRANGER, _redraw(), MiknahStore.NotPendingDraw.selector, "one block more and the deadline holds");
        _must(STRANGER, _advance(0), "void");
        assertEq(_st().phase, 3, "void");
        vm.revertToState(snap);

        _fill(4);
        _engage(address(0));
        _openWith(100, true);
        _next(5, 100);
        _must(STRANGER, _advance(7), "the deadline's own second");
        assertEq(_st().phase, 1, "still open");
        for (uint64 k = 0; k < 3; k++) {
            _must(STRANGER, _redraw(), "drawn");
            _must(inst.seatOf(id, k).judge, _resign(k), "declined");
            assertEq(_st().phase, k == 2 ? 3 : 1, "three seats and no more");
            _next(1, 12);
        }
        vm.revertToState(snap);
    }

    /// A guild that records a second panel has not withdrawn the first (galeed.venue/1 section 4: a later record retires nothing):
    /// where the second runs out first, the first is the latest unexpired one again. A guild that declined the contract by recording
    /// another word is drawn from all the same, once that record's life is over, and so is the member it had meanwhile dropped.
    function test_c7_I_anOlderPanelComesBackWhenTheNewerRunsOut() public {
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 t0_ = uint64(vm.getBlockTimestamp());
        _fill(1);
        vm.prank(_guild());
        pbook.engage(key, mem, words, 0, t0_ + 365 days, address(0));
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(_guild(), WORD, quote);
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (_member(7), keccak256("another word"));
        vm.prank(_guild());
        pbook.engage(key, m, w, 0, t0_ + 7 days, address(0));
        inst = deployProxy(t);
        bytes memory old = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), mem, words));
        _not(STRANGER, old, MiknahVerifier.NoPanel.selector, "a record is read from the block after it");
        _next(1, 0);
        _not(STRANGER, old, MiknahVerifier.PanelMismatch.selector, "the second is the latest");
        _next(1, 7 days);
        _not(STRANGER, old, MiknahVerifier.PanelMismatch.selector, "to its last second");
        _next(1, 1);
        _must(STRANGER, old, "and then the first is");
        (id,) = contractIdOf(t);
        _next(1, 12);
        _must(STRANGER, _redraw(), "drawn");
        assertEq(inst.seatOf(id, 0).judge, _member(0), "the member the guild had dropped sits");
    }

    /// How long a followed-up claim can wait on the guild track where the quote carries no consent: each member of the pool can take
    /// the last second of its offer and then the whole ruling window, so that the wait is the pool times the two windows together.
    function test_c7_I_aSilentMemberHoldsTheClaimForBothWindows() public {
        _guildLive(3, address(0), false);
        _must(STRANGER, _redraw(), "drawn");
        _must(inst.seatOf(id, 0).judge, _accept(0), "accepted");
        _next(1, 1 days);
        _must(SERVING, _file(0, 1), "filed");
        _must(PAYING, abi.encodeWithSignature("contest(uint64,bytes)", 0, ""), "contested");
        _must(SERVING, abi.encodeWithSignature("followUp(uint64,bytes)", 0, ""), "followed up");
        uint256 from = vm.getBlockTimestamp();
        for (uint256 k = 0; k < 3; k++) {
            uint64 seat = uint64(_st().seats - 1);
            assertEq(inst.seatOf(id, seat).state, 1, "the claim's seat waits for its ruling");
            vm.warp(inst.seatOf(id, seat).windowEnd + 1);
            _must(STRANGER, _advance(seat), "nothing said");
            vm.roll(vm.getBlockNumber() + 1);
            _must(STRANGER, _redraw(), "the next draw");
            if (k == 2) break;
            vm.warp(inst.seatOf(id, seat + 1).windowEnd);
            _must(inst.seatOf(id, seat + 1).judge, _accept(seat + 1), "taken at the last second");
        }
        assertTrue(_st().noJudge, "the pool is empty");
        assertEq(vm.getBlockTimestamp() - from, 3 * 14 days + 2 * 3 days + 3, "three ruling windows and two offer windows");
    }

    // ------------------------------------------------------------------ class 8

    /// A contract that never began has spent its words: neither the offer, whatever is changed beside it, nor the receipt opens
    /// anything again, and the seat it had answers nobody.
    function test_c8_safe_aVoidContractLeavesNoWordToUse() public {
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes memory sg = servingSig(t);
        bytes memory sp = payingSig(t);
        _begin(t, quote, false);
        _must(JUDGE_A, _resign(0), "declined");
        bytes memory again = abi.encodeCall(Miknah.init, (t, quote, sg, sp, new address[](0), new bytes32[](0)));
        _not(STRANGER, again, MiknahStore.AlreadyInitialized.selector, "the same contract");
        _not(JUDGE_A, _accept(0), MiknahStore.NotOpen.selector, "its seat");
        _not(JUDGE_A, _resign(0), MiknahStore.NotOpen.selector, "its seat");
        _not(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), MiknahStore.WrongPhase.selector, "its dues");
        _not(STRANGER, abi.encodeCall(IGaleedVenue.commit, (id, 0)), MiknahStore.NotOpen.selector, "its record");
        // the same offer under another paying fund, which its holder binds: another contract, another address
        t.payingFund = STRANGER;
        inst = deployProxy(t);
        again = abi.encodeCall(Miknah.init, (t, quote, sg, "", new address[](0), new bytes32[](0)));
        _not(PAYING, again, MiknahStore.FundUnbound.selector, "a fund that has not bound itself pays for nobody");
        vm.prank(STRANGER);
        logic.acceptFunding(PAYING);
        again = abi.encodeCall(Miknah.init, (t, quote, sg, sp, new address[](0), new bytes32[](0)));
        _not(PAYING, again, MiknahVerifier.BadPayingSig.selector, "the receipt was for the other");
        again = abi.encodeCall(Miknah.init, (t, quote, sg, "", new address[](0), new bytes32[](0)));
        _not(PAYING, again, MiknahStore.OfferTaken.selector, "the offer is spent");
        // and on the other chain the same words open nothing
        vm.chainId(11155111);
        _not(PAYING, again, MiknahVerifier.BadServingSig.selector, "nor elsewhere");
    }

    // ------------------------------------------------------------------ class 9

    function _cost(address who, bytes memory data, string memory why) internal {
        vm.cool(address(inst));
        vm.cool(address(tok));
        uint256 g = gasleft();
        _must(who, data, why);
        g -= gasleft();
        emit log_named_uint(why, g);
        assertGt(g, 1_900_000, "both funds burned what they were given");
        assertLt(g, 1 << 22, why);
    }

    /// Every road out of an opening, with both funds burning the gas their payment is given: each stays under a quarter of one
    /// transaction's limit, whoever sends it.
    function test_c9_safe_noFundHoldsAnOpeningShut() public {
        (bytes memory burn, address f) = (hex"5b600056", address(0x7300));
        vm.etch(f, burn);
        vm.mockFunction(address(tok), f, abi.encodeWithSignature("transfer(address,uint256)"));
        uint256 snap = vm.snapshotState();
        _openWith(1 days, false);
        _cost(JUDGE_A, _resign(0), "a judge declines");
        vm.revertToState(snap);
        _openWith(1 days, false);
        _next(1, 2 days);
        _cost(STRANGER, _advance(0), "an offer runs out");
        vm.revertToState(snap);
        _fill(300);
        _engage(address(0));
        _openWith(1 days, true);
        _next(2, 2 days);
        _cost(STRANGER, _advance(0), "a draw nobody made");
        vm.revertToState(snap);
        _fill(300);
        _engage(address(0));
        _openWith(1 days, true);
        _next(257, 12);
        _cost(STRANGER, _redraw(), "a draw whose seed is gone");
        vm.revertToState(snap);
    }
}
