// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm, VmSafe} from "forge-std/Vm.sol";
import {IGaleedVenue, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {IMiknahLogic, Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";

// =====================================================================================================
// VULN seat, audit round A1 (instances known by address), on proxyCodeHash 0x6808eb9f…48b4. One section for
// each of the nine classes; `safe` in a name marks a property that holds, `I` a behaviour reported as
// information. Every token, router and forged account below is a fixture of this file.
// =====================================================================================================

/// A token whose answers, costs and callbacks are set by the test.
contract AToken {
    mapping(address => uint256) internal _bal;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public constant decimals = 18;
    uint256 public burn; // gas `balanceOf` spends before it answers
    uint8 public mode; // how `transferFrom` answers, below
    address public blocked; // a transfer to it reverts
    address public silent; // a transfer to it answers false and moves nothing
    address public hookTarget;
    bytes public hookData;
    uint8 public hookOn; // 1 a push, 2 a pull
    bool public hookRan;
    bool public lastOk;
    bytes public lastRet;

    function setBurn(uint256 b) external {
        burn = b;
    }

    function setMode(uint8 m) external {
        mode = m;
    }

    function setBlocked(address b) external {
        blocked = b;
    }

    function setSilent(address s) external {
        silent = s;
    }

    function setHook(address target, bytes calldata data, uint8 on) external {
        (hookTarget, hookData, hookOn, hookRan, lastOk, lastRet) = (target, data, on, false, false, "");
    }

    function mint(address to, uint256 v) external {
        _bal[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function raw(address a) external view returns (uint256) {
        return _bal[a];
    }

    function balanceOf(address a) external view returns (uint256) {
        uint256 b = burn;
        uint256 g = gasleft();
        while (g - gasleft() < b) {}
        return _bal[a];
    }

    function transfer(address to, uint256 v) external returns (bool) {
        require(to != blocked, "blocked");
        if (to == silent) return false;
        _move(msg.sender, to, v);
        _hook(1);
        return true;
    }

    /// 0 moves, answers true; 1 moves, answers nothing; 2 moves nothing, answers false; 3 moves nothing, answers
    /// true; 4 moves, answers 2; 5 moves, answers two words; 6 moves 99 parts of 100, answers true.
    function transferFrom(address f, address to, uint256 v) external {
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        uint8 m = mode;
        if (m != 2 && m != 3) _move(f, to, m == 6 ? v * 99 / 100 : v);
        _hook(2);
        uint256 word = m == 2 ? 0 : (m == 4 ? 2 : 1);
        uint256 size = m == 1 ? 0 : (m == 5 ? 64 : 32);
        assembly {
            mstore(0, word)
            mstore(32, 1)
            return(0, size)
        }
    }

    function _hook(uint8 on) internal {
        if (hookOn != on || hookRan) return;
        hookRan = true;
        (lastOk, lastRet) = hookTarget.call(hookData);
    }

    function _move(address f, address to, uint256 v) internal {
        require(_bal[f] >= v, "balance");
        _bal[f] -= v;
        _bal[to] += v;
    }
}

/// Writes any instance's storage under the layout's own names, by `delegatecall` from a constructor.
contract AWriter is MiknahStore {
    struct Plan {
        bytes32 id;
        address logic_;
        address token_;
        address sKey;
        address pKey;
        address sFund;
        address pFund;
        address loot;
        address judge;
        uint256 sum;
        bytes32 terms;
        bytes32 word;
        bytes32 quote;
    }

    /// A live contract whose first period costs `sum`, whose litigation fee is `sum`, and whose one claim, where
    /// `step` is nonzero, demands `sum` for the serving side at that step.
    function write(Plan calldata p, uint8 step) external {
        _phase = 2;
        (caseId, _logic, _token) = (p.id, p.logic_, p.token_);
        (servingKey, payingKey, servingPayout) = (p.sKey, p.pKey, p.loot);
        (servingFund, payingFund) = (p.sFund, p.pFund);
        (period, notice) = (30 days, 1);
        (_termsHash, _amanahHash, _quoteHash, headHash) = (p.terms, p.word, p.quote, p.terms);
        t0 = uint64(block.timestamp);
        dues = p.sum;
        feeFixed = p.sum;
        (rulingWindow, followUpWindow, responseWindow) = (14 days, 7 days, 7 days);
        _steps.push(Step({from: 0, dues: p.sum}));
        TypeRec storage t = _types.push();
        (t.claimant, t.claimWindow, t.classHash, t.filed) = (0, 30 days, keccak256("a class"), step != 0);
        t.ladder.push(Rung(0, 0, 0, 0, 0, 0, 0));
        t.ladder.push(Rung(0, 0, 0, 0, 0, p.sum, 1));
        if (step == 0) return;
        Claim storage c = _claims.push();
        (c.ctype, c.rung, c.step, c.demand) = (0, 1, step, p.sum);
        c.respondBy = uint64(block.timestamp) + 7 days;
        c.followBy = uint64(block.timestamp) + 7 days;
        openClaims = 1;
        if (p.judge == address(0)) return;
        // the standing seat and the claim's, both accepted by a judge who never heard of them
        (deposit, depositTarget) = (p.sum, p.sum);
        (c.lfRespondent, c.lfClaimant, locked) = (p.sum, p.sum, 2 * p.sum);
        SeatRec storage s = _seats.push();
        (s.judge, s.accepted) = (p.judge, uint64(block.timestamp));
        SeatRec storage u = _seats.push();
        (u.judge, u.accepted, u.state, u.claim) = (p.judge, uint64(block.timestamp), 1, 1);
        (u.windowStart, u.windowEnd) = (uint64(block.timestamp), uint64(block.timestamp) + 14 days);
        (standing, c.seat) = (1, 2);
        emit IGaleedVenue.Seated(p.judge, p.id, 0);
        emit IGaleedVenue.Seated(p.judge, p.id, 1);
    }
}

/// Creation code that writes storage first and leaves the standard's forty-five bytes after.
contract AForged {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// A "logic" of the attacker's own, named in a forged account's storage: it agrees to everything and hands the
/// pull on to the real one.
contract ARelay {
    address internal immutable real;

    constructor(address r) {
        real = r;
    }

    function consented(address, bytes32) external pure returns (bool) {
        return true;
    }

    function pull(address key, address fund, address token, uint256 amount) external {
        IMiknahLogic(real).pull(key, fund, token, amount);
    }
}

/// The store's internal arithmetic, opened.
contract AArith is MiknahStore {
    function set(uint64 t0_, uint32 period_, bool adv, uint64[] calldata from, uint256[] calldata d, Own[] calldata o) external {
        (t0, period, inAdvance) = (t0_, period_, adv);
        for (uint256 i = 0; i < from.length; i++) {
            if (i != 0) {
                // as `register` does: the sum of the periods before a step goes in with it
                (uint256 lo, uint256 hi) = _baseBefore(from[i]);
                _sums.push(Sum({lo: lo, hi: uint64(hi)}));
            }
            _steps.push(Step({from: from[i], dues: d[i]}));
        }
        for (uint256 i = 0; i < o.length; i++) {
            _own.push(o[i]);
        }
    }

    function duesOf(uint256 a, uint256 b) external view returns (uint256) {
        return _duesOf(a, b);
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
}

/// A router that needs most of what `routeGas()` promises it.
contract AHungryRouter {
    function route(RouteView calldata) external view returns (uint256) {
        uint256 g = gasleft();
        while (g - gasleft() < 900_000) {}
        return 0;
    }
}

abstract contract A1Base is MiknahBase {
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000077);
    address internal constant VICTIM = address(0xF00D);
    address internal constant THIEF = address(0xBAD);
    address internal constant LOOT = address(0x1007);
    address[] internal none;
    bytes32[] internal noWords;

    function _held(address inst) internal view returns (uint256) {
        MiknahStore.Escrow memory e = MiknahBench(inst).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    function _st(address inst) internal view returns (MiknahStore.Status memory) {
        return MiknahBench(inst).status();
    }

    /// A contract's address by the law's words (miknah.terms/1 s1, s4.3), spelled here and read nowhere else.
    function _law(bytes32 salt) internal view returns (address) {
        bytes memory initcode =
            bytes.concat(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", bytes20(address(logic)), hex"5af43d82803e903d91602b57fd5bf3");
        return address(
            uint160(uint256(keccak256(bytes.concat(hex"ff4e59b44847b379578588920ca78fbf26c0b4956c", salt, keccak256(initcode)))))
        );
    }

    function _atoken() internal returns (AToken a) {
        a = new AToken();
        tok = MockERC20(address(a));
    }
}

// =====================================================================================================
// 5. What identity is read from
// =====================================================================================================

contract VulnA1Identity is A1Base {
    AWriter internal writer;

    function setUp() public {
        setUpBase();
        writer = new AWriter();
    }

    function _forge(AWriter.Plan memory p, uint8 step) internal returns (address f) {
        f = address(new AForged(address(logic), address(writer), abi.encodeCall(AWriter.write, (p, step))));
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "the standard's code hash");
    }

    function _plan(bytes32 id) internal view returns (AWriter.Plan memory p) {
        p = AWriter.Plan({
            id: id,
            logic_: address(logic),
            token_: address(tok),
            sKey: THIEF,
            pKey: THIEF,
            sFund: VICTIM,
            pFund: VICTIM,
            loot: LOOT,
            judge: address(0),
            sum: 1000 ether,
            terms: keccak256("terms"),
            word: WORD,
            quote: keccak256("quote")
        });
    }

    /// The formula in its four places: the law's words, the deployer's own work, the verifier's address proof and
    /// the logic's test of its caller name one address for one salt; and the logic takes that caller under that
    /// salt and no other pair.
    function testFuzz_c5_safe_oneFormulaInFourPlaces(bytes32 salt, bytes32 other, address who) public {
        vm.assume(salt != other);
        address a = _law(salt);
        assertEq(vm.computeCreate2Address(salt, keccak256(proxyInitcode()), DEPLOYER), a, "the EVM's rule");
        assertEq(deployThrough(salt, proxyInitcode()), a, "the deployer's work");
        assertEq(a.code, abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"));
        assertEq(a.codehash, logic.PROXY_CODEHASH());
        vm.assume(who != a);
        // the proxy at the salt's address is no instance until `take` has recorded it: the logic pulls nothing for it
        vm.prank(a);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1);
        // under another salt the same caller is refused; under its own (the call `init` makes) it is recorded
        vm.prank(a);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(other, bytes32(uint256(1)));
        vm.prank(a);
        logic.take(salt, keccak256(abi.encode(salt)));
        assertTrue(logic.taken(keccak256(abi.encode(salt))));
        assertTrue(logic.opened(a));
        // recorded, it passes the logic's test and meets the token: the token's refusal comes back as
        // TransferFailed, not NotInstance
        vm.prank(a);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1);
        // another caller under this salt
        vm.prank(who);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1);
        vm.prank(who);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, bytes32(uint256(1)));
    }

    /// The verifier's half of the same: a real contract's instance opens, so `_instanceOf` named its address.
    function test_c5_safe_theVerifierNamesTheSameAddress() public {
        (Miknah inst, bytes32 id,,) = openLive();
        assertEq(address(inst), _law(id));
        assertEq(inst.LOGIC(), address(logic));
    }

    /// The logic's runtime carries the hash of the fifty-five bytes the law spells, computed at construction.
    function test_c5_safe_theInitcodeHashIsInTheLogicsCode() public view {
        bytes32 h = keccak256(
            bytes.concat(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", bytes20(address(logic)), hex"5af43d82803e903d91602b57fd5bf3")
        );
        assertEq(proxyInitcode().length, 55);
        bytes memory code = address(logic).code;
        uint256 found;
        for (uint256 i = 0; i + 32 <= code.length; i++) {
            bytes32 w;
            assembly {
                w := mload(add(add(code, 32), i))
            }
            if (w == h) found++;
        }
        assertGt(found, 0, "PROXY_INITCODE_HASH");
    }

    /// An account of the standard's code hash over storage of its creator's writing, at every act that pulls:
    /// dues, an amendment's net from either side, an answer to a claim, a contest, a follow-up. The victim's
    /// allowance stands and it is no party of anything. Each is refused at the logic.
    function test_c5_safe_forgedStorageAtEveryPull() public {
        tok.mint(VICTIM, 10_000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        bytes32 id = keccak256("a salt of the thief's choice");

        address f = _forge(_plan(id), 0);
        vm.startPrank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        // the paying side's net of a link
        Amendment memory a;
        (a.prev, a.seq, a.notice, a.amendmentHash, a.depositPeriods) = (keccak256("terms"), 1, 1, keccak256("link"), 1);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).register(a, "", "");
        vm.stopPrank();

        f = _forge(_plan(id), 1);
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).respondPay(0, "");
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).contest(0, "");

        f = _forge(_plan(id), 2);
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).followUp(0, "");

        assertEq(tok.balanceOf(VICTIM), 10_000 ether);
        assertEq(tok.balanceOf(LOOT), 0);
    }

    /// The forged account names a logic of the thief's own, which agrees to every consent and relays the pull:
    /// the real logic reads its caller, the relay, and refuses it under any salt.
    function test_c5_safe_forgedLogicInStorageRelaysNothing() public {
        tok.mint(VICTIM, 10_000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        (, bytes32 id,,) = openLive();
        AWriter.Plan memory p = _plan(id);
        p.logic_ = address(new ARelay(address(logic)));
        address f = _forge(p, 0);
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        assertEq(tok.balanceOf(VICTIM), 10_000 ether);
    }

    /// Forty-five other bytes that do what the proxy does (PUSH0 for RETURNDATASIZE), created under the
    /// contract's own salt by the same ten-byte prefix: the verifier's proof, which hashes the caller's own code,
    /// is satisfied, both consents are good, the funds are bound; the logic's test refuses the account at `take`,
    /// so that the offer is not spent and no money moves. The proof in `check` says "an address made from its own
    /// code"; that the code is this standard's proxy is what the logic adds.
    function test_c5_safe_aLikeProxyPassesTheVerifierAndNotTheLogic() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        bytes memory rt = abi.encodePacked(hex"365f5f375f5f5f365f73", address(logic), hex"5af43d82803e903d91602b57fd5bf3");
        assertEq(rt.length, 45);
        address like = deployThrough(id, abi.encodePacked(hex"3d602d80600a3d3981f3", rt));
        assertEq(like.code, rt);
        assertEq(Miknah(like).LOGIC(), address(logic), "it runs the logic");
        assertTrue(like != _law(id) && like.codehash != logic.PROXY_CODEHASH());
        bytes memory ss = servingSig(t);
        bytes memory ps = sign(PAYING_PK, verifier.digest(like, id));
        // the verifier alone is satisfied
        vm.prank(like);
        MiknahVerifier.Checked memory c = verifier.check(t, quote, ss, ps, none, noWords);
        assertEq(c.id, id);
        assertEq(c.fault, 0);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        Miknah(like).init(t, quote, ss, ps, none, noWords);
        assertFalse(logic.taken(offerHash));
        // the real instance opens under the same offer
        open(t, quote);
        assertTrue(logic.taken(offerHash));
    }

    /// A proxy at a deployer address under any salt, before `init`: any member of the logic or of either module,
    /// from any caller, with any words, writes no storage but the caller's own payout and makes no call of the
    /// logic's registries.
    function testFuzz_c5_safe_anUnopenedProxyDoesNothingForAnyone(
        bytes32 salt,
        uint256 which,
        address who,
        bool own,
        address x,
        address y,
        bytes32 w,
        uint64 n
    ) public {
        vm.assume(who != address(0) && who.code.length == 0 && uint160(who) > 0xffff);
        address p = deployThrough(salt, proxyInitcode());
        address key = own ? who : x;
        bytes[] memory cd = new bytes[](28);
        cd[0] = abi.encodeCall(Miknah.setPayout, (key, y));
        cd[1] = abi.encodeCall(Miknah.withdraw, (address(tok), key, y));
        cd[2] = abi.encodeCall(Miknah.sweep, (who, address(tok)));
        cd[3] = abi.encodeCall(Miknah.commit, (w, w));
        cd[4] = abi.encodeCall(Miknah.commit, (bytes32(0), w));
        cd[5] = abi.encodeCall(Miknah.accept, (bytes32(0), 0));
        cd[6] = abi.encodeCall(Miknah.advance, (bytes32(0), n));
        cd[7] = abi.encodeCall(Miknah.redraw, (none, noWords));
        cd[8] = abi.encodeCall(Miknah.pull, (key, y, address(tok), n));
        cd[9] = abi.encodeCall(Miknah.take, (salt, w));
        cd[10] = abi.encodeCall(Miknah.consent, (key, w));
        cd[11] = abi.encodeCall(Miknah.acceptFunding, (key));
        cd[12] = abi.encodeCall(Miknah.rule, (bytes32(0), 0, sha256(""), 0, "", ""));
        cd[13] = abi.encodeCall(Miknah.resign, (bytes32(0), 0, sha256(""), ""));
        cd[14] = abi.encodeCall(MiknahTerm.pay, (0));
        cd[15] = abi.encodeCall(MiknahTerm.credit, (0));
        cd[16] = abi.encodeCall(MiknahTerm.claimOnce, (n));
        cd[17] = abi.encodeCall(MiknahTerm.release, ("", ""));
        cd[18] = abi.encodeCall(MiknahTerm.terminate, (0, ""));
        cd[19] = abi.encodeCall(MiknahTerm.advanceClaim, (n));
        cd[20] = abi.encodeCall(MiknahTerm.respondPay, (n, ""));
        cd[21] = abi.encodeCall(MiknahTerm.contest, (n, ""));
        cd[22] = abi.encodeCall(MiknahTerm.followUp, (n, ""));
        cd[23] = abi.encodeCall(MiknahTerm.settle, (n, 0, type(uint256).max, "", ""));
        cd[24] = abi.encodePacked(bytes4(0xffffffff), cd[2]);
        cd[25] = abi.encodePacked(bytes4(0xffffffff), cd[13]);
        cd[26] = abi.encodeCall(Miknah.engage, (w, none, noWords, w, n, y));
        cd[27] = abi.encodePacked(w, n);
        which = bound(which, 0, cd.length - 1);
        vm.startStateDiffRecording();
        vm.prank(who, who);
        (bool ok,) = p.call(cd[which]);
        VmSafe.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        uint256 written;
        for (uint256 i = 0; i < acc.length; i++) {
            // a token is never called either: an unopened proxy has no money to move
            assertTrue(acc[i].account != address(tok));
            if (acc[i].account == address(logic)) {
                assertTrue(
                    acc[i].kind != VmSafe.AccountAccessKind.Call && acc[i].kind != VmSafe.AccountAccessKind.StaticCall
                        && acc[i].kind != VmSafe.AccountAccessKind.CallCode,
                    "the logic is never called for itself"
                );
            }
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                VmSafe.StorageAccess memory s = acc[i].storageAccesses[j];
                if (s.isWrite && !s.reverted && s.newValue != s.previousValue && uint256(s.slot) > 100) {
                    written++;
                    assertEq(s.account, p);
                }
            }
        }
        if (written != 0) {
            assertTrue(ok && which < 2 && key == who && y != address(0), "a payout, by the key's own call");
            (address payout,) = Miknah(p).accountOf(who, address(tok));
            assertEq(payout, y);
        }
        assertEq(written > 0 ? 1 : 0, written, "one word at most");
        assertEq(_st(p).phase, 0);
        for (uint256 s = 0; s < 101; s++) {
            assertEq(vm.load(p, bytes32(s)), bytes32(0), "the layout's own slots are empty");
        }
    }

    /// I: an instance's storage is written before `init` too: anybody's current key registers its own payout on
    /// an unopened proxy, by `setPayout` or by an empty `withdraw`, and the entry stands once the contract opens.
    /// It reaches the writer's own credits alone. The text (standard s1; the comment at `_fromInstance`) says
    /// "from `init` on".
    function test_c5_I_aPayoutIsWrittenBeforeInit() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, address(0xCAFE));
        vm.prank(STRANGER);
        inst.withdraw(address(tok), STRANGER, address(0xBEEF));
        assertEq(_st(address(inst)).phase, 0, "not opened");
        inst.init(t, quote, servingSig(t), payingSig(t), none, noWords);
        (address p,) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(p, address(0xCAFE));
        (p,) = inst.accountOf(STRANGER, address(tok));
        assertEq(p, address(0xBEEF));
        assertEq(tok.balanceOf(address(inst)), _held(address(inst)));
    }

    /// I: to a reader that knows an instance by its code hash alone (`galeed.venue/1` s1: "the desk recognises a
    /// deployment by that `codeHash` alone"), a forged account is a MIKNAH case: two parties who signed nothing,
    /// the judge's own quote and covenant word, consent carried though the quote carries none, a claim followed up
    /// and waiting for a ruling. The judge's ruling is taken and credited, and no token stands behind the credit.
    /// One hash tells: an instance's address follows from its `caseId`.
    function test_c5_safe_aForgedCaseAnswersNoReaderOfTheCodeHash() public {
        bytes32 id = keccak256("no contract at all");
        AWriter.Plan memory p = _plan(id);
        (p.sKey, p.pKey, p.sFund, p.pFund, p.judge) = (SERVING, PAYING, SERVING, PAYING, JUDGE_A);
        p.quote = keccak256(encodeQuote(defaultQuote(false)));
        vm.recordLogs();
        address f = _forge(p, 3);
        Vm.Log[] memory logs = vm.getRecordedLogs();
        assertEq(logs[0].topics[0], IGaleedVenue.Seated.selector);
        assertEq(logs[0].emitter, f, "Seated, from the forged account: a log no contract can stop");
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "what the judge's document declares");
        // on the bytes of Court 34f487320 the seat answered, the ruling was taken and credited with no token behind
        // it; the account now proves its address before it answers for a seat
        assertTrue(_law(id) != f);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(id, 1);
        bytes32 entryId = sha256(ENTRY);
        judgeCall();
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).rule(id, 1, entryId, 1, ENTRY, "");
        (, uint256 claimable) = Miknah(f).accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 0);
    }
}

