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
import {ContractTerms, Amendment, Item} from "../src/interfaces.sol";
import {Forged} from "./Instance.forged.t.sol";
import {MockERC20} from "./replay/MockERC20.sol";

/// `_isInstance` exposed: run by `delegatecall` from a forty-five byte proxy, it answers for that proxy's account.
contract SecA2Probe is MiknahStore {
    function isInstance(bytes32 id) external view returns (bool) {
        return _isInstance(id);
    }
}

/// Storage of a live contract nobody opened, for an account of the proxy's code that its own constructor wrote:
/// an accepted standing seat, a credit to the judge nobody earned, and an armed draw over a panel of its writing.
contract SecA2Writer is MiknahStore {
    struct W {
        bytes32 id;
        address logic;
        address token;
        address serving;
        address paying;
        address judge;
        bytes32 word;
        bytes32 quote;
        address[] members;
        bytes32[] words;
    }

    function write(W calldata w) external {
        _phase = 2;
        _logic = w.logic;
        (servingKey, payingKey) = (w.serving, w.paying);
        (servingPayout, servingFund, payingFund) = (w.serving, w.serving, w.paying);
        _token = w.token;
        period = 30 days;
        (rulingWindow, offerWindow) = (14 days, 3 days);
        (_termsHash, _amanahHash, _quoteHash, caseId) = (keccak256("a document nobody signed"), w.word, w.quote, w.id);
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: 10 ether}));
        dues = 10 ether;
        SeatRec storage s = _seats.push();
        (s.judge, s.accepted) = (w.judge, uint64(block.timestamp));
        standing = 1;
        _claimable[w.judge][w.token] = 100 ether;
        unpaid = 100 ether;
        pendingDraw = true;
        drawBlock = uint64(block.number);
        panelHash = keccak256(abi.encode(w.members, w.words));
        panelSize = w.members.length;
        _eligible.push((1 << w.members.length) - 1);
        _drawn.push(0);
    }
}

/// A logic of an attacker's own behind the same forty-five bytes: every registry question answers yes and every
/// other call runs the real logic's code on the storage of whoever delegates to it.
contract SecA2Lookalike {
    address internal immutable REAL;

    constructor(address real) {
        REAL = real;
    }

    function funds(address, address) external pure returns (bool) {
        return true;
    }

    function consented(address, bytes32) external pure returns (bool) {
        return true;
    }

    fallback() external {
        address real = REAL;
        assembly {
            calldatacopy(0, 0, calldatasize())
            let ok := delegatecall(gas(), real, 0, calldatasize(), 0, 0)
            returndatacopy(0, 0, returndatasize())
            if iszero(ok) { revert(0, returndatasize()) }
            return(0, returndatasize())
        }
    }
}

/// Free code for an address: relays a call and reports whether it went through.
contract SecA2Relay {
    function run(address to, bytes calldata data) external returns (bool ok, bytes memory ret) {
        (ok, ret) = to.call(data);
    }
}

/// A settlement token whose first `transferFrom` runs the calls it is armed with, from its own address, and keeps
/// what each answered and whether the logic had recorded `watch` at that moment.
contract SecA2HookToken {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public decimals = 18;
    address[] internal to_;
    bytes[] internal data_;
    bool[] public oks;
    bytes[] public rets;
    bool internal fired;
    address public logic;
    address public watch;
    bool public watchedOpened;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function arm(address logic_, address watch_, address[] calldata to, bytes[] calldata data) external {
        (logic, watch) = (logic_, watch_);
        for (uint256 i = 0; i < to.length; i++) {
            to_.push(to[i]);
            data_.push(data[i]);
        }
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
        if (!fired && to_.length != 0) {
            fired = true;
            watchedOpened = Miknah(logic).opened(watch);
            for (uint256 i = 0; i < to_.length; i++) {
                (bool ok, bytes memory r) = to_[i].call(data_[i]);
                oks.push(ok);
                rets.push(r);
            }
        }
        return true;
    }
}

