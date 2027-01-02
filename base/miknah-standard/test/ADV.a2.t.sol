// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A settlement token whose k-th `transferFrom` runs the calls armed for it and keeps what each answered, or
/// reverts where k is `failAt`. Its state is undone with any call that reverts around it.
contract HookTokenA2 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public decimals = 18;
    uint256 public pulls;
    uint256 public failAt;
    mapping(uint256 => address[]) internal to_;
    mapping(uint256 => bytes[]) internal data_;
    bool[] public oks;
    bytes[] internal rets_;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function arm(uint256 k, address to, bytes calldata data) external {
        to_[k].push(to);
        data_[k].push(data);
    }

    function setFailAt(uint256 k) external {
        failAt = k;
    }

    function ret(uint256 i) external view returns (bytes memory) {
        return rets_[i];
    }

    function count() external view returns (uint256) {
        return oks.length;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        require(allowance[f][msg.sender] >= v, "allowance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
        uint256 k = ++pulls;
        require(k != failAt, "fail");
        address[] storage t = to_[k];
        for (uint256 i = 0; i < t.length; i++) {
            (bool ok, bytes memory r) = t[i].call(data_[k][i]);
            oks.push(ok);
            rets_.push(r);
        }
        return true;
    }
}

/// Runs a call and swallows its failure.
contract CatcherA2 {
    function run(address to, bytes calldata data) external returns (bool ok) {
        (ok,) = to.call(data);
    }
}

/// Writes a live contract nobody opened under the layout's own names, by `delegatecall` from a constructor.
contract WriterA2 is MiknahStore {
    function live(bytes32 id_, address logic_, address token_, address sk, address pk, address judge) external {
        caseId = id_;
        _phase = 2;
        _logic = logic_;
        (servingKey, payingKey) = (sk, pk);
        (servingPayout, servingFund, payingFund) = (sk, sk, pk);
        _token = token_;
        period = 30 days;
        responseWindow = 7 days;
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: 100 ether}));
        TypeRec storage r = _types.push();
        (r.claimant, r.claimWindow, r.classHash) = (0, 30 days, keccak256("class"));
        r.ladder.push();
        r.ladder.push(Rung(10000, 0, 0, 0, 0, 0, 1));
        SeatRec storage st = _seats.push();
        (st.judge, st.accepted) = (judge, uint64(block.timestamp));
        standing = 1;
    }
}