// =====================================================================================================
// 1. Reentrancy; 6. tokens; 9. gas
// =====================================================================================================

contract VulnA1Money is A1Base {
    AToken internal a;

    function setUp() public {
        setUpBase();
        a = _atoken();
        fundBoth();
    }

    function _open(bool servingRow) internal returns (Miknah inst, bytes32 id, ContractTerms memory t, bytes memory quote) {
        quote = encodeQuote(defaultQuote(true));
        t = namedTerms(JUDGE_A, quote);
        if (servingRow) t.offer.servingRowBy = 1;
        (inst, id) = open(t, quote);
    }

    /// Class 1: from inside a pull of one contract's `init`, everything the callback can reach: another pull, a
    /// second contract's `init`, the opening contract's own members, an offer's mark. The two guards refuse what
    /// they guard, and the books of both contracts are whole afterwards.
    function test_c1_safe_insideThePullOfInit() public {
        (Miknah other, bytes32 otherId,,) = _open(false);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        Miknah inst2 = deployProxy(t2);
        (bytes32 id,) = contractIdOf(t);
        (bytes32 id2, bytes32 offer2) = contractIdOf(t2);
        bytes[7] memory cd = [
            abi.encodeCall(Miknah.pull, (PAYING, PAYING, address(a), 1)),
            abi.encodeCall(Miknah.take, (id2, offer2)),
            abi.encodeCall(Miknah.init, (t2, quote, servingSig(t2), payingSig(t2), none, noWords)),
            abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), none, noWords)),
            abi.encodeCall(Miknah.sweep, (PAYING, address(a))),
            abi.encodeCall(Miknah.commit, (id, bytes32(uint256(1)))),
            abi.encodeCall(MiknahTerm.pay, (0))
        ];
        address[7] memory to =
            [address(logic), address(logic), address(inst2), address(inst), address(inst), address(inst), address(inst)];
        bytes4[7] memory want = [
            MiknahStore.Reentered.selector,
            MiknahStore.NotInstance.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector,
            MiknahStore.NotOpen.selector,
            MiknahStore.Reentered.selector
        ];
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        for (uint256 i = 0; i < 7; i++) {
            uint256 snap = vm.snapshotState();
            a.setHook(to[i], cd[i], 2);
            inst.init(t, quote, ss, ps, none, noWords);
            assertTrue(a.hookRan() && !a.lastOk());
            assertEq(bytes4(a.lastRet()), want[i]);
            assertFalse(logic.taken(offer2), "the second offer is whole");
            assertEq(a.raw(address(inst)), _held(address(inst)));
            assertEq(a.raw(address(other)), _held(address(other)));
            // both guards are open again, and the second contract opens
            inst2.init(t2, quote, servingSig(t2), payingSig(t2), none, noWords);
            assertEq(_st(address(inst2)).phase, 2);
            vm.revertToState(snap);
        }
        otherId;
    }

    /// Class 1: from inside a push of one contract, another contract of the same two sides is acted on: both
    /// books come out whole, each contract's guard being its own.
    function test_c1_safe_aPushReachesAnotherContract() public {
        (Miknah one,,,) = _open(false);
        (Miknah two,,,) = _open(false);
        a.mint(address(two), 101 ether);
        a.setHook(address(two), abi.encodeCall(MiknahTerm.credit, (0)), 1);
        vm.prank(PAYING);
        term(one).pay(0);
        assertTrue(a.hookRan() && a.lastOk(), "the second contract's period is credited inside the first's push");
        assertEq(a.raw(SERVING_PAYOUT), 200 ether);
        assertEq(_st(address(one)).settled, 1);
        assertEq(_st(address(two)).settled, 1);
        assertEq(a.raw(address(one)), _held(address(one)));
        assertEq(a.raw(address(two)), _held(address(two)));
    }

    /// Class 6: what `transferFrom` may answer. Taken: true, or nothing, with the whole sum arrived. Refused: any
    /// other word, two words, false, and a sum that did not arrive or arrived short.
    function test_c6_safe_everyAnswerOfTransferFrom() public {
        (Miknah inst,,,) = _open(false);
        for (uint8 m = 0; m < 7; m++) {
            uint256 snap = vm.snapshotState();
            a.setMode(m);
            uint256 before = a.raw(PAYING);
            vm.prank(PAYING);
            if (m == 2 || m == 4 || m == 5) vm.expectRevert(MiknahStore.TransferFailed.selector);
            if (m == 3 || m == 6) vm.expectRevert(MiknahStore.PullShort.selector);
            term(inst).pay(0);
            if (m < 2) {
                assertEq(before - a.raw(PAYING), 101 ether);
                assertEq(a.raw(SERVING_PAYOUT), 100 ether);
            } else {
                assertEq(a.raw(PAYING), before);
            }
            assertEq(a.raw(address(inst)), _held(address(inst)));
            vm.revertToState(snap);
        }
        // a "token" with no code answers every call with success and nothing, and holds nothing
        bytes memory quote = _quoteOf(address(0xC0DE1E55));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(0xC0DE1E55);
        Miknah i2 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.PullShort.selector);
        i2.init(t, quote, ss, ps, none, noWords);
    }

    function _quoteOf(address token) internal view returns (bytes memory) {
        Q memory q = defaultQuote(true);
        q.token = token;
        return encodeQuote(q);
    }

    function _owe(uint256 burn_) internal returns (Miknah inst) {
        (inst,,,) = _open(false);
        a.setBlocked(SERVING_PAYOUT);
        vm.prank(PAYING);
        term(inst).pay(0);
        a.setBlocked(address(0));
        a.setBurn(burn_);
        assertEq(inst.owed(SERVING_PAYOUT, address(a)), 100 ether);
    }

    /// Class 6 and 9: the balance is read by a call that takes 63 parts in 64 of the gas left, so the sender of a
    /// `sweep` chooses whether a costly `balanceOf` runs out. Over every gas limit, with a `balanceOf` of 3, 100
    /// and 500 thousand gas, a call that comes back has booked exactly what moved: paid and no longer owed, or
    /// not paid and owed still, whether the token refuses by reverting or by answering false.
    function test_c6_safe_noGasLimitMisbooksAPush() public {
        uint256[3] memory burns = [uint256(3_000), 100_000, 500_000];
        for (uint256 b = 0; b < 3; b++) {
            uint256 snap0 = vm.snapshotState();
            Miknah inst = _owe(burns[b]);
            uint256 top = 6 * burns[b] + 300_000;
            uint256 done;
            for (uint256 k = 0; k < 2; k++) {
                a.setSilent(k == 0 ? address(0) : SERVING_PAYOUT);
                for (uint256 g = 30_000; g < top; g += 2_500 + burns[b] / 100) {
                    uint256 snap = vm.snapshotState();
                    vm.prank(STRANGER);
                    (bool ok,) = address(inst).call{gas: g}(abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(a))));
                    uint256 paid = a.raw(SERVING_PAYOUT);
                    uint256 still = inst.owed(SERVING_PAYOUT, address(a));
                    assertEq(paid + still, 100 ether, "what moved is what is booked");
                    if (ok && paid != 0) done++;
                    vm.revertToState(snap);
                }
            }
            assertGt(done, 0, "the scan reaches the calls that pay");
            vm.revertToState(snap0);
        }
    }

    /// Class 6, the bound of the last: only where one `balanceOf` costs so much that a sixty-fourth of it pays for
    /// the rest of the call does a gas limit exist that misbooks: the second read runs out, reads as nothing, and
    /// a push the token refused by answering false is booked as made. No token of use is near it, and the token
    /// is the two sides' own choice (standard s2).
    function test_c6_bound_aBalanceOfNearAMillionGasCanBeStarved() public {
        uint256[6] memory burns = [uint256(500_000), 600_000, 700_000, 800_000, 1_000_000, 1_500_000];
        uint256 lost;
        for (uint256 b = 0; b < 6; b++) {
            uint256 snap0 = vm.snapshotState();
            Miknah inst = _owe(burns[b]);
            a.setSilent(SERVING_PAYOUT);
            lost = 0;
            for (uint256 g = 2 * burns[b]; g < 2 * burns[b] + burns[b] / 20 + 150_000; g += 1_000) {
                uint256 snap = vm.snapshotState();
                vm.prank(STRANGER);
                (bool ok,) = address(inst).call{gas: g}(abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(a))));
                if (ok && a.raw(SERVING_PAYOUT) == 0 && inst.owed(SERVING_PAYOUT, address(a)) == 0) lost++;
                vm.revertToState(snap);
            }
            emit log_named_uint(string.concat("gas limits that misbook at a balanceOf of ", vm.toString(burns[b])), lost);
            if (b == 0) assertEq(lost, 0);
            vm.revertToState(snap0);
        }
        assertGt(lost, 0);
    }

    /// Class 9: what a stranger may do to a live contract (commitments, stray tokens of any kind and their sweeps,
    /// clocks with nothing due, payouts of its own) leaves the cost of the sides' own acts where it was.
    function test_c9_safe_aStrangerMakesNoActDearer() public {
        (Miknah inst, bytes32 id,,) = _open(false);
        uint256 snap = vm.snapshotState();
        uint256 clean = _payGas(inst);
        vm.revertToState(snap);
        AToken junk = new AToken();
        for (uint256 i = 0; i < 100; i++) {
            address who = address(uint160(0x5000_0000 + i));
            vm.startPrank(who);
            inst.commit(id, bytes32(i));
            inst.setPayout(who, who);
            inst.withdraw(address(a), who, address(0));
            junk.mint(address(inst), 1);
            inst.sweep(who, address(junk));
            inst.sweep(who, address(a));
            inst.advance(id, uint64(i));
            logic.acceptFunding(PAYING);
            logic.consent(who, bytes32(i));
            vm.stopPrank();
        }
        uint256 after_ = _payGas(inst);
        assertLe(after_, clean + 100, "no act costs more");
        assertEq(a.raw(address(inst)), _held(address(inst)));
    }

    function _payGas(Miknah inst) internal returns (uint256 g) {
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.prank(PAYING);
        g = gasleft();
        term(inst).pay(0);
        g -= gasleft();
    }

    // ------------------------------------------------------------------ 3. who may call

    /// A stranger at every member of a live contract with a claim filed: what names a party, a judge or a side's
    /// consent refuses it by name; what is open to anyone moves nothing that is not due.
    function test_c3_safe_aStrangerAtEveryMember() public {
        (Miknah inst, bytes32 id,,) = _open(false);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.warp(vm.getBlockTimestamp() + 1);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        Amendment memory am;
        (am.prev, am.seq, am.notice, am.amendmentHash, am.depositPeriods, am.bond) =
            (keccak256("terms document"), 1, 1, keccak256("link"), 3, 50 ether);
        bytes32 books = keccak256(abi.encode(MiknahBench(address(inst)).escrow(), _st(address(inst))));
        (ty[0], rg[0]) = (1, 1);
        bytes[17] memory cd = [
            abi.encodeCall(MiknahTerm.pay, (0)),
            abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg)),
            abi.encodeCall(MiknahTerm.respondPay, (0, "")),
            abi.encodeCall(MiknahTerm.contest, (0, "")),
            abi.encodeCall(MiknahTerm.settle, (0, 0, type(uint256).max, "", "")),
            abi.encodeCall(MiknahTerm.terminate, (0, "")),
            abi.encodeCall(MiknahTerm.release, ("", "")),
            abi.encodeCall(MiknahTerm.register, (am, "", "")),
            abi.encodeCall(MiknahTerm.credit, (0)),
            abi.encodeCall(MiknahTerm.advanceClaim, (0)),
            abi.encodeCall(Miknah.rule, (id, 1, sha256(""), 0, "", "")),
            abi.encodeCall(Miknah.resign, (id, 1, sha256(""), "")),
            abi.encodeCall(Miknah.accept, (id, 0)),
            abi.encodeCall(Miknah.setPayout, (JUDGE_A, STRANGER)),
            abi.encodeCall(Miknah.withdraw, (address(a), JUDGE_A, STRANGER)),
            abi.encodeCall(Miknah.redraw, (none, noWords)),
            abi.encodeCall(MiknahTerm.claimOnce, (0))
        ];
        bytes4[17] memory want = [
            MiknahStore.NotCurrent.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.NotParty.selector,
            MiknahStore.WrongPhase.selector, // the term has stopped; the consents are tested below
            MiknahStore.Underfunded.selector,
            MiknahStore.NotYet.selector,
            MiknahStore.NotDirect.selector,
            MiknahStore.NotDirect.selector,
            MiknahStore.NotDirect.selector,
            MiknahStore.NotCurrent.selector,
            MiknahStore.NotCurrent.selector,
            MiknahStore.NotPendingDraw.selector,
            bytes4(0x4e487b71) // Panic: no such one-time sum
        ];
        for (uint256 i = 0; i < 17; i++) {
            vm.prank(STRANGER, STRANGER);
            (bool ok, bytes memory ret) = address(inst).call(cd[i]);
            assertFalse(ok);
            assertEq(bytes4(ret), want[i]);
        }
        // open to anyone, and nothing due
        vm.startPrank(STRANGER);
        inst.advance(id, 0);
        inst.advance(id, 1);
        inst.sweep(STRANGER, address(a));
        inst.sweep(PAYING, address(a));
        inst.commit(id, bytes32(0));
        // the logic's registries
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(SERVING, bytes32(uint256(1)));
        logic.acceptFunding(PAYING);
        vm.stopPrank();
        assertTrue(logic.funds(PAYING, STRANGER) && !logic.funds(STRANGER, PAYING), "a sender binds itself alone");
        assertEq(keccak256(abi.encode(MiknahBench(address(inst)).escrow(), _st(address(inst)))), books);
        // an amendment on a running term, from a stranger and with no consent
        (Miknah i2,,,) = _open(false);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        term(i2).register(am, "", "");
    }

    // ------------------------------------------------------------------ 8. signatures

    /// The offer's domain names the logic, and this logic is a new one: an offer signed under the former logic
    /// opens nothing here. Neither does the malleated form of a good signature, a v of 0 or 1, a short or long
    /// slot, a signature of the other side, or one made for another chain.
    function test_c8_safe_offersOfTheFormerLogicAndMalleatedSlots() public {
        address former = 0x70Db9b682e79b1A68C88599E02fc8bf68E9E0387;
        assertTrue(address(logic) != former);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        bytes memory ps = payingSig(t);
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(SERVING_PK, verifier.digest(address(logic), oh));
        bytes32 high = bytes32(0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141 - uint256(s));
        bytes[8] memory bad = [
            sign(SERVING_PK, verifier.digest(former, oh)),
            sign(SERVING_PK, verifier.digest(address(inst), oh)),
            abi.encodePacked(r, high, uint8(55 - v)),
            abi.encodePacked(r, s, uint8(v - 27)),
            abi.encodePacked(r, s),
            abi.encodePacked(r, s, v, uint8(0)),
            sign(PAYING_PK, verifier.digest(address(logic), oh)),
            abi.encodePacked(bytes32(0), bytes32(0), uint8(27))
        ];
        for (uint256 i = 0; i < 8; i++) {
            vm.expectRevert(MiknahVerifier.BadServingSig.selector);
            inst.init(t, quote, bad[i], ps, none, noWords);
        }
        bytes memory good = abi.encodePacked(r, s, v);
        vm.chainId(11155111);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, good, ps, none, noWords);
        vm.chainId(31337);
        inst.init(t, quote, good, ps, none, noWords);
        assertEq(_st(address(inst)).phase, 2);
        // the offer is spent: another receipt under it opens nothing, whoever hands the instance its salt
        t.payingFund = address(0xF1D0);
        vm.prank(address(0xF1D0));
        logic.acceptFunding(PAYING);
        Miknah i2 = deployProxy(t);
        bytes memory p2 = payingSig(t);
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        i2.init(t, quote, good, p2, none, noWords);
        id;
    }
}

