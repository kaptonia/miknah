// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {IMiknahLogic, Rung, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

// =====================================================================================================
// VULN seat, audit round A2 (instances recorded by `init`), on proxyCodeHash 0x65935960…fcee. One section for
// each of the nine classes; `safe` in a name marks a property that holds, `bound` the premise a safe property
// rests on, `I` a behaviour reported as information. Every token, writer and account below is this file's.
// =====================================================================================================

/// A settlement token whose answer to `transferFrom` is set by the test, and whose `transferFrom` can run a
/// list of calls on its n-th pull, recording what each answered.
contract V2Token {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public constant decimals = 18;
    /// 0 moves, answers true; 1 moves, answers nothing; 2 moves nothing, answers false; 3 moves nothing, answers
    /// true; 4 moves, answers 2; 5 reverts; 6 moves 99 parts of 100, answers true; 7 moves, answers two words.
    uint8 public mode;
    uint256 public pulls;
    uint256 public hookAt;
    address[] internal _targets;
    bytes[] internal _datas;
    bool[] internal _oks;
    bytes[] internal _rets;

    function setMode(uint8 m) external {
        mode = m;
    }

    function setHook(uint256 at_, address[] calldata t, bytes[] calldata d) external {
        hookAt = at_;
        delete _targets;
        delete _datas;
        delete _oks;
        delete _rets;
        for (uint256 i = 0; i < t.length; i++) {
            _targets.push(t[i]);
            _datas.push(d[i]);
        }
    }

    function results() external view returns (bool[] memory, bytes[] memory) {
        return (_oks, _rets);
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

    function transferFrom(address f, address to, uint256 v) external {
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        uint8 m = mode;
        require(m != 5, "refused");
        if (m != 2 && m != 3) _move(f, to, m == 6 ? v * 99 / 100 : v);
        pulls++;
        if (pulls == hookAt) {
            for (uint256 i = 0; i < _targets.length; i++) {
                (bool ok, bytes memory r) = _targets[i].call(_datas[i]);
                _oks.push(ok);
                _rets.push(r);
            }
        }
        uint256 word = m == 2 ? 0 : (m == 4 ? 2 : 1);
        uint256 size = m == 1 ? 0 : (m == 7 ? 64 : 32);
        assembly ("memory-safe") {
            mstore(0, word)
            mstore(32, 1)
            return(0, size)
        }
    }

    function _move(address f, address to, uint256 v) internal {
        require(balanceOf[f] >= v, "balance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
    }
}

/// Writes an instance's storage under the layout's own names; run by `delegatecall`.
contract V2Writer is MiknahStore {
    /// A live case of `judge`: seat 0 a standing seat accepted, seat 1 a claim's seat disputed whose ruling
    /// window closes in a second; a second claim type still unfiled; `sKey` the serving key.
    function seated(bytes32 id, address token_, address judge, address sKey) external {
        _phase = 2;
        caseId = id;
        _token = token_;
        (servingKey, payingKey, servingPayout, servingFund, payingFund) = (sKey, address(0x9A), sKey, sKey, address(0x9A));
        period = 30 days;
        responseWindow = 7 days;
        t0 = uint64(block.timestamp);
        (_termsHash, _amanahHash, _quoteHash) = (keccak256("terms"), keccak256("word"), keccak256("quote"));
        _steps.push(Step({from: 0, dues: 1}));
        for (uint256 k = 0; k < 2; k++) {
            TypeRec storage t = _types.push();
            t.classHash = keccak256(abi.encode("class", k));
            t.ladder.push(Rung(0, 0, 0, 0, 0, 0, 0));
            t.ladder.push(Rung(0, 0, 0, 0, 0, 1, 0));
        }
        _types[0].filed = true;
        SeatRec storage s0 = _seats.push();
        (s0.judge, s0.accepted) = (judge, uint64(block.timestamp));
        standing = 1;
        Claim storage c = _claims.push();
        (c.rung, c.step, c.seat, c.demand) = (1, 3, 2, 1);
        SeatRec storage s1 = _seats.push();
        (s1.judge, s1.accepted, s1.state, s1.claim) = (judge, uint64(block.timestamp), 1, 1);
        (s1.windowStart, s1.windowEnd) = (uint64(block.timestamp), uint64(block.timestamp) + 1);
        openClaims = 1;
    }

    /// A live contract nobody opened whose first period, `sum`, the paying key `payer` pays from `fund`.
    function pulling(bytes32 id, address logic_, address token_, address payer, address fund, address payout, uint256 sum)
        external
    {
        _phase = 2;
        caseId = id;
        _logic = logic_;
        (servingKey, payingKey) = (address(0x5E), payer);
        (servingPayout, servingFund, payingFund) = (payout, address(0x5E), fund);
        _token = token_;
        period = 30 days;
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: sum}));
    }

    function nothing() external {}
}