/// SEC seat, round A2: the record `init` makes (`take`, `_opened`, `pull`) and the judge's face proving its own
/// address (`_isInstance`), on the bytes of `proxyCodeHash` 0x65935960…fcee.
contract SecA2 is MiknahBase {
    address internal constant STRANGER = address(0x5EC0);
    address internal constant LOOT = address(0x1007);
    address internal constant VICTIM = address(0xF00D);
    address internal constant SF = address(0x5F00D); // the serving side's outside fund
    address internal constant PF = address(0x9F00D); // the paying side's outside fund
    address internal constant GUILD2 = address(uint160(uint256(keccak256("sec a2 guild 2"))));
    address internal constant M1 = address(uint160(uint256(keccak256("sec a2 member 1"))));
    address internal constant M2 = address(uint160(uint256(keccak256("sec a2 member 2"))));
    address internal constant M3 = address(uint160(uint256(keccak256("sec a2 member 3"))));
    uint256 internal constant SLOT_PAYOUT = 55;
    uint256 internal constant SLOT_TAKEN = 63;
    uint256 internal constant SLOT_OPENED = 64;
    bytes10 internal constant INIT_PREFIX = 0x3d602d80600a3d3981f3;
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");

    function setUp() public {
        setUpBase();
    }

    // ------------------------------------------------------------------ helpers

    function _status(address i) internal view returns (MiknahStore.Status memory) {
        return MiknahBench(i).status();
    }

    function _runtimeOf(address l) internal pure returns (bytes memory) {
        return abi.encodePacked(hex"363d3d373d3d3d363d73", l, hex"5af43d82803e903d91602b57fd5bf3");
    }

    function _at(bytes32 salt, bytes memory initcode) internal pure returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(initcode))))));
    }

    function _count(bytes memory code, bytes32 word) internal pure returns (uint256 seen) {
        for (uint256 i = 0; i + 32 <= code.length; i++) {
            bytes32 x;
            assembly ("memory-safe") {
                x := mload(add(add(code, 32), i))
            }
            if (x == word) seen++;
        }
    }

    function _initCall(ContractTerms memory t, bytes memory quote, address[] memory m, bytes32[] memory w)
        internal
        view
        returns (bytes memory)
    {
        return abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), m, w));
    }

    function _none() internal pure returns (address[] memory m, bytes32[] memory w) {
        m = new address[](0);
        w = new bytes32[](0);
    }

    function _file(address i, address from, uint8 ty_, uint8 rg_) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ty_, rg_);
        vm.prank(from);
        MiknahTerm(i).fileClaim(ty, rg, sg);
    }

    // ==================================================================
    // 1. one address, written in four places
    // ==================================================================

    /// The fifty-five bytes `miknah.terms/1` s1 spells, the fixture's `proxyInitcode()`, the deployer's own answer, the
    /// test `_isInstance` makes from the account's own code, the verifier's address proof and the logic's `take`:
    /// one address for every salt. (`take` is pranked from the proxy here to show what its two tests accept; the
    /// proxy's own code calls it from `init` alone.)
    function testFuzz_a2_oneAddressInEveryWriting(bytes32 salt, bytes32 offerHash) public {
        bytes memory lit = abi.encodePacked(
            hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"
        );
        assertEq(lit.length, 55);
        assertEq(keccak256(lit), keccak256(proxyInitcode()));
        address p = deployThrough(salt, lit);
        assertEq(p, _at(salt, lit), "the deployer's answer");
        assertEq(keccak256(abi.encodePacked(INIT_PREFIX, p.code)), keccak256(lit), "_isInstance's creation code");
        assertEq(p.codehash, logic.PROXY_CODEHASH());
        // the probe's own forty-five byte proxy at the same salt: `_isInstance` holds there and nowhere else
        SecA2Probe probe = new SecA2Probe();
        address pp = deployThrough(salt, abi.encodePacked(INIT_PREFIX, _runtimeOf(address(probe))));
        assertTrue(SecA2Probe(pp).isInstance(salt));
        assertFalse(SecA2Probe(pp).isInstance(keccak256(abi.encode(salt))));
        assertFalse(probe.isInstance(salt), "the probe at its own address is no instance");
        // the logic: a wrong salt, then the right one
        vm.prank(p);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(keccak256(abi.encode(salt)), offerHash);
        vm.prank(p);
        logic.take(salt, offerHash);
        assertTrue(logic.opened(p));
        assertTrue(logic.taken(offerHash));
    }

    /// The verifier's `_instanceOf`: a real contract's address passes `check`, any other caller is `WrongAddress`.
    function test_a2_theVerifierNamesTheSameAddress() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        address at = instanceOf(t);
        assertEq(at, _at(id, proxyInitcode()));
        Miknah p = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        (address[] memory m, bytes32[] memory w) = _none();
        vm.prank(address(p));
        MiknahVerifier.Checked memory c = verifier.check(t, quote, ss, ps, m, w);
        assertEq(c.id, id);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        verifier.check(t, quote, ss, ps, m, w);
    }

    /// The constructor's two hashes are of `address(this)`: a second logic at another address embeds the creation
    /// code hash of its own proxy and not the canonical one, and a proxy of it is no caller the canonical logic
    /// records.
    function test_a2_theConstructorHashesItsOwnAddress() public {
        Miknah l2 = new Miknah();
        bytes32 own = keccak256(abi.encodePacked(INIT_PREFIX, _runtimeOf(address(l2))));
        bytes32 canon = keccak256(proxyInitcode());
        assertEq(_count(address(l2).code, own), 1);
        assertEq(_count(address(l2).code, canon), 0);
        assertEq(_count(address(logic).code, canon), 1, "the one immutable, read by take alone");
        assertEq(_count(address(logic).code, own), 0);
        assertEq(l2.PROXY_CODEHASH(), keccak256(_runtimeOf(address(l2))));
        bytes32 salt = keccak256("a proxy of the second logic");
        address p2 = deployThrough(salt, abi.encodePacked(INIT_PREFIX, _runtimeOf(address(l2))));
        vm.prank(p2);
        l2.take(salt, bytes32(uint256(1)));
        assertTrue(l2.opened(p2), "its own logic's registry");
        vm.prank(p2);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, bytes32(uint256(1)));
        assertFalse(logic.opened(p2));
    }

    // ==================================================================
    // 2. who can be recorded
    // ==================================================================

    /// Every account that meets one test of `take` and not the other, and the one that meets both and has not run
    /// `init`: none is recorded, none spends an offer, none pulls.
    function test_a2_nobodyButAnInitIsRecorded() public {
        fundBoth();
        tok.mint(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        bytes memory pullIt = abi.encodeCall(Miknah.pull, (VICTIM, VICTIM, address(tok), 1000 ether));
        // the code alone: an account of the proxy's runtime its own constructor made, under this contract's id
        SecA2Writer wr = new SecA2Writer();
        address f = _forgeAt(wr, id);
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, oh);
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1000 ether);
        (address[] memory m, bytes32[] memory w) = _none();
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        Miknah(f).init(t, quote, ss, ps, m, w);
        // the address alone, of a contract nobody opens: a key standing there, then free code standing there
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        (bytes32 id2, bytes32 oh2) = contractIdOf(t2);
        address at = instanceOf(t2);
        vm.prank(at);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id2, oh2);
        vm.etch(at, address(new SecA2Relay()).code);
        (bool ok, bytes memory r) = SecA2Relay(at).run(address(logic), abi.encodeCall(Miknah.take, (id2, oh2)));
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.NotInstance.selector);
        (ok, r) = SecA2Relay(at).run(address(logic), pullIt);
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.NotInstance.selector);
        assertFalse(logic.taken(oh2));
        // an account that proves its own address to the verifier: a proxy of a lookalike logic under this id
        SecA2Lookalike evil = new SecA2Lookalike(address(logic));
        ContractTerms memory u = namedTerms(JUDGE_A, quote);
        (bytes32 uid, bytes32 uoh) = contractIdOf(u);
        address a = deployThrough(uid, abi.encodePacked(INIT_PREFIX, _runtimeOf(address(evil))));
        bytes memory uss = servingSig(u);
        bytes memory ups = sign(PAYING_PK, verifier.digest(a, uid));
        vm.expectRevert(MiknahStore.NotInstance.selector);
        Miknah(a).init(u, quote, uss, ups, m, w);
        assertFalse(logic.taken(uoh));
        // both tests met and no init: the true proxy, under a salt no terms hash to
        bytes32 bare = keccak256("no terms hash to this");
        address p = deployThrough(bare, proxyInitcode());
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        Miknah(p).init(t, quote, ss, ps, m, w);
        for (uint256 k = 0; k < 5; k++) {
            address x = [f, at, a, p, address(evil)][k];
            assertFalse(logic.opened(x));
        }
        assertFalse(logic.taken(oh));
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        // and the contract opens on its own instance, once
        Miknah inst = deployProxy(t);
        inst.init(t, quote, ss, ps, m, w);
        assertTrue(logic.opened(address(inst)));
    }

    function _forgeAt(SecA2Writer wr, bytes32 id) internal returns (address f) {
        address[] memory m = new address[](2);
        bytes32[] memory w = new bytes32[](2);
        (m[0], m[1], w[0], w[1]) = (M1, M2, WORD, WORD);
        SecA2Writer.W memory x = SecA2Writer.W({
            id: id,
            logic: address(logic),
            token: address(tok),
            serving: address(0xC0),
            paying: address(0xC1),
            judge: JUDGE_A,
            word: WORD,
            quote: keccak256(encodeQuote(defaultQuote(true))),
            members: m,
            words: w
        });
        f = address(new Forged(address(logic), address(wr), abi.encodeCall(SecA2Writer.write, (x))));
        assertEq(f.codehash, logic.PROXY_CODEHASH());
    }

    // ==================================================================
    // 3. an `init` that fails after `take`
    // ==================================================================

    /// The call ran `take` (its two writes are in the record of the call) and the failure undid both: the offer is
    /// not marked, the account is not recorded, no money moved.
    function _undone(address inst, bytes memory call_, bytes32 oh, bytes4 err) internal {
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.startStateDiffRecording();
        (bool ok, bytes memory ret) = inst.call(call_);
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        assertFalse(ok, "init failed");
        assertEq(bytes4(ret), err, "where it failed");
        bytes32 sT = keccak256(abi.encode(oh, SLOT_TAKEN));
        bytes32 sO = keccak256(abi.encode(inst, SLOT_OPENED));
        bool sawT;
        bool sawO;
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (s.account != address(logic) || !s.isWrite) continue;
                if (s.slot == sT) sawT = true;
                if (s.slot == sO) sawO = true;
            }
        }
        assertTrue(sawT && sawO, "take ran in the failed call");
        assertEq(vm.load(address(logic), sT), bytes32(0));
        assertEq(vm.load(address(logic), sO), bytes32(0));
        assertFalse(logic.opened(inst));
        assertFalse(logic.taken(oh));
        assertEq(_status(inst).phase, 0);
        assertEq(tok.balanceOf(PAYING), p0);
        assertEq(tok.balanceOf(SERVING), s0);
    }

    function _named(Q memory q) internal returns (address inst, bytes memory call_, bytes32 oh) {
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (, oh) = contractIdOf(t);
        inst = address(deployProxy(t));
        (address[] memory m, bytes32[] memory w) = _none();
        call_ = _initCall(t, quote, m, w);
    }

    function _guild(address g, address[] memory m, bytes32[] memory w) internal returns (address inst, bytes memory call_, bytes32 oh) {
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(g, WORD, quote);
        (, oh) = contractIdOf(t);
        inst = address(deployProxy(t));
        call_ = _initCall(t, quote, m, w);
    }

    function _engage(address g, address[] memory m, bytes32[] memory w) internal {
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 expires = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(g, g);
        pbook.engage(key, m, w, keccak256("roster"), expires, address(0));
        vm.roll(vm.getBlockNumber() + 1);
    }

    function test_a2_everyFailureBehindTakeUndoesTheRecord() public {
        fundBoth();
        address inst;
        bytes memory call_;
        bytes32 oh;
        // a price that does not answer
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken) = (address(tok), address(0xDEAD));
        (inst, call_, oh) = _named(q);
        _undone(inst, call_, oh, MiknahStore.RateStale.selector);
        // the escrow past 2^256 - 1
        {
            bytes memory quote = encodeQuote(defaultQuote(true));
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            (t.offer.fee, t.offer.depositPeriods) = (type(uint256).max - 1, 1);
            (, oh) = contractIdOf(t);
            inst = address(deployProxy(t));
            (address[] memory m0, bytes32[] memory w0) = _none();
            _undone(inst, _initCall(t, quote, m0, w0), oh, MiknahStore.FeeOverflow.selector);
        }
        // the cap
        q = defaultQuote(true);
        q.amountCap = 1;
        (inst, call_, oh) = _named(q);
        _undone(inst, call_, oh, MiknahStore.OverCap.selector);
        // a named judge with a panel handed in
        {
            bytes memory quote = encodeQuote(defaultQuote(true));
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            (, oh) = contractIdOf(t);
            inst = address(deployProxy(t));
            address[] memory m1 = new address[](1);
            bytes32[] memory w1 = new bytes32[](1);
            (m1[0], w1[0]) = (M1, WORD);
            _undone(inst, _initCall(t, quote, m1, w1), oh, MiknahStore.BadTerms.selector);
        }
        // the guild track's five refusals at the freezing
        address[] memory m = new address[](3);
        bytes32[] memory w = new bytes32[](3);
        (m[0], m[1], m[2], w[0], w[1], w[2]) = (M1, M2, M3, WORD, WORD, WORD);
        (inst, call_, oh) = _guild(GUILD2, m, w);
        _undone(inst, call_, oh, MiknahVerifier.NoPanel.selector);
        _engage(GUILD2, m, w);
        address[] memory m2 = new address[](2);
        bytes32[] memory w2 = new bytes32[](2);
        (m2[0], m2[1], w2[0], w2[1]) = (M1, M2, WORD, WORD);
        (inst, call_, oh) = _guild(GUILD2, m2, w2);
        _undone(inst, call_, oh, MiknahVerifier.PanelMismatch.selector);
        {
            uint256 snap = vm.snapshotState();
            vm.etch(address(pbook), "");
            (inst, call_, oh) = _guild(GUILD2, m, w);
            _undone(inst, call_, oh, MiknahVerifier.PanelBookMissing.selector);
            vm.revertToState(snap);
        }
        bytes32[] memory wx = new bytes32[](3);
        (wx[0], wx[1], wx[2]) = (keccak256("another word"), keccak256("another word"), keccak256("another word"));
        address g3 = address(uint160(uint256(keccak256("sec a2 guild 3"))));
        _engage(g3, m, wx);
        (inst, call_, oh) = _guild(g3, m, wx);
        _undone(inst, call_, oh, MiknahVerifier.PanelWord.selector);
        address[] memory mp = new address[](2);
        (mp[0], mp[1]) = (SERVING, PAYING);
        address g4 = address(uint160(uint256(keccak256("sec a2 guild 4"))));
        _engage(g4, mp, w2);
        (inst, call_, oh) = _guild(g4, mp, w2);
        _undone(inst, call_, oh, MiknahVerifier.NoMembers.selector);
        // the first pull, then the second after the first went through
        vm.prank(PAYING);
        tok.approve(address(logic), 0);
        (inst, call_, oh) = _named(defaultQuote(true));
        _undone(inst, call_, oh, MiknahStore.TransferFailed.selector);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(SERVING);
        tok.approve(address(logic), 0);
        _undone(inst, call_, oh, MiknahStore.TransferFailed.selector);
        // and the same instance opens once its side's allowance is back
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        (bool ok,) = inst.call(call_);
        assertTrue(ok);
        assertTrue(logic.opened(inst));
        assertTrue(logic.taken(oh));
    }

    /// Whatever gas `init` is sent with: recorded exactly where it opened.
    function test_a2_aStarvedInitIsRecordedExactlyWhereItOpened() public {
        fundBoth();
        (address inst, bytes memory call_, bytes32 oh) = _named(defaultQuote(true));
        uint256 opened_;
        uint256 refused;
        for (uint256 g = 150_000; g <= 3_000_000; g += 50_000) {
            uint256 snap = vm.snapshotState();
            (bool ok,) = inst.call{gas: g}(call_);
            assertEq(logic.opened(inst), ok);
            assertEq(logic.taken(oh), ok);
            assertEq(_status(inst).phase, ok ? 2 : 0);
            assertEq(tok.balanceOf(inst), ok ? 413 ether : 0);
            if (ok) opened_++;
            else refused++;
            vm.revertToState(snap);
        }
        assertGt(opened_, 0);
        assertGt(refused, 0);
    }

    // ==================================================================
    // 4. re-entry between `take` and the pulls
    // ==================================================================

    /// Inside the first pull of `init` the logic has recorded the instance and the instance is not yet open. From the
    /// token's callback every path to the instance's money, and the logic's two members, are shut.
    function test_a2_insideInitsFirstPull_theRecordServesNobody() public {
        SecA2HookToken h = new SecA2HookToken();
        tok = MockERC20(address(h));
        fundBoth();
        h.mint(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        h.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        (address[] memory m, bytes32[] memory w) = _none();
        bytes memory initIt = _initCall(t, quote, m, w);
        Amendment memory am;
        address[] memory to = new address[](11);
        bytes[] memory data = new bytes[](11);
        (to[0], data[0]) = (address(logic), abi.encodeCall(Miknah.take, (id, bytes32(uint256(7)))));
        (to[1], data[1]) = (address(logic), abi.encodeCall(Miknah.pull, (VICTIM, VICTIM, address(h), 1000 ether)));
        (to[2], data[2]) = (address(inst), initIt);
        (to[3], data[3]) = (address(inst), abi.encodeCall(MiknahTerm.pay, (uint64(0))));
        (to[4], data[4]) = (address(inst), abi.encodeCall(MiknahTerm.credit, (uint64(0))));
        (to[5], data[5]) = (address(inst), abi.encodeCall(MiknahTerm.register, (am, "", "")));
        (to[6], data[6]) = (address(inst), abi.encodeCall(MiknahTerm.claimOnce, (0)));
        (to[7], data[7]) = (address(inst), abi.encodeCall(Miknah.sweep, (LOOT, address(h))));
        (to[8], data[8]) = (address(inst), abi.encodeCall(Miknah.redraw, (m, w)));
        (to[9], data[9]) = (address(inst), abi.encodeCall(Miknah.advance, (id, uint64(0))));
        (to[10], data[10]) = (address(inst), abi.encodeCall(Miknah.commit, (id, bytes32(uint256(1)))));
        h.arm(address(logic), address(inst), to, data);
        (bool ok,) = address(inst).call(initIt);
        assertTrue(ok);
        assertTrue(h.watchedOpened(), "the record stood while the callback ran");
        assertEq(h.count(), 11);
        bytes4[11] memory want = [
            MiknahStore.NotInstance.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.NotOpen.selector
        ];
        for (uint256 k = 0; k < 11; k++) {
            assertFalse(h.oks(k));
            assertEq(bytes4(h.rets(k)), want[k]);
        }
        assertEq(h.balanceOf(VICTIM), 1000 ether);
        assertEq(h.balanceOf(LOOT), 0);
        assertEq(_status(address(inst)).phase, 2);
    }

    // ==================================================================
    // 5. what every pull reads
    // ==================================================================

    /// A contract with an outside fund on each side and a stranger beside them who left the logic an allowance and
    /// bound itself to another key. Every pull site runs once or more (`init` twice, `pay`, `register` twice,
    /// `respondPay`, `contest` and `followUp` through a fee row's shortfall): each `Pulled` the logic emits names
    /// this instance, the terms' token, and a (key, fund) pair the terms wrote; the stranger is untouched.
    function test_a2_everyPullReadsTheWordsInitWrote() public {
        fundBoth();
        for (uint256 k = 0; k < 3; k++) {
            address a = [SF, PF, VICTIM][k];
            tok.mint(a, 1_000_000 ether);
            vm.prank(a);
            tok.approve(address(logic), type(uint256).max);
        }
        vm.prank(SF);
        logic.acceptFunding(SERVING);
        vm.prank(PF);
        logic.acceptFunding(PAYING);
        vm.prank(VICTIM);
        logic.acceptFunding(address(0xC0FFEE));
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingFund, t.payingFund) = (SF, PF);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        address i = address(inst);
        (address[] memory m, bytes32[] memory w) = _none();
        vm.recordLogs();
        vm.expectCall(address(logic), abi.encodeCall(Miknah.take, (id, oh)), 1);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        uint256 n = _pulls(i, 2);
        // a period's dues with the standby fee
        vm.warp(vm.getBlockTimestamp() + 1);
        vm.prank(PAYING);
        MiknahTerm(i).pay(0);
        n += _pulls(i, 1);
        // an amendment that raises the dues and the bond: both sides bring their net
        {
            Item[] memory items = new Item[](1);
            items[0] = Item(10 ether, 1, 0, 0);
            Amendment memory a;
            (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice) =
                (keccak256("terms document"), 1, items, 3, 60 ether, 1);
            a.amendmentHash = keccak256("amendment 1");
            bytes32 d = verifier.digest(i, verifier.hashAmendment(a));
            MiknahTerm(i).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        }
        n += _pulls(i, 2);
        // three periods unpaid; the serving side files on them and on the notice, the paying side on the bond
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD));
        _file(i, SERVING, 0, 2);
        _file(i, PAYING, 1, 1);
        assertEq(MiknahBench(i).claimOf(0).demand, 440 ether);
        n += _pulls(i, 0);
        vm.prank(SERVING);
        MiknahTerm(i).respondPay(1, "");
        n += _pulls(i, 1);
        vm.prank(PAYING);
        MiknahTerm(i).contest(0, "");
        n += _pulls(i, 1);
        vm.prank(SERVING);
        MiknahTerm(i).followUp(0, "");
        n += _pulls(i, 1);
        bytes32 eh = sha256(ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        n += _pulls(i, 0);
        assertEq(n, 8);
        assertEq(tok.balanceOf(VICTIM), 1_000_000 ether, "the stranger beside them");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether, "the serving key, its fund outside");
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether, "the paying key, its fund outside");
    }

    /// The `Pulled` logs since the last call: exactly `want`, each of this instance and token and a (key, fund) pair
    /// of the terms.
    function _pulls(address i, uint256 want) internal returns (uint256 n) {
        Vm.Log[] memory logs = vm.getRecordedLogs();
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].topics.length == 0 || logs[k].topics[0] != PULLED) continue;
            assertEq(logs[k].emitter, address(logic), "only the logic emits it");
            address key = address(uint160(uint256(logs[k].topics[1])));
            address fund = address(uint160(uint256(logs[k].topics[2])));
            (address token_, address inst_,) = abi.decode(logs[k].data, (address, address, uint256));
            assertEq(inst_, i);
            assertEq(token_, address(tok));
            assertTrue((key == SERVING && fund == SF) || (key == PAYING && fund == PF), "a pair the terms wrote");
            n++;
        }
        assertEq(n, want, "pulls in this step");
        vm.recordLogs();
    }

    /// A fund written as the side's own key is read at that key's current key at every pull (standard s2a): the
    /// address pulled from is then one `init` did not write, and it is the key that took up the record.
    function test_a2_aFundWrittenAsTheKeyIsPulledAtTheCurrentKey() public {
        (Miknah inst,,,) = openLive();
        address p2 = vm.addr(0xB0B2);
        vm.prank(PAYING);
        sbook.declare(p2);
        vm.prank(p2);
        sbook.accede(PAYING);
        tok.mint(p2, 1000 ether);
        vm.prank(p2);
        tok.approve(address(logic), type(uint256).max);
        uint256 before = tok.balanceOf(PAYING);
        vm.warp(vm.getBlockTimestamp() + 1);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        MiknahTerm(address(inst)).pay(0);
        vm.expectEmit(true, true, false, true, address(logic));
        emit MiknahStore.Pulled(PAYING, p2, address(tok), address(inst), 101 ether);
        vm.prank(p2);
        MiknahTerm(address(inst)).pay(0);
        assertEq(tok.balanceOf(PAYING), before, "the key that handed its record on pays nothing");
        assertEq(tok.balanceOf(p2), 899 ether);
    }

    // ==================================================================
    // 6. a proxy at an instance's address, before `init`
    // ==================================================================

    /// Every member of the three contracts' interfaces, each bench member again under the view tag, no calldata and
    /// an unknown selector, from four senders: what is written survives only in the senders' own payout slots, on
    /// this account alone; the logic's and the token's storage are not touched. Its own contract then opens on it
    /// and pulls what it always does, and a payout a judge registered before `init` is the judge's own.
    function test_a2_aProxyBeforeInit_everyEntryFromEverySender() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        ContractTerms memory other = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        Miknah p = deployProxy(t);
        address[4] memory who = [STRANGER, JUDGE_A, SERVING, PAYING];
        vm.startStateDiffRecording();
        uint256 went;
        for (uint256 k = 0; k < 4; k++) {
            bytes[] memory cs = _entries(p, other, quote, id, oh, who[k]);
            for (uint256 c = 0; c < cs.length; c++) {
                vm.prank(who[k], who[k]);
                (bool ok,) = address(p).call(cs[c]);
                if (ok) went++;
            }
        }
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (!s.isWrite || s.reverted) continue;
                assertEq(s.account, address(p), "no other account's storage");
                bool mine = uint256(s.slot) == 1;
                for (uint256 k = 0; k < 4; k++) {
                    if (s.slot == keccak256(abi.encode(who[k], SLOT_PAYOUT))) mine = true;
                }
                assertTrue(mine, "the guard, or a sender's own payout");
            }
        }
        emit log_named_uint("calls that went through, of 4 x 77", went);
        for (uint256 s = 0; s <= 64; s++) {
            assertEq(vm.load(address(p), bytes32(s)), bytes32(0), "every fixed slot is empty");
        }
        for (uint256 k = 0; k < 4; k++) {
            (address po,) = p.accountOf(who[k], address(tok));
            assertEq(po, _payoutFor(who[k]), "each sender's own, and nobody else's");
        }
        assertFalse(logic.opened(address(p)));
        assertFalse(logic.taken(oh));
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        p.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(p)));
        assertEq(p0 - tok.balanceOf(PAYING), 363 ether);
        assertEq(s0 - tok.balanceOf(SERVING), 50 ether);
        // the judge's fee goes where the judge itself said before init
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        MiknahTerm(address(p)).pay(0);
        p.sweep(JUDGE_A, address(tok));
        assertEq(tok.balanceOf(_payoutFor(JUDGE_A)), 1 ether);
    }

    function _payoutFor(address a) internal pure returns (address) {
        return address(uint160(uint256(keccak256(abi.encode("payout", a)))));
    }

    function _entries(Miknah p, ContractTerms memory other, bytes memory quote, bytes32 id, bytes32 oh, address me)
        internal
        view
        returns (bytes[] memory cs)
    {
        cs = new bytes[](77);
        uint256 n;
        (address[] memory m, bytes32[] memory w) = _none();
        Amendment memory am;
        // the logic's thirty-three
        cs[n++] = abi.encodeCall(Miknah.init, (other, quote, servingSig(other), payingSig(other), m, w));
        cs[n++] = abi.encodeCall(Miknah.pull, (PAYING, PAYING, address(tok), 1 ether));
        cs[n++] = abi.encodeCall(Miknah.acceptFunding, (me));
        cs[n++] = abi.encodeCall(Miknah.funds, (me, me));
        cs[n++] = abi.encodeCall(Miknah.take, (id, oh));
        cs[n++] = abi.encodeCall(Miknah.opened, (address(p)));
        cs[n++] = abi.encodeCall(Miknah.taken, (oh));
        cs[n++] = abi.encodeCall(Miknah.consent, (me, id));
        cs[n++] = abi.encodeCall(Miknah.consented, (me, id));
        cs[n++] = abi.encodeCall(Miknah.owed, (me, address(tok)));
        cs[n++] = abi.encodeCall(Miknah.redraw, (m, w));
        cs[n++] = abi.encodeCall(Miknah.seatOf, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.quoteType, ());
        cs[n++] = abi.encodeCall(Miknah.extraType, ());
        cs[n++] = abi.encodeCall(Miknah.partyRoles, ());
        cs[n++] = abi.encodeCall(Miknah.successionBook, ());
        cs[n++] = abi.encodeCall(Miknah.routeGas, ());
        cs[n++] = abi.encodeCall(Miknah.rule, (id, uint64(0), sha256(ENTRY), uint64(0), ENTRY, bytes("")));
        cs[n++] = abi.encodeCall(Miknah.resign, (id, uint64(0), sha256(RESIGNATION), RESIGNATION));
        cs[n++] = abi.encodeCall(Miknah.advance, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.sweep, (me, address(tok)));
        cs[n++] = abi.encodeCall(Miknah.outcomeOf, (id, uint64(0), uint64(0), bytes("")));
        cs[n++] = abi.encodeCall(Miknah.advanceOf, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.accept, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.commit, (id, id));
        cs[n++] = abi.encodeCall(Miknah.setPayout, (me, _payoutFor(me)));
        cs[n++] = abi.encodeCall(Miknah.withdraw, (address(tok), me, _payoutFor(me)));
        cs[n++] = abi.encodeCall(Miknah.accountOf, (me, address(tok)));
        cs[n++] = abi.encodeCall(Miknah.engage, (id, m, w, id, uint64(0), address(0)));
        cs[n++] = abi.encodeCall(Miknah.panelBook, ());
        cs[n++] = abi.encodeCall(Miknah.modules, ());
        cs[n++] = abi.encodeWithSignature("LOGIC()");
        cs[n++] = abi.encodeWithSignature("PROXY_CODEHASH()");
        // the term module's twelve
        cs[n++] = abi.encodeCall(MiknahTerm.pay, (uint64(0)));
        cs[n++] = abi.encodeCall(MiknahTerm.credit, (uint64(0)));
        cs[n++] = abi.encodeCall(MiknahTerm.register, (am, "", ""));
        cs[n++] = abi.encodeCall(MiknahTerm.claimOnce, (0));
        cs[n++] = abi.encodeCall(MiknahTerm.fileClaim, (new uint8[](1), new uint8[](1), new bytes[](1)));
        cs[n++] = abi.encodeCall(MiknahTerm.respondPay, (uint64(0), ""));
        cs[n++] = abi.encodeCall(MiknahTerm.contest, (uint64(0), ""));
        cs[n++] = abi.encodeCall(MiknahTerm.followUp, (uint64(0), ""));
        cs[n++] = abi.encodeCall(MiknahTerm.settle, (uint64(0), 0, type(uint256).max, "", ""));
        cs[n++] = abi.encodeCall(MiknahTerm.advanceClaim, (uint64(0)));
        cs[n++] = abi.encodeCall(MiknahTerm.terminate, (uint8(0), ""));
        cs[n++] = abi.encodeCall(MiknahTerm.release, ("", ""));
        // the bench module's fifteen, plain and under the view tag
        bytes[15] memory b = [
            abi.encodeCall(MiknahBench.outcomeOf, (id, uint64(0), uint64(0), bytes(""))),
            abi.encodeCall(MiknahBench.advanceOf, (id, uint64(0))),
            abi.encodeCall(MiknahBench.rule, (id, uint64(0), sha256(ENTRY), uint64(0), ENTRY, bytes(""))),
            abi.encodeCall(MiknahBench.resign, (id, uint64(0), sha256(RESIGNATION), RESIGNATION)),
            abi.encodeCall(MiknahBench.advance, (id, uint64(0))),
            abi.encodeCall(MiknahBench.sweep, (me, address(tok))),
            abi.encodeCall(MiknahBench.dueOf, (uint64(0))),
            abi.encodeCall(MiknahBench.status, ()),
            abi.encodeCall(MiknahBench.escrow, ()),
            abi.encodeCall(MiknahBench.head, ()),
            abi.encodeCall(MiknahBench.claimOf, (uint64(0))),
            abi.encodeCall(MiknahBench.typeOf, (uint8(0))),
            abi.encodeCall(MiknahBench.items, ()),
            abi.encodeCall(MiknahBench.panel, ()),
            abi.encodeCall(MiknahBench.paidOut, ())
        ];
        for (uint256 k = 0; k < 15; k++) {
            cs[n++] = b[k];
            cs[n++] = abi.encodePacked(bytes4(0xffffffff), b[k]);
        }
        cs[n++] = "";
        cs[n++] = abi.encodeWithSelector(bytes4(0x12345678), id);
        require(n == 77, "count");
    }

    // ==================================================================
    // 7. an account that is no instance, before a judge
    // ==================================================================

    /// The forged account: every seat member answers as for a seat never opened, `advance` writes nothing but its
    /// guard, `withdraw` finds nothing behind the forged credit. After its creation, through the standard's own code
    /// on its own storage, it still emits `Committed` (by `commit`), `Seated` (by `redraw`) and `PeriodPaid` (by
    /// `credit` out of tokens it holds), never `Anchored`; and every write lands on itself and on the token's ledger
    /// of its own balance.
    function test_a2_aForgedAccountBeforeAJudge() public {
        SecA2Writer wr = new SecA2Writer();
        bytes32 id = keccak256("a case nobody opened");
        address f = _forgeAt(wr, id);
        IGaleedVenue v = IGaleedVenue(f);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.seatOf(id, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.advanceOf(id, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.outcomeOf(id, 0, 0, "");
        (bool ok, bytes memory r) = f.staticcall(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(MiknahBench.advanceOf, (id, uint64(0)))));
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.UnknownSeat.selector);
        bytes32 eh = sha256(ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.rule(id, 0, eh, 0, ENTRY, "");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.resign(id, 0, eh, ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.accept(id, 0);
        (, uint256 claimable) = v.accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 100 ether, "a credit the account's creator wrote");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        v.withdraw(address(tok), JUDGE_A, JUDGE_A);
        // after its creation
        tok.mint(f, 200 ether);
        vm.roll(vm.getBlockNumber() + 1);
        address[] memory m = new address[](2);
        bytes32[] memory w = new bytes32[](2);
        (m[0], m[1], w[0], w[1]) = (M1, M2, WORD, WORD);
        vm.recordLogs();
        vm.startStateDiffRecording();
        vm.prank(STRANGER);
        v.commit(id, keccak256("manifest"));
        vm.prank(STRANGER);
        MiknahTerm(f).credit(0);
        vm.prank(STRANGER);
        Miknah(f).redraw(m, w);
        vm.warp(vm.getBlockTimestamp() + 3650 days);
        v.advance(id, 1);
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        Vm.Log[] memory logs = vm.getRecordedLogs();
        bool committed;
        bool seated;
        bool paid;
        for (uint256 k = 0; k < logs.length; k++) {
            bytes32 t0_ = logs[k].topics[0];
            if (logs[k].emitter != f) continue;
            if (t0_ == IGaleedVenue.Committed.selector) committed = true;
            if (t0_ == IGaleedVenue.Seated.selector) seated = true;
            if (t0_ == MiknahStore.PeriodPaid.selector) paid = true;
            assertTrue(t0_ != IGaleedVenue.Anchored.selector);
        }
        assertTrue(committed && seated && paid, "logs after its creation");
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.seatOf(id, 1);
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (!s.isWrite || s.reverted) continue;
                assertTrue(s.account == f || s.account == address(tok), "itself, or the token's ledger");
            }
        }
        assertEq(tok.balanceOf(f) + tok.balanceOf(address(0xC0)), 200 ether, "its own tokens and nobody else's");
    }

    // ==================================================================
    // 8. `_isInstance` on the logic, on the modules, and on a proxy of other code
    // ==================================================================

    /// The logic and both modules called at their own addresses, their storage written by the test as no call can:
    /// a phase, a case and a seat. The address proof still refuses every seat and `advance` writes nothing but its
    /// guard. A forty-five byte proxy of the bench module at its own deployer address proves its address and
    /// answers: what tells a desk the standard's proxy from it is the code hash.
    function test_a2_theAddressProofOnTheLogicTheModulesAndAnotherProxy() public {
        bytes32 x = keccak256("a case");
        address[3] memory at = [address(logic), address(benchModule), address(termModule)];
        for (uint256 k = 0; k < 3; k++) {
            vm.store(at[k], bytes32(uint256(0)), bytes32(uint256(2)));
            vm.store(at[k], bytes32(uint256(14)), x);
            vm.store(at[k], bytes32(uint256(45)), bytes32(uint256(1)));
        }
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        logic.seatOf(x, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        logic.outcomeOf(x, 0, 0, "");
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        logic.advanceOf(x, 0);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        logic.accept(x, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        benchModule.advanceOf(x, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        benchModule.outcomeOf(x, 0, 0, "");
        bytes32 eh = sha256(ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        benchModule.rule(x, 0, eh, 0, ENTRY, "");
        for (uint256 k = 0; k < 2; k++) {
            vm.record();
            MiknahBench(at[k]).advance(x, 0);
            (, bytes32[] memory writes) = vm.accesses(at[k]);
            assertEq(writes.length, 2, "the guard set and cleared");
            assertEq(writes[0], bytes32(uint256(1)));
        }
        // a proxy of the bench module at its own deployer address
        bytes32 salt = keccak256("a proxy of other code");
        address p = deployThrough(salt, abi.encodePacked(INIT_PREFIX, _runtimeOf(address(benchModule))));
        vm.store(p, bytes32(uint256(0)), bytes32(uint256(2)));
        vm.store(p, bytes32(uint256(14)), salt);
        vm.store(p, bytes32(uint256(45)), bytes32(uint256(1)));
        IGaleedVenue.Outcome memory o = MiknahBench(p).advanceOf(salt, 0);
        assertEq(o.state, 0, "it answers");
        assertTrue(p.codehash != logic.PROXY_CODEHASH(), "and its code hash is not the standard's");
    }

    // ==================================================================
    // 9. a real instance, in every phase
    // ==================================================================

    /// A named judge without consent carried: the offer while activating, the judge's record moving before it
    /// accepts, a claim's seat disputed and ruled by the new key, a release under both consents, and every seat
    /// member answering after the end as before it.
    function test_a2_aRealInstanceAnswersInEveryPhase() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (Miknah inst, bytes32 id) = open(t, quote);
        address i = address(inst);
        assertEq(_status(i).phase, 1);
        assertEq(inst.seatOf(id, 0).accepted, 0);
        assertEq(inst.advanceOf(id, 0).state, 0);
        address j2 = vm.addr(0x10D6F);
        vm.prank(JUDGE_A);
        sbook.declare(j2);
        vm.prank(j2);
        sbook.accede(JUDGE_A);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.accept(id, 0);
        vm.prank(j2, j2);
        inst.accept(id, 0);
        assertEq(_status(i).phase, 2);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) + 1);
        _file(i, SERVING, 0, 2);
        vm.prank(PAYING);
        MiknahTerm(i).contest(0, "");
        vm.prank(SERVING);
        MiknahTerm(i).followUp(0, "");
        assertEq(inst.seatOf(id, 1).state, 1);
        IGaleedVenue.Outcome memory o = inst.outcomeOf(id, 1, 1, "");
        assertEq(o.state, 2);
        bytes32 eh = sha256(ENTRY);
        vm.prank(j2, j2);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        assertEq(inst.seatOf(id, 1).state, 2);
        bytes32 d = actionDigest(i, keccak256(abi.encode(keccak256("Release()"))));
        bytes memory rs = sign(SERVING_PK, d);
        bytes memory rp = sign(PAYING_PK, d);
        vm.prank(SERVING);
        MiknahTerm(i).release(rs, rp);
        assertEq(_status(i).phase, 3);
        assertEq(inst.seatOf(id, 0).state, 5);
        assertEq(inst.seatOf(id, 1).state, 2);
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], o.shares[0]);
        assertEq(inst.advanceOf(id, 1).state, 2);
        vm.record();
        inst.advance(id, 1);
        (, bytes32[] memory writes) = vm.accesses(i);
        assertEq(writes.length, 2, "nothing due after the end: the guard alone");
        assertTrue(logic.opened(i), "the record stands, and an ended contract pulls nothing");
    }

    /// The guild track while activating: no seat before the draw; a draw nobody made is voided by `advance` under the
    /// contract's own id (the address proof holding on the real instance), and by nothing under another.
    function test_a2_aRealInstanceVoidsADrawNobodyMade() public {
        fundBoth();
        address[] memory m = new address[](3);
        bytes32[] memory w = new bytes32[](3);
        (m[0], m[1], m[2], w[0], w[1], w[2]) = (M1, M2, M3, WORD, WORD, WORD);
        _engage(GUILD2, m, w);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 s0 = tok.balanceOf(SERVING);
        (address inst, bytes memory call_,) = _guild(GUILD2, m, w);
        (bool ok,) = inst.call(call_);
        assertTrue(ok);
        MiknahStore.Status memory s = _status(inst);
        assertEq(s.phase, 1);
        assertTrue(s.pendingDraw);
        bytes32 id = _caseIdOf(inst);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(inst).seatOf(id, 0);
        vm.warp(vm.getBlockTimestamp() + 4 days);
        vm.roll(vm.getBlockNumber() + 300);
        Miknah(inst).advance(keccak256("another case"), 0);
        assertEq(_status(inst).phase, 1, "another case's clock moves nothing");
        Miknah(inst).advance(id, 0);
        s = _status(inst);
        assertEq(s.phase, 3);
        assertEq(s.terminal, 2);
        assertEq(tok.balanceOf(PAYING), p0);
        assertEq(tok.balanceOf(SERVING), s0);
    }

    function _caseIdOf(address inst) internal view returns (bytes32) {
        return vm.load(inst, bytes32(uint256(14)));
    }
}