// =====================================================================================================
// 2. Integers; 4. the proxy, the modules and their selectors
// =====================================================================================================

contract VulnA1Code is A1Base {
    AArith internal ar;

    function setUp() public {
        setUpBase();
        ar = new AArith();
    }

    /// The store's share is the floor of the exact product (the verifier's 512-bit figure), for any amount and any
    /// share up to the whole; the two saturating sums and the 64-bit second stop where they say.
    function testFuzz_c2_safe_sharesAndSaturation(uint256 x, uint256 y, uint16 bps) public view {
        uint256 share = bound(bps, 0, 10_000);
        (uint256 exact, bool ok) = verifier.fee(0, share, 0, 0, x);
        assertTrue(ok);
        assertEq(ar.mulDiv(x, share), exact);
        assertLe(ar.mulDiv(x, share), x);
        unchecked {
            assertEq(ar.addSat(x, y), x + y < x ? type(uint256).max : x + y);
        }
        (uint256 p, bool fits) = _mul(x, y);
        assertEq(ar.mulSat(x, y), fits ? p : type(uint256).max);
        assertEq(ar.sat64(x), x > type(uint64).max ? type(uint64).max : uint64(x));
    }

    function _mul(uint256 x, uint256 y) internal pure returns (uint256 p, bool fits) {
        unchecked {
            p = x * y;
            fits = x == 0 || p / x == y;
        }
    }

    /// The dues of a range are the dues of its periods, one by one, over random steps and own-period items, in
    /// arrears and in advance.
    function testFuzz_c2_safe_aRangeIsItsPeriods(uint256 seed, bool adv, uint8 a, uint8 span) public {
        uint256 m = 1 + seed % 5;
        uint64[] memory from = new uint64[](m);
        uint256[] memory d = new uint256[](m);
        for (uint256 i = 0; i < m; i++) {
            from[i] = i == 0 ? 0 : from[i - 1] + 1 + uint64(uint256(keccak256(abi.encode(seed, i))) % 9);
            d[i] = uint256(keccak256(abi.encode(seed, "d", i))) >> 60;
        }
        MiknahStore.Own[] memory o = new MiknahStore.Own[](seed % 4);
        uint64 start = 1_800_000_000;
        uint32 period = uint32(1 + (seed >> 9) % 40 days);
        for (uint256 i = 0; i < o.length; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, "o", i)));
            o[i] = MiknahStore.Own(h >> 60, uint32(1 + (h >> 8) % 90 days), start + uint64(h % 12) * period);
        }
        ar.set(start, period, adv, from, d, o);
        uint256 b = uint256(a) % 40 + uint256(span) % 30;
        uint256 lo = uint256(a) % 40;
        uint256 sum;
        for (uint256 n = lo; n <= b; n++) {
            sum += ar.duesOf(n, n);
        }
        assertEq(ar.duesOf(lo, b), sum);
        assertEq(ar.duesOf(b + 1, b), 0);
    }

    /// Class 4: the fallback tells members by selector, so no selector stands in two of the three contracts that
    /// run on an instance but for the six the logic hands on, none is the views' prefix, and none is a token's or
    /// a feed's, so that no contract of the standard answers as either. `pull` and `take` carry new selectors here.
    function test_c4_safe_selectorsOfTheThreeContracts() public view {
        string[] memory l = _sels("Miknah");
        string[] memory t = _sels("MiknahTerm");
        string[] memory b = _sels("MiknahBench");
        uint256 shared;
        for (uint256 i = 0; i < l.length; i++) {
            for (uint256 j = 0; j < t.length; j++) {
                assertTrue(!_eq(l[i], t[j]), "logic and term");
            }
            for (uint256 j = 0; j < b.length; j++) {
                if (_eq(l[i], b[j])) shared++;
            }
        }
        assertEq(shared, 6, "rule, resign, advance, sweep, outcomeOf, advanceOf");
        for (uint256 i = 0; i < t.length; i++) {
            for (uint256 j = 0; j < b.length; j++) {
                assertTrue(!_eq(t[i], b[j]), "term and bench");
            }
        }
        string[7] memory foreign =
            ["ffffffff", "a9059cbb", "23b872dd", "70a08231", "313ce567", "feaf968c", "095ea7b3"];
        for (uint256 k = 0; k < 7; k++) {
            for (uint256 i = 0; i < l.length; i++) {
                assertTrue(!_eq(l[i], foreign[k]));
            }
            for (uint256 i = 0; i < t.length; i++) {
                assertTrue(!_eq(t[i], foreign[k]));
            }
            for (uint256 i = 0; i < b.length; i++) {
                assertTrue(!_eq(b[i], foreign[k]));
            }
        }
    }

    function _sels(string memory name) internal view returns (string[] memory s) {
        string memory json = vm.readFile(string.concat("out/", name, ".sol/", name, ".json"));
        string[] memory keys = vm.parseJsonKeys(json, ".methodIdentifiers");
        s = new string[](keys.length);
        for (uint256 i = 0; i < keys.length; i++) {
            s[i] = vm.parseJsonString(json, string.concat(".methodIdentifiers['", keys[i], "']"));
        }
        assertGt(s.length, 0);
    }

    function _eq(string memory x, string memory y) internal pure returns (bool) {
        return keccak256(bytes(x)) == keccak256(bytes(y));
    }

    /// Class 4: the logic called for itself: the two new members refuse everyone but an instance, and what belongs
    /// to an instance writes nothing on the logic.
    function test_c4_safe_theLogicCalledForItself() public {
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 0);
        vm.prank(address(logic));
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        logic.sweep(STRANGER, address(tok));
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        MiknahTerm(address(logic)).credit(0);
        (bool ok,) = address(logic).call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(Miknah.sweep, (STRANGER, address(tok)))));
        assertFalse(ok);
        for (uint256 s = 0; s < 101; s++) {
            assertEq(vm.load(address(logic), bytes32(s)), bytes32(0));
        }
    }
}

