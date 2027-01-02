// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V4Base} from "./VULN.a4.t.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A4, class 9: every act of a contract grown as far as two sides, a guild and the clock can
// grow it (sixteen claim types, all filed; sixteen items on periods of their own; a period of twelve seconds and one
// step of the dues in each of 2^25 of them, some twelve years of a link in every block; an address that burns all
// it is handed at every end a push goes to), each measured cold as one transaction against EIP-7825's 2^24.
// =====================================================================================================

/// A token under which the addresses named burn whatever a push hands them.
contract V4Burner {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public burns;

    function setBurns(address who, bool on) external {
        burns[who] = on;
    }

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        if (burns[to]) while (true) {}
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        allowance[f][msg.sender] -= v;
        balanceOf[f] -= v;
        balanceOf[to] += v;
        return true;
    }
}

contract VULNa4Gas is V4Base {
    uint256 internal constant TX_CAP = 16_777_216;
    uint256 internal constant LONG = 1 << 25;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000004);

    V4Burner internal vt;
    Miknah internal inst;
    bytes32 internal id;
    address[] internal members;
    bytes32[] internal words;
    uint256 internal t0;
    bool internal long_;
    uint256 internal turn;
    string[] internal names;
    uint256[] internal costs;
    bytes32 internal answers;

    function setUp() public {
        setUpBase();
        vt = new V4Burner();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            vt.mint(who[i], 1e36);
            vm.prank(who[i]);
            vt.approve(address(logic), MAX);
        }
        for (uint160 k = 1; k <= 3; k++) {
            members.push(address((uint160(0x70) << 152) + k));
            words.push(WORD);
        }
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(T, members, words, 0, type(uint64).max, address(0));
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _types16() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](16);
        for (uint256 i = 0; i < 16; i++) {
            Rung[] memory l = new Rung[](2);
            l[0] = rung(0, 0, 0, 0, 0, 0, 0);
            l[1] = i < 8 ? rung(10000, 10000, 2, 5000, 0, 1, 1) : rung(0, 0, 1, 10000, 10000, 1, 0);
            cts[i] = ClaimType(i < 8 ? 0 : 1, 30 days, keccak256(abi.encode("class", i)), 1, l);
        }
    }

    function openExt() external {
        Q memory q = defaultQuote(false);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        t.offer.token = address(vt);
        (t.offer.period, t.offer.dueOffset, t.offer.depositPeriods, t.offer.inAdvance) = (12, 0, 1, true);
        t.offer.claimTypes = _types16();
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        _seatNext(false);
        t0 = _bench(inst).status().t0;
        // sixteen items on periods of their own
        Amendment memory a = _link(TERMS, 1, 0, 0);
        a.items = new Item[](16);
        for (uint256 i = 0; i < 16; i++) a.items[i] = Item(int256(1 + i), 2, uint32(1 days + i), 0);
        a.depositPeriods = 100;
        _must(STRANGER, inst, _registerData(inst, a), "sixteen items");
        vt.setBurns(SERVING_PAYOUT, true);
        vt.setBurns(SERVING, true);
        vt.setBurns(PAYING, true);
    }

    function _seatNext(bool measured) internal {
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory data = abi.encodeCall(Miknah.redraw, (members, words));
        if (measured) _cost("redraw, sixteen claims open", STRANGER, data);
        else _must(STRANGER, inst, data, "draw");
        uint64 seat = uint64(_bench(inst).status().seats) - 1;
        data = abi.encodeCall(IGaleedVenue.accept, (id, seat));
        address j = inst.seatOf(id, seat).judge;
        if (measured) _cost("accept, sixteen claims open", j, data);
        else _must(j, inst, data, "accept");
    }

    // ---- a chain of 2^25 steps, one a period, every one at the same dues: only what a search for `n` reads is written

    function _lay(uint256 n) internal {
        if (!long_) return;
        (uint256 i, uint256 j) = (0, LONG);
        while (j - i > 1) {
            uint256 mid = (i + j) / 2;
            vm.store(address(inst), _at(S_STEPS, mid, 0), bytes32(mid));
            if (mid <= n) i = mid;
            else j = mid;
        }
        vm.store(address(inst), _at(S_STEPS, i, 1), bytes32(uint256(100 ether)));
        if (i != 0) vm.store(address(inst), _at(S_SUMS, i - 1, 0), bytes32(i * 100 ether));
        vm.store(address(inst), bytes32(S_STEPS), bytes32(LONG));
        vm.store(address(inst), bytes32(S_SUMS), bytes32(LONG - 1));
    }

    function _cold() internal {
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(vt));
        vm.cool(SUCCESSION);
    }

    function _intrinsic(bytes memory data) internal pure returns (uint256 g) {
        g = 21_000;
        for (uint256 i = 0; i < data.length; i++) g += data[i] == 0 ? 4 : 16;
    }

    function _cost(string memory name, address who, bytes memory data) internal {
        _cold();
        uint256 g = _intrinsic(data);
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (bool ok, bytes memory r) = address(inst).call{gas: TX_CAP - g}(data);
        g += g0 - gasleft();
        assertTrue(ok, name);
        answers = keccak256(abi.encode(answers, name, r, _bench(inst).escrow(), _bench(inst).status()));
        _note(name, g);
    }

    function _note(string memory name, uint256 g) internal {
        assertLt(g, TX_CAP, name);
        if (names.length == turn) {
            names.push(name);
            costs.push(g);
            emit log_named_uint(name, g);
        } else {
            assertEq(names[turn], name);
            emit log_named_uint(name, g);
            assertLt(g, costs[turn] + 400_000, "what 2^25 steps add is a search");
        }
        turn++;
    }

    function _try(string memory name, address who, bytes memory data) internal {
        uint256 snap = vm.snapshotState();
        _cold();
        uint256 g = _intrinsic(data);
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (bool ok, bytes memory r) = address(inst).call{gas: TX_CAP - g}(data);
        g += g0 - gasleft();
        bytes32 h = keccak256(abi.encode(r, _bench(inst).escrow(), _bench(inst).status()));
        vm.revertToStateAndDelete(snap);
        assertTrue(ok, name);
        answers = keccak256(abi.encode(answers, h));
        _note(name, g);
    }

    function _filing(uint8 first) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](8);
        uint8[] memory rg = new uint8[](8);
        for (uint8 i = 0; i < 8; i++) (ty[i], rg[i]) = (first + i, 1);
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](8)));
    }

    function _entry() internal pure returns (bytes memory e) {
        e = new bytes(2000);
        for (uint256 i = 0; i < 2000; i++) e[i] = bytes1(uint8(33 + i % 90));
    }

    function _claims(string memory first, bytes4 sel, bool byClaimant) internal {
        for (uint64 i = 0; i < 16; i++) {
            address who = (i < 8) == byClaimant ? SERVING : PAYING;
            bytes memory data = abi.encodeWithSelector(sel, i, "");
            if (i == 0) _cost(first, who, data);
            else _must(who, inst, data, first);
        }
    }

    function duesExt() external {
        _lay(0);
        _lay(1);
        _lay(2);
        _cost("pay", PAYING, abi.encodeCall(MiknahTerm.pay, (0)));
        vm.warp(t0 + 12);
        vt.mint(address(inst), 102 ether);
        _cost("credit", STRANGER, abi.encodeCall(MiknahTerm.credit, (1)));
        vm.warp(t0 + LONG * 12);
        _lay(LONG);
        _lay(LONG + 1);
        _lay(LONG + 2);
        _try("terminate", SERVING, abi.encodeCall(MiknahTerm.terminate, (0, "")));
        _try("a link", STRANGER, _registerData(inst, _next()));
        _try("release, both sides", SERVING, abi.encodeCall(MiknahTerm.release, ("", _releaseSig())));
        _cost("fileClaim, eight of the serving side's", SERVING, _filing(0));
        _cost("fileClaim, eight of the paying side's", PAYING, _filing(8));
        assertEq(_bench(inst).status().lastPeriod, LONG);
        answers = keccak256(abi.encode(answers, _bench(inst).claimOf(0), _bench(inst).claimOf(9)));
    }

    function _next() internal view returns (Amendment memory a) {
        (bytes32 h, uint32 s,,,) = _bench(inst).head();
        a = _link(h, s + 1, 100 ether, 99 ether);
        a.depositPeriods = 90;
    }

    function _releaseSig() internal view returns (bytes memory) {
        return sign(PAYING_PK, verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
    }

    function claimsExt() external {
        _try("respondPay", PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        _claims("contest", MiknahTerm.contest.selector, false);
        _claims("followUp", MiknahTerm.followUp.selector, true);
        bytes32 h = verifier.digest(address(inst), settleHash(0, 5 ether, type(uint64).max));
        _try("settle", SERVING, abi.encodeCall(MiknahTerm.settle, (0, 5 ether, type(uint64).max, "", sign(PAYING_PK, h))));
    }

    function benchExt() external {
        address j = inst.seatOf(id, 0).judge;
        bytes memory e = _entry();
        uint64 s = _bench(inst).claimOf(0).seat - 1;
        uint64 p = _bench(inst).claimOf(15).seat - 1;
        _try("outcomeOf", j, abi.encodeCall(IGaleedVenue.outcomeOf, (id, s, 1, "")));
        _try("rule, nothing", j, abi.encodeCall(IGaleedVenue.rule, (id, s, sha256(e), 0, e, "")));
        _try("rule, the rung filed", j, abi.encodeCall(IGaleedVenue.rule, (id, s, sha256(e), 1, e, "")));
        _try("rule, the paying side's claim", j, abi.encodeCall(IGaleedVenue.rule, (id, p, sha256(e), 1, e, "")));
        _try("resign, sixteen claims open", j, abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(e), e)));
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        _cost("advance, a ruling window run out", STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, s)));
        _seatNext(true);
        // the other two leave, and the pool is empty
        for (uint256 k = 0; k < 2; k++) {
            uint64 standing_ = _bench(inst).status().standing - 1;
            j = inst.seatOf(id, standing_).judge;
            _must(j, inst, abi.encodeCall(IGaleedVenue.resign, (id, standing_, sha256(e), e)), "resign");
            if (k == 0) _seatNext(false);
        }
        vm.roll(vm.getBlockNumber() + 1);
        _cost("redraw, nobody left", STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
    }

    function goneExt() external {
        assertTrue(_bench(inst).status().noJudge);
        _try("no judge: sweep", STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(vt))));
        _cost("no judge: a claim at its default rung", STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        for (uint64 i = 1; i < 16; i++) _must(STRANGER, inst, abi.encodeCall(MiknahTerm.advanceClaim, (i)), "default");
        _cost("no judge: release", STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
    }

    function _life(bool l) internal returns (bytes32) {
        (long_, turn, answers) = (l, 0, 0);
        this.openExt();
        this.duesExt();
        this.claimsExt();
        this.benchExt();
        this.goneExt();
        return answers;
    }

    /// The two lives go the same way, to the unit and to the second; one reads its dues over one step, the other over
    /// thirty-three million. Every act of either fits a transaction, and the longer chain adds a search and no walk.
    function test_c9_safe_everyActOfTheLargestContract() public {
        uint256 snap = vm.snapshotState();
        nonceCounter = 0;
        bytes32 one = _life(false);
        (string[] memory n, uint256[] memory c) = (names, costs);
        vm.revertToState(snap);
        nonceCounter = 0;
        for (uint256 i = 0; i < n.length; i++) {
            names.push(n[i]);
            costs.push(c[i]);
        }
        emit log("--- with 2^25 steps");
        bytes32 two = _life(true);
        assertEq(turn, n.length, "as many acts");
        assertEq(one, two, "and every answer the same");
    }

    /// One view alone answers with the whole array of steps: `items()`. Nothing in the contract calls it, and no
    /// member of the venue's interface answers with it.
    function test_c9_bound_theOneReadingThatGrows() public {
        this.openExt();
        uint256[2] memory g;
        for (uint256 k = 0; k < 2; k++) {
            vm.store(address(inst), bytes32(S_STEPS), bytes32(uint256(k == 0 ? 1 : 2001)));
            _cold();
            uint256 g0 = gasleft();
            _bench(inst).items();
            g[k] = g0 - gasleft();
        }
        emit log_named_uint("items(), gas for each step", (g[1] - g[0]) / 2000);
        assertLt((g[1] - g[0]) / 2000, 6_000);
    }
}
