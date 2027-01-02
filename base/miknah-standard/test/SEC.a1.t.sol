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
import {Rung, ContractTerms, Amendment} from "../src/interfaces.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {Forged} from "./Instance.forged.t.sol";
import {VToken} from "./VULN.r1port.t.sol";

/// Storage of a live contract with one claim, for an account that no instance's initcode made.
contract A1Writer is MiknahStore {
    struct W {
        address registry; // what the account reads as its logic
        address token;
        address serving;
        address paying;
        address payingFund_;
        address loot;
        address judge;
        bytes32 id;
        bytes32 word;
        bytes32 quote;
        uint256 sum; // the deposit and the demand
        uint256 fee;
        uint8 step; // the claim's step: 1 filed, 2 contested, 3 followed up
        uint8 seatState;
    }

    function write(W calldata w) external {
        _phase = 2;
        _logic = w.registry;
        (servingKey, payingKey) = (w.serving, w.paying);
        (servingPayout, servingFund, payingFund) = (w.loot, w.serving, w.payingFund_);
        _token = w.token;
        (period, responseWindow, followUpWindow, rulingWindow) = (30 days, 7 days, 7 days, 14 days);
        (_termsHash, _amanahHash, _quoteHash, caseId) = (keccak256("a document nobody signed"), w.word, w.quote, w.id);
        t0 = uint64(block.timestamp - 1 days);
        _steps.push(Step({from: 0, dues: w.sum}));
        dues = w.sum;
        (feeFixed, feeMin) = (w.fee, w.fee);
        (deposit, depositTarget) = (w.sum, w.sum);
        TypeRec storage t = _types.push();
        (t.claimWindow, t.noJudgeRung, t.filed, t.classHash) = (30 days, 1, true, keccak256("class: unpaid dues"));
        t.ladder.push(Rung(0, 0, 0, 0, 0, 0, 0));
        t.ladder.push(Rung(0, 0, 0, 10000, 0, 0, 1));
        (lastSet, tStop) = (true, uint64(block.timestamp - 1));
        Claim storage c = _claims.push();
        (c.rung, c.step, c.seat, c.demand) = (1, w.step, 2, w.sum);
        (c.respondBy, c.followBy) = (uint64(block.timestamp + 7 days), uint64(block.timestamp + 7 days));
        if (w.step == 3) (c.lfRespondent, c.lfClaimant, locked) = (w.fee, w.fee, 2 * w.fee);
        openClaims = 1;
        SeatRec storage a = _seats.push();
        (a.judge, a.accepted) = (w.judge, uint64(block.timestamp - 1 days));
        SeatRec storage b = _seats.push();
        (b.judge, b.accepted, b.claim, b.state) = (w.judge, uint64(block.timestamp - 1 days), 1, w.seatState);
        (b.windowStart, b.windowEnd) = (uint64(block.timestamp), uint64(block.timestamp + 14 days));
        standing = 1;
        // a credit nobody earned: whatever the account is shown to hold leaves by `sweep` at the writer's word
        _owed[w.loot][w.token] = w.sum + 2 * w.fee;
        unpaid = w.sum + 2 * w.fee;
        emit IGaleedVenue.Seated(w.judge, w.id, 0);
        emit IGaleedVenue.Seated(w.judge, w.id, 1);
    }
}

/// Emits a judge's anchor from a constructor's own frame.
contract A1Anchorer {
    function anchor(address judge, bytes calldata entry) external {
        emit IGaleedVenue.Anchored(judge, sha256(entry), entry);
    }
}

