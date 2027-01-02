// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, ClaimType, Candidate, Amendment} from "../src/interfaces.sol";
import {SECa4Kit} from "./SEC.a4.kit.sol";

/// A token of 2^256 - 1 units that calls back, once, inside the n-th transfer of its life.
contract WideToken {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint256 public moves;
    uint256 public at;
    address public to;
    bytes public data;
    bool public went;
    bytes public said;
    bool public shut;

    constructor(address a, address b) {
        (balanceOf[a], balanceOf[b]) = (type(uint256).max - (1 << 200), 1 << 200);
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function hook(uint256 inMoves, address to_, bytes calldata data_) external {
        (at, to, data) = (moves + inMoves, to_, data_);
    }

    function close(bool v) external {
        shut = v;
    }

    function transfer(address t, uint256 v) external returns (bool) {
        _move(msg.sender, t, v);
        return true;
    }

    function transferFrom(address f, address t, uint256 v) external returns (bool) {
        require(!shut, "shut");
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        _move(f, t, v);
        return true;
    }

    function _move(address f, address t, uint256 v) internal {
        require(balanceOf[f] >= v, "balance");
        moves++;
        if (moves == at) (went, said) = to.call(data);
        balanceOf[f] -= v;
        balanceOf[t] += v;
    }
}

/// SEC, round A4: where the sums kept with the steps meet what stood before them: the two sides' keys changing
/// hands around a change of the dues; a link in every state of a contract that takes one and in every state that
/// refuses it; a link that fails after its sum was written; the largest numbers a real instance can carry; two
/// chains.
contract SECa4Seams is SECa4Kit {
    uint256 internal constant S1_PK = 0x5EC1;
    uint256 internal constant P1_PK = 0x5EC2;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);

    function setUp() public {
        _kit();
        address[2] memory more = [vm.addr(S1_PK), vm.addr(P1_PK)];
        for (uint256 i = 0; i < 2; i++) {
            tok.mint(more[i], 1_000_000 ether);
            vm.prank(more[i]);
            tok.approve(address(logic), type(uint256).max);
        }
    }

    // ---- helpers ----

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function _refused(bytes4 why, address from, bytes memory data) internal {
        vm.prank(from);
        (bool ok, bytes memory ret) = address(inst).call(data);
        assertFalse(ok, "refused");
        assertEq(bytes4(ret), why, "under this error");
    }

    /// The lengths of the two arrays.
    function _kept(uint256 steps, uint256 sums) internal view {
        assertEq(_w(STEPS), steps, "steps");
        assertEq(_w(SUMS), sums, "sums");
    }

    function _stepIs(uint256 i, uint256 from, uint256 v, uint256 sumBefore) internal view {
        (uint256 f, uint256 u) = _step(i);
        assertEq(f, from, "the period it starts in");
        assertEq(u, v, "its dues");
        if (i == 0) return;
        (uint256 lo, uint256 hi) = _sum(i - 1);
        assertEq(lo, sumBefore, "the sum before it");
        assertEq(hi, 0);
    }

    function _data(Amendment memory a, bytes memory x, bytes memory y) internal pure returns (bytes memory) {
        return abi.encodeCall(MiknahTerm.register, (a, x, y));
    }

    // ------------------------------------------------------------------
    // the keys
    // ------------------------------------------------------------------

    /// Links signed by keys that have since handed their records on are refused and leave neither step nor sum;
    /// the same link signed by the keys in office is taken; one the former key recorded on the logic while in
    /// office is taken after the move (s2a); and what the periods cost is one figure through it all.
    function test_a4_theKeysChangeHandsAroundALink() public {
        _open();
        _at(1, 1 days);
        _link(10 ether); // from period 2: 110
        Amendment memory a = _linkOf(5 ether, 0, 0, 0, 0);
        (bytes memory x, bytes memory y) = _slots(a);
        (address s1, address p1) = (vm.addr(S1_PK), vm.addr(P1_PK));
        _move(SERVING, s1);
        _refused(MiknahVerifier.BadServingSig.selector, STRANGER, _data(a, x, y));
        _move(PAYING, p1);
        sPk = S1_PK;
        (x,) = _slots(a);
        _refused(MiknahVerifier.BadPayingSig.selector, STRANGER, _data(a, x, y));
        _kept(2, 1);
        pPk = P1_PK;
        _register(a); // the same period: the step the link before made
        _kept(2, 1);
        _stepIs(1, 2, 115 ether, 200 ether);
        _at(3, 0);
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 q0 = tok.balanceOf(p1);
        _link(-15 ether); // from period 4: 100
        _kept(3, 2);
        _stepIs(2, 4, 100 ether, 200 ether + 230 ether);
        // the deposit falls by three periods of 15 and the reserve with it: back to the paying key in office
        assertEq(tok.balanceOf(p1) - q0, 45.45 ether, "the net of the link");
        assertEq(tok.balanceOf(SERVING), s0, "nothing at the former keys");
        assertEq(tok.balanceOf(PAYING), p0);
        for (uint64 n = 0; n < 4; n++) _pay(n);
        assertEq(tok.balanceOf(PAYING), p0, "the former key pays nothing");
        assertEq(q0 + 45.45 ether - tok.balanceOf(p1), 430 ether * 101 / 100);
        assertEq(_cost(0, 3), 430 ether);
        _solvent();
    }

    /// The digest a key recorded in office stands after the move: the link is taken in the period the call falls
    /// in and not in the one the record was made in.
    function test_a4_aRecordedLink_countsFromTheCall() public {
        _open();
        _at(0, 1 days);
        Amendment memory a = _linkOf(40 ether, 0, 0, 0, 0);
        bytes32 dg = verifier.digest(address(inst), verifier.hashAmendment(a));
        vm.prank(SERVING);
        logic.consent(SERVING, dg);
        vm.prank(PAYING);
        logic.consent(PAYING, dg);
        _move(SERVING, vm.addr(S1_PK));
        _move(PAYING, vm.addr(P1_PK));
        (sPk, pPk) = (S1_PK, P1_PK);
        _at(5, 1 days);
        vm.prank(STRANGER);
        term(inst).register(a, "", "");
        _count(a);
        _kept(2, 1);
        _stepIs(1, 6, 140 ether, 600 ether);
        assertEq(_cost(0, 5), 600 ether, "no period that had begun is touched");
        // the same link again, and a link that skips one: refused
        _refused(MiknahVerifier.BadAmendment.selector, STRANGER, _data(a, "", ""));
        _kept(2, 1);
    }

    // ------------------------------------------------------------------
    // the states of a contract
    // ------------------------------------------------------------------

    /// No link before the first period, none once a claim is open or the term has stopped, none after the end; and
    /// the steps and the sums stand as they were through each refusal.
    function test_a4_whereNoLinkIsTaken() public {
        cfg.auto_ = false;
        _open();
        Amendment memory a = _linkOf(1 ether, 0, 0, 0, 0);
        (bytes memory x, bytes memory y) = _slots(a);
        _refused(MiknahStore.WrongPhase.selector, SERVING, _data(a, x, y)); // activating
        judgeCall();
        inst.accept(id, 0);
        t0 = _now();
        _at(0, 1);
        _link(20 ether);
        _at(2, 0);
        uint256 snap = vm.snapshotState();
        this.shutXt(0);
        vm.revertToState(snap);
        this.shutXt(1);
        vm.revertToState(snap);
        this.shutXt(2);
        vm.revertToStateAndDelete(snap);
        this.shutXt(3);
    }

    /// 0 a claim, 1 the named judge's leaving, 2 a notice that ran out, 3 a release by both.
    function shutXt(uint256 how) external {
        if (how == 0) {
            _file(1, 1);
        } else if (how == 1) {
            judgeCall();
            inst.resign(id, 0, RH, RESIGNATION);
        } else if (how == 2) {
            vm.prank(SERVING);
            term(inst).terminate(0, "");
            _at(4, 0); // the period then running and one more have run out
        } else {
            bytes memory sig = sign(PAYING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
            vm.prank(SERVING);
            term(inst).release("", sig);
        }
        Amendment memory a = _linkOf(1 ether, 0, 0, 0, 0);
        (bytes memory x, bytes memory y) = _slots(a);
        _refused(MiknahStore.WrongPhase.selector, SERVING, _data(a, x, y));
        _kept(2, 1);
        _stepIs(1, 1, 120 ether, 100 ether);
        (uint256 d,,) = MiknahBench(address(inst)).dueOf(1);
        assertEq(d, 120 ether, "the periods read on, whatever became of the contract");
    }

    /// A notice given, the term runs two periods more: a link registered in the last one starts a step past the
    /// term's end, which no sum the contract collects reads; the claim is for the periods inside.
    function test_a4_aLinkUnderNotice() public {
        _open();
        _at(1, 1 days);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        assertEq(_st().lastPeriod, 2);
        _link(10 ether); // from period 2
        _at(2, 1 days);
        _link(90 ether); // from period 3, which the term never reaches
        _kept(3, 2);
        _stepIs(1, 2, 110 ether, 200 ether);
        _stepIs(2, 3, 200 ether, 310 ether);
        _pay(0);
        _at(3, 1 days);
        assertEq(_st().tStop, t0 + 3 * 30 days, "stopped at the end of period 2");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadPeriod.selector);
        term(inst).pay(3);
        _file(0, 1);
        assertEq(_cl(0).demand, 210 ether, "periods 1 and 2");
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 310 ether);
        _solvent();
    }

    /// A claim overtakes the notice and pulls the last period back behind a step already written.
    function test_a4_aClaimStopsTheTermBeforeAStep() public {
        _open();
        _at(1, 1 days);
        _link(-30 ether); // from period 2: 70
        _at(4, 1 days);
        vm.prank(PAYING);
        term(inst).terminate(1, "");
        _link(130 ether); // from period 5: 200
        _file(0, 1); // the same period: the term stops at period 4
        assertEq(_st().lastPeriod, 4);
        assertEq(_cl(0).demand, 100 ether + 100 ether + 210 ether, "the step past the stop is outside");
        (uint256 d,,) = MiknahBench(address(inst)).dueOf(5);
        assertEq(d, 200 ether, "and stands");
    }

    // ---- the guild track: a judge leaves, links go on ----

    address[] internal members;
    bytes32[] internal words;

    function _openGuild(uint256 n) internal {
        fundBoth();
        for (uint256 i = 0; i < n; i++) {
            members.push(address(uint160(0x1000 + i)));
            words.push(WORD);
        }
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(key, members, words, keccak256("roster"), uint64(_now() + 3650 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        t.offer.candidates[0] = Candidate(address(0), GUILD, WORD, keccak256(quote));
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        _began();
    }

    function _by(uint64 seat) internal {
        address j = inst.seatOf(id, seat).judge;
        vm.prank(j, j);
    }

    /// While a draw is armed the term runs on (s6): a link is taken with nobody standing by, its step and its sum
    /// as at any other time; the next judge rules on the whole run, and each judge has the standby fee of the
    /// periods paid or written off under it.
    function test_a4_aLinkBetweenTwoJudges() public {
        _openGuild(3);
        address j0 = inst.seatOf(id, 0).judge;
        _at(1, 1 days);
        _pay(0);
        _link(20 ether); // from period 2: 120
        _by(0);
        inst.resign(id, 0, RH, RESIGNATION);
        assertTrue(_st().pendingDraw);
        assertEq(_st().tStop, 0, "the term runs on");
        _at(3, 1 days);
        _link(-60 ether); // from period 4: 60
        _kept(3, 2);
        _stepIs(2, 4, 60 ether, 440 ether);
        _pay(1); // nobody stands by: no fee
        vm.roll(vm.getBlockNumber() + 300);
        inst.redraw(members, words); // the seed is lost: armed again
        assertTrue(_st().pendingDraw);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        address j1 = inst.seatOf(id, 1).judge;
        assertTrue(j1 != j0);
        _at(5, 1 days);
        _file(0, 1);
        assertEq(_cl(0).demand, 120 ether + 120 ether + 60 ether + 60 ether, "periods 2 to 5");
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        _by(2);
        inst.rule(id, 2, EH, 1, ENTRY, "");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether + 360 ether);
        (, uint256 c0) = inst.accountOf(j0, address(tok));
        (, uint256 c1) = inst.accountOf(j1, address(tok));
        assertEq(c0, 1 ether, "the first judge: period 0");
        // the reserve: three periods of 60 at one per cent; the ruling fee: a tenth of the demand
        assertEq(c1, 1.8 ether + 36 ether, "the second: the reserve, and the ruling");
        _solvent();
    }

    // ------------------------------------------------------------------
    // what a link writes, and a link that fails
    // ------------------------------------------------------------------

    mapping(uint256 => bool) internal wrote;
    uint256 internal other;

    function _watch() internal {
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        for (uint256 i = 0; i < acc.length; i++) {
            Vm.StorageAccess[] memory sa = acc[i].storageAccesses;
            for (uint256 j = 0; j < sa.length; j++) {
                if (!sa[j].isWrite || sa[j].reverted) continue;
                if (sa[j].account == address(inst)) wrote[uint256(sa[j].slot)] = true;
                // the logic: its guard and nothing else
                if (sa[j].account == address(logic)) assertEq(uint256(sa[j].slot), 1, "the logic's guard alone");
                if (sa[j].account == address(verifier) || sa[j].account == address(termModule) || sa[j].account == address(benchModule)) other++;
            }
        }
    }

    /// The first change in a period writes one step and one sum, each at the end of its array, and both lengths;
    /// a second change in that period writes the step's dues and touches neither array's length nor any sum; a
    /// link that moves no base dues touches neither array.
    function test_a4_whatALinkWrites() public {
        _open();
        uint256 st = uint256(keccak256(abi.encode(STEPS)));
        uint256 sm = uint256(keccak256(abi.encode(SUMS)));
        _at(1, 1);
        vm.startStateDiffRecording();
        _link(1 ether);
        _watch();
        assertTrue(wrote[STEPS] && wrote[SUMS], "both lengths");
        assertTrue(wrote[st + 2] && wrote[st + 3] && wrote[sm] && wrote[sm + 1], "one step, one sum");
        assertFalse(wrote[st] || wrote[st + 1] || wrote[st + 4] || wrote[sm + 2], "and no other");
        _forget(st, sm);
        vm.startStateDiffRecording();
        _link(1 ether);
        _watch();
        assertTrue(wrote[st + 3], "the step's dues");
        assertFalse(wrote[STEPS] || wrote[SUMS] || wrote[st + 2] || wrote[sm] || wrote[sm + 1], "and nothing else of the two");
        _forget(st, sm);
        _at(2, 1);
        vm.startStateDiffRecording();
        _own(3 ether, 7 days);
        _watch();
        assertFalse(wrote[STEPS] || wrote[SUMS] || wrote[st + 3] || wrote[st + 4] || wrote[sm + 2], "no base dues, no step");
        assertEq(other, 0, "the verifier and the modules hold nothing");
    }

    function _forget(uint256 st, uint256 sm) internal {
        for (uint256 i = 0; i < 8; i++) (wrote[st + i], wrote[sm + i]) = (false, false);
        (wrote[STEPS], wrote[SUMS]) = (false, false);
    }

    /// The token shut, so that the link's pull fails after its step and its sum were written: the call reverts
    /// whole, and the same link is taken once the token opens, in a later period, from that period.
    function test_a4_aLinkThatFailsAtItsPull() public {
        WideToken wide = _openWide(100, 5000);
        _at(1, 1);
        Amendment memory a = _linkOf(70, 0, 0, 0, 0);
        (bytes memory x, bytes memory y) = _slots(a);
        wide.close(true);
        _refused(MiknahStore.TransferFailed.selector, STRANGER, _data(a, x, y));
        _kept(1, 0);
        assertEq(_w(uint256(keccak256(abi.encode(SUMS)))), 0, "no word left");
        wide.close(false);
        _at(3, 1);
        // the token calls back inside the link's pull: the step and the sum already stand, and no door opens
        wide.hook(1, address(this), abi.encodeCall(this.insideXt, ()));
        _register(a);
        assertTrue(wide.went(), string(wide.said()));
        _kept(2, 1);
        _stepIs(1, 4, 170, 400);
    }

    /// Run from inside the link's own pull.
    function insideXt() external {
        _kept(2, 1);
        (uint256 d,,) = MiknahBench(address(inst)).dueOf(4);
        assertEq(d, 170, "read as it will stand");
        bytes[4] memory acts = [
            abi.encodeCall(MiknahTerm.credit, (0)),
            abi.encodeCall(Miknah.sweep, (STRANGER, address(inst))),
            abi.encodeCall(MiknahTerm.claimOnce, (0)),
            abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0)))
        ];
        for (uint256 i = 0; i < 4; i++) _refused(MiknahStore.Reentered.selector, STRANGER, acts[i]);
    }

    // ------------------------------------------------------------------
    // the largest numbers
    // ------------------------------------------------------------------

    function _openWide(uint256 fee, uint256 extra) internal returns (WideToken wide) {
        wide = new WideToken(PAYING, SERVING);
        vm.prank(PAYING);
        wide.approve(address(logic), MAXW);
        vm.prank(SERVING);
        wide.approve(address(logic), MAXW);
        (cfg.fee, cfg.depositPeriods, cfg.depositExtra, cfg.bond) = (fee, 1, int256(extra), 50);
        Q memory q = defaultQuote(true);
        (q.token, q.feeMin, q.feeMax) = (address(wide), 1, 1000);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = _terms(quote);
        t.offer.token = address(wide);
        (inst, id) = open(t, quote);
        _began();
    }

    /// A real instance whose dues are 2^254 a second: a link after 2^40 seconds and another after 2^62 more keep
    /// sums past 2^256, exact in their two words; every run is read whole or saturated at 2^256 - 1; the claim for
    /// them is filed, contested, ruled and released with no overflow anywhere, and the last unit comes out.
    function test_a4_duesPastEveryWord() public {
        (cfg.period, cfg.dueOffset) = (1, 0);
        WideToken wide = _openWide(1 << 254, 0);
        uint256 g1 = 1 << 40;
        _at(g1 - 1, 0);
        _link(-int256(uint256(1) << 253)); // from period 2^40: 2^253
        uint256 g2 = g1 + (1 << 62);
        _at(g2 - 1, 0);
        _link(-int256((uint256(1) << 253) - 7)); // from period g2: 7
        _kept(3, 2);
        (uint256 lo, uint256 hi) = _sum(0);
        assertEq(lo, 0);
        assertEq(hi, 1 << 38, "2^40 x 2^254 = 2^294");
        (lo, hi) = _sum(1);
        assertEq(lo, 0);
        assertEq(hi, (1 << 38) + (1 << 59), "and 2^62 x 2^253");
        _at(g2 + 9, 0);
        this.wideXt(wide, g2);
    }

    function wideXt(WideToken wide, uint256 g2) external {
        (uint256 d,,) = MiknahBench(address(inst)).dueOf(uint64(g2 - 1));
        assertEq(d, 1 << 253, "a period alone, out of two sums of five words' size");
        (d,,) = MiknahBench(address(inst)).dueOf(uint64(g2));
        assertEq(d, 7);
        _file(0, 1);
        assertEq(_cl(0).demand, MAXW, "the run saturates");
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        uint256 dep = _es().deposit;
        assertEq(dep, 7);
        uint256 snap = vm.snapshotState();
        judgeCall();
        inst.rule(id, 1, EH, 1, ENTRY, "");
        assertEq(wide.balanceOf(SERVING_PAYOUT), 7, "the deposit, as far as it reaches");
        assertEq(_st().paidThrough, 0, "not paid in full");
        vm.revertToStateAndDelete(snap);
        vm.warp(_now() + 40 days);
        vm.roll(vm.getBlockNumber() + 1);
        inst.advance(id, 1); // the judge let the window run out
        term(inst).advanceClaim(0);
        vm.warp(_now() + 40 days);
        term(inst).release("", "");
        assertEq(wide.balanceOf(address(inst)), 0, "the last unit");
    }

    // integers of two words, by halves of 128 bits
    function _mul(uint256 x, uint256 y) internal pure returns (uint256 lo, uint256 hi) {
        uint256 m = (1 << 128) - 1;
        (uint256 x0, uint256 x1, uint256 y0, uint256 y1) = (x & m, x >> 128, y & m, y >> 128);
        uint256 a = x0 * y0;
        uint256 b = x1 * y0 + (a >> 128);
        uint256 c = x0 * y1 + (b & m);
        lo = (c << 128) | (a & m);
        hi = x1 * y1 + (b >> 128) + (c >> 128);
    }

    uint256[2] internal exact; // the base dues of the periods before the last change, (lo, hi)

    function _run(uint256 v, uint256 periods) internal {
        (uint256 lo, uint256 hi) = _mul(v, periods);
        unchecked {
            uint256 t = lo + exact[0];
            exact[1] += hi + (t < lo ? 1 : 0);
            exact[0] = t;
        }
    }

    /// Random chains of dues up to 2^250 a second, seconds to 2^58 apart, registered on a real instance: after
    /// every link the last sum in its storage is the exact integer, and the claim for the whole run comes to that
    /// integer or to 2^256 - 1 where it is past one word.
    function testFuzz_a4_wideChainsOnAnInstance(uint256 seed) public {
        (cfg.period, cfg.dueOffset) = (1, 0);
        delete exact;
        _openWide(1 + (uint256(keccak256(abi.encode(seed))) >> (6 + seed % 250)), 0);
        uint256 from = 0; // the last step's period
        uint256 m = 1 + (seed >> 8) % 8;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, i)));
            uint256 v = uint256(keccak256(abi.encode(h))) >> (6 + h % 250);
            uint256 old = cDues[cDues.length - 1];
            if (v == old) continue;
            uint256 next = from + (h >> 16) % 3 + ((h >> 24) >> (174 + (h >> 200) % 56)); // a gap to 2^58 periods
            if (next == 0) next = 1;
            _at(next - 1, 0);
            _link(int256(v) - int256(old));
            if (next != from) _run(old, next - from);
            from = next;
            (uint256 lo, uint256 hi) = _sum(_w(SUMS) - 1);
            assertEq(lo, exact[0], "the kept sum, low");
            assertEq(hi, exact[1], "the kept sum, high");
        }
        uint256 end = from + (seed >> 40) % 1000;
        _at(end, 0);
        _run(cDues[cDues.length - 1], end + 1 - from);
        _file(0, 1);
        assertEq(_cl(0).demand, exact[1] != 0 ? MAXW : exact[0], "the whole run");
    }

    // ------------------------------------------------------------------
    // two chains
    // ------------------------------------------------------------------

    /// One set of terms opened on chains 1 and 11155111: one address, and on each its own steps and sums; a link
    /// signed for the one is refused on the other in the very state that would take it.
    function test_a4_twoChainsTwoSetsOfSums() public {
        fundBoth();
        bytes memory quote = _quote();
        ContractTerms memory t = _terms(quote);
        address at = instanceOf(t);
        uint256 snap = vm.snapshotState();
        for (uint256 k = 0; k < 2; k++) {
            this.chainXt(t, quote, k);
            assertEq(address(inst), at, "one address");
            vm.revertToState(snap);
            assertEq(at.code.length, 0);
            assertEq(uint256(vm.load(at, bytes32(SUMS))), 0, "the other chain has none of it");
        }
    }

    function chainXt(ContractTerms calldata t, bytes calldata quote, uint256 k) external {
        (sPk, pPk) = (SERVING_PK, PAYING_PK);
        uint256 here = k == 0 ? 1 : 11155111;
        vm.chainId(here);
        (inst, id) = open(t, quote);
        _began();
        _at(k + 1, 0);
        Amendment memory a = _linkOf(k == 0 ? int256(10 ether) : int256(-10 ether), 0, 0, 0, 0);
        vm.chainId(k == 0 ? 11155111 : 1);
        (bytes memory x, bytes memory y) = _slots(a);
        vm.chainId(here);
        _refused(MiknahVerifier.BadServingSig.selector, STRANGER, _data(a, x, y));
        _kept(1, 0);
        _register(a);
        _kept(2, 1);
        _stepIs(1, k + 2, k == 0 ? 110 ether : 90 ether, (k + 2) * 100 ether);
        _pay(0);
    }
}