/// The standard's proxy runtime over storage its own constructor wrote first.
contract V2Forged {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly ("memory-safe") {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// Code of the attacker's choosing, placed at an instance's address (the collision taken as found).
contract V2Thief {
    function attack(address logic, bytes32 salt, bytes32 offerHash, address token, address victim, uint256 amount)
        external
        returns (bool took, bool pulled)
    {
        (took,) = logic.call(abi.encodeCall(IMiknahLogic.take, (salt, offerHash)));
        (pulled,) = logic.call(abi.encodeCall(IMiknahLogic.pull, (address(this), victim, token, amount)));
    }
}

/// Another logic: `plant` writes the proxy's storage, everything else runs the standard's logic code on it.
contract V2OwnLogic {
    address internal immutable REAL;
    address internal immutable WRITER;

    constructor(address real, address writer) {
        (REAL, WRITER) = (real, writer);
    }

    function plant(bytes calldata data) external {
        (bool ok,) = WRITER.delegatecall(data);
        require(ok, "plant");
    }

    fallback() external {
        address r = REAL;
        assembly {
            calldatacopy(0, 0, calldatasize())
            let ok := delegatecall(gas(), r, 0, calldatasize(), 0, 0)
            returndatacopy(0, 0, returndatasize())
            if iszero(ok) { revert(0, returndatasize()) }
            return(0, returndatasize())
        }
    }
}

/// A price feed and a router in one that calls out before it answers, and answers badly where the call wrote.
contract V2Caller {
    address internal immutable TARGET;
    uint8 public constant decimals = 8;

    constructor(address target) {
        TARGET = target;
    }

    /// A write open to any sender: it fails only where the frame is static.
    function _wrote() internal returns (bool ok) {
        (ok,) = TARGET.call{gas: 60_000}(abi.encodeCall(Miknah.acceptFunding, (address(this))));
    }

    function latestRoundData() external returns (uint80, int256, uint256, uint256, uint80) {
        return (1, _wrote() ? int256(0) : int256(1e8), block.timestamp, block.timestamp, 1);
    }

    function route(RouteView calldata) external returns (uint256) {
        require(!_wrote(), "a router that can write");
        return 0;
    }
}

/// The store's internal helpers, exposed.
contract V2Probe is MiknahStore {
    function isInstance(bytes32 id) external view returns (bool ok, uint256 spent) {
        uint256 g = gasleft();
        ok = _isInstance(id);
        spent = g - gasleft();
    }

    function create2Of(bytes32 salt, bytes32 h) external pure returns (address) {
        return _create2(salt, h);
    }

    function mulDiv(uint256 x, uint256 bps) external pure returns (uint256) {
        return _mulDiv(x, bps);
    }

    function addSat(uint256 a, uint256 b) external pure returns (uint256) {
        return _addSat(a, b);
    }

    function mulSat(uint256 a, uint256 b) external pure returns (uint256) {
        return _mulSat(a, b);
    }

    function sat64(uint256 t) external pure returns (uint64) {
        return _sat64(t);
    }

    function feeOf(uint256 fixed_, uint16 bps, uint256 min_, uint256 max_, uint256 amount) external returns (uint256) {
        (feeFixed, feeBps, feeMin, feeMax) = (fixed_, bps, min_, max_);
        return _fee(amount);
    }
}

/// Calls the probe from a frame of its own.
contract V2Meter {
    function proof(address p, bytes32 salt) external view returns (bool, uint256) {
        return V2Probe(p).isInstance(salt);
    }

    /// The gas of one call to `a` with `d`, the account and the slots it reads warmed by the same call before.
    function warm(address a, bytes calldata d) external returns (uint256 spent) {
        (bool ok,) = a.call(d);
        require(ok, "call");
        spent = gasleft();
        (ok,) = a.call(d);
        spent -= gasleft();
    }
}

contract VulnA2Test is MiknahBase {
    address internal constant VICTIM = address(0xF00D);
    address internal constant THIEF = address(0xBAD);
    address internal constant LOOT = address(0x1007);
    /// The logics of the first gated bytes (2026-11-29), of the bytes gated 2026-12-02 and of step 0 (A1), as the audit record lists them.
    address internal constant LOGIC_FIRST = 0x8F6979B80381233CE78440A8Bc06b325093cF7C4;
    address internal constant LOGIC_GATED = 0x70Db9b682e79b1A68C88599E02fc8bf68E9E0387;
    address internal constant LOGIC_STEP0 = 0x41C6E5177515628CBAe7DA9Cc86a6952b5E07264;
    V2Writer internal writer;
    /// Taken in `setUp`: `sha256` is itself a call, and would take the prank or the expected revert meant for the next.
    bytes32 internal ENTRY_ID;
    bytes32 internal RESIGNATION_ID;

    function setUp() public {
        setUpBase();
        writer = new V2Writer();
        (ENTRY_ID, RESIGNATION_ID) = (sha256(ENTRY), sha256(RESIGNATION));
    }

    // ---------------------------------------------------------------------------------------------------
    // helpers
    // ---------------------------------------------------------------------------------------------------

    function runtimeOf(address lg) internal pure returns (bytes memory) {
        return abi.encodePacked(hex"363d3d373d3d3d363d73", lg, hex"5af43d82803e903d91602b57fd5bf3");
    }

    function addrOf(bytes32 salt, bytes memory initcode) internal pure returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(initcode))))));
    }

    /// `_isInstance`'s formula over an account's code, computed here.
    function proofHolds(address a, bytes32 id) internal view returns (bool) {
        return a == addrOf(id, abi.encodePacked(hex"3d602d80600a3d3981f3", a.code));
    }

    function forged(bytes memory data) internal returns (address f) {
        f = address(new V2Forged(address(logic), address(writer), data));
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "a forged account carries proxyCodeHash");
    }

    function likeProxyAt(bytes32 salt) internal returns (address p) {
        V2OwnLogic own = new V2OwnLogic(address(logic), address(writer));
        p = deployThrough(salt, abi.encodePacked(hex"3d602d80600a3d3981f3", runtimeOf(address(own))));
    }

    function sel(bytes memory ret) internal pure returns (bytes4 s) {
        if (ret.length >= 4) s = bytes4(ret);
    }

    function victimWithAllowance(uint256 v) internal {
        tok.mint(VICTIM, v);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
    }

    function seatedData(bytes32 id) internal view returns (bytes memory) {
        return abi.encodeCall(V2Writer.seated, (id, address(tok), JUDGE_A, THIEF));
    }

    function bench(address a) internal pure returns (MiknahBench) {
        return MiknahBench(a);
    }

    // ===================================================================================================
    // 1. reentrancy
    // ===================================================================================================

    /// Inside either pull of `init` (the paying side's, then the serving side's), after `take` has recorded the
    /// instance and before `init` has finished, the token runs thirteen calls. The logic's guard shuts `pull`,
    /// the identity test shuts `take`, the instance's guard shuts every act, `commit` sees phase 0, and a second
    /// contract opened from inside the callback is undone with its own `take`. The record of the first instance
    /// is visible and lends nothing.
    function test_c1_safe_insideEitherPullOfInitNoDoorOpens() public {
        V2Token vt = new V2Token();
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(vt);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        vt.mint(SERVING, 1_000 ether);
        vt.mint(PAYING, 1_000 ether);
        vm.prank(SERVING);
        vt.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        vt.approve(address(logic), type(uint256).max);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        // a second contract, in the plain token, ready to open
        fundBoth();
        bytes memory quote2 = encodeQuote(defaultQuote(true));
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote2);
        (, bytes32 offer2) = contractIdOf(t2);
        Miknah inst2 = deployProxy(t2);
        bytes memory ss2 = servingSig(t2);
        bytes memory ps2 = payingSig(t2);

        address[] memory tg = new address[](13);
        bytes[] memory d = new bytes[](13);
        (tg[0], d[0]) = (address(logic), abi.encodeCall(IMiknahLogic.pull, (PAYING, PAYING, address(vt), 1)));
        (tg[1], d[1]) = (address(logic), abi.encodeCall(IMiknahLogic.take, (id, keccak256("another offer"))));
        (tg[2], d[2]) = (address(inst), abi.encodeCall(Miknah.init, (t, quote, ss, ps, new address[](0), new bytes32[](0))));
        (tg[3], d[3]) = (address(inst), abi.encodeCall(MiknahTerm.credit, (0)));
        (tg[4], d[4]) = (address(inst), abi.encodeCall(Miknah.sweep, (PAYING, address(vt))));
        (tg[5], d[5]) = (address(inst), abi.encodeCall(Miknah.advance, (id, 0)));
        (tg[6], d[6]) = (address(inst), abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0))));
        (tg[7], d[7]) = (address(inst), abi.encodeCall(Miknah.withdraw, (address(vt), JUDGE_A, LOOT)));
        (tg[8], d[8]) = (address(inst), abi.encodeCall(MiknahTerm.claimOnce, (0)));
        (tg[9], d[9]) = (address(inst), abi.encodeCall(Miknah.accept, (id, 0)));
        (tg[10], d[10]) = (address(inst), abi.encodeCall(Miknah.commit, (id, bytes32(uint256(1)))));
        (tg[11], d[11]) = (address(inst2), abi.encodeCall(Miknah.init, (t2, quote2, ss2, ps2, new address[](0), new bytes32[](0))));
        (tg[12], d[12]) = (address(logic), abi.encodeCall(Miknah.opened, (address(inst))));
        bytes4[12] memory want = [
            MiknahStore.Reentered.selector,
            MiknahStore.NotInstance.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.NotOpen.selector,
            MiknahStore.Reentered.selector
        ];
        for (uint256 at_ = 1; at_ <= 2; at_++) {
            uint256 snap = vm.snapshotState();
            vt.setHook(at_, tg, d);
            inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
            (bool[] memory oks, bytes[] memory rets) = vt.results();
            assertEq(oks.length, 13, "the hook ran");
            for (uint256 k = 0; k < 12; k++) {
                assertFalse(oks[k], "no door opens");
                assertEq(sel(rets[k]), want[k], "and each refuses for its own reason");
            }
            assertTrue(oks[12] && abi.decode(rets[12], (bool)), "the record stands while init still runs");
            assertTrue(logic.opened(address(inst)) && logic.taken(offerHash));
            assertFalse(logic.opened(address(inst2)), "the second contract's take went with its init");
            assertFalse(logic.taken(offer2));
            MiknahStore.Escrow memory e = bench(address(inst)).escrow();
            assertEq(vt.balanceOf(address(inst)), e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing, "the ledger is whole");
            assertEq(vt.balanceOf(address(inst)), 363 ether + 50 ether);
            // the offer of the second contract is still good, once
            inst2.init(t2, quote2, ss2, ps2, new address[](0), new bytes32[](0));
            assertTrue(logic.opened(address(inst2)));
            vm.revertToState(snap);
        }
    }

    /// The other callees of `init` and of the draw, the feed (before `take`), the router and with them the
    /// verifier's reads of the panel book, the succession book and the logic, run in static frames: a feed and a
    /// router that try a write open to anyone find it refused, or the contract would not open and nobody be drawn.
    function test_c1_safe_feedsAndRoutersCallBackIntoNothing() public {
        fundBoth();
        V2Caller c = new V2Caller(address(logic));
        vm.prank(address(c));
        logic.acceptFunding(address(0xC0));
        assertTrue(logic.funds(address(0xC0), address(c)), "the write is open to it outside a static frame");
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.maxStale) = (address(tok), address(c), 1 hours);
        bytes memory quote = encodeQuote(q);
        address guild_ = address(0x6111D);
        (address[] memory m, bytes32[] memory w) = (new address[](1), new bytes32[](1));
        (m[0], w[0]) = (JUDGE_A, WORD);
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(guild_);
        pbook.engage(key, m, w, bytes32(uint256(1)), uint64(vm.getBlockTimestamp() + 30 days), address(c));
        vm.roll(vm.getBlockNumber() + 1);
        ContractTerms memory t = guildTerms(guild_, WORD, quote);
        Miknah inst = deployProxy(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        assertTrue(logic.opened(address(inst)));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(m, w);
        (bytes32 id,) = contractIdOf(t);
        assertEq(inst.seatOf(id, 0).judge, JUDGE_A, "the router's answer seated the judge");
        assertFalse(logic.funds(address(c), address(c)), "and neither call wrote");
    }

    // ===================================================================================================
    // 2. integers
    // ===================================================================================================

    /// The store's share and fee (saturating) against the verifier's 512-bit ones.
    function testFuzz_c2_safe_sharesAndFeesAgreeWithTheVerifier(
        uint256 x,
        uint16 bps,
        uint256 fixed_,
        uint256 min_,
        uint256 max_
    ) public {
        bps = uint16(bound(bps, 0, 10000));
        V2Probe p = new V2Probe();
        (uint256 share, bool ok0) = verifier.fee(0, bps, 0, 0, x);
        assertTrue(ok0);
        assertEq(p.mulDiv(x, bps), share, "floor(x * bps / 10000)");
        (uint256 lf, bool ok) = verifier.fee(fixed_, bps, min_, max_, x);
        uint256 mine = p.feeOf(fixed_, bps, min_, max_, x);
        if (ok) {
            assertEq(mine, lf);
        } else {
            // the sum passes 2^256 - 1: the store saturates, then the bounds apply
            assertEq(mine, max_ != 0 ? max_ : type(uint256).max);
        }
    }

    function testFuzz_c2_safe_saturations(uint256 a, uint256 b, uint256 t) public {
        V2Probe p = new V2Probe();
        uint256 s;
        unchecked {
            s = a + b;
        }
        assertEq(p.addSat(a, b), s < a ? type(uint256).max : s);
        if (a == 0 || b == 0) assertEq(p.mulSat(a, b), 0);
        else if (a > type(uint256).max / b) assertEq(p.mulSat(a, b), type(uint256).max);
        else assertEq(p.mulSat(a, b), a * b);
        assertEq(p.sat64(t), t > type(uint64).max ? type(uint64).max : uint64(t));
    }

    // ===================================================================================================
    // 3. authorization and callers
    // ===================================================================================================

    /// `take` and `pull` from any caller but the opened instance: refused, whatever the salt and the offer.
    function testFuzz_c3_safe_onlyTheOpenedInstanceIsServed(address caller, bytes32 salt, bytes32 offerHash) public {
        (Miknah inst,,,) = openLive();
        vm.assume(caller != address(inst) && caller.code.length == 0 && uint160(caller) > 0x1000);
        vm.prank(caller);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, offerHash);
        vm.prank(caller);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1);
        assertFalse(logic.opened(caller));
    }

    /// The same for every account of the system and every kind of look-alike.
    function test_c3_safe_noAccountOfTheSystemIsServed() public {
        fundBoth();
        bytes32 salt = keccak256("a salt no contract has");
        address[9] memory who = [
            address(logic),
            address(verifier),
            address(termModule),
            address(benchModule),
            address(pbook),
            DEPLOYER,
            forged(abi.encodeCall(V2Writer.nothing, ())),
            likeProxyAt(salt),
            deployThrough(keccak256("an unopened proxy"), proxyInitcode())
        ];
        for (uint256 k = 0; k < who.length; k++) {
            vm.prank(who[k]);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.pull(PAYING, PAYING, address(tok), 1);
            vm.prank(who[k]);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(salt, keccak256("offer"));
        }
    }

    /// The premise the record rests on: a proxy of this logic at its own salt's address passes both tests of
    /// `take` from whatever frame it calls, so that what makes `take` `init`'s is that the proxy's code reaches it
    /// from `init` alone. The source has one call site (`Miknah.sol` 107) and the term and bench modules none;
    /// the scan in the report finds the selector in no module's runtime. A proxy made to call from another
    /// frame (here by the test's prank, no transaction can) would be recorded.
    function test_c3_bound_theRecordRestsOnTheProxysCodePath() public {
        bytes32 salt = keccak256("an unopened proxy");
        address p = deployThrough(salt, proxyInitcode());
        vm.prank(p);
        logic.take(salt, keccak256("offer"));
        assertTrue(logic.opened(p));
    }

    // ===================================================================================================
    // 4. proxy and delegatecall
    // ===================================================================================================

    /// The record sits in the slot after `_taken` (64; `forge inspect` gives the same for the three contracts),
    /// on the logic and never on the instance, and no slot of the instance moved: `_phase` at 0, `caseId` at 14.
    function test_c4_safe_theRecordSitsAtTheEndOfTheLayout() public {
        (Miknah inst, bytes32 id, ContractTerms memory t,) = openLive();
        (, bytes32 offerHash) = contractIdOf(t);
        assertEq(uint256(vm.load(address(logic), keccak256(abi.encode(address(inst), uint256(64))))), 1, "_opened[inst]");
        assertEq(uint256(vm.load(address(logic), keccak256(abi.encode(offerHash, uint256(63))))), 1, "_taken[offer]");
        assertEq(uint256(vm.load(address(inst), keccak256(abi.encode(address(inst), uint256(64))))), 0);
        assertEq(uint256(vm.load(address(inst), bytes32(0))) & 0xff, 2, "_phase");
        assertEq(vm.load(address(inst), bytes32(uint256(14))), id, "caseId");
        assertEq(address(uint160(uint256(vm.load(address(inst), bytes32(uint256(2)))))), address(logic), "_logic");
        assertFalse(inst.opened(address(inst)), "an instance's own record is empty");
    }

    /// The `0xffffffff` path is the member it stands for, on the instance and on a forged account alike.
    function test_c4_safe_thePrefixPathIsTheMember() public {
        (Miknah inst, bytes32 id,,) = openLive();
        bytes memory call_ = abi.encodeCall(IGaleedVenue.advanceOf, (id, 0));
        (bool ok1, bytes memory r1) = address(inst).call(call_);
        (bool ok2, bytes memory r2) = address(inst).call(abi.encodePacked(bytes4(0xffffffff), call_));
        assertTrue(ok1 && ok2);
        assertEq(keccak256(r1), keccak256(r2));
        bytes32 fid = keccak256("forged");
        address f = forged(seatedData(fid));
        vm.warp(vm.getBlockTimestamp() + 2);
        bytes memory fc = abi.encodeCall(IGaleedVenue.advanceOf, (fid, 1));
        (ok1, r1) = f.call(fc);
        (ok2, r2) = f.call(abi.encodePacked(bytes4(0xffffffff), fc));
        assertFalse(ok1 || ok2);
        assertEq(sel(r1), MiknahStore.UnknownSeat.selector);
        assertEq(sel(r2), MiknahStore.UnknownSeat.selector);
        vm.recordLogs();
        (ok1,) = f.call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(IGaleedVenue.advance, (fid, 1))));
        assertTrue(ok1);
        assertEq(vm.getRecordedLogs().length, 0, "advance at a forged account does nothing, by either path");
    }

    /// The logic and the two modules, called for themselves.
    function test_c4_safe_theLogicAndTheModulesForThemselves() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.init(t, quote, "", "", new address[](0), new bytes32[](0));
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.setPayout(address(this), LOOT);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.withdraw(address(tok), address(this), LOOT);
        vm.recordLogs();
        logic.advance(bytes32(0), 0);
        benchModule.advance(bytes32(0), 0);
        assertEq(vm.getRecordedLogs().length, 0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        termModule.pay(0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        benchModule.sweep(LOOT, address(tok));
        // and the logic's registries are on the logic alone: an instance refuses them
        Miknah p = Miknah(deployThrough(keccak256("an unopened proxy"), proxyInitcode()));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.take(keccak256("an unopened proxy"), keccak256("offer"));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.pull(PAYING, PAYING, address(tok), 1);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.consent(address(this), keccak256("d"));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.acceptFunding(address(this));
    }

    // ===================================================================================================
    // 5. the tests of identity
    // ===================================================================================================

    /// One address, six ways: the fixture's, terms/1 s4.3 written out byte by byte, the EVM's rule, the
    /// deployer's answer, `_isInstance`'s formula over the code that lands there, and the verifier's proof; and
    /// the logic's `take` agrees, for `init` opens the contract there.
    function testFuzz_c5_safe_oneAddressSixWays(uint256 nonce) public {
        nonce = bound(nonce, 1, 9007199254740991);
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.nonce = nonce;
        (bytes32 id,) = contractIdOf(t);
        address lit = address(
            uint160(
                uint256(
                    keccak256(
                        abi.encodePacked(
                            bytes1(0xff),
                            DEPLOYER,
                            id,
                            keccak256(
                                abi.encodePacked(
                                    hex"3d602d80600a3d3981f3", hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"
                                )
                            )
                        )
                    )
                )
            )
        );
        assertEq(instanceOf(t), lit);
        assertEq(vm.computeCreate2Address(id, keccak256(proxyInitcode()), DEPLOYER), lit);
        Miknah inst = deployProxy(t);
        assertEq(address(inst), lit);
        assertTrue(proofHolds(address(inst), id), "_isInstance's formula");
        V2Probe probe = new V2Probe();
        assertEq(probe.create2Of(id, keccak256(abi.encodePacked(hex"3d602d80600a3d3981f3", address(inst).code))), lit);
        vm.prank(address(inst));
        verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
        vm.prank(address(uint160(lit) ^ 1));
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(lit));
    }

    /// What each test of `take` stops, each account meeting one of the two. The proxy's code off the salt's
    /// address (a forged account): refused by the address, and the verifier stops its `init` before `take`.
    /// The salt's address under code of the attacker's choosing (the collision taken as found): refused by the
    /// code hash, so that it can neither record itself nor pull, and a stranger's allowance stays where it is;
    /// without that test such an account took every allowance left to the logic, not one contract's.
    function test_c5_safe_whatEachTestOfTakeStops() public {
        fundBoth();
        victimWithAllowance(1000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        // the code hash alone
        address f = forged(abi.encodeCall(V2Writer.nothing, ()));
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, offerHash);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        Miknah(f).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // the address alone
        bytes32 salt = keccak256("terms some attacker made collide");
        address at_ = instanceAt(salt);
        vm.etch(at_, address(new V2Thief()).code);
        (bool took, bool pulled) = V2Thief(at_).attack(address(logic), salt, offerHash, address(tok), VICTIM, 1000 ether);
        assertFalse(took, "take refuses other code at the instance's address");
        assertFalse(pulled, "and the logic pulls for nobody it did not record");
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertFalse(logic.opened(at_) || logic.opened(f) || logic.taken(offerHash));
        // both, through init
        open(t, quote);
        assertTrue(logic.opened(instanceOf(t)) && logic.taken(offerHash));
    }

    function instanceAt(bytes32 salt) internal view returns (address) {
        return addrOf(salt, proxyInitcode());
    }

    /// Nobody writes the record but a proxy's `init` at its own address: an `init` that fails after `take`
    /// leaves no record; a look-alike of other code passes the verifier's proof and stops at `take`; an instance
    /// that has ended keeps its record and has no act left that pulls.
    function test_c5_safe_noOneElseWritesTheRecord() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        // a proxy of another logic at this contract's own salt
        address p = likeProxyAt(id);
        assertTrue(proofHolds(p, id));
        // the paying side consents by its own call (a slot over the real instance's domain is no consent here)
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        Miknah(p).init(t, quote, ss, "", new address[](0), new bytes32[](0));
        // a forged account created through the deployer under this contract's salt: its own address
        address g = deployThrough(
            id,
            abi.encodePacked(
                vm.getCode("VULN.a2.t.sol:V2Forged"), abi.encode(address(logic), address(writer), abi.encodeCall(V2Writer.nothing, ()))
            )
        );
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        Miknah(g).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // a proxy at another salt, handed these terms
        Miknah other = Miknah(deployThrough(keccak256("other"), proxyInitcode()));
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        other.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // the instance itself, failing after take (the serving side withdrew its allowance)
        Miknah inst = deployProxy(t);
        vm.prank(SERVING);
        tok.approve(address(logic), 0);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.opened(address(inst)) || logic.taken(offerHash));
        assertFalse(logic.opened(p) || logic.opened(g) || logic.opened(address(other)));
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(inst)));
        // released by both sides: the record stays, no act pulls
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(SERVING);
        term(inst).release(sign(SERVING_PK, d), sign(PAYING_PK, d));
        assertEq(bench(address(inst)).status().phase, 3);
        assertTrue(logic.opened(address(inst)));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(inst).pay(0);
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// `_isInstance` across accounts, each holding the storage of a live case with a lapsing claim seat: the
    /// deployer's proxy at the case's salt answers; a forged account of the proxy's code elsewhere, the logic and
    /// the bench module answer UnknownSeat and `advance` there does nothing; a proxy of another logic at the
    /// case's salt passes the proof, and its code hash is another, so that the desk's code hash and the proof
    /// together leave the instance alone. The term module holds no seat member.
    function test_c5_safe_theAddressProofAcrossAccounts() public {
        bytes32 id = keccak256("a case");
        address src = forged(seatedData(id));
        address real = deployThrough(id, proxyInitcode());
        vm.copyStorage(src, real);
        address like = likeProxyAt(id);
        V2OwnLogic(like).plant(seatedData(id));
        vm.warp(vm.getBlockTimestamp() + 2);
        bytes32 h = logic.PROXY_CODEHASH();
        // the code hash and the proof, account by account
        assertTrue(real.codehash == h && proofHolds(real, id));
        assertTrue(src.codehash == h && !proofHolds(src, id));
        assertTrue(like.codehash != h && proofHolds(like, id));
        assertTrue(address(logic).codehash != h && !proofHolds(address(logic), id));
        assertTrue(address(benchModule).codehash != h && !proofHolds(address(benchModule), id));
        assertTrue(address(termModule).codehash != h && !proofHolds(address(termModule), id));
        // the deployer's proxy answers
        assertEq(Miknah(real).seatOf(id, 0).judge, JUDGE_A);
        assertEq(Miknah(real).advanceOf(id, 1).state, 4);
        assertEq(IGaleedVenue(like).advanceOf(id, 1).state, 4, "the proof holds for the code standing there");
        // the forged account answers nothing
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).seatOf(id, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).advanceOf(id, 1);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).outcomeOf(id, 1, 0, "");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).accept(id, 0);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).rule(id, 1, ENTRY_ID, 1, ENTRY, "");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(src).resign(id, 0, RESIGNATION_ID, RESIGNATION);
        vm.recordLogs();
        Miknah(src).advance(id, 1);
        assertEq(vm.getRecordedLogs().length, 0);
        assertEq(bench(src).status().seats, 2);
        // the logic and the bench module under the same storage
        vm.copyStorage(src, address(benchModule));
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        bench(address(benchModule)).advanceOf(id, 1);
        vm.recordLogs();
        benchModule.advance(id, 1);
        assertEq(vm.getRecordedLogs().length, 0);
        vm.copyStorage(src, address(logic));
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        logic.seatOf(id, 0);
        (bool ok,) = address(termModule).call(abi.encodeCall(IGaleedVenue.advanceOf, (id, 1)));
        assertFalse(ok);
        // and the deployer's proxy lapses the seat by its clock
        Miknah(real).advance(id, 1);
        assertEq(Miknah(real).seatOf(id, 1).state, 4);
    }

    /// A delegation designator of EIP-7702 as code (read the way a delegated account is read: 23 bytes, its own
    /// hash), at a stranger's address and at an instance's address: no code hash of the proxy, no proof of the
    /// address, no `take`. The pinned EVM is cancun; the reads are those of a delegated account under Prague.
    function test_c5_safe_aDelegationDesignatorIsNoInstance() public {
        bytes memory des = abi.encodePacked(hex"ef0100", address(logic));
        bytes32 salt = keccak256("an instance's salt");
        address[2] memory a = [address(0xE0A), instanceAt(salt)];
        for (uint256 k = 0; k < 2; k++) {
            vm.etch(a[k], des);
            assertTrue(a[k].codehash != logic.PROXY_CODEHASH());
            assertFalse(proofHolds(a[k], salt));
            vm.prank(a[k]);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(salt, keccak256("offer"));
        }
    }

    /// I: an account of the proxy's code that is no instance emits an instance's logs long after its creation,
    /// on its creator's call: here `Seated` naming a judge by a filing on forged storage, at a later block. The
    /// seat it names answers UnknownSeat. A reader that takes logs by their emitter (standard s1, s11) is not
    /// misled; one that reads "as it is created" as "only as it is created" would be.
    function test_c5_I_aForgedAccountEmitsSeatedLater() public {
        bytes32 id = keccak256("a forged case");
        address f = forged(seatedData(id));
        vm.roll(vm.getBlockNumber() + 100);
        vm.warp(vm.getBlockTimestamp() + 1000);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], ru[0]) = (1, 1);
        vm.expectEmit(true, true, true, true, f);
        emit IGaleedVenue.Seated(JUDGE_A, id, 2);
        vm.prank(THIEF);
        MiknahTerm(f).fileClaim(ty, ru, sg);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(id, 2);
    }

    // ===================================================================================================
    // 6. token behaviour
    // ===================================================================================================

    /// Every answer of `transferFrom` at `init`'s pull, and a token with no code: what arrived decides; every
    /// refusal leaves no record and no offer spent.
    function test_c6_safe_everyAnswerOfThePullAtInit() public {
        uint8[8] memory modes = [0, 1, 2, 3, 4, 5, 6, 7];
        bytes4[8] memory want = [
            bytes4(0),
            bytes4(0),
            MiknahStore.TransferFailed.selector,
            MiknahStore.PullShort.selector,
            MiknahStore.TransferFailed.selector,
            MiknahStore.TransferFailed.selector,
            MiknahStore.PullShort.selector,
            MiknahStore.TransferFailed.selector
        ];
        for (uint256 k = 0; k <= modes.length; k++) {
            uint256 snap = vm.snapshotState();
            address token_;
            if (k < modes.length) {
                V2Token vt = new V2Token();
                vt.setMode(modes[k]);
                vt.mint(SERVING, 1_000 ether);
                vt.mint(PAYING, 1_000 ether);
                vm.prank(SERVING);
                vt.approve(address(logic), type(uint256).max);
                vm.prank(PAYING);
                vt.approve(address(logic), type(uint256).max);
                token_ = address(vt);
            } else {
                token_ = address(0xDEAD); // no code: the call succeeds, nothing arrives
            }
            Q memory q = defaultQuote(true);
            q.token = token_;
            bytes memory quote = encodeQuote(q);
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            t.offer.token = token_;
            (, bytes32 offerHash) = contractIdOf(t);
            Miknah inst = deployProxy(t);
            bytes memory ss = servingSig(t);
            bytes memory ps = payingSig(t);
            bytes4 w = k < modes.length ? want[k] : MiknahStore.PullShort.selector;
            if (w == bytes4(0)) {
                inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
                assertTrue(logic.opened(address(inst)));
                assertEq(V2Token(token_).balanceOf(address(inst)), 413 ether);
            } else {
                vm.expectRevert(w);
                inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
                assertFalse(logic.opened(address(inst)) || logic.taken(offerHash));
            }
            vm.revertToState(snap);
        }
    }

    // ===================================================================================================
    // 7. clocks and windows
    // ===================================================================================================

    /// A ruling window's two sides through the address proof: at its last second `advance` does nothing and the
    /// judge rules; a second later the judge cannot and `advance` lapses the seat.
    function test_c7_safe_theRulingWindowsTwoSides() public {
        (Miknah inst, bytes32 id,,) = openLive();
        vm.warp(vm.getBlockTimestamp() + 1);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], ru[0]) = (0, 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, ru, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        IGaleedVenue.Seat memory s = inst.seatOf(id, 1);
        assertEq(s.state, 1);
        vm.warp(s.windowEnd);
        uint256 snap = vm.snapshotState();
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 1, "nothing due at the window's last second");
        assertEq(inst.advanceOf(id, 1).state, 1);
        judgeCall();
        inst.rule(id, 1, ENTRY_ID, 1, ENTRY, "");
        assertEq(inst.seatOf(id, 1).state, 2);
        vm.revertToState(snap);
        vm.warp(s.windowEnd + 1);
        judgeCall();
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        inst.rule(id, 1, ENTRY_ID, 1, ENTRY, "");
        assertEq(inst.advanceOf(id, 1).state, 4);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 4);
    }

    // ===================================================================================================
    // 8. signatures and replay
    // ===================================================================================================

    /// Offers signed under the three former logics' domains, under another chain's, a malleated slot, a paying
    /// slot over the former logic's instance address, and a second contract under one offer: all refused.
    function test_c8_safe_formerLogicsOtherChainsAndMalleatedSlots() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        bytes memory ps = payingSig(t);
        address[3] memory former = [LOGIC_FIRST, LOGIC_GATED, LOGIC_STEP0];
        for (uint256 k = 0; k < 3; k++) {
            bytes memory old = sign(SERVING_PK, verifier.digest(former[k], offerHash));
            vm.expectRevert(MiknahVerifier.BadServingSig.selector);
            inst.init(t, quote, old, ps, new address[](0), new bytes32[](0));
        }
        bytes32 dom5 = keccak256(
            abi.encode(
                keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"),
                keccak256("MIKNAH"),
                keccak256("1"),
                uint256(5),
                address(logic)
            )
        );
        bytes memory other = sign(SERVING_PK, keccak256(abi.encodePacked(hex"1901", dom5, offerHash)));
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, other, ps, new address[](0), new bytes32[](0));
        bytes memory ss = servingSig(t);
        (bytes32 r, bytes32 s_, uint8 v) = (bytes32(0), bytes32(0), uint8(0));
        assembly ("memory-safe") {
            r := mload(add(ss, 32))
            s_ := mload(add(ss, 64))
            v := byte(0, mload(add(ss, 96)))
        }
        bytes memory high = abi.encodePacked(
            r, bytes32(0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141 - uint256(s_)), v == 27 ? uint8(28) : uint8(27)
        );
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, high, ps, new address[](0), new bytes32[](0));
        address oldInstance = addrOf(id, abi.encodePacked(hex"3d602d80600a3d3981f3", runtimeOf(LOGIC_GATED)));
        bytes memory oldPaying = sign(PAYING_PK, verifier.digest(oldInstance, id));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, ss, oldPaying, new address[](0), new bytes32[](0));
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // the same offer, another paying side: one offer opens one contract
        uint256 pk2 = 0xC0FFEE;
        address paying2 = vm.addr(pk2);
        tok.mint(paying2, 1_000 ether);
        vm.prank(paying2);
        tok.approve(address(logic), type(uint256).max);
        ContractTerms memory t2 = t;
        (t2.payingKey, t2.payingFund) = (paying2, paying2);
        (bytes32 id2,) = contractIdOf(t2);
        Miknah inst2 = deployProxy(t2);
        bytes memory ps2 = sign(pk2, verifier.digest(address(inst2), id2));
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        inst2.init(t2, quote, ss, ps2, new address[](0), new bytes32[](0));
        assertFalse(logic.opened(address(inst2)));
    }

    // ===================================================================================================
    // 9. denial of service and gas
    // ===================================================================================================

    /// The address proof at a proxy's address: forty-five bytes copied and two hashes. The proxy of a probe stands
    /// for the instance (the same proof code over a 45-byte account). Measured from inside a call, where the
    /// account is warm as every called account is: forge runs a test's own calls each as a transaction of its own.
    function test_c9_safe_theAddressProofCostsLittle() public {
        V2Probe probe = new V2Probe();
        bytes32 salt = keccak256("probe");
        address p = deployThrough(salt, abi.encodePacked(hex"3d602d80600a3d3981f3", runtimeOf(address(probe))));
        (bool ok, uint256 spent) = new V2Meter().proof(p, salt);
        emit log_named_uint("gas of _isInstance at a 45-byte account", spent);
        assertTrue(ok);
        assertLt(spent, 2_000, "the proof costs under two thousand gas");
        (ok,) = probe.isInstance(salt);
        assertFalse(ok);
        (ok,) = V2Probe(p).isInstance(keccak256("another salt"));
        assertFalse(ok);
    }

    /// A stranger ahead of the parties: it deploys the proxy (the same instance), tries to spend the offer or to
    /// record an account by every look-alike, and blocks nothing; the parties open as they would have.
    function test_c9_safe_aStrangerAheadBlocksNothing() public {
        fundBoth();
        victimWithAllowance(1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        vm.startPrank(THIEF);
        address p = deployThrough(id, proxyInitcode());
        assertEq(p, instanceOf(t));
        vm.stopPrank();
        address f = forged(abi.encodeCall(V2Writer.nothing, ()));
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, offerHash);
        address like = likeProxyAt(keccak256("like"));
        vm.prank(like);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, offerHash);
        assertFalse(logic.taken(offerHash));
        Miknah(p).init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(p) && logic.taken(offerHash));
    }
}