/// A logic of an attacker's own: it answers every registry question yes and runs the real logic's code on the
/// storage of whoever delegates to it. A forty-five byte proxy of it, deployed through the public deployer, is an
/// account whose own code proves its own address.
contract LookalikeLogic {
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

/// SEC seat, round A1: an instance is told by its address.
contract SecA1 is MiknahBase {
    address internal constant STRANGER = address(0xBAD);
    address internal constant LOOT = address(0x1007);
    address internal constant VICTIM = address(0xF00D);
    uint256 internal constant THIEF_PK = 0x7E1F;
    A1Writer internal writer;

    function setUp() public {
        setUpBase();
        writer = new A1Writer();
    }

    function _forge(A1Writer.W memory w) internal returns (address f) {
        f = address(new Forged(address(logic), address(writer), abi.encodeCall(A1Writer.write, (w))));
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "carries proxyCodeHash");
    }

    function _w(uint8 step, uint8 seatState) internal view returns (A1Writer.W memory w) {
        w = A1Writer.W({
            registry: address(logic),
            token: address(tok),
            serving: address(0xC0),
            paying: address(0xC1),
            payingFund_: address(0xC1),
            loot: LOOT,
            judge: JUDGE_A,
            id: keccak256("a case nobody opened"),
            word: WORD,
            quote: keccak256(encodeQuote(defaultQuote(true))),
            sum: 1000 ether,
            fee: 100 ether,
            step: step,
            seatState: seatState
        });
    }

    // =============================================================== the address, written in three places

    /// The deployer's own answer, the logic's test and the constant the constructor froze agree for every salt.
    /// The verifier's `_instanceOf` is the fourth writing: a real `init` passes it and the logic's in one call.
    function testFuzz_a1_addressFormula(bytes32 salt, bytes32 offerHash, address other) public {
        address p = deployThrough(salt, proxyInitcode());
        assertEq(p, address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(proxyInitcode())))))));
        assertEq(p.codehash, logic.PROXY_CODEHASH());
        vm.assume(other != p);
        vm.prank(other);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, offerHash);
        vm.prank(p);
        logic.take(salt, offerHash);
        assertTrue(logic.taken(offerHash));
    }

    /// The immutable in the deployed bytes is keccak256 of the fifty-five byte creation code of terms/1 s1.
    function test_a1_initcodeHashStandsInTheRuntimeCode() public view {
        bytes memory ic = proxyInitcode();
        assertEq(ic.length, 55);
        bytes32 want = keccak256(ic);
        bytes memory code = address(logic).code;
        uint256 seen;
        for (uint256 i = 0; i + 32 <= code.length; i++) {
            bytes32 x;
            assembly {
                x := mload(add(add(code, 32), i))
            }
            if (x == want) seen++;
        }
        assertEq(seen, 1, "one test, which pull and take share");
    }

    // =============================================================== an empty proxy before `init`

    /// Every member that changes state, sent by a stranger to a proxy at an instance's own address before `init`:
    /// nothing is written on it, on the logic or on a token, but a payout the sender registers for itself.
    function test_a1_emptyProxy_beforeInit_nothingMoves() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah p = deployProxy(t);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        tok.mint(address(p), 7 ether); // tokens sent early
        ContractTerms memory other = namedTerms(JUDGE_A, quote);
        bytes[] memory cs = new bytes[](34);
        uint256 n;
        cs[n++] = abi.encodeCall(Miknah.init, (other, quote, servingSig(other), payingSig(other), new address[](0), new bytes32[](0)));
        cs[n++] = abi.encodeCall(Miknah.init, (t, quote, "", "", new address[](0), new bytes32[](0)));
        cs[n++] = abi.encodeCall(Miknah.pull, (PAYING, PAYING, address(tok), 1 ether));
        cs[n++] = abi.encodeCall(Miknah.take, (id, oh));
        cs[n++] = abi.encodeCall(Miknah.consent, (STRANGER, id));
        cs[n++] = abi.encodeCall(Miknah.acceptFunding, (PAYING));
        cs[n++] = abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0)));
        cs[n++] = abi.encodeCall(Miknah.accept, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.accept, (bytes32(0), uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.commit, (id, id));
        cs[n++] = abi.encodeCall(Miknah.commit, (bytes32(0), id));
        cs[n++] = abi.encodeCall(Miknah.rule, (bytes32(0), uint64(0), sha256(ENTRY), uint64(0), ENTRY, bytes("")));
        cs[n++] = abi.encodeCall(Miknah.resign, (bytes32(0), uint64(0), sha256(ENTRY), ENTRY));
        cs[n++] = abi.encodeCall(Miknah.advance, (bytes32(0), uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.advance, (id, uint64(0)));
        cs[n++] = abi.encodeCall(Miknah.sweep, (STRANGER, address(tok)));
        cs[n++] = abi.encodeCall(Miknah.sweep, (STRANGER, address(0)));
        cs[n++] = abi.encodeCall(Miknah.withdraw, (address(tok), JUDGE_A, STRANGER));
        cs[n++] = abi.encodeCall(Miknah.setPayout, (JUDGE_A, STRANGER));
        cs[n++] = abi.encodeCall(MiknahTerm.pay, (uint64(0)));
        cs[n++] = abi.encodeCall(MiknahTerm.credit, (uint64(0)));
        Amendment memory am;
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
        uint256 plain = n;
        cs[n++] = abi.encodePacked(bytes4(0xffffffff), cs[15]); // sweep through the tag
        cs[n++] = abi.encodePacked(bytes4(0xffffffff), cs[14]); // advance through the tag
        cs[n++] = abi.encodePacked(bytes4(0xffffffff), cs[11]); // rule through the tag
        assertEq(n, cs.length);
        assertEq(plain, 31);
        vm.startStateDiffRecording();
        uint256 taken_;
        for (uint256 i = 0; i < cs.length; i++) {
            vm.prank(STRANGER, STRANGER);
            (bool ok,) = address(p).call(cs[i]);
            if (ok) taken_++;
        }
        assertEq(taken_, 3, "advance alone is accepted, and changes nothing");
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory s = acc[i].storageAccesses[j];
                if (!s.isWrite || s.reverted) continue;
                assertEq(s.account, address(p), "no other account's storage is written");
                assertEq(uint256(s.slot), 1, "the guard's own slot alone, set and cleared");
            }
        }
        for (uint256 i = 0; i < 80; i++) {
            assertEq(vm.load(address(p), bytes32(i)), bytes32(0), "the storage is empty");
        }
        assertEq(tok.balanceOf(address(p)), 7 ether);
        assertFalse(logic.taken(oh));
        // and its own contract still opens on it
        p.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertEq(MiknahBench(address(p)).status().phase, 2);
    }

    /// Information: the economic face writes before `init`. A judge's current key registers a payout on the bare
    /// proxy (`setPayout`, or `withdraw` naming one), and the contract that opens there afterwards pays it.
    function test_a1_note_payoutWrittenBeforeInit() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah p = deployProxy(t);
        vm.prank(JUDGE_A);
        p.setPayout(JUDGE_A, address(0x9A1D));
        vm.prank(STRANGER);
        p.withdraw(address(tok), STRANGER, LOOT);
        (address a,) = p.accountOf(JUDGE_A, address(tok));
        (address b,) = p.accountOf(STRANGER, address(tok));
        assertEq(a, address(0x9A1D), "a word of the instance's storage written before init");
        assertEq(b, LOOT);
        assertEq(MiknahBench(address(p)).status().phase, 0, "and no contract yet");
        p.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        (a,) = p.accountOf(JUDGE_A, address(tok));
        assertEq(a, address(0x9A1D));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        p.setPayout(JUDGE_A, PAYING);
    }

    /// Information: no view answers `caseId`; it is read from `Opened` or by asking `seatOf` under it.
    function test_a1_note_noViewAnswersTheCaseId() public {
        (Miknah inst, bytes32 id,,) = openLive();
        (bool ok,) = address(inst).staticcall(abi.encodeWithSignature("caseId()"));
        assertFalse(ok);
        assertEq(inst.seatOf(id, 0).judge, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        inst.seatOf(bytes32(0), 0);
    }

    // =============================================================== an account that is no instance: money and registries

    /// Every place the standard's code pulls from (`pay`, `respondPay`, a fee row's shortfall at `contest` and at
    /// `followUp`), run by an account whose storage names a stranger's fund: none reaches it.
    function test_a1_forged_everyPullSiteIsRefused() public {
        tok.mint(VICTIM, 10_000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        A1Writer.W memory w = _w(1, 0);
        (w.serving, w.paying, w.payingFund_, w.id) = (LOOT, STRANGER, VICTIM, bytes32(0));
        address f = _forge(w);
        vm.startPrank(STRANGER);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).respondPay(0, "");
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).contest(0, "");
        vm.stopPrank();
        w.step = 2;
        (w.serving, w.paying) = (VICTIM, STRANGER); // the claimant's own row, its key the victim's own address
        f = _forge(w);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        MiknahTerm(f).followUp(0, "");
        // a registry of its own answers every consent yes and is then the one asked to pull
        w.registry = address(new LookalikeLogic(address(logic)));
        f = _forge(w);
        vm.prank(STRANGER);
        vm.expectRevert();
        MiknahTerm(f).followUp(0, "");
        assertEq(tok.balanceOf(VICTIM), 10_000 ether);
        assertEq(tok.balanceOf(LOOT), 0);
    }

    /// An account that proves its own address to the verifier: a proxy of an attacker's logic, deployed through the
    /// public deployer under the contract's own salt. The verifier's `check` takes it (its code is what the address
    /// is computed from), an open offer's real signature stands, and the logic's `take` is what refuses it, so the
    /// offer is not spent and nothing is pulled.
    function test_a1_lookalikeProvesItsAddress_andTakeRefusesIt() public {
        fundBoth();
        address thief = vm.addr(THIEF_PK);
        LookalikeLogic evil = new LookalikeLogic(address(logic));
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.payingKey, t.payingFund) = (thief, PAYING); // the paying side's fund is a stranger's
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", address(evil), hex"5af43d82803e903d91602b57fd5bf3");
        address a = deployThrough(id, abi.encodePacked(hex"3d602d80600a3d3981f3", rt));
        bytes memory ss = servingSig(t);
        bytes memory ps = sign(THIEF_PK, verifier.digest(a, id));
        // the verifier alone, asked by that account, answers with no fault and both funds bound
        vm.prank(a);
        MiknahVerifier.Checked memory c = verifier.check(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(c.fault, 0);
        assertFalse(c.payingUnbound, "its own logic says so");
        vm.expectRevert(MiknahStore.NotInstance.selector);
        Miknah(a).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.taken(oh), "the serving side's offer is still good");
        assertEq(tok.balanceOf(PAYING), 1_000_000 ether);
        // the same terms on the real instance: the stranger's fund is not bound to the thief's key
        Miknah inst = deployProxy(t);
        ps = sign(THIEF_PK, verifier.digest(address(inst), id));
        vm.expectRevert(MiknahStore.FundUnbound.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    // =============================================================== a real instance and another contract's sides

    /// A thief on both sides of a real contract names a stranger's fund in every way the terms can: as an outside
    /// fund (unbound, or bound to another key), as the paying key itself, and through a move the stranger never
    /// took up. The one address its instance pulls from is one that consented to this key.
    function test_a1_realInstance_reachesNoOtherSidesFund() public {
        fundBoth();
        tok.mint(VICTIM, 1000 ether);
        vm.startPrank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        logic.acceptFunding(PAYING); // bound, to somebody else's key
        vm.stopPrank();
        address thief = vm.addr(THIEF_PK);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        // an outside fund bound to another key
        (t.payingKey, t.payingFund) = (thief, VICTIM);
        _expectRefused(t, quote, MiknahStore.FundUnbound.selector);
        // the stranger as the key: its consent is wanted
        (t.payingKey, t.payingFund) = (VICTIM, VICTIM);
        _expectRefused(t, quote, MiknahVerifier.BadPayingSig.selector);
        // the thief's own key, handed on to the stranger, who never took it up: the fund stays the thief's
        vm.prank(thief);
        sbook.declare(VICTIM);
        (t.payingKey, t.payingFund) = (thief, thief);
        vm.prank(thief);
        tok.approve(address(logic), type(uint256).max);
        _expectRefused(t, quote, MiknahStore.TransferFailed.selector);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        // the same terms once the thief's own key holds the money: every unit comes from the thief
        tok.mint(thief, 1000 ether);
        Miknah inst = Miknah(instanceOf(t));
        (bytes32 id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), sign(THIEF_PK, verifier.digest(address(inst), id)), new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertLt(tok.balanceOf(thief), 1000 ether);
    }

    function _expectRefused(ContractTerms memory t, bytes memory quote, bytes4 err) internal {
        (bytes32 id,) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = sign(THIEF_PK, verifier.digest(address(inst), id));
        vm.expectRevert(err);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// Inside a pull the token calls out: a second real instance's pull is refused by the logic's own guard, the
    /// logic's `pull` and `take` refuse the token itself under any salt, and the guard is open again afterwards.
    function test_a1_insideAPull_theLogicIsShut() public {
        VToken v = new VToken();
        tok = MockERC20(address(v));
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        (Miknah one, bytes32 id1) = open(namedTerms(JUDGE_A, quote), quote);
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        t2.payingKey = address(v); // the token is the second contract's paying side, so that its hook may pay
        t2.payingFund = PAYING;
        vm.prank(PAYING);
        logic.acceptFunding(address(v));
        Miknah two = deployProxy(t2);
        bytes memory ss = servingSig(t2);
        vm.prank(address(v));
        two.init(t2, quote, ss, "", new address[](0), new bytes32[](0));
        vm.warp(vm.getBlockTimestamp() + 1);

        v.setHook(address(two), abi.encodeCall(MiknahTerm.pay, (uint64(0))), false, true);
        vm.prank(PAYING);
        term(one).pay(0);
        assertTrue(v.hookRan());
        assertFalse(v.lastOk());
        assertEq(bytes4(v.lastRet()), MiknahStore.Reentered.selector);

        vm.warp(vm.getBlockTimestamp() + PERIOD);
        v.setHook(address(logic), abi.encodeCall(Miknah.pull, (PAYING, PAYING, address(v), 1 ether)), false, true);
        vm.prank(PAYING);
        term(one).pay(1);
        assertFalse(v.lastOk());
        assertEq(bytes4(v.lastRet()), MiknahStore.Reentered.selector);

        vm.warp(vm.getBlockTimestamp() + PERIOD);
        v.setHook(address(logic), abi.encodeCall(Miknah.take, (id1, keccak256("an offer"))), false, true);
        vm.prank(PAYING);
        term(one).pay(2);
        assertFalse(v.lastOk());
        assertEq(bytes4(v.lastRet()), MiknahStore.NotInstance.selector);

        // open again: the second instance pays its first period
        v.setHook(address(0), "", false, false);
        vm.prank(address(v));
        term(two).pay(0);
    }

    // =============================================================== an account that is no instance: the judge

    /// What the desk of `galeed.venue/1` reads of a seat (s1: it knows a deployment by its code hash alone; s2.4,
    /// s2.5: the covenant word and the quote hash; s2.3: the token and the amount; s2.12: the fee) was answered in
    /// full by an account nobody opened: the judge's own word and quote, a real token, a balance that covers it;
    /// the judge ruled, the entry was anchored, the fee was credited, and there was nothing behind it (this test
    /// on the bytes of Court `34f487320`). Every member that names a seat now proves the account's own address
    /// first: the forged account answers as for a seat never opened.
    function test_a1_forged_noSeatBeforeAJudge() public {
        A1Writer.W memory w = _w(3, 1);
        address f = _forge(w);
        tok.mint(f, w.sum + 2 * w.fee);
        IGaleedVenue v = IGaleedVenue(f);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.seatOf(w.id, 1);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.outcomeOf(w.id, 1, 1, "");
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.advanceOf(w.id, 1);
        bytes32 entryId = sha256(ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.rule(w.id, 1, entryId, 1, ENTRY, "");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.resign(w.id, 1, entryId, ENTRY);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        v.accept(w.id, 0);
        // the clock of a seat that is none: `advance` returns and nothing is written
        vm.warp(vm.getBlockTimestamp() + 3650 days);
        vm.record();
        v.advance(w.id, 1);
        (, bytes32[] memory writes) = vm.accesses(f);
        assertEq(writes.length, 2, "the reentry guard, set and cleared, and no other word");
        (, uint256 claimable) = v.accountOf(JUDGE_A, address(tok));
        assertEq(claimable, 0);
    }

    /// The same account written at the end of a story that never happened, a seat lapsed under the judge's name:
    /// it can still emit `Seated` as it is created, and the seat it tells of is unknown to its own code.
    function test_a1_forged_reportsNoLapse() public {
        A1Writer.W memory w = _w(3, 4);
        vm.recordLogs();
        address f = _forge(w);
        Vm.Log[] memory logs = vm.getRecordedLogs();
        assertEq(logs.length, 2);
        assertEq(logs[1].emitter, f);
        assertEq(logs[1].topics[0], IGaleedVenue.Seated.selector);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        IGaleedVenue(f).seatOf(w.id, 1);
    }

    /// Information, for the readers upstream: a log is the emitter's, and the emitter's code hash is read after its
    /// creation. An `Anchored` naming any judge as its sender, with any bytes, stands on the chain under an account
    /// whose code hash is `proxyCodeHash`, and no judge sent anything. No contract of this standard can stop it.
    function test_a1_note_anchoredFromAConstructorCarriesTheCodeHash() public {
        A1Anchorer a = new A1Anchorer();
        bytes memory forgedEntry = "an entry the judge never wrote";
        vm.recordLogs();
        address f = address(new Forged(address(logic), address(a), abi.encodeCall(A1Anchorer.anchor, (JUDGE_A, forgedEntry))));
        Vm.Log[] memory logs = vm.getRecordedLogs();
        assertEq(logs.length, 1);
        assertEq(logs[0].emitter, f);
        assertEq(f.codehash, logic.PROXY_CODEHASH());
        assertEq(logs[0].topics[0], IGaleedVenue.Anchored.selector);
        assertEq(logs[0].topics[1], bytes32(uint256(uint160(JUDGE_A))));
        assertEq(logs[0].topics[2], sha256(forgedEntry));
    }

    /// The control: under the same word and the same quote a real instance holds the fee before the seat exists.
    function test_a1_control_aRealSeatIsFunded() public {
        (Miknah inst, bytes32 id,, Q memory q) = openLive();
        IGaleedVenue.Seat memory s = inst.seatOf(id, 0);
        assertEq(s.quoteHash, keccak256(encodeQuote(q)));
        assertGe(tok.balanceOf(address(inst)), s.amount + 2 * lfOf(q, 300 ether));
    }
}