/// The standard's proxy runtime over storage its own constructor wrote.
contract ForgedA2 {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// ADV seat, round A2 (bytes `proxyCodeHash` 0x65935960...fcee): the record `take` makes and `pull` serves, and
/// the judge's face proving its own address, attacked as the parties, a third party, a token and a guild would.
contract AdvA2 is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2G = address(uint160(0x001000000000000000000000000000000000000A02));
    address internal constant J3 = address(uint160(0x001000000000000000000000000000000000000A03));
    bytes4 internal constant VIEW_TAG = 0xffffffff;
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");

    HookTokenA2 internal htok;
    CatcherA2 internal catcher;

    function setUp() public {
        setUpBase();
        htok = new HookTokenA2();
        catcher = new CatcherA2();
    }

    // ------------------------------------------------------------------ helpers

    function _sel(bytes memory r) internal pure returns (bytes4 s) {
        if (r.length < 4) return bytes4(0);
        assembly {
            s := mload(add(r, 32))
        }
    }

    function _hfund(address who) internal {
        htok.mint(who, 1_000_000 ether);
        vm.prank(who);
        htok.approve(address(logic), type(uint256).max);
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function _fundTok(address who) internal {
        tok.mint(who, 1_000_000 ether);
        vm.prank(who);
        tok.approve(address(logic), type(uint256).max);
    }

    function _one(uint8 t_, uint8 r_) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0]) = (t_, r_);
    }

    function _amend(uint32 seq, bytes32 prev, Item[] memory items) internal pure returns (Amendment memory a) {
        a.prev = prev;
        a.seq = seq;
        a.items = items;
        a.depositPeriods = 3;
        a.bond = 50 ether;
        a.notice = 1;
        a.amendmentHash = keccak256(abi.encode("amendment", seq, prev));
    }

    function _bench(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    /// Named-track terms on the hook token.
    function _hookTerms(bool auto_) internal returns (ContractTerms memory t, bytes memory quote) {
        Q memory q = defaultQuote(auto_);
        q.token = address(htok);
        quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(htok);
    }

    function _initData(ContractTerms memory t, bytes memory quote) internal view returns (bytes memory) {
        return abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
    }

    /// The calls a token's hook makes from inside a pull of `init`, with what each must answer (zero: succeeds).
    function _armInside(uint256 k, address inst, bytes32 cid, bytes32 oh, bytes memory again, address b, bytes memory bInit, bytes32 bOh)
        internal
        returns (bytes4[] memory want)
    {
        want = new bytes4[](18);
        htok.arm(k, address(logic), abi.encodeCall(Miknah.opened, (inst)));
        htok.arm(k, inst, abi.encodeCall(MiknahBench.status, ()));
        htok.arm(k, address(logic), abi.encodeCall(Miknah.pull, (SERVING, SERVING, address(htok), 1)));
        want[2] = MiknahStore.Reentered.selector;
        htok.arm(k, address(logic), abi.encodeCall(Miknah.take, (cid, oh)));
        want[3] = MiknahStore.NotInstance.selector;
        htok.arm(k, inst, again);
        want[4] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(MiknahTerm.credit, (0)));
        want[5] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0))));
        want[6] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.advance, (cid, 0)));
        want[7] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.sweep, (SERVING, address(htok))));
        want[8] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodePacked(VIEW_TAG, abi.encodeCall(Miknah.sweep, (SERVING, address(htok)))));
        want[9] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(MiknahTerm.claimOnce, (0)));
        want[10] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.commit, (cid, bytes32(uint256(1)))));
        want[11] = MiknahStore.NotOpen.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.withdraw, (address(htok), JUDGE_A, address(1))));
        want[12] = MiknahStore.Reentered.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.seatOf, (cid, 0)));
        want[13] = MiknahStore.UnknownSeat.selector;
        htok.arm(k, inst, abi.encodeCall(Miknah.setPayout, (JUDGE_A, address(1))));
        want[14] = MiknahStore.NotCurrent.selector;
        htok.arm(k, b, bInit);
        want[15] = MiknahStore.Reentered.selector;
        htok.arm(k, address(logic), abi.encodeCall(Miknah.opened, (b)));
        htok.arm(k, address(logic), abi.encodeCall(Miknah.taken, (bOh)));
    }

    function _checkInside(uint256 base, bytes4[] memory want) internal view {
        for (uint256 i = 0; i < want.length; i++) {
            bool ok = htok.oks(base + i);
            bytes memory r = htok.ret(base + i);
            if (want[i] == bytes4(0)) {
                assertTrue(ok, "a read inside the pull");
            } else {
                assertFalse(ok, "an act inside the pull");
                assertEq(_sel(r), want[i], "its refusal");
            }
        }
        // the record is written before the money moves, and the phase is still zero
        assertTrue(abi.decode(htok.ret(base), (bool)), "opened inside init");
        MiknahStore.Status memory s = abi.decode(htok.ret(base + 1), (MiknahStore.Status));
        assertEq(s.phase, 0, "activation has not happened yet");
        // the other contract opened from inside the pull left nothing behind
        assertFalse(abi.decode(htok.ret(base + 16), (bool)), "the nested init's record is undone");
        assertFalse(abi.decode(htok.ret(base + 17), (bool)), "the nested init's offer is not taken");
    }

    // ==================================================================
    // Script 1: the record. Inside both pulls of a named `init`, with the token's hook calling back into the
    // logic, into every member of the instance being opened, and into another contract's `init`.
    // ==================================================================

    function test_R1_insideBothPullsOfANamedInit() public {
        fundBoth();
        _hfund(SERVING);
        _hfund(PAYING);
        (ContractTerms memory t, bytes memory quote) = _hookTerms(true);
        Miknah inst = deployProxy(t);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        // another contract on the plain token, deployed and ready to open
        bytes memory qB = encodeQuote(defaultQuote(true));
        ContractTerms memory tB = namedTerms(JUDGE_A, qB);
        Miknah b = deployProxy(tB);
        (, bytes32 ohB) = contractIdOf(tB);
        bytes memory bInit = _initData(tB, qB);
        bytes memory again = _initData(t, quote);
        bytes4[] memory w1 = _armInside(1, address(inst), cid, oh, again, address(b), bInit, ohB);
        bytes4[] memory w2 = _armInside(2, address(inst), cid, oh, again, address(b), bInit, ohB);
        uint256 pb = htok.balanceOf(PAYING);
        uint256 sb = htok.balanceOf(SERVING);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertEq(htok.pulls(), 2, "two pulls, two hooks");
        assertEq(htok.count(), 36);
        _checkInside(0, w1);
        _checkInside(18, w2);
        // the outer contract opened whole, and only from its own two funds
        assertTrue(logic.opened(address(inst)));
        assertEq(_bench(inst).status().phase, 2);
        assertEq(pb - htok.balanceOf(PAYING), 300 ether + 3 ether + 60 ether);
        assertEq(sb - htok.balanceOf(SERVING), 50 ether);
        // the other contract opens afterwards as if nothing had been tried
        (bool ok,) = address(b).call(bInit);
        assertTrue(ok);
        assertTrue(logic.opened(address(b)));
    }

    /// The guild track: inside the pulls the panel is frozen and the draw not yet armed; `redraw` and the logic are
    /// locked; the record stands only if `init` ends.
    function test_R1_insideThePullOfAGuildInit() public {
        _hfund(SERVING);
        _hfund(PAYING);
        address[] memory members = new address[](3);
        bytes32[] memory words = new bytes32[](3);
        (members[0], members[1], members[2]) = (J1, J2G, J3);
        (words[0], words[1], words[2]) = (WORD, WORD, WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 365 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(false);
        q.token = address(htok);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        t.offer.token = address(htok);
        Miknah inst = deployProxy(t);
        htok.arm(1, address(inst), abi.encodeCall(Miknah.redraw, (members, words)));
        htok.arm(1, address(inst), abi.encodeCall(MiknahBench.panel, ()));
        htok.arm(1, address(inst), abi.encodeCall(MiknahBench.status, ()));
        htok.arm(1, address(logic), abi.encodeCall(Miknah.opened, (address(inst))));
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        assertFalse(htok.oks(0));
        assertEq(_sel(htok.ret(0)), MiknahStore.Reentered.selector, "no draw from inside the pull");
        (, , bytes32 ph, uint256 size,) = abi.decode(htok.ret(1), (address, uint256, bytes32, uint256, address));
        assertEq(ph, keccak256(abi.encode(members, words)), "the panel is frozen before the money moves");
        assertEq(size, 3);
        MiknahStore.Status memory s = abi.decode(htok.ret(2), (MiknahStore.Status));
        assertFalse(s.pendingDraw, "the draw is armed after the money");
        assertEq(s.phase, 0);
        assertTrue(abi.decode(htok.ret(3), (bool)));
        s = _bench(inst).status();
        assertTrue(s.pendingDraw);
        assertEq(s.phase, 1);
    }

    /// A refusal in the last pull (the token's hook reverts in the serving side's pull): the whole `init` reverts
    /// under a caller that swallows it, and with it the record, the offer's mark and every word `_store` wrote.
    function test_R1_aRefusalInTheLastPullUndoesTheRecord() public {
        _hfund(SERVING);
        _hfund(PAYING);
        (ContractTerms memory t, bytes memory quote) = _hookTerms(true);
        Miknah inst = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        htok.setFailAt(2);
        assertFalse(catcher.run(address(inst), _initData(t, quote)));
        assertFalse(logic.opened(address(inst)));
        assertFalse(logic.taken(oh));
        for (uint256 k = 0; k < 40; k++) {
            assertEq(vm.load(address(inst), bytes32(k)), bytes32(0), "no word of the failed init stays");
        }
        assertEq(htok.balanceOf(address(inst)), 0);
        htok.setFailAt(0);
        assertTrue(catcher.run(address(inst), _initData(t, quote)));
        assertTrue(logic.opened(address(inst)));
        assertTrue(logic.taken(oh));
    }

    /// A recorded instance at every phase but live: activating, voided, released. Every act that pulls refuses
    /// before it reads a fund, and `init` cannot run again; the record stays and serves nothing.
    function test_R1_aRecordOutsideTheLivePhasePullsNothing() public {
        fundBoth();
        // activating, then voided by the named judge's decline
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (Miknah inst, bytes32 cid) = open(t, quote);
        assertEq(_bench(inst).status().phase, 1);
        _noPull(inst, t, quote);
        bytes32 rh = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.resign(cid, 0, rh, RESIGNATION);
        assertEq(_bench(inst).status().phase, 3);
        assertEq(_bench(inst).status().terminal, 2);
        _noPull(inst, t, quote);
        // live, then released under both consents
        bytes memory quote2 = encodeQuote(defaultQuote(true));
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote2);
        (Miknah inst2,) = open(t2, quote2);
        bytes memory ps = sign(PAYING_PK, actionDigest(address(inst2), keccak256(abi.encode(keccak256("Release()")))));
        vm.prank(SERVING);
        term(inst2).release("", ps);
        assertEq(_bench(inst2).status().phase, 3);
        _noPull(inst2, t2, quote2);
    }

    function _noPull(Miknah inst, ContractTerms memory t, bytes memory quote) internal {
        assertTrue(logic.opened(address(inst)), "the record stays");
        uint256 pb = tok.balanceOf(PAYING);
        uint256 sb = tok.balanceOf(SERVING);
        MiknahTerm m = term(inst);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.pay(0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.credit(0);
        Item[] memory items = new Item[](1);
        items[0] = Item(50 ether, 1, 0, 0);
        Amendment memory a = _amend(1, keccak256("terms document"), items);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.register(a, ss, ps);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.respondPay(0, "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.contest(0, "");
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        m.followUp(0, "");
        bytes memory sS = servingSig(t);
        bytes memory sP = payingSig(t);
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        inst.init(t, quote, sS, sP, new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(PAYING), pb);
        assertEq(tok.balanceOf(SERVING), sb);
    }

    // ==================================================================
    // Script 2: a true contract, then everything after it. The words every `pull` reads (`_logic`, the two keys,
    // the three ends, the token: slots 2 to 8 of the layout) are written by `init` alone; no act of any party, of
    // the judge or of anyone writes them again, through amendments, claims, rulings, moves of every key, the
    // release and the sweeps; and every pull comes from the two sides' own records.
    // ==================================================================

    function test_R2_noActAfterInitWritesAWordAPullReads() public {
        (Miknah inst, bytes32 cid,,) = openLive();
        // the layout as this test reads it
        assertEq(vm.load(address(inst), bytes32(uint256(2))), bytes32(uint256(uint160(address(logic)))), "slot 2 _logic");
        assertEq(vm.load(address(inst), bytes32(uint256(7))), bytes32(uint256(uint160(PAYING))), "slot 7 payingFund");
        assertEq(vm.load(address(inst), bytes32(uint256(8))), bytes32(uint256(uint160(address(tok)))), "slot 8 _token");
        bytes32[9] memory before;
        for (uint256 k = 2; k <= 8; k++) {
            before[k] = vm.load(address(inst), bytes32(k));
        }
        uint64 t0 = _bench(inst).status().t0;
        address p2 = vm.addr(0xB0B2);
        address s2 = vm.addr(0xA11CE2);
        address j2 = vm.addr(0x10D6E2);
        _fundTok(p2);
        _fundTok(s2);
        vm.record();
        vm.recordLogs();
        MiknahTerm m = term(inst);
        // period 0 paid by the paying side
        vm.prank(PAYING);
        m.pay(0);
        inst.seatOf(cid, 0);
        // an amendment: a raise from period 1, the paying side bringing the difference
        {
            Item[] memory items = new Item[](1);
            items[0] = Item(50 ether, 1, 0, 0);
            Amendment memory a = _amend(1, keccak256("terms document"), items);
            bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
            m.register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        }
        // every key moves: both sides and the judge
        _move(PAYING, p2);
        _move(SERVING, s2);
        _move(JUDGE_A, j2);
        inst.seatOf(cid, 0);
        vm.warp(t0 + PERIOD);
        vm.prank(p2);
        m.pay(1);
        // period 2 by credit, out of tokens sent in
        vm.warp(t0 + 2 * PERIOD);
        (uint256 d2, uint256 st2,) = _bench(inst).dueOf(2);
        tok.mint(address(inst), d2 + st2);
        m.credit(2);
        // periods 3 and 4 unpaid: the serving side files, the paying side contests, the serving side follows up,
        // the judge's new key rules
        vm.warp(t0 + 4 * PERIOD + 1);
        {
            (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
            vm.prank(s2);
            m.fileClaim(ty, rg, sg);
        }
        vm.prank(p2);
        m.contest(0, "");
        vm.prank(s2);
        m.followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        vm.prank(j2, j2);
        inst.rule(cid, 1, eh, 1, ENTRY, "");
        inst.seatOf(cid, 1);
        // the paying side's claim against the bond, paid by the serving side out of its fund
        {
            (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(1, 1);
            vm.prank(p2);
            m.fileClaim(ty, rg, sg);
        }
        vm.prank(s2);
        m.respondPay(1, "");
        // the release is due; the sweeps and the clocks after it
        m.release("", "");
        inst.sweep(JUDGE_A, address(tok));
        inst.advance(cid, 0);
        inst.seatOf(cid, 0);
        assertEq(_bench(inst).status().phase, 3);
        // nothing after `init` wrote slots 2 to 8, and they read as `init` left them
        (, bytes32[] memory writes) = vm.accesses(address(inst));
        assertGt(writes.length, 0);
        for (uint256 i = 0; i < writes.length; i++) {
            uint256 s = uint256(writes[i]);
            assertTrue(s < 2 || s > 8, "a word a pull reads was written after init");
        }
        for (uint256 k = 2; k <= 8; k++) {
            assertEq(vm.load(address(inst), bytes32(k)), before[k]);
        }
        // and every pull came from the two sides' own records, into this instance
        Vm.Log[] memory logs = vm.getRecordedLogs();
        uint256 pulls;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != address(logic) || logs[i].topics[0] != PULLED) continue;
            pulls++;
            address fund = address(uint160(uint256(logs[i].topics[2])));
            (, address into,) = abi.decode(logs[i].data, (address, address, uint256));
            assertTrue(fund == PAYING || fund == p2 || fund == SERVING || fund == s2, "a fund outside the two records");
            assertEq(into, address(inst));
        }
        assertEq(pulls, 4, "pay(0), register, pay(1), respondPay");
    }

    /// The guild track, through draws, a decline, acceptances, a payment and a judge's leaving: the same words
    /// stay as `init` wrote them, and the instance answers for its seats at every step.
    function test_R2_theGuildTrackWritesNoWordAPullReads() public {
        fundBoth();
        uint256[3] memory pk = [uint256(0xA1A1), 0xA2A2, 0xA3A3];
        address[] memory members = new address[](3);
        bytes32[] memory words = new bytes32[](3);
        for (uint256 i = 0; i < 3; i++) {
            (members[i], words[i]) = (vm.addr(pk[i]), WORD);
        }
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 365 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        Miknah inst = deployProxy(t);
        (bytes32 cid,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        bytes32[9] memory before;
        for (uint256 k = 2; k <= 8; k++) {
            before[k] = vm.load(address(inst), bytes32(k));
        }
        vm.record();
        // first draw; the drawn member declines; the next draw; that member accepts
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        address m0 = inst.seatOf(cid, 0).judge;
        bytes32 rh = sha256(RESIGNATION);
        vm.prank(m0, m0);
        inst.resign(cid, 0, rh, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        address m1 = inst.seatOf(cid, 1).judge;
        vm.prank(m1, m1);
        inst.accept(cid, 1);
        assertEq(_bench(inst).status().phase, 2);
        vm.prank(PAYING);
        term(inst).pay(0);
        // the judge leaves the live contract; the next draw opens a standing seat again
        vm.prank(m1, m1);
        inst.resign(cid, 1, rh, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        inst.seatOf(cid, 2);
        inst.advance(cid, 2);
        (, bytes32[] memory writes) = vm.accesses(address(inst));
        for (uint256 i = 0; i < writes.length; i++) {
            uint256 s = uint256(writes[i]);
            assertTrue(s < 2 || s > 8, "a word a pull reads was written after init");
        }
        for (uint256 k = 2; k <= 8; k++) {
            assertEq(vm.load(address(inst), bytes32(k)), before[k]);
        }
    }

    /// A victim who did what people do: left the logic an allowance, bound its own wallet to its key, signed and
    /// opened a contract with the attacker (the attacker the serving side), and recorded its consent to that
    /// contract on the logic. (a) Inside that contract the attacker reaches the victim's fund by no act of its own.
    /// (b) In a contract of the attacker's own, neither the victim's signature, nor its record, nor its wallet
    /// opens anything.
    function test_R2_aVictimsOrdinaryActsOpenNothingForTheAttacker() public {
        uint256 apk = 0xBAD01;
        uint256 apk2 = 0xBAD02;
        address a1 = vm.addr(apk);
        address a2 = vm.addr(apk2);
        address w = address(0xF00D02);
        _fundTok(a1);
        _fundTok(a2);
        _fundTok(PAYING);
        _fundTok(w);
        vm.prank(w);
        logic.acceptFunding(PAYING);
        // X1: the attacker serves, the victim (PAYING) pays; the victim consents by its record
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t1 = namedTerms(JUDGE_A, quote);
        t1.offer.servingKey = a1;
        t1.offer.servingFund = a1;
        (bytes32 id1, bytes32 oh1) = contractIdOf(t1);
        Miknah x1 = deployProxy(t1);
        bytes32 d1 = verifier.digest(address(x1), id1);
        vm.prank(PAYING);
        logic.consent(PAYING, d1);
        bytes memory ss1 = sign(apk, verifier.digest(address(logic), oh1));
        bytes memory vsig = sign(PAYING_PK, verifier.digest(address(x1), id1));
        x1.init(t1, quote, ss1, "", new address[](0), new bytes32[](0));
        uint256 vb = tok.balanceOf(PAYING);
        uint256 wb = tok.balanceOf(w);
        // (a) inside X1, from the attacker's key: pay, an amendment it alone signed, a response to its own
        // claim, a contest in the victim's name
        MiknahTerm m = term(x1);
        vm.prank(a1);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        m.pay(0);
        {
            Item[] memory items = new Item[](1);
            items[0] = Item(1000 ether, 1, 0, 0);
            Amendment memory a = _amend(1, keccak256("terms document"), items);
            bytes32 d = verifier.digest(address(x1), verifier.hashAmendment(a));
            bytes memory sa = sign(apk, d);
            vm.prank(a1);
            vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
            m.register(a, sa, "");
        }
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1);
        {
            (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 2);
            vm.prank(a1);
            m.fileClaim(ty, rg, sg);
        }
        vm.prank(a1);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        m.respondPay(0, "");
        vm.prank(a1);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        m.contest(0, "");
        assertEq(tok.balanceOf(PAYING), vb, "the victim's key");
        // (b) X2: the attacker on both sides, the victim's key or wallet written in
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        t2.offer.servingKey = a1;
        t2.offer.servingFund = a1;
        t2.payingKey = PAYING;
        t2.payingFund = PAYING;
        Miknah x2 = deployProxy(t2);
        (, bytes32 oh2) = contractIdOf(t2);
        bytes memory ss2 = sign(apk, verifier.digest(address(logic), oh2));
        // the victim's X1 signature, and its X1 record, are for another instance's digest
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        x2.init(t2, quote, ss2, vsig, new address[](0), new bytes32[](0));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        x2.init(t2, quote, ss2, "", new address[](0), new bytes32[](0));
        // the victim's wallet as the fund of the attacker's own paying key
        ContractTerms memory t3 = namedTerms(JUDGE_A, quote);
        t3.offer.servingKey = a1;
        t3.offer.servingFund = a1;
        t3.payingKey = a2;
        t3.payingFund = w;
        Miknah x3 = deployProxy(t3);
        (bytes32 id3, bytes32 oh3) = contractIdOf(t3);
        bytes memory ss3 = sign(apk, verifier.digest(address(logic), oh3));
        bytes memory ps3 = sign(apk2, verifier.digest(address(x3), id3));
        vm.expectRevert(MiknahStore.FundUnbound.selector);
        x3.init(t3, quote, ss3, ps3, new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(PAYING), vb);
        assertEq(tok.balanceOf(w), wb);
    }


    // ==================================================================
    // Script 3: what an account of the proxy's code hash that is no instance still shows. Long after its creation
    // it emits, from the standard's own code, the instance's logs on a real contract's caseId (a period paid, a
    // claim filed, the term stopped, an honest judge seated, a commitment), and it holds no seat: `seatOf`,
    // `rule` and `resign` refuse, so no `Anchored` is ever emitted there.
    // ==================================================================

    function test_S3_aForgedAccountEmitsInstanceLogsLongAfterItsCreation() public {
        (Miknah real, bytes32 cid,,) = openLive();
        address atk = vm.addr(0xA77);
        address atk2 = vm.addr(0xA78);
        WriterA2 w = new WriterA2();
        vm.warp(vm.getBlockTimestamp() + 1 days);
        address f = address(
            new ForgedA2(address(logic), address(w), abi.encodeCall(WriterA2.live, (cid, address(logic), address(tok), atk, atk2, JUDGE_A)))
        );
        assertEq(f.codehash, logic.PROXY_CODEHASH());
        assertFalse(logic.opened(f));
        vm.warp(vm.getBlockTimestamp() + 10 days);
        tok.mint(f, 100 ether);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        bytes32 rh = sha256(RESIGNATION);
        vm.recordLogs();
        MiknahTerm(f).credit(0);
        vm.prank(atk);
        MiknahTerm(f).fileClaim(ty, rg, sg);
        Miknah(f).commit(cid, bytes32(uint256(7)));
        Vm.Log[] memory logs = vm.getRecordedLogs();
        uint256 seen;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != f) continue;
            bytes32 t0_ = logs[i].topics[0];
            if (t0_ == MiknahStore.PeriodPaid.selector) seen |= 1;
            if (t0_ == MiknahStore.ClaimFiled.selector) seen |= 2;
            if (t0_ == MiknahStore.TermStopped.selector) seen |= 4;
            if (t0_ == IGaleedVenue.Seated.selector) {
                assertEq(address(uint160(uint256(logs[i].topics[1]))), JUDGE_A, "an honest judge's name");
                assertEq(logs[i].topics[2], cid, "a real contract's caseId");
                seen |= 8;
            }
            if (t0_ == IGaleedVenue.Committed.selector) seen |= 16;
            assertTrue(t0_ != IGaleedVenue.Anchored.selector);
        }
        assertEq(seen, 31, "five of the instance's events, from an account that is none, after its creation");
        assertEq(tok.balanceOf(atk), 100 ether, "the period it paid was its own money, to itself");
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(cid, 1);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).resign(cid, 1, rh, RESIGNATION);
        // the real instance answers as before
        assertEq(real.seatOf(cid, 0).judge, JUDGE_A);
    }

    // ==================================================================
    // Script 6: what the address proof costs the judge's face, on a true instance (logged, nothing asserted but
    // that every call answers).
    // ==================================================================

    function test_G6_theProofsGas() public {
        (Miknah inst, bytes32 cid,,) = openLive();
        uint256 g = gasleft();
        inst.seatOf(cid, 0);
        uint256 gSeat = g - gasleft();
        g = gasleft();
        inst.advance(cid, 0);
        uint256 gAdvance = g - gasleft();
        g = gasleft();
        inst.advanceOf(cid, 0);
        uint256 gAdvanceOf = g - gasleft();
        emit log_named_uint("seatOf", gSeat);
        emit log_named_uint("advance (nothing due)", gAdvance);
        emit log_named_uint("advanceOf", gAdvanceOf);
        // the proof alone: the account's code, one keccak over 55 bytes, one over 85
        g = gasleft();
        bytes32 h = keccak256(abi.encodePacked(bytes10(0x3d602d80600a3d3981f3), address(inst).code));
        address at = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, cid, h)))));
        uint256 gProof = g - gasleft();
        assertEq(at, address(inst));
        emit log_named_uint("the proof, recomputed from outside (cold code read)", gProof);
    }
}