// =====================================================================================================
// 7. Clocks; 9. the router's gas
// =====================================================================================================

contract VulnA1Draw is A1Base {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address[] internal members;
    bytes32[] internal words;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        members.push(J1);
        words.push(WORD);
    }

    function _open(address router) internal {
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(T, members, words, keccak256("roster"), uint64(vm.getBlockTimestamp() + 3650 days), router);
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
    }

    /// The seed is served for 256 blocks: at the 256th the draw is made and the clock voids nothing; at the 257th
    /// the seed is gone and either call voids the contract, every sum back where it came from.
    function test_c7_safe_theSeedsLastBlock() public {
        _open(address(0));
        uint256 armed = vm.getBlockNumber();
        uint256 snap = vm.snapshotState();
        vm.expectRevert(MiknahVerifier.DrawPending.selector);
        inst.redraw(members, words);
        vm.roll(armed + 256);
        inst.advance(id, 0);
        assertEq(_st(address(inst)).phase, 1, "nothing due while the seed is served");
        inst.redraw(members, words);
        assertEq(_st(address(inst)).phase, 2);
        assertEq(inst.seatOf(id, 0).judge, J1);
        for (uint256 i = 0; i < 2; i++) {
            vm.revertToState(snap);
            snap = vm.snapshotState();
            vm.roll(armed + 257);
            if (i == 0) inst.redraw(members, words);
            else inst.advance(id, 0);
            assertEq(_st(address(inst)).phase, 3);
            assertEq(_st(address(inst)).terminal, 2);
            assertEq(tok.balanceOf(PAYING), 1_000_000 ether);
            assertEq(tok.balanceOf(SERVING), 1_000_000 ether);
        }
    }

    /// Each window shuts for the side that acts in the second the clock opens for everyone else: at `respondBy`
    /// the contest is taken and the execution refused, one second later the reverse.
    function test_c7_safe_theTwoSidesOfAWindow() public {
        (Miknah i2, bytes32 cid,,) = openLive();
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        (ty[0], rg[0]) = (0, 1);
        vm.prank(SERVING);
        term(i2).fileClaim(ty, rg, new bytes[](1));
        uint256 by = MiknahBench(address(i2)).claimOf(0).respondBy;
        vm.warp(by);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(i2).advanceClaim(0);
        i2.advance(cid, 1);
        assertEq(MiknahBench(address(i2)).claimOf(0).step, 1);
        uint256 snap = vm.snapshotState();
        vm.prank(PAYING);
        term(i2).contest(0, "");
        vm.revertToState(snap);
        vm.warp(by + 1);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        term(i2).contest(0, "");
        term(i2).advanceClaim(0);
        assertEq(MiknahBench(address(i2)).claimOf(0).outcome, 2);
    }

    /// Class 9: the sender of `redraw` cannot starve the router into a failed draw: over the gas limits around the
    /// router's million, a call that comes back has seated the member; no limit voids the contract.
    function test_c9_safe_noGasLimitStarvesTheRouter() public {
        _open(address(new AHungryRouter()));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory cd = abi.encodeCall(Miknah.redraw, (members, words));
        uint256 seated;
        uint256 refused;
        for (uint256 g = 900_000; g < 1_500_000; g += 2_000) {
            uint256 snap = vm.snapshotState();
            (bool ok, bytes memory ret) = address(inst).call{gas: g}(cd);
            MiknahStore.Status memory s = _st(address(inst));
            if (ok) {
                assertEq(s.phase, 2);
                assertEq(s.seats, 1);
                seated++;
            } else {
                assertEq(s.phase, 1);
                assertTrue(s.pendingDraw);
                if (bytes4(ret) == MiknahStore.RouterGas.selector) refused++;
            }
            vm.revertToState(snap);
        }
        assertGt(seated, 0);
        assertGt(refused, 0);
    }
}
