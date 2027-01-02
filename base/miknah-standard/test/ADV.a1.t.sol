// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Writes an instance's storage under the layout's own names, by `delegatecall` from a constructor.
contract AdvWriter is MiknahStore {
    /// A live contract nobody opened: its `caseId` the salt the attacker will hand, its paying fund the victim.
    function live(bytes32 id, address logic_, address token_, address payer, address fund, address payout, uint256 sum)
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

    /// A standing seat offered to `judge` on a case named `id`, as a desk would read it, with the `Seated` log a
    /// desk scans for, emitted by the account being created.
    function offered(bytes32 id, address token_, address judge, address[3] calldata spo, bytes32 th, bytes32 word, bytes32 qh)
        external
    {
        _phase = 1;
        caseId = id;
        (servingKey, payingKey) = (spo[0], spo[1]);
        (servingPayout, servingFund, payingFund) = (spo[2], spo[0], spo[1]);
        _token = token_;
        (_termsHash, _amanahHash, _quoteHash) = (th, word, qh);
        (deposit, bond) = (300 ether, 50 ether);
        offerWindow = 3 days;
        SeatRec storage r = _seats.push();
        r.judge = judge;
        r.windowStart = uint64(block.timestamp);
        r.windowEnd = uint64(block.timestamp) + 3 days;
        standing = 1;
        emit IGaleedVenue.Seated(judge, id, 0);
    }

    /// Words a later `init` does not write: a credit owed to `who` and the ledger's `unpaid` to match.
    function leftover(address who, address token_, uint256 v) external {
        _owed[who][token_] = v;
        unpaid = v;
    }

    function nothing() external {}
}

