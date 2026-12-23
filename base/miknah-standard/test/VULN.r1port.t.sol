// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {FixedRouter} from "./replay/ReplayRouters.sol";

// =====================================================================================================
// VULN seat, audit round 1, carried to the round-2 bytes (views read through MiknahBench). The five functions
// named obsolete_* asserted round-1 defects that the round-2 bytes fixed; they are kept as the record and are
// not run; test/VULN.r2.t.sol asserts the new behaviour. VULN seat, audit round 1: proofs by vulnerability class. Every token below is a fixture of this file.
// =====================================================================================================

/// A plain ERC-20 whose transfer can be given a hook and whose balanceOf can be made to fail.
contract VToken {
    mapping(address => uint256) internal _bal;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public decimals = 18;
    uint256 public totalSupply;

    // reentrancy hook (on transfer and on transferFrom)
    address public hookTarget;
    bytes public hookData;
    bool public hookOnTransfer;
    bool public hookOnTransferFrom;
    bool public lastOk;
    bytes public lastRet;
    bool public hookRan;

    // balanceOf failure and a blocked recipient
    bool public glitch;
    address public blocked;

    function setHook(address target, bytes calldata data, bool onTransfer, bool onTransferFrom) external {
        (hookTarget, hookData, hookOnTransfer, hookOnTransferFrom) = (target, data, onTransfer, onTransferFrom);
        hookRan = false;
    }

    function setGlitch(bool g) external {
        glitch = g;
    }

    function setBlocked(address b) external {
        blocked = b;
    }

    function balanceOf(address a) external view returns (uint256) {
        require(!glitch, "glitch");
        return _bal[a];
    }

    function rawBalance(address a) external view returns (uint256) {
        return _bal[a];
    }

    function mint(address to, uint256 v) external {
        totalSupply += v;
        _bal[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        require(to != blocked, "blocked");
        _move(msg.sender, to, v);
        if (hookOnTransfer && hookTarget != address(0) && !hookRan) _hook();
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        _move(f, to, v);
        if (hookOnTransferFrom && hookTarget != address(0) && !hookRan) _hook();
        return true;
    }

    function _hook() internal {
        hookRan = true;
        (lastOk, lastRet) = hookTarget.call(hookData);
    }

    function _move(address f, address to, uint256 v) internal {
        require(_bal[f] >= v, "balance");
        _bal[f] -= v;
        _bal[to] += v;
    }
}

/// A token with two entries onto one ledger: the primary, and a legacy entry whose transfer moves the
/// primary's balances.
contract PrimaryToken {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public decimals = 18;
    address public legacy;

    function setLegacy(address l) external {
        legacy = l;
    }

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

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        _move(f, to, v);
        return true;
    }

    function legacyMove(address f, address to, uint256 v) external {
        require(msg.sender == legacy, "legacy");
        _move(f, to, v);
    }

    function _move(address f, address to, uint256 v) internal {
        require(balanceOf[f] >= v, "balance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
    }
}

contract LegacyEntry {
    PrimaryToken internal immutable p;

    constructor(PrimaryToken p_) {
        p = p_;
    }

    function balanceOf(address a) external view returns (uint256) {
        return p.balanceOf(a);
    }

    function transfer(address to, uint256 v) external returns (bool) {
        p.legacyMove(msg.sender, to, v);
        return true;
    }
}

/// A Chainlink-shaped feed whose answer is old.
contract StaleFeed {
    function decimals() external pure returns (uint8) {
        return 8;
    }

    function latestRoundData() external pure returns (uint80, int256, uint256, uint256, uint80) {
        return (1, 1e8, 1, 1, 1);
    }
}

// =====================================================================================================
// The named track
// =====================================================================================================

contract R1PortNamed is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal t;
    Q internal q;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000077);

    function setUp() public {
        setUpBase();
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    function _one(uint8 ty_, uint8 rg_) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
    }

    /// A live named contract whose paying side's type (type 1, against the bond) has the default rung 2, the
    /// whole bond: the two sides' own choice of `noJudgeRung`.
    function _liveDefaultTwo() internal {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.offer.claimTypes[1].noJudgeRung = 2;
        (inst, id) = open(tt, quote);
    }

    /// The paying side files type 1 at rung 2 (the whole bond, 50); the serving side contests; the paying side
    /// lets its follow-up window run out.
    function _fileContestNoFollowUp() internal {
        vm.warp(vm.getBlockTimestamp() + 1 days);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(1, 2);
        vm.prank(PAYING);
        term(inst).fileClaim(ty, rg, sg);
        assertEq(MiknahBench(address(inst)).claimOf(0).demand, 50 ether);
        vm.prank(SERVING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        // by the claim's own clock the claim has lapsed: advanceOf on its seat says so
        assertEq(inst.advanceOf(id, 1).state, 5);
        assertEq(inst.advanceOf(id, 1).shares[1], 0, "a missed follow-up executes nothing");
    }

    // ------------------------------------------------------------------ L-1

    /// Control: the lapse is triggered while the judge stands. Nothing is executed and the bond stays whole.
    function test_L1_control_lapseWhileTheJudgeStands() public {
        _liveDefaultTwo();
        _fileContestNoFollowUp();
        vm.prank(STRANGER);
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = MiknahBench(address(inst)).claimOf(0);
        assertEq(c.outcome, 5, "lapsed");
        assertEq(c.executed, 0);
        assertEq(MiknahBench(address(inst)).escrow().bond, 50 ether);
        // the judge leaving afterwards changes nothing about that claim
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(MiknahBench(address(inst)).escrow().bond, 50 ether);
    }

    /// L-1: the same claim, past the same follow-up window, but nobody advanced it before the judge left. The
    /// claim that had lapsed by its own clock is executed at the default rung: the whole bond to the claimant.
    function obsolete_test_L1_lapsedClaimExecutedAtDefaultRungOnceTheJudgeLeaves() public {
        _liveDefaultTwo();
        _fileContestNoFollowUp();
        uint256 payingBefore = tok.balanceOf(PAYING);
        // the judge leaves on its standing seat (accepted, no window): a resignation, moving no money
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertTrue(MiknahBench(address(inst)).status().noJudge);
        assertEq(MiknahBench(address(inst)).escrow().bond, 50 ether);
        // anyone, the claimant included, now ends the claim: no lapse, the default rung
        vm.prank(STRANGER);
        term(inst).advanceClaim(0);
        MiknahStore.Claim memory c = MiknahBench(address(inst)).claimOf(0);
        assertEq(c.outcome, 6, "noJudge, not lapsed");
        assertEq(c.ruledRung, 2);
        assertEq(c.executed, 50 ether, "the whole bond");
        assertEq(MiknahBench(address(inst)).escrow().bond, 0);
        assertEq(tok.balanceOf(PAYING) - payingBefore, 50 ether, "the paying side's fund received the bond");
        _solvent();
    }

    /// L-1 on the fixture's own terms: the serving side's unpaid-dues type (default rung 1). Lapsing first writes
    /// the unpaid periods off; the judge leaving first turns the forfeited claim into 300 for the serving side.
    function obsolete_test_L1_fixtureTerms_writeOffBecomesThreeHundred() public {
        // both runs from one snapshot
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        uint256 snap = vm.snapshotState();

        // (a) lapsed while the judge stands, then the judge leaves
        term(inst).advanceClaim(0);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        vm.prank(STRANGER);
        inst.sweep(SERVING_PAYOUT, address(tok));
        uint256 a = tok.balanceOf(SERVING_PAYOUT);

        vm.revertToState(snap);
        // (b) the judge leaves first, then anyone advances the claim
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        vm.prank(STRANGER);
        term(inst).advanceClaim(0);
        uint256 b = tok.balanceOf(SERVING_PAYOUT);
        assertEq(a, 0, "lapsed: the unpaid periods were written off with the claim");
        assertEq(b, 300 ether, "the same claim, past the same window: 200 overdue and 100 at the default rung");
    }

    // ------------------------------------------------------------------ class 8: settle at its expiry second

    /// I: `settle` is accepted at the second `expiry` names; the text says "before expiry".
    function test_I_settleAcceptedAtItsExpirySecond() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        uint256 expiry = vm.getBlockTimestamp();
        bytes32 d = actionDigest(address(inst), settleHash(0, 10 ether, expiry));
        vm.prank(PAYING);
        term(inst).settle(0, 10 ether, expiry, sign(SERVING_PK, d), "");
        assertEq(MiknahBench(address(inst)).claimOf(0).outcome, 4);
    }

    // ------------------------------------------------------------------ class 4: the VIEW_TAG route

    /// Anyone may put 0xffffffff before calldata: the six members of the bench module are reached with the same
    /// checks as through the logic's own members, and nothing else is reached.
    function test_safe_viewTagReachesTheBenchWithTheSameChecks() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        bytes32 eh = sha256(ENTRY);
        bytes memory ruleCall = abi.encodeCall(Miknah.rule, (id, uint64(1), eh, uint64(1), ENTRY, bytes("")));
        // a stranger through the tag: NotDirect, as through `rule`
        vm.prank(STRANGER, STRANGER);
        (bool ok, bytes memory ret) = address(inst).call(abi.encodePacked(bytes4(0xffffffff), ruleCall));
        assertFalse(ok);
        assertEq(bytes4(ret), MiknahStore.NotDirect.selector);
        // a term-module member through the tag: the bench has none, so it reverts
        (ok,) = address(inst).call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(MiknahTerm.pay, (uint64(0)))));
        assertFalse(ok);
        // the tag twice: no bench member has that selector
        (ok,) = address(inst).call(abi.encodePacked(bytes4(0xffffffff), bytes4(0xffffffff), ruleCall));
        assertFalse(ok);
        // a view through the tag answers what the member answers
        (ok, ret) = address(inst).staticcall(
            abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(Miknah.outcomeOf, (id, uint64(1), uint64(1), bytes(""))))
        );
        assertTrue(ok);
        IGaleedVenue.Outcome memory o1 = abi.decode(ret, (IGaleedVenue.Outcome));
        IGaleedVenue.Outcome memory o2 = inst.outcomeOf(id, 1, 1, "");
        assertEq(keccak256(abi.encode(o1)), keccak256(abi.encode(o2)));
        // the judge's direct call through the tag is a ruling like any other
        vm.prank(JUDGE_A, JUDGE_A);
        (ok,) = address(inst).call(abi.encodePacked(bytes4(0xffffffff), ruleCall));
        assertTrue(ok);
        assertEq(inst.seatOf(id, 1).state, 2);
        _solvent();
    }

    // ------------------------------------------------------------------ class 4: direct calls on the logic and the modules

    function test_safe_directCallsOnLogicAndModulesChangeNothing() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        // init on the logic itself
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.init(tt, quote, "", "", new address[](0), new bytes32[](0));
        // the parties' side on the logic and on the term module's own account
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        MiknahTerm(address(logic)).pay(0);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        termModule.pay(0);
        vm.expectRevert();
        termModule.claimOnce(0);
        // the bench on its own account: advance finds nothing, sweep is refused, rule names no seat
        benchModule.advance(id, 0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        benchModule.sweep(PAYING, address(tok));
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        benchModule.rule(id, 0, bytes32(0), 0, "", "");
        // the economic face and the registries stay where they belong
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.setPayout(JUDGE_A, JUDGE_A);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.consent(SERVING, bytes32(uint256(1)));
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        inst.acceptFunding(SERVING);
        // the modules' own storage is untouched
        assertEq(benchModule.status().phase, 0);
        assertEq(MiknahBench(address(logic)).status().phase, 0);
        assertEq(MiknahBench(address(inst)).status().phase, 2, "the instance alone carries a contract");
    }

    // ------------------------------------------------------------------ class 1: reentrancy

    function _vtoken() internal returns (VToken v) {
        v = new VToken();
        tok = MockERC20(address(v));
    }

    function _openOn(bytes memory quoteOverride) internal returns (ContractTerms memory tt, bytes memory quote) {
        tok.mint(SERVING, 1_000_000 ether);
        tok.mint(PAYING, 1_000_000 ether);
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
        q = defaultQuote(true);
        quote = quoteOverride.length != 0 ? quoteOverride : encodeQuote(q);
        tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
    }

    /// A push calls the recipient's hook: every guarded entry of the instance refuses it (Reentered) and the
    /// push itself goes through; an unguarded one (commit) only emits.
    function test_safe_reentryFromAPushIsRefused() public {
        VToken v = _vtoken();
        _openOn("");
        bytes4[3] memory sels;
        bytes[3] memory calls = [
            abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(v))),
            abi.encodeCall(MiknahTerm.advanceClaim, (uint64(0))),
            abi.encodeCall(Miknah.withdraw, (address(v), JUDGE_A, JUDGE_A))
        ];
        for (uint256 i = 0; i < 3; i++) {
            uint256 snap = vm.snapshotState();
            v.setHook(address(inst), calls[i], true, false);
            vm.prank(PAYING);
            term(inst).pay(0);
            assertTrue(v.hookRan());
            assertFalse(v.lastOk());
            sels[i] = bytes4(v.lastRet());
            assertEq(sels[i], MiknahStore.Reentered.selector);
            assertEq(v.rawBalance(SERVING_PAYOUT), 100 ether, "the push went through");
            vm.revertToState(snap);
        }
        v.setHook(address(inst), abi.encodeCall(Miknah.commit, (id, bytes32(uint256(7)))), true, false);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertTrue(v.lastOk(), "commit is unguarded and emits only");
    }

    /// The fund's hook inside a pull: the logic's own guard refuses a second pull, the instance's refuses any act.
    function test_safe_reentryFromAPullIsRefused() public {
        VToken v = _vtoken();
        _openOn("");
        v.setHook(address(logic), abi.encodeCall(Miknah.pull, (PAYING, PAYING, address(v), 1)), false, true);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(bytes4(v.lastRet()), MiknahStore.Reentered.selector, "the logic's guard");
        // the instance's guard, reached from inside the pay's pull
        v.setHook(address(inst), abi.encodeCall(MiknahTerm.credit, (uint64(1))), false, true);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(bytes4(v.lastRet()), MiknahStore.Reentered.selector, "the instance's guard");
        _solvent();
    }

    // ------------------------------------------------------------------ class 6: a balanceOf that fails

    /// I: a balanceOf that fails reads as zero. A push whose first read fails is counted as nothing sent though
    /// the transfer went through; the credit stays owed and a later sweep pays it again, out of the ledger.
    function test_I_failingBalanceOfMakesAPushCountNothing() public {
        VToken v = _vtoken();
        _openOn("");
        // the first push to the payout fails at the token, so the dues stay owed
        v.setBlocked(SERVING_PAYOUT);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(inst.owed(SERVING_PAYOUT, address(v)), 100 ether);
        v.setBlocked(address(0));
        // a sweep while balanceOf fails: the transfer happens, the count says nothing left
        v.setGlitch(true);
        vm.prank(STRANGER);
        inst.sweep(SERVING_PAYOUT, address(v));
        v.setGlitch(false);
        assertEq(v.rawBalance(SERVING_PAYOUT), 100 ether, "paid once");
        assertEq(inst.owed(SERVING_PAYOUT, address(v)), 100 ether, "and still owed");
        vm.prank(STRANGER);
        inst.sweep(SERVING_PAYOUT, address(v));
        assertEq(v.rawBalance(SERVING_PAYOUT), 200 ether, "paid twice");
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertLt(v.rawBalance(address(inst)), held, "the ledger is short by the second payment");
    }

    // ------------------------------------------------------------------ class 6: double-entry token

    function test_safe_doubleEntryTokenCannotBeSweptAsForeign() public {
        PrimaryToken p = new PrimaryToken();
        LegacyEntry l = new LegacyEntry(p);
        p.setLegacy(address(l));
        tok = MockERC20(address(p));
        _openOn("");
        uint256 bal = p.balanceOf(address(inst));
        assertGt(bal, 0);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahStore.NotForeign.selector);
        inst.sweep(STRANGER, address(l));
        assertEq(p.balanceOf(address(inst)), bal);
    }

    // ------------------------------------------------------------------ class 2: the life counter

    /// I: `_paidOut` adds with overflow checks. With dues near 2^255 cycling through the instance, the third
    /// period's payment and every later credit to the serving side revert though the instance is solvent; a
    /// claim against the deposit can then end only at nothing.
    function obsolete_test_I_lifeCounterOverflowStopsCreditsToTheServingSide() public {
        uint256 fee = (uint256(1) << 255) - 1;
        _vtoken(); // a token that keeps no per-address tally of its own to overflow first
        q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeMax) = (0, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (tt.offer.fee, tt.offer.depositPeriods, tt.offer.bond) = (fee, 1, 0);
        tt.offer.nonce = ++nonceCounter;
        tok.mint(PAYING, 2 * fee);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
        (inst, id) = open(tt, quote);
        for (uint64 n = 0; n < 2; n++) {
            vm.prank(PAYING);
            term(inst).pay(n);
            vm.prank(SERVING_PAYOUT);
            tok.transfer(PAYING, fee);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
        }
        vm.prank(PAYING);
        vm.expectRevert(abi.encodeWithSignature("Panic(uint256)", uint256(0x11)));
        term(inst).pay(2);
        // the serving side files for the unpaid period; its silent execution reverts the same way
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        vm.expectRevert(abi.encodeWithSignature("Panic(uint256)", uint256(0x11)));
        term(inst).advanceClaim(0);
        _solvent();
    }

    // ------------------------------------------------------------------ class 6: stray and credit

    /// I: `credit` settles a period out of any stray balance, whoever sent it and whenever: a stranger settles the
    /// period the paying side withholds out of tokens that, left alone, the end would send to payingFund.
    function test_I_creditSpendsAnyStray() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        // a yield, a rebase or a mistaken transfer lands on the instance in some earlier transaction
        tok.mint(address(inst), 101 ether);
        vm.roll(vm.getBlockNumber() + 5);
        vm.prank(STRANGER);
        term(inst).credit(0);
        assertEq(MiknahBench(address(inst)).status().settled, 1, "period 0 settled without the paying side");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 100 ether);
    }

    // ------------------------------------------------------------------ class 5/3: the order of init's refusals

    /// I: with an unbound fund and a stale feed, init answers RateStale; s5 names the fund test before pricing.
    function test_I_initOrder_staleBeforeUnbound() public {
        fundBoth();
        StaleFeed f = new StaleFeed();
        q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.maxStale) = (address(tok), address(f), 3600);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        tt.payingFund = address(0xF00D); // never bound to the paying key
        inst = deployProxy(tt);
        bytes memory ss = servingSig(tt);
        bytes memory ps = payingSig(tt);
        vm.expectRevert(MiknahStore.RateStale.selector);
        inst.init(tt, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    // ------------------------------------------------------------------ class 5: a pinned contract missing

    /// Each pinned contract that is not there makes the calls that need it revert by name; the calls that need
    /// none of them go on; and an instance whose logic has no code answers every call with an empty success.
    function test_safe_missingPinnedContractsRevertByName() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        uint256 snap = vm.snapshotState();
        vm.etch(address(termModule), "");
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.ModuleMissing.selector);
        term(inst).pay(0);
        vm.revertToState(snap);
        vm.etch(address(benchModule), "");
        vm.expectRevert(MiknahStore.ModuleMissing.selector);
        inst.advance(id, 0);
        vm.expectRevert(MiknahStore.ModuleMissing.selector);
        inst.advanceOf(id, 0);
        vm.revertToState(snap);
        vm.etch(address(verifier), "");
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.VerifierMissing.selector);
        term(inst).fileClaim(ty, rg, sg);
        // pay needs no verifier
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(MiknahBench(address(inst)).status().settled, 1);
    }

    /// I: an EIP-1167 instance whose logic address carries no code (a chain where the logic was never deployed)
    /// returns success with empty data on every call, `init` included; nothing moves.
    function test_I_instanceOfAnUndeployedLogicSucceedsSilently() public {
        address noLogic = address(0x00000000000000000000000000000000DeaDBeef);
        address fake = address(0x1111111111111111111111111111111111111111);
        vm.etch(fake, abi.encodePacked(hex"363d3d373d3d3d363d73", noLogic, hex"5af43d82803e903d91602b57fd5bf3"));
        ContractTerms memory tt = namedTerms(JUDGE_A, encodeQuote(defaultQuote(true)));
        (bool ok, bytes memory ret) =
            fake.call(abi.encodeCall(Miknah.init, (tt, bytes(""), bytes(""), bytes(""), new address[](0), new bytes32[](0))));
        assertTrue(ok);
        assertEq(ret.length, 0);
    }

    // ------------------------------------------------------------------ class 3: resign on another seat after a lapse

    /// I: once a disputed claim seat's ruling window has run out, its judge can still resign on its standing seat
    /// (accepted, no window): the lapsed seat then reads `closed`, never `lapsed`.
    function obsolete_test_I_resignOnTheStandingSeatAfterAClaimSeatsWindowRanOut() public {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory tt = namedTerms(JUDGE_A, quote);
        (inst, id) = open(tt, quote);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        assertEq(inst.advanceOf(id, 1).state, 4, "the clock says lapsed");
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3);
        assertEq(inst.seatOf(id, 1).state, 5, "closed, not lapsed");
        assertTrue(MiknahBench(address(inst)).status().noJudge);
    }
}

// =====================================================================================================
// The guild track
// =====================================================================================================

contract R1PortGuild is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    bytes32 internal constant ROSTER = keccak256("roster");
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    /// I (to the judge): a router's answer is taken whatever member it names but a seated one; a party's key in
    /// the panel can be seated as the judge of its own case. The no-router pool excludes both parties' keys.
    function obsolete_test_I_routerMaySeatAPartysKey() public {
        address[] memory members = new address[](2);
        bytes32[] memory words = new bytes32[](2);
        (members[0], members[1]) = (J1, SERVING);
        (words[0], words[1]) = (WORD, WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        address router = address(new FixedRouter(1));
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, ROSTER, uint64(vm.getBlockTimestamp() + 365 days), router);
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(members, words);
        assertEq(inst.seatOf(id, 0).judge, SERVING, "the serving side's key judges its own case");
        assertEq(MiknahBench(address(inst)).status().phase, 2);
    }
}