/// An account that carries the standard's proxy runtime over storage its own constructor wrote.
contract AdvForged {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// Any code an attacker can place at an address: it calls the logic's two instance-only members directly.
contract AdvStealer {
    function steal(address logic_, bytes32 salt, address fund, address token_, uint256 amount) external {
        Miknah(logic_).pull(fund, fund, token_, amount);
    }

    function mark(address logic_, bytes32 salt, bytes32 offerHash) external {
        Miknah(logic_).take(salt, offerHash);
    }
}

/// ADV seat, round A1 (the instance known by its address). The attacker's scripts, one per test.
contract AdvA1 is MiknahBase {
    address internal constant VICTIM = address(0xF00D);
    address internal constant THIEF = address(0xBAD);
    address internal constant LOOT = address(0x1007);
    address internal constant COPIER = address(0xC0FE);
    AdvWriter internal writer;
    mapping(uint32 => uint256) internal seen;

    function setUp() public {
        setUpBase();
        writer = new AdvWriter();
    }

    function _A(bytes32 salt) internal view returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(proxyInitcode()))))));
    }

    function _c2(bytes32 salt, bytes32 h) internal pure returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, h)))));
    }

    function _victim(address v, uint256 amount) internal {
        tok.mint(v, amount);
        vm.prank(v);
        tok.approve(address(logic), type(uint256).max);
    }

    function _signTerms(uint256 servingPk, uint256 payingPk, ContractTerms memory t, address inst)
        internal
        view
        returns (bytes memory ss, bytes memory ps)
    {
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        ss = sign(servingPk, verifier.digest(address(logic), oh));
        ps = sign(payingPk, verifier.digest(inst, id));
    }

    // =====================================================================================================
    // Script 0: the three formulas are one. The logic's PROXY_INITCODE_HASH (an immutable, so it sits in the
    // logic's runtime), the law's initcode(logic) (terms/1 s1), the verifier's INIT_PREFIX ‖ account.code, and
    // the fixture's proxyInitcode() agree byte for byte, and the instance the deployer yields is at that address.
    // =====================================================================================================

    function test_A0_theThreeFormulasAreOne() public {
        bytes memory law = abi.encodePacked(
            hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"
        );
        assertEq(law.length, 55);
        assertEq(keccak256(law), keccak256(proxyInitcode()), "fixture = law");
        // the immutable sits in the logic's runtime code: find its 32 bytes there
        bytes32 pih = keccak256(law);
        bytes memory code = address(logic).code;
        bool found;
        for (uint256 i = 0; i + 32 <= code.length; i++) {
            bytes32 w;
            assembly {
                w := mload(add(add(code, 32), i))
            }
            if (w == pih) {
                found = true;
                break;
            }
        }
        assertTrue(found, "PROXY_INITCODE_HASH is the law's keccak256(initcode(logic))");
        (Miknah inst, bytes32 id,,) = openLive();
        assertEq(keccak256(abi.encodePacked(hex"3d602d80600a3d3981f3", address(inst).code)), pih, "verifier's form");
        assertEq(address(inst), _A(id), "the deployer's address under the contractId");
        assertEq(address(inst).codehash, logic.PROXY_CODEHASH());
    }

    // =====================================================================================================
    // Script 1: forged instances, every creation path, every salt.
    // =====================================================================================================

    /// A forged proxy (constructor writes "live, paying fund = victim", returns the proxy runtime), created by CREATE,
    /// by the attacker's own CREATE2, and by the public deployer under an attacker's salt, each written with each
    /// of four caseIds (a fabricated one, a real contract's, zero, the salt it was created under), and driven to
    /// pull by its own paying key. Every one stops at the logic's address test.
    function test_A1_forgedProxyEveryPathEverySalt() public {
        (, bytes32 realId,,) = openLive();
        _victim(VICTIM, 1000 ether);
        bytes32 made = keccak256("attacker's creation salt");
        bytes32[4] memory ids = [keccak256("fabricated"), realId, bytes32(0), bytes32(0)];
        for (uint256 path = 0; path < 3; path++) {
            for (uint256 k = 0; k < 4; k++) {
                address f;
                bytes32 s = keccak256(abi.encode(made, path, k));
                // k = 3: the caseId is the very salt the account is created under (for path 2, through the deployer)
                bytes32 cid = k == 3 ? s : ids[k];
                bytes memory data =
                    abi.encodeCall(AdvWriter.live, (cid, address(logic), address(tok), THIEF, VICTIM, LOOT, 1000 ether));
                if (path == 0) {
                    f = address(new AdvForged(address(logic), address(writer), data));
                } else if (path == 1) {
                    f = address(new AdvForged{salt: s}(address(logic), address(writer), data));
                } else {
                    f = deployThrough(
                        s, abi.encodePacked(vm.getCode("ADV.a1.t.sol:AdvForged"), abi.encode(address(logic), address(writer), data))
                    );
                }
                assertEq(f.codehash, logic.PROXY_CODEHASH(), "the forged account carries proxyCodeHash");
                vm.prank(THIEF);
                vm.expectRevert(MiknahStore.NotInstance.selector);
                MiknahTerm(f).pay(0);
            }
        }
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertEq(tok.balanceOf(LOOT), 0);
    }

    /// Any caller, any salt: the two instance-only members of the logic answer NotInstance unless the caller is the
    /// deployer's address for the proxy creation code under that very salt.
    function testFuzz_A1_anyCallerAnySalt(address caller, bytes32 salt, bytes32 offerHash) public {
        vm.assume(caller != _A(salt));
        _victim(VICTIM, 1 ether);
        vm.prank(caller);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1 ether);
        vm.prank(caller);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, offerHash);
        assertFalse(logic.taken(offerHash));
    }

    /// Half real: the genuine proxy at the deployer's address under a salt the attacker chose. Before `init` every
    /// entry is tried; the only word any of them leaves is `_payoutOf[thief]`, written by the thief's own key for
    /// its own record. No terms hash to the salt, so `init` refuses every terms (WrongAddress), and every member
    /// that pulls needs a live contract (WrongPhase): the account never reaches `pull`.
    function test_A1_halfRealProxyBeforeInit() public {
        fundBoth();
        bytes32 salt = keccak256("the thief's own salt");
        Miknah p = Miknah(deployThrough(salt, proxyInitcode()));
        assertEq(address(p), _A(salt));
        MiknahTerm tp = term(p);
        Amendment memory a;
        bytes32 eid = sha256(ENTRY);
        bytes32 rid = sha256(RESIGNATION);
        vm.startPrank(THIEF, THIEF);
        p.setPayout(THIEF, LOOT);
        p.withdraw(address(tok), THIEF, address(0));
        p.advance(salt, 0);
        p.advance(bytes32(0), 0);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        p.commit(salt, bytes32(uint256(1)));
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        p.accept(salt, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        p.rule(salt, 0, eid, 0, ENTRY, "");
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        p.resign(salt, 0, rid, RESIGNATION);
        vm.expectRevert(MiknahStore.NotPendingDraw.selector);
        p.redraw(new address[](0), new bytes32[](0));
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        p.sweep(THIEF, address(tok));
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.pay(0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.credit(0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.register(a, "", "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.fileClaim(new uint8[](0), new uint8[](0), new bytes[](0));
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.respondPay(0, "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.contest(0, "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.followUp(0, "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.settle(0, 0, type(uint256).max, "", "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.advanceClaim(0);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.terminate(0, "");
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        tp.release("", "");
        vm.expectRevert();
        tp.claimOnce(0);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.pull(VICTIM, VICTIM, address(tok), 1);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.take(salt, bytes32(0));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.consent(THIEF, bytes32(0));
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        p.acceptFunding(THIEF);
        vm.stopPrank();
        // every fixed slot of the layout is still zero
        for (uint256 i = 0; i < 128; i++) {
            assertEq(vm.load(address(p), bytes32(i)), bytes32(0));
        }
        (address payout,) = p.accountOf(THIEF, address(tok));
        assertEq(payout, LOOT, "the one word: the thief's own payout, by its own key");
        // the thief's own terms, or anyone's, prove another address
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        p.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// Half real on the victims' own address: the thief reads published terms, deploys their proxy first, touches
    /// every entry open before `init`, leaves dust, and registers a payout for itself. The two sides' own `init`
    /// then opens the contract as it would have: the same sums pulled, the dust a stray that `credit` spends on
    /// the paying side's dues.
    function test_A1_halfRealOnTheVictimsAddress() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        address at = instanceOf(t);
        (bytes32 id,) = contractIdOf(t);
        Miknah p = Miknah(deployThrough(id, proxyInitcode()));
        assertEq(address(p), at);
        bytes32 eid = sha256(ENTRY);
        bytes32 rid = sha256(RESIGNATION);
        vm.startPrank(THIEF, THIEF);
        p.setPayout(THIEF, LOOT);
        p.advance(id, 0);
        vm.stopPrank();
        tok.mint(address(p), 7);
        // the sides' client finds the account deployed: its own deployer call fails, its `init` does not
        (bool ok,) = DEPLOYER.call(abi.encodePacked(id, proxyInitcode()));
        assertFalse(ok, "the address is taken: the client calls init on the account there");
        uint256 sBefore = tok.balanceOf(SERVING);
        uint256 pBefore = tok.balanceOf(PAYING);
        p.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        uint256 lf = lfOf(defaultQuote(true), 300 ether);
        assertEq(pBefore - tok.balanceOf(PAYING), 300 ether + 3 ether + 2 * lf, "deposit, reserve, two rows");
        assertEq(sBefore - tok.balanceOf(SERVING), 50 ether, "the bond");
        MiknahStore.Status memory st = MiknahBench(address(p)).status();
        assertEq(st.phase, 2);
        (address payout,) = p.accountOf(THIEF, address(tok));
        assertEq(payout, LOOT, "inert: the thief holds no seat of this contract");
        assertEq(tok.balanceOf(address(p)) - MiknahBench(address(p)).escrow().unpaid, 300 ether + 3 ether + 2 * lf + 50 ether + 7);
    }

    /// A copy of the logic's runtime at another address (an immutable LOGIC that names the real logic) behind a
    /// proxy that names the copy, at the deployer's address for that proxy under a real contractId: the verifier's
    /// address proof passes (it reads the caller's own code) and both consents hold, and the real logic's `take`
    /// refuses the caller. A forged proxy naming the copy pulls nothing either.
    function test_A1_aCopyOfTheLogicElsewhere() public {
        fundBoth();
        address X = address(0xC0991);
        vm.etch(X, address(logic).code);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        address px = deployThrough(
            id, abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", X, hex"5af43d82803e903d91602b57fd5bf3")
        );
        (bytes memory ss, bytes memory ps) = _signTerms(SERVING_PK, PAYING_PK, t, px);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        Miknah(px).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        _victim(VICTIM, 10 ether);
        address f = address(
            new AdvForged(X, address(writer), abi.encodeCall(AdvWriter.live, (id, address(logic), address(tok), THIEF, VICTIM, LOOT, 10 ether)))
        );
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        assertEq(tok.balanceOf(VICTIM), 10 ether);
        (, bytes32 oh) = contractIdOf(t);
        assertFalse(logic.taken(oh));
    }

    // =====================================================================================================
    // Script 2: the attacker contracts with itself to pull a stranger's money.
    // =====================================================================================================

    /// Both sides the attacker's (SERVING_PK and PAYING_PK are its two keys); the paying fund, then the serving
    /// fund, written as a stranger who left the logic an allowance and bound itself to a key of its own.
    function test_A2_selfDealingNamesAStrangersFund() public {
        fundBoth();
        uint256 vpk = 0xF00D5;
        address vkey = vm.addr(vpk);
        _victim(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        logic.acceptFunding(vkey);
        bytes memory quote = encodeQuote(defaultQuote(true));
        for (uint256 side = 0; side < 2; side++) {
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            if (side == 0) t.payingFund = VICTIM;
            else t.offer.servingFund = VICTIM;
            Miknah inst = deployProxy(t);
            (bytes memory ss, bytes memory ps) = _signTerms(SERVING_PK, PAYING_PK, t, address(inst));
            vm.expectRevert(MiknahStore.FundUnbound.selector);
            inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        }
        // the stranger's own key, written as the paying key with the stranger's fund: that key's consent is needed
        ContractTerms memory u = namedTerms(JUDGE_A, quote);
        (u.payingKey, u.payingFund) = (vkey, VICTIM);
        Miknah i2 = deployProxy(u);
        (bytes memory ss2, bytes memory ps2) = _signTerms(SERVING_PK, PAYING_PK, u, address(i2));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(u, quote, ss2, ps2, new address[](0), new bytes32[](0));
        vm.prank(THIEF);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(u, quote, ss2, "", new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
    }

    /// The stranger's record moved from an old key to its current key; the attacker holds the old key's secret.
    /// Terms naming the old key as the paying key and fund would pull at the record's current key, the stranger:
    /// the old key's signature is refused (not in office), its call is no current key's, and it can register no
    /// digest.
    function test_A2_throughAStrangersRetiredKey() public {
        fundBoth();
        uint256 oldPk = 0x01D;
        address oldKey = vm.addr(oldPk);
        address cur = vm.addr(0xC0221);
        vm.prank(oldKey);
        sbook.declare(cur);
        vm.prank(cur);
        sbook.accede(oldKey);
        assertEq(sbook.current(oldKey), cur);
        _victim(cur, 1000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.payingKey, t.payingFund) = (oldKey, oldKey);
        Miknah inst = deployProxy(t);
        (bytes memory ss, bytes memory ps) = _signTerms(SERVING_PK, oldPk, t, address(inst));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        vm.prank(oldKey);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, ss, "", new address[](0), new bytes32[](0));
        (bytes32 id,) = contractIdOf(t);
        bytes32 d = verifier.digest(address(inst), id);
        vm.prank(oldKey);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(oldKey, d);
        assertEq(tok.balanceOf(cur), 1000 ether);
    }

    // =====================================================================================================
    // Script 3: front-running.
    // =====================================================================================================

    /// A searcher copies a pending `init`: carried by signatures, the copy opens the very contract the sides signed
    /// (the original then answers AlreadyInitialized) and moves the same sums; carried by the paying key's own call,
    /// the copy is refused.
    function test_A3_copiedInit() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 pBefore = tok.balanceOf(PAYING);
        vm.prank(COPIER);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        vm.prank(PAYING);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(pBefore - tok.balanceOf(PAYING), 300 ether + 3 ether + 2 * lfOf(defaultQuote(true), 300 ether));
        assertEq(tok.balanceOf(COPIER), 0);
        // by call: the paying key sends init with its slot empty; the copy, sent by anyone else, is refused
        ContractTerms memory u = namedTerms(JUDGE_A, quote);
        Miknah i2 = deployProxy(u);
        bytes memory ss2 = servingSig(u);
        vm.prank(COPIER);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(u, quote, ss2, "", new address[](0), new bytes32[](0));
        vm.prank(PAYING);
        i2.init(u, quote, ss2, "", new address[](0), new bytes32[](0));
    }

    /// One offer, one contract. A named offer of two candidates: the paying side's consent to pick 0 opens no
    /// contract under pick 1. A public offer: a stranger who opens first spends it (the design: whoever opens
    /// first), and the paying side the serving side meant is refused with OfferTaken.
    function test_A3_oneOfferOneContract() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Candidate[] memory cs = new Candidate[](2);
        cs[0] = t.offer.candidates[0];
        cs[1] = Candidate(address(0x10D6F), address(0), WORD, keccak256(quote));
        t.offer.candidates = cs;
        (t.offer.payingKey, t.offer.payingFund) = (PAYING, PAYING);
        bytes memory ss = servingSig(t);
        bytes memory ps0 = payingSig(t);
        ContractTerms memory t1 = t;
        t1.pick = 1;
        Miknah i1 = deployProxy(t1);
        vm.prank(THIEF);
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i1.init(t1, quote, ss, ps0, new address[](0), new bytes32[](0));
        // the public offer
        ContractTerms memory pub = namedTerms(JUDGE_A, quote);
        bytes memory pss = servingSig(pub);
        uint256 spk = 0x57A;
        address stranger = vm.addr(spk);
        _victim(stranger, 1000 ether);
        ContractTerms memory mine = abi.decode(abi.encode(pub), (ContractTerms));
        (mine.payingKey, mine.payingFund) = (stranger, stranger);
        Miknah im = deployProxy(mine);
        (, bytes memory sps) = _signTerms(SERVING_PK, spk, mine, address(im));
        vm.prank(stranger);
        im.init(mine, quote, pss, sps, new address[](0), new bytes32[](0));
        Miknah ip = deployProxy(pub);
        bytes memory pps = payingSig(pub);
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        ip.init(pub, quote, pss, pps, new address[](0), new bytes32[](0));
    }

    // =====================================================================================================
    // Script 4: stalling the other side.
    // =====================================================================================================

    /// The guild the sides picked records, after they signed and before `init`, a newer panel under another word:
    /// `init` freezes the newest record and refuses it (PanelWord), and the old panel no longer matches
    /// (PanelMismatch). The guild declines the case this way at the price of one record; the sides pick again.
    function test_A4_theGuildRecordsAnotherWordBeforeInit() public {
        fundBoth();
        address guild = address(0x6000000000000000000000000000000000000001);
        address[] memory m = new address[](1);
        m[0] = address(0xA01);
        bytes32[] memory w = new bytes32[](1);
        w[0] = WORD;
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(guild, guild);
        pbook.engage(T, m, w, keccak256("roster"), uint64(vm.getBlockTimestamp() + 365 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(guild, WORD, quote);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        bytes32[] memory w2 = new bytes32[](1);
        w2[0] = keccak256("another word");
        vm.prank(guild, guild);
        pbook.engage(T, m, w2, keccak256("roster"), uint64(vm.getBlockTimestamp() + 365 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        vm.expectRevert(MiknahVerifier.PanelWord.selector);
        inst.init(t, quote, ss, ps, m, w2);
        vm.expectRevert(MiknahVerifier.PanelMismatch.selector);
        inst.init(t, quote, ss, ps, m, w);
    }

    // =====================================================================================================
    // Script 5: a forged account shown to a judge's desk (the venue interface's side; information).
    // =====================================================================================================

    /// An account of the proxy's code hash, created by CREATE: its constructor emits `Seated(judge, realCaseId, 0)`
    /// from the account's own address and writes a seat that `seatOf` reports with the real contract's parties,
    /// terms digest, word and quote hash. A desk that knows a venue "by that codeHash alone" (galeed.venue/1 s1)
    /// takes it for a MIKNAH case; the judge's `accept` goes through and activates nothing real. The address test
    /// of standard s1 and s11 tells it apart: it is not create2(DEPLOYER, caseId, keccak256(initcode(logic))).
    function test_A5_aForgedVenueShowsADeskARealCase() public {
        (Miknah real, bytes32 id, ContractTerms memory t,) = openLive();
        vm.recordLogs();
        address f = address(
            new AdvForged(
                address(logic),
                address(writer),
                abi.encodeCall(
                    AdvWriter.offered,
                    (id, address(tok), JUDGE_A, [SERVING, PAYING, SERVING_PAYOUT], t.offer.termsHash, WORD, t.offer.candidates[0].quoteHash)
                )
            )
        );
        Vm.Log[] memory logs = vm.getRecordedLogs();
        bool seatedFromF;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter == f && logs[i].topics[0] == IGaleedVenue.Seated.selector && logs[i].topics[2] == id) {
                seatedFromF = true;
            }
        }
        assertTrue(seatedFromF, "a Seated log for the real caseId, from an account of the proxy's code hash");
        assertEq(f.codehash, logic.PROXY_CODEHASH());
        // on the bytes of Court 34f487320 the forged account answered `seatOf` with the real contract's own seat and
        // took the judge's `accept`; it now proves its address first, and the real instance alone answers
        assertTrue(f != _A(id), "the address tells it apart");
        assertEq(address(real), _A(id));
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(id, 0);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).accept(id, 0);
        assertEq(real.seatOf(id, 0).judge, JUDGE_A);
    }

    // =====================================================================================================
    // Script C: the address test against an attacker who chooses the salt. `pull` and `take` take any salt from
    // the caller, so the family of addresses they accept is create2(DEPLOYER, S, PIH) over every S, and an attacker
    // who controls the code at any one of them takes every allowance left to the logic. Finding one needs a
    // collision between that family and a family of addresses the attacker can deploy to (its own initcode
    // through the same public deployer, every salt): a 160-bit birthday search, about 2^80 keccak evaluations.
    // =====================================================================================================

    /// The consequence, the collision taken as found: arbitrary code at create2(DEPLOYER, S, PIH), for a salt S no
    /// contract has and no `init` ever ran under, takes a stranger's standing allowance, the standing allowances of
    /// a live contract's two funds, and spends a signed offer nobody has opened. The same code at any other address
    /// is refused: the address is the whole of the test.
    function test_C1_codeAtAnyDerivedAddressTakesNoAllowance() public {
        openLive();
        _victim(VICTIM, 1000 ether);
        bytes32 S = keccak256("a salt no contract has");
        address X = _A(S);
        bytes memory stealer = vm.getDeployedCode("ADV.a1.t.sol:AdvStealer");
        vm.etch(address(0xBEEF), stealer);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        AdvStealer(address(0xBEEF)).steal(address(logic), S, VICTIM, address(tok), 1000 ether);
        // on the bytes of Court 34f487320 the same code at X took the stranger's allowance and both funds of the live
        // contract, and spent an unopened offer; the logic now pulls for the accounts `init` recorded and takes the
        // mark from the proxy's code alone
        vm.etch(X, stealer);
        uint256 p = tok.balanceOf(PAYING);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        AdvStealer(X).steal(address(logic), S, VICTIM, address(tok), 1000 ether);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        AdvStealer(X).steal(address(logic), S, PAYING, address(tok), p);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertEq(tok.balanceOf(PAYING), p);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (, bytes32 oh) = contractIdOf(t);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        AdvStealer(X).mark(address(logic), S, oh);
        assertFalse(logic.taken(oh));
        open(t, quote);
        assertTrue(logic.taken(oh), "the offer opens under its own instance");
    }

    /// The same with the standard's own runtime at the derived address: a forged proxy (storage "live, paying fund =
    /// the stranger", caseId = S) standing where a collision would put it. On the bytes of Court 34f487320 its own
    /// paying key's `pay(0)` pulled the stranger's allowance; no `init` recorded it, and the logic pulls nothing.
    function test_C1b_aForgedProxyAtADerivedAddressPullsNothing() public {
        _victim(VICTIM, 1000 ether);
        bytes32 S = keccak256("another salt no contract has");
        address X = _A(S);
        address y = address(
            new AdvForged(address(logic), address(writer), abi.encodeCall(AdvWriter.live, (S, address(logic), address(tok), THIEF, VICTIM, LOOT, 1000 ether)))
        );
        vm.etch(X, y.code);
        vm.copyStorage(y, X);
        assertEq(X.codehash, logic.PROXY_CODEHASH());
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(X).pay(0);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertEq(tok.balanceOf(LOOT), 0);
    }

    /// What is left of a collision: a forged proxy at the address of the attacker's own terms, with words `init`
    /// does not write (a credit owed to the thief), goes through `init` and is recorded; `init` wrote its keys and
    /// funds from the terms it proved, so its pulls reach the attacker's own two funds and nobody else's, and the
    /// leftover credit pays the thief out of money that came from those funds.
    function test_C1c_leftoversThroughInitReachOnlyTheFundsInitProved() public {
        fundBoth(); // SERVING_PK and PAYING_PK: the attacker's two keys
        _victim(VICTIM, 1000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        address X = _A(id);
        address y = address(new AdvForged(address(logic), address(writer), abi.encodeCall(AdvWriter.leftover, (THIEF, address(tok), 413 ether))));
        vm.etch(X, y.code);
        vm.copyStorage(y, X);
        Miknah(X).init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(X));
        assertEq(MiknahBench(X).status().phase, 2);
        uint256 held = tok.balanceOf(X);
        assertEq(held, 413 ether, "the escrow init pulled from the attacker's two funds");
        Miknah(X).sweep(THIEF, address(tok));
        assertEq(tok.balanceOf(THIEF), held, "the leftover credit drains the attacker's own escrow");
        assertEq(tok.balanceOf(VICTIM), 1000 ether, "and nothing of anyone else's");
    }

    /// The search itself, at 32 of the 160 bits: the instance family A(i) = create2(DEPLOYER, i, PIH) against the
    /// attacker's family B(j) = create2(DEPLOYER, j, keccak256(AdvStealer's initcode)), both pure keccak, both free in
    /// their salt. A table of 2^16 A's meets a B after about 2^16 tries: sqrt of the space. At 160 bits the same
    /// search is about 2^80 evaluations (with distinguished points it needs no table). The B found is deployable
    /// by the attacker through the public deployer, at the address predicted.
    function test_C2_theBirthdaySearchAt32Bits() public {
        bytes32 pih = keccak256(proxyInitcode());
        bytes memory init_ = vm.getCode("ADV.a1.t.sol:AdvStealer");
        bytes32 ha = keccak256(init_);
        uint256 n = 1 << 16;
        for (uint256 i = 1; i <= n; i++) {
            uint32 k = uint32(uint160(_c2(bytes32(i), pih)));
            if (seen[k] == 0) seen[k] = i;
        }
        uint256 hitI;
        uint256 hitJ;
        for (uint256 j = 1; j < (1 << 22); j++) {
            uint256 i = seen[uint32(uint160(_c2(bytes32(j), ha)))];
            if (i != 0) {
                (hitI, hitJ) = (i, j);
                break;
            }
        }
        assertTrue(hitJ != 0, "a 32-bit collision");
        address a = _c2(bytes32(hitI), pih);
        address b = deployThrough(bytes32(hitJ), init_);
        assertEq(b, _c2(bytes32(hitJ), ha), "the attacker's side is deployable where predicted");
        assertEq(uint32(uint160(a)), uint32(uint160(b)), "the low 32 bits meet");
        emit log_named_uint("A-side table", n);
        emit log_named_uint("B-side tries to the first hit", hitJ);
        emit log_named_address("instance-family address", a);
        emit log_named_address("attacker-family address", b);
    }
}
