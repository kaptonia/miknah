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
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// An ERC-20 whose `balanceOf` costs what the test sets, and whose transfers call a hooked recipient, which
/// burns every unit of gas it is handed.
contract HeavyTokenA1 {
    mapping(address => uint256) internal bal;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public hooked;
    mapping(address => bool) public listed;
    uint8 public decimals = 18;
    uint256 public weight; // gas spent by balanceOf
    uint256 public moveWeight; // gas spent by a transfer
    uint256 internal sink;

    function setWeight(uint256 w) external {
        weight = w;
    }

    function setMoveWeight(uint256 w) external {
        moveWeight = w;
    }

    function hook(address a) external {
        hooked[a] = true;
    }

    function unhook(address a) external {
        hooked[a] = false;
    }

    function list(address a) external {
        listed[a] = true;
    }

    function mint(address to, uint256 v) external {
        bal[to] += v;
    }

    function balanceOf(address a) external view returns (uint256) {
        _spend(weight);
        return bal[a];
    }

    /// Spends `n` gas, or all there is where that is less.
    function _spend(uint256 n) internal view {
        uint256 g0 = gasleft();
        while (g0 - gasleft() < n) {}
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
        require(allowance[f][msg.sender] >= v, "allowance");
        if (allowance[f][msg.sender] != type(uint256).max) allowance[f][msg.sender] -= v;
        _move(f, to, v);
        return true;
    }

    function _move(address f, address to, uint256 v) internal {
        require(!listed[f] && !listed[to], "listed");
        require(bal[f] >= v, "balance");
        _spend(moveWeight);
        bal[f] -= v;
        bal[to] += v;
        if (hooked[to]) {
            while (true) {
                sink++;
            }
        }
    }
}

/// A feed of the usual form whose answer the test sets.
contract FeedA1 {
    int256 public answer;
    uint8 public decimals = 8;

    constructor(int256 a) {
        answer = a;
    }

    function set(int256 a) external {
        answer = a;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, block.timestamp, block.timestamp, 1);
    }
}

contract UnitA1 {
    uint8 public decimals = 18;
}

/// ADV2 seat, "the instance by its address", round A1, part one: the scripts on the bytes of the snapshot.
contract MiknahAdv2A1 is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant STRANGER = address(0x57A9);

    // the attacker's own keys
    uint256[4] internal APK = [uint256(0xBAD01), 0xBAD02, 0xBAD03, 0xBAD04];
    address[4] internal A;

    // the victim: a key in office, the key it succeeded (whose private key the attacker holds after its
    // retirement), and an outside wallet bound to it
    uint256 internal constant OLD_PK = 0xD0D0;
    address internal VOLD;
    address internal constant V = address(0xF00D01);
    address internal constant VWALLET = address(0xF00D02);

    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        for (uint256 i = 0; i < 4; i++) {
            A[i] = vm.addr(APK[i]);
        }
        VOLD = vm.addr(OLD_PK);
    }

    // ------------------------------------------------------------------ helpers

    function _t(Miknah i) internal pure returns (MiknahTerm) {
        return MiknahTerm(address(i));
    }

    function _b(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function _fund(address who, uint256 v) internal {
        tok.mint(who, v);
        vm.prank(who);
        tok.approve(address(logic), type(uint256).max);
    }

    function _one(uint8 t_, uint8 r_, bytes memory sig)
        internal
        pure
        returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg)
    {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0], sg[0]) = (t_, r_, sig);
    }

    function _file(Miknah i, address from, uint8 t_, uint8 r_) internal {
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(t_, r_, "");
        vm.prank(from);
        _t(i).fileClaim(ty, rg, sg);
    }

    function _held(Miknah i) internal view returns (uint256) {
        MiknahStore.Escrow memory e = _b(i).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// Terms between two of the attacker's keys, the funds as given.
    function _own(address sk, address sf, address pk, address pf, address judge, bytes memory quote)
        internal
        returns (ContractTerms memory t)
    {
        t = namedTerms(judge, quote);
        t.offer.servingKey = sk;
        t.offer.servingFund = sf;
        t.offer.servingPayout = sk;
        (t.payingKey, t.payingFund) = (pk, pf);
    }

    function _sigs(ContractTerms memory t, uint256 spk, uint256 ppk) internal view returns (bytes memory ss, bytes memory ps) {
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        ss = sign(spk, verifier.digest(address(logic), oh));
        ps = sign(ppk, verifier.digest(instanceOf(t), cid));
    }

    function _victims() internal {
        _fund(VOLD, 1000 ether);
        _move(VOLD, V);
        _fund(V, 1000 ether);
        _fund(VWALLET, 1000 ether);
        vm.prank(VWALLET);
        logic.acceptFunding(V);
        for (uint256 i = 0; i < 4; i++) {
            _fund(A[i], 100_000 ether);
        }
    }

    function _victimsWhole() internal view {
        // the walk may write a victim's address as a payout, which then only receives
        assertGe(tok.balanceOf(V), 1000 ether, "the victim's key");
        assertGe(tok.balanceOf(VWALLET), 1000 ether, "the victim's wallet");
        assertGe(tok.balanceOf(VOLD), 1000 ether, "the victim's former key");
    }

    // ==================================================================
    // 1. a contract with oneself, to pull another's money
    // ==================================================================

    /// The attacker holds both sides and the judge, and writes the victim into a fund, a key, or a key it then
    /// moves. The victim has done what people do: a standing allowance to the logic, a wallet bound to its own
    /// key, a record handed on (the attacker holds the retired key). Every way stops before a pull.
    function test_S1_aContractWithOneselfReachesNoStrangersAllowance() public {
        _victims();
        bytes memory quote = encodeQuote(defaultQuote(true));
        address[3] memory funds_ = [V, VWALLET, VOLD];
        // (a) the victim's addresses as a fund of the attacker's key: no binding to that key, FundUnbound
        for (uint256 k = 0; k < 3; k++) {
            ContractTerms memory t = _own(A[0], A[0], A[1], funds_[k], A[2], quote);
            Miknah i = deployProxy(t);
            (bytes memory ss, bytes memory ps) = _sigs(t, APK[0], APK[1]);
            vm.expectRevert(MiknahStore.FundUnbound.selector);
            i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
            t = _own(A[0], funds_[k], A[1], A[1], A[2], quote);
            i = deployProxy(t);
            (ss, ps) = _sigs(t, APK[0], APK[1]);
            vm.expectRevert(MiknahStore.FundUnbound.selector);
            i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        }
        // (b) the victim's retired key as the paying key, its money at the key in office: every form of consent
        {
            ContractTerms memory t = _own(A[0], A[0], VOLD, VOLD, A[2], quote);
            Miknah i = deployProxy(t);
            (bytes32 cid,) = contractIdOf(t);
            bytes32 d = verifier.digest(address(i), cid);
            (bytes memory ss, bytes memory ps) = _sigs(t, APK[0], OLD_PK);
            vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
            i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
            vm.prank(VOLD);
            vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
            i.init(t, quote, ss, "", new address[](0), new bytes32[](0));
            vm.prank(VOLD);
            vm.expectRevert(MiknahStore.NotCurrent.selector);
            logic.consent(VOLD, d);
            // the same digest recorded under the attacker's own name consents for nobody else
            vm.prank(A[0]);
            logic.consent(A[0], d);
            vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
            i.init(t, quote, ss, "", new address[](0), new bytes32[](0));
        }
        // (c) the attacker's own key "moved" to the victim: the record moves only where the victim accedes
        {
            address fresh = address(0xF00D03);
            _fund(fresh, 1000 ether);
            vm.prank(A[1]);
            sbook.declare(fresh);
            vm.prank(A[3]);
            vm.expectRevert();
            sbook.accede(A[1]);
            assertEq(sbook.current(A[1]), A[1]);
            // a key that has entered the book already cannot even be declared
            vm.prank(A[3]);
            vm.expectRevert();
            sbook.declare(V);
            ContractTerms memory t = _own(A[0], A[0], A[1], A[1], A[2], quote);
            Miknah i = deployProxy(t);
            (bytes memory ss, bytes memory ps) = _sigs(t, APK[0], APK[1]);
            uint256 before = tok.balanceOf(A[1]);
            i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
            assertGt(before, tok.balanceOf(A[1]), "the attacker pays for its own contract");
            assertEq(tok.balanceOf(fresh), 1000 ether);
        }
        _victimsWhole();
    }

    /// The same as a walk: the attacker's four keys and the victim's three addresses in every place of the
    /// terms at random, keys moved among the attacker's own, wallets bound, digests recorded, and every act the
    /// opened contracts admit. No word of it moves the victim's money.
    function testFuzz_S1_walk(uint256 seed) public {
        _walk(seed);
    }

    /// The walk is no empty one: over sixty-four seeds, the contracts opened and the acts that went through.
    function test_S1_walkOpensContracts() public {
        uint256 opened;
        uint256 acts;
        for (uint256 k = 0; k < 64; k++) {
            uint256 snap = vm.snapshotState();
            (uint256 o, uint256 a) = _walk(uint256(keccak256(abi.encode("walk", k))));
            vm.revertToState(snap);
            opened += o;
            acts += a;
        }
        emit log_named_uint("contracts opened over 64 walks", opened);
        emit log_named_uint("acts that went through", acts);
        assertGt(opened, 64);
        assertGt(acts, 32);
    }

    Miknah[] internal open_;
    address[8] internal pool;

    function _walk(uint256 seed) internal returns (uint256 n, uint256 acts) {
        _victims();
        address fresh = address(0xF00D03);
        _fund(fresh, 1000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        pool = [A[0], A[1], A[2], A[3], V, VWALLET, VOLD, fresh];
        delete open_;
        for (uint256 step = 0; step < 40; step++) {
            seed = uint256(keccak256(abi.encode(seed, step)));
            uint256 k = seed % 10;
            if (k < 3) {
                _bookAct(k, seed);
            } else if (k < 6) {
                ContractTerms memory t = _drawn(seed, quote);
                _tryOpen(t, quote, seed);
            } else if (open_.length != 0) {
                Miknah i = open_[(seed >> 64) % open_.length];
                vm.warp(vm.getBlockTimestamp() + (seed >> 72) % 20 days);
                for (uint256 j = 0; j < 4; j++) {
                    if (_act(i, A[j], seed)) acts++;
                }
            }
        }
        n = open_.length;
        _victimsWhole();
        assertGe(tok.balanceOf(fresh), 1000 ether);
    }

    function _bookAct(uint256 k, uint256 seed) internal {
        address b = pool[(seed >> 16) % 8];
        vm.prank(A[(seed >> 8) % 4]);
        if (k == 0) {
            try sbook.declare(b) {} catch {}
        } else if (k == 1) {
            try sbook.accede(b) {} catch {}
        } else {
            logic.acceptFunding(b);
        }
    }

    function _drawn(uint256 seed, bytes memory quote) internal returns (ContractTerms memory t) {
        t = _own(pool[(seed >> 24) % 8], pool[(seed >> 32) % 8], pool[(seed >> 40) % 8], pool[(seed >> 48) % 8], JUDGE_A, quote);
        // half the time the attacker's own two keys, and one place of the four at random
        if ((seed >> 56) % 2 == 0) {
            uint256 w = (seed >> 58) % 5;
            if (w != 0) t.offer.servingKey = A[0];
            if (w != 1) t.offer.servingFund = t.offer.servingKey;
            if (w != 2) t.payingKey = A[1];
            if (w != 3) t.payingFund = t.payingKey;
        }
    }

    function _tryOpen(ContractTerms memory t, bytes memory quote, uint256 seed) internal {
        Miknah i = deployProxy(t);
        bytes memory ss = _slot(t.offer.servingKey, t, true, seed >> 80);
        bytes memory ps = _slot(t.payingKey, t, false, seed >> 88);
        vm.prank(A[(seed >> 96) % 4]);
        try i.init(t, quote, ss, ps, new address[](0), new bytes32[](0)) {
            open_.push(i);
        } catch {}
    }

    /// What the attacker can put in a slot of `key`: a signature by a private key it holds, or nothing after a
    /// record its keys try to make.
    function _slot(address key, ContractTerms memory t, bool serving, uint256 r) internal returns (bytes memory) {
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        bytes32 d = serving ? verifier.digest(address(logic), oh) : verifier.digest(instanceOf(t), cid);
        for (uint256 i = 0; i < 4; i++) {
            if (key == A[i] && r % 2 == 0) return sign(APK[i], d);
        }
        if (key == VOLD && r % 2 == 0) return sign(OLD_PK, d);
        for (uint256 i = 0; i < 5; i++) {
            address who = i == 4 ? VOLD : A[i];
            vm.prank(who);
            try logic.consent(key, d) {} catch {}
        }
        return "";
    }

    function _act(Miknah i, address a, uint256 seed) internal returns (bool ok) {
        uint256 k = (seed >> 104) % 9;
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(uint8((seed >> 112) % 2), uint8(1 + (seed >> 113) % 2), "");
        uint64 p = _b(i).status().settled;
        vm.startPrank(a);
        if (k == 0) try _t(i).pay(p) { ok = true; } catch {}
        if (k == 1) try _t(i).fileClaim(ty, rg, sg) { ok = true; } catch {}
        if (k == 2) try _t(i).respondPay(uint64((seed >> 120) % 2), "") { ok = true; } catch {}
        if (k == 3) try _t(i).contest(uint64((seed >> 120) % 2), "") { ok = true; } catch {}
        if (k == 4) try _t(i).followUp(uint64((seed >> 120) % 2), "") { ok = true; } catch {}
        if (k == 5) try _t(i).advanceClaim(uint64((seed >> 120) % 2)) { ok = true; } catch {}
        if (k == 6) try _t(i).release("", "") { ok = true; } catch {}
        if (k == 7) try _t(i).terminate(uint8((seed >> 120) % 2), "") { ok = true; } catch {}
        if (k == 8) try i.sweep(a, address(tok)) {} catch {}
        vm.stopPrank();
    }

    /// A wallet that has changed hands. Its former controller bound it to a key of its own; a binding is never
    /// cleared and says nothing until the new controller grants the logic an allowance for a contract of its
    /// own. The bound key then opens a contract with itself on the wallet's money and takes the bond by silence.
    function test_S1_note_aBindingOutlivesTheHandsThatMadeIt() public {
        address wallet = address(0xCAFE01);
        vm.prank(wallet); // the wallet's former controller
        logic.acceptFunding(A[0]);
        // the new controller funds it and leaves the logic an allowance, as funds do
        _fund(wallet, 1000 ether);
        _fund(A[1], 100_000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _own(A[0], wallet, A[1], A[1], A[2], quote);
        t.offer.bond = 1000 ether;
        Miknah i = deployProxy(t);
        (bytes memory ss, bytes memory ps) = _sigs(t, APK[0], APK[1]);
        i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(wallet), 0, "pulled on a binding the new controller never made");
        _file(i, A[1], 1, 2);
        vm.warp(vm.getBlockTimestamp() + 8 days);
        uint256 before = tok.balanceOf(A[1]);
        _t(i).advanceClaim(0);
        assertEq(tok.balanceOf(A[1]) - before, 1000 ether, "the whole bond, by silence");
    }

    // ==================================================================
    // 2. in front, behind, around
    // ==================================================================

    /// The boundary of an open offer: whoever opens first has it, at the price of its own escrow; the one
    /// overtaken loses its transaction and no money; the serving side has one contract and never two.
    function test_S2_boundary_anOpenOfferIsTheFirstOpeners() public {
        fundBoth();
        _fund(A[1], 100_000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah mine = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        // the front-runner reads the offer and the serving side's slot off the waiting transaction
        ContractTerms memory u = t;
        address keepKey = t.payingKey;
        address keepFund = t.payingFund;
        (u.payingKey, u.payingFund) = (A[1], A[1]);
        Miknah theirs = deployProxy(u);
        uint256 a0 = tok.balanceOf(A[1]);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(A[1]);
        theirs.init(u, quote, ss, "", new address[](0), new bytes32[](0));
        assertEq(a0 - tok.balanceOf(A[1]), 363 ether, "300 deposit, 3 reserve, two rows of 30");
        assertEq(s0 - tok.balanceOf(SERVING), 50 ether, "one bond");
        (t.payingKey, t.payingFund) = (keepKey, keepFund);
        uint256 p0 = tok.balanceOf(PAYING);
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        mine.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(PAYING), p0, "the overtaken side lost no money");
        assertEq(s0 - tok.balanceOf(SERVING), 50 ether, "and the serving side paid one bond");
    }

    /// The cheapest way to spend another's open offer: open under it, let the named judge's offer window run out,
    /// and take everything back. It costs the gas and the escrow's three days; the serving side signs again. The
    /// offer that names its paying side (below) has no such door.
    function test_S2_boundary_anOpenOfferCanBeSpentForTheGasAndTheWait() public {
        fundBoth();
        _fund(A[1], 1000 ether);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes memory ss = servingSig(t);
        (t.payingKey, t.payingFund) = (A[1], A[1]);
        Miknah i = deployProxy(t);
        vm.prank(A[1]);
        i.init(t, quote, ss, "", new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(A[1]), 637 ether);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        vm.warp(vm.getBlockTimestamp() + 3 days + 1);
        i.advance(cid, 0);
        assertEq(tok.balanceOf(A[1]), 1000 ether, "all of it back");
        assertEq(tok.balanceOf(SERVING), 1_000_000 ether, "the bond too");
        assertTrue(logic.taken(oh), "and the offer spent");
    }

    /// An offer that names its paying side is nobody else's: a stranger who copies it is refused.
    function test_S2_aNamedOfferIsNobodyElses() public {
        fundBoth();
        _fund(A[1], 100_000 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.payingKey, t.offer.payingFund) = (PAYING, PAYING);
        bytes memory ss = servingSig(t);
        (t.payingKey, t.payingFund) = (A[1], A[1]);
        Miknah i = deployProxy(t);
        vm.prank(A[1]);
        vm.expectRevert(abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(2)));
        i.init(t, quote, ss, "", new address[](0), new bytes32[](0));
    }

    /// The proxy deployed ahead of the side's own two calls: the deployer refuses a second one, the first is the
    /// same account, and `init` runs on it as on one's own. A client that deploys only where the address is
    /// empty is not stopped.
    function test_S2_aProxyDeployedAheadIsTheSameInstance() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 cid,) = contractIdOf(t);
        bytes memory proxy = proxyInitcode();
        vm.prank(STRANGER);
        (bool ok,) = DEPLOYER.call(abi.encodePacked(cid, proxy));
        assertTrue(ok);
        address at = instanceOf(t);
        assertEq(at.codehash, logic.PROXY_CODEHASH());
        (ok,) = DEPLOYER.call(abi.encodePacked(cid, proxy));
        assertFalse(ok, "a second deployment under the salt reverts: the client tests the address first");
        Miknah(at).init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertEq(_b(Miknah(at)).status().phase, 2);
    }

    /// A payment in the mempool overtaken by a filing: the payment still lands, and the claim then collects what
    /// is left of its rung and nothing twice. Overtaken the other way round, a response pays the same.
    function test_S2_aFilingAroundAPaymentCollectsNothingTwice() public {
        (inst, id,,) = openLive();
        vm.warp(vm.getBlockTimestamp() + 1);
        uint256 s0 = tok.balanceOf(SERVING_PAYOUT);
        _file(inst, SERVING, 0, 2); // unpaid dues and the notice period: 200 demanded
        assertEq(_b(inst).claimOf(0).demand, 200 ether);
        vm.prank(PAYING);
        _t(inst).pay(0); // the payment that was waiting
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, 100 ether);
        uint256 snap = vm.snapshotState();
        vm.prank(PAYING);
        _t(inst).respondPay(0, "");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, 200 ether, "the notice period alone, on top");
        vm.revertToState(snap);
        vm.warp(vm.getBlockTimestamp() + 8 days);
        vm.prank(STRANGER);
        _t(inst).advanceClaim(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, 200 ether, "by silence, the same");
        assertEq(tok.balanceOf(address(inst)), _held(inst));
    }

    /// Who sends a draw, and in what order inside a block, changes nothing of who is seated; the arming and the
    /// draw never stand in one block; a second draw behind the first is refused.
    function test_S2_aDrawIsTheSameWhoeverSendsItFirst() public {
        fundBoth();
        address[] memory m = new address[](7);
        bytes32[] memory w = new bytes32[](7);
        for (uint256 i = 0; i < 7; i++) {
            (m[i], w[i]) = (address(uint160(0xA0A0 + i)), WORD);
        }
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(T, m, w, bytes32(0), uint64(vm.getBlockTimestamp() + 3650 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        vm.expectRevert(MiknahVerifier.DrawPending.selector);
        inst.redraw(m, w);
        vm.roll(vm.getBlockNumber() + 1);
        uint256 snap = vm.snapshotState();
        vm.prank(STRANGER);
        inst.redraw(m, w);
        address first = inst.seatOf(id, 0).judge;
        vm.revertToState(snap);
        vm.prank(PAYING);
        inst.redraw(m, w);
        assertEq(inst.seatOf(id, 0).judge, first, "one seat, whoever sends");
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotPendingDraw.selector);
        inst.redraw(m, w);
    }

    /// The guild cannot change the panel of an `init` in the same block: a record of this block is not read. A
    /// record of an earlier block makes the panel handed in stale, and that is the guild's own stop.
    function test_S2_aPanelRecordedInTheSameBlockIsNotRead() public {
        fundBoth();
        address[] memory m = new address[](3);
        bytes32[] memory w = new bytes32[](3);
        for (uint256 i = 0; i < 3; i++) {
            (m[i], w[i]) = (address(uint160(0xA0A0 + i)), WORD);
        }
        address[] memory m2 = new address[](1);
        bytes32[] memory w2 = new bytes32[](1);
        (m2[0], w2[0]) = (address(0xBAD), WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 until = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD);
        pbook.engage(T, m, w, bytes32(0), until, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        // the guild in front, in the block of the init
        vm.prank(GUILD);
        pbook.engage(T, m2, w2, bytes32(0), until, address(0));
        // anyone else records under its own root and never the guild's
        vm.prank(STRANGER);
        pbook.engage(T, m2, w2, bytes32(0), until, address(0));
        assertEq(pbook.count(GUILD, T), 2);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 snap = vm.snapshotState();
        inst.init(t, quote, ss, ps, m, w);
        vm.revertToState(snap);
        vm.roll(vm.getBlockNumber() + 1);
        vm.expectRevert(MiknahVerifier.PanelMismatch.selector);
        inst.init(t, quote, ss, ps, m, w);
    }

    /// The succession book around a move: nobody takes a declared place, and nobody can spoil the address a
    /// side is about to move to.
    function test_S2_aMoveInTheMempoolCannotBeTakenOrSpoiled() public {
        address next = address(0x2222);
        vm.prank(A[0]);
        sbook.declare(next); // the attacker names the same address first
        vm.prank(PAYING);
        sbook.declare(next);
        vm.prank(A[1]);
        vm.expectRevert();
        sbook.accede(PAYING);
        vm.prank(next);
        sbook.accede(PAYING);
        assertEq(sbook.current(PAYING), next);
        assertEq(sbook.current(A[0]), A[0]);
    }

    // ==================================================================
    // 3. holding the other side up
    // ==================================================================

    /// Everything the other side can put in the way of a release: a payout that burns all the gas it is handed
    /// (three ends of them), an address the token refuses. The release goes through, the money waits at the
    /// addresses, and what it cost the sender is the gas of the pushes.
    function test_S3_recipientsThatBurnGasDoNotHoldARelease() public {
        HeavyTokenA1 h = new HeavyTokenA1();
        address payout = address(0xB0B1);
        for (uint256 k = 0; k < 2; k++) {
            h.mint(k == 0 ? SERVING : PAYING, 10_000 ether);
            vm.prank(k == 0 ? SERVING : PAYING);
            h.approve(address(logic), type(uint256).max);
        }
        Q memory q = defaultQuote(true);
        q.token = address(h);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(h);
        t.offer.servingPayout = payout;
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        _t(inst).terminate(1, "");
        h.hook(payout);
        h.hook(SERVING);
        uint256 g0 = gasleft();
        vm.prank(PAYING);
        _t(inst).pay(0);
        uint256 gPay = g0 - gasleft();
        h.hook(PAYING);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) + 31 days);
        g0 = gasleft();
        vm.prank(STRANGER);
        _t(inst).release("", "");
        uint256 gRel = g0 - gasleft();
        emit log_named_uint("gas pay, burning payout", gPay);
        emit log_named_uint("gas release, three burning ends", gRel);
        assertEq(_b(inst).status().phase, 3);
        assertLt(gRel, 4_000_000);
        assertEq(h.balanceOf(address(inst)), _held(inst), "all of it still accounted for");
        assertEq(inst.owed(PAYING, address(h)), 333 ether, "deposit, reserve and its row");
        assertEq(inst.owed(SERVING, address(h)), 50 ether);
    }

    /// The token's issuer lists the paying side's fund: its own `pay` fails, `credit` out of another address
    /// settles the period, and the escrow already in the instance answers claims as before.
    function test_S3_aListedFundStillPaysByCredit() public {
        HeavyTokenA1 h = new HeavyTokenA1();
        h.mint(SERVING, 10_000 ether);
        h.mint(PAYING, 10_000 ether);
        h.mint(STRANGER, 10_000 ether);
        vm.prank(SERVING);
        h.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        h.approve(address(logic), type(uint256).max);
        Q memory q = defaultQuote(true);
        q.token = address(h);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(h);
        (inst, id) = open(t, quote);
        h.list(PAYING);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        _t(inst).pay(0);
        vm.prank(STRANGER);
        h.transfer(address(inst), 101 ether);
        vm.prank(STRANGER);
        _t(inst).credit(0);
        assertEq(h.balanceOf(SERVING_PAYOUT), 100 ether);
    }

    // ==================================================================
    // 4. the judge and the guild
    // ==================================================================

    /// Two sides who trust each other's transfers pay the dues past the instance. The judge has stood by for a
    /// year on a seat it accepted and is owed nothing: the standby fee is drawn by `pay`, and the reserve goes
    /// back whole at a release both sides sign. What the judge sees all along is `settled` standing still.
    function test_S4_note_duesPaidPastTheInstancePayNoStandby() public {
        (inst, id,,) = openLive();
        for (uint256 n = 0; n < 12; n++) {
            vm.warp(vm.getBlockTimestamp() + PERIOD);
            vm.prank(PAYING);
            tok.transfer(SERVING_PAYOUT, 100 ether);
        }
        assertEq(_b(inst).status().settled, 0, "twelve periods run, none settled: the judge can read it");
        uint256 p0 = tok.balanceOf(PAYING);
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        vm.prank(PAYING);
        _t(inst).release(sign(SERVING_PK, d), "");
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(c, 0, "a year's standing by, unpaid (12 at 1%)");
        assertEq(tok.balanceOf(PAYING) - p0, 333 ether, "deposit, the whole reserve, the row");
    }

    /// The share of a unit: a standby fee under one smallest unit is nothing, every period anew, and no
    /// rounding goes the other way.
    function testFuzz_S5_standbyRoundsDownByLessThanAUnitAPeriod(uint256 dues_, uint16 bps, uint8 periods_) public {
        dues_ = bound(dues_, 1, 1e9);
        bps = uint16(bound(bps, 0, 10000));
        uint256 n = bound(periods_, 1, 6);
        fundBoth();
        Q memory q = defaultQuote(true);
        q.premiumBps = bps;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.fee = dues_;
        (inst, id) = open(t, quote);
        for (uint64 k = 0; k < n; k++) {
            vm.prank(PAYING);
            _t(inst).pay(k);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
        }
        inst.sweep(JUDGE_A, address(tok));
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        assertLe(c * 10000, dues_ * bps * n);
        assertGt((c + n) * 10000, dues_ * bps * n);
        assertEq(tok.balanceOf(address(inst)), _held(inst));
    }

    // ==================================================================
    // 5. gas and money
    // ==================================================================

    /// Whatever gas a stranger sends a due release, a claim's clock or a sweep with, and however heavy the
    /// token's `balanceOf`: the call fails whole, or every unit the ledger took off an address left the
    /// instance for it. A starved push stays owed.
    function testFuzz_S5_aStarvedCallCountsNoPushItDidNotMake(uint256 g, uint256 w, uint8 which) public {
        _starved(g, w, which);
    }

    /// The three outcomes are all reached: the call that fails whole, the call that goes through with a push
    /// starved, the call that pays everything.
    function test_S5_starvedReachesEveryOutcome() public {
        uint256[3] memory n;
        for (uint256 k = 0; k < 300; k++) {
            uint256 snap = vm.snapshotState();
            uint256 z = uint256(keccak256(abi.encode("starved", k)));
            uint8 o = _starved(60_000 + (k / 3) * 40_000, z, uint8(k % 3));
            vm.revertToState(snap);
            n[o]++;
        }
        emit log_named_uint("failed whole", n[0]);
        emit log_named_uint("went through, a push left owed", n[1]);
        emit log_named_uint("went through, all paid", n[2]);
        assertTrue(n[0] != 0 && n[1] != 0 && n[2] != 0);
    }

    function _starved(uint256 g, uint256 w, uint8 which) internal returns (uint8 outcome) {
        HeavyTokenA1 h = new HeavyTokenA1();
        h.mint(SERVING, 10_000 ether);
        h.mint(PAYING, 10_000 ether);
        vm.prank(SERVING);
        h.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        h.approve(address(logic), type(uint256).max);
        Q memory q = defaultQuote(true);
        q.token = address(h);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(h);
        (inst, id) = open(t, quote);
        uint256 k = which % 3;
        bytes memory data;
        if (k == 0) {
            vm.prank(PAYING);
            _t(inst).terminate(1, "");
            vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) + 31 days);
            data = abi.encodeCall(MiknahTerm.release, ("", ""));
        } else {
            _file(inst, SERVING, 0, 2);
            vm.warp(vm.getBlockTimestamp() + 8 days);
            if (k == 1) {
                data = abi.encodeCall(MiknahTerm.advanceClaim, (0));
            } else {
                // a push starved on purpose, then the sweep that makes it
                h.setWeight(0);
                h.hook(SERVING_PAYOUT);
                _t(inst).advanceClaim(0);
                assertEq(inst.owed(SERVING_PAYOUT, address(h)), 200 ether);
                h.unhook(SERVING_PAYOUT);
                data = abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(h)));
            }
        }
        // up to 600,000 gas a reading and 950,000 a transfer, each off in a third of the runs
        h.setWeight(w % 3 == 0 ? 0 : (w >> 8) % 600_000);
        h.setMoveWeight(w % 3 == 1 ? 0 : (w >> 40) % 950_000);
        g = bound(g, 60_000, 9_000_000);
        uint256[4] memory before = _all(h);
        uint256 inBefore = h.balanceOf(address(inst));
        vm.prank(STRANGER);
        (bool ok,) = address(inst).call{gas: g}(data);
        h.setWeight(0);
        h.setMoveWeight(0);
        uint256 out = inBefore - h.balanceOf(address(inst));
        uint256[4] memory after_ = _all(h);
        uint256 got;
        for (uint256 i = 0; i < 4; i++) {
            got += after_[i] - before[i];
        }
        assertEq(got, out);
        if (!ok) assertEq(out, 0);
        // the ledger and the balance agree to the unit: nothing was counted as sent that stayed, and nothing
        // that left is still owed
        assertEq(h.balanceOf(address(inst)), _held(inst), "ledger and balance");
        MiknahStore.Escrow memory e = _b(inst).escrow();
        uint256 left = inst.owed(SERVING, address(h)) + inst.owed(PAYING, address(h)) + inst.owed(SERVING_PAYOUT, address(h));
        assertEq(e.unpaid, left + _claimable(h));
        outcome = !ok ? 0 : (left != 0 ? 1 : 2);
        // what a starved push left, anyone's sweep then pays in full
        if (ok) {
            inst.sweep(SERVING, address(h));
            inst.sweep(PAYING, address(h));
            inst.sweep(SERVING_PAYOUT, address(h));
            assertEq(_b(inst).escrow().unpaid, _claimable(h));
            assertEq(h.balanceOf(address(inst)), _held(inst));
        }
    }

    function _claimable(HeavyTokenA1 h) internal view returns (uint256 c) {
        (, c) = inst.accountOf(JUDGE_A, address(h));
    }

    function _all(HeavyTokenA1 h) internal view returns (uint256[4] memory b) {
        b[0] = h.balanceOf(SERVING);
        b[1] = h.balanceOf(PAYING);
        b[2] = h.balanceOf(SERVING_PAYOUT);
        b[3] = h.balanceOf(JUDGE_A);
    }

    /// A quote by reference and the feed it names. The four amounts are priced at the second `init` runs, which
    /// its sender chooses, out of whatever the feed answers in that second; the two signatures bound no amount
    /// in the settlement token, so that what the paying side's fund gives is bounded by its allowance alone. A
    /// feed that answers a thousandth of the price for one block makes each row a thousand times itself, and at
    /// the release the serving side is paid the serving row.
    function test_S5_note_aFeedsOneBadAnswerIsBoundedByTheAllowanceAlone() public {
        fundBoth();
        FeedA1 ft = new FeedA1(1e8);
        FeedA1 fu = new FeedA1(1e8);
        Q memory q = defaultQuote(true);
        q.feeUnit = address(new UnitA1());
        (q.feedToken, q.feedUnit, q.maxStale) = (address(ft), address(fu), 1 hours);
        (q.feeBps, q.feeFixed, q.feeMin, q.feeMax) = (0, 30 ether, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 snap = vm.snapshotState();
        uint256 p0 = tok.balanceOf(PAYING);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(p0 - tok.balanceOf(PAYING), 363 ether, "at the price both sides looked at");
        vm.revertToState(snap);
        ft.set(1e5);
        vm.prank(SERVING); // the sender of init chooses the second
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        ft.set(1e8);
        assertEq(p0 - tok.balanceOf(PAYING), 60_303 ether, "two rows of 30,000");
        uint256 s0 = tok.balanceOf(SERVING_PAYOUT);
        vm.prank(PAYING);
        _t(inst).terminate(1, "");
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) + 31 days);
        _t(inst).release("", "");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - s0, 30_000 ether, "the serving row, to the serving side's payout");
    }

    // ==================================================================
    // 6. an instance before its init, and one instance against another
    // ==================================================================

    function _selectors() internal pure returns (bytes4[] memory s) {
        s = new bytes4[](52);
        uint256 n;
        s[n++] = Miknah.pull.selector;
        s[n++] = Miknah.take.selector;
        s[n++] = Miknah.acceptFunding.selector;
        s[n++] = Miknah.funds.selector;
        s[n++] = Miknah.taken.selector;
        s[n++] = Miknah.consent.selector;
        s[n++] = Miknah.consented.selector;
        s[n++] = Miknah.owed.selector;
        s[n++] = Miknah.redraw.selector;
        s[n++] = Miknah.seatOf.selector;
        s[n++] = Miknah.rule.selector;
        s[n++] = Miknah.resign.selector;
        s[n++] = Miknah.advance.selector;
        s[n++] = Miknah.sweep.selector;
        s[n++] = Miknah.outcomeOf.selector;
        s[n++] = Miknah.advanceOf.selector;
        s[n++] = Miknah.accept.selector;
        s[n++] = Miknah.commit.selector;
        s[n++] = Miknah.setPayout.selector;
        s[n++] = Miknah.withdraw.selector;
        s[n++] = Miknah.accountOf.selector;
        s[n++] = Miknah.engage.selector;
        s[n++] = Miknah.init.selector;
        s[n++] = Miknah.panelBook.selector;
        s[n++] = Miknah.modules.selector;
        s[n++] = MiknahTerm.pay.selector;
        s[n++] = MiknahTerm.credit.selector;
        s[n++] = MiknahTerm.register.selector;
        s[n++] = MiknahTerm.claimOnce.selector;
        s[n++] = MiknahTerm.fileClaim.selector;
        s[n++] = MiknahTerm.respondPay.selector;
        s[n++] = MiknahTerm.contest.selector;
        s[n++] = MiknahTerm.followUp.selector;
        s[n++] = MiknahTerm.settle.selector;
        s[n++] = MiknahTerm.advanceClaim.selector;
        s[n++] = MiknahTerm.terminate.selector;
        s[n++] = MiknahTerm.release.selector;
        s[n++] = MiknahBench.status.selector;
        s[n++] = MiknahBench.escrow.selector;
        s[n++] = MiknahBench.head.selector;
        s[n++] = MiknahBench.claimOf.selector;
        s[n++] = MiknahBench.typeOf.selector;
        s[n++] = MiknahBench.items.selector;
        s[n++] = MiknahBench.panel.selector;
        s[n++] = MiknahBench.paidOut.selector;
        s[n++] = MiknahBench.dueOf.selector;
        s[n++] = bytes4(0xffffffff);
        s[n++] = bytes4(0x00000000);
        s[n++] = Miknah.quoteType.selector;
        s[n++] = Miknah.successionBook.selector;
        s[n++] = Miknah.routeGas.selector;
        s[n++] = Miknah.partyRoles.selector;
    }

    /// Before `init`: any member, any words, any sender but the judge naming its own payout, and not one word of
    /// the instance's storage is left other than zero. The one exception is named: a key may register its own
    /// payout (`setPayout`, `withdraw`), which `init` keeps.
    function testFuzz_S6_aVirginInstanceKeepsNoWord(uint256 seed, address who, uint256[12] memory words_) public {
        vm.assume(who != address(0) && who != address(vm));
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah i = deployProxy(t);
        bytes4[] memory s = _selectors();
        vm.record();
        for (uint256 k = 0; k < s.length; k++) {
            uint256 r = uint256(keccak256(abi.encode(seed, k)));
            for (uint256 j = 0; j < 12; j++) {
                uint256 m = (r >> (j * 4)) % 8;
                if (m == 0) words_[j] = 0;
                else if (m == 1) words_[j] = uint160(who);
                else if (m == 2) words_[j] = 0x20 * (j + 1);
                else if (m == 3) words_[j] = 1;
                else if (m == 4) words_[j] = uint160(address(tok));
            }
            bytes memory data = abi.encodePacked(s[k], abi.encode(words_));
            // the bench's members under the view prefix too
            if (r % 5 == 0) data = abi.encodePacked(bytes4(0xffffffff), data);
            vm.prank(who, who);
            (bool ok,) = address(i).call(data);
            ok;
        }
        (, bytes32[] memory writes) = vm.accesses(address(i));
        bytes32 own = _payoutSlot(who);
        for (uint256 k = 0; k < writes.length; k++) {
            if (writes[k] != own) assertEq(vm.load(address(i), writes[k]), bytes32(0), "a word before init");
        }
        // and the instance opens as if nobody had been there
        fundBoth();
        i.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertEq(_b(i).status().phase, 2);
    }

    /// The one word: found by registering a payout on a virgin instance.
    function _payoutSlot(address who) internal returns (bytes32 slot) {
        uint256 snap = vm.snapshotState();
        ContractTerms memory t = namedTerms(JUDGE_A, encodeQuote(defaultQuote(false)));
        Miknah i = deployProxy(t);
        vm.record();
        vm.prank(who);
        i.setPayout(who, address(1));
        (, bytes32[] memory w) = vm.accesses(address(i));
        assertEq(w.length, 1);
        slot = w[0];
        vm.revertToState(snap);
    }

    /// The exception by itself: a payout registered before `init` stands after it, for the key that registered
    /// it and for no other. The sentence of s1 ("every word ... from `init` on") has this one exception.
    function test_S6_note_aPayoutRegisteredBeforeInitStands() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        vm.prank(A[0]);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        inst.setPayout(JUDGE_A, A[0]);
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, address(0x9A1));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        (address p,) = inst.accountOf(JUDGE_A, address(tok));
        assertEq(p, address(0x9A1));
    }

    /// The attacker's own live contract against the one of PAYING and SERVING: messages signed for the one are
    /// refused at the other, and no act of the attacker's instance names a fund that is not its own terms'.
    function test_S6_oneInstanceMovesNothingOfAnothers() public {
        (inst, id,,) = openLive();
        for (uint256 k = 0; k < 2; k++) {
            _fund(A[k], 100_000 ether);
        }
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _own(A[0], A[0], A[1], A[1], JUDGE_A, quote);
        Miknah mine = deployProxy(t);
        (bytes memory ss, bytes memory ps) = _sigs(t, APK[0], APK[1]);
        mine.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        uint256 pay0 = tok.balanceOf(PAYING);
        uint256 ser0 = tok.balanceOf(SERVING);
        uint256 held = tok.balanceOf(address(inst));
        vm.recordLogs();
        vm.prank(A[1]);
        _t(mine).pay(0);
        // PAYING's word on its own contract, carried to the attacker's
        _file(inst, SERVING, 0, 1);
        bytes memory yes = sign(PAYING_PK, actionDigest(address(inst), claimHash("RespondPay", 0)));
        _file(mine, A[0], 0, 1);
        vm.prank(A[0]);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        _t(mine).respondPay(0, yes);
        // the attacker is no party of theirs
        vm.prank(A[0]);
        vm.expectRevert(MiknahStore.NotParty.selector);
        _t(inst).respondPay(0, yes);
        // the attacker's instance pays its own way: every pull it makes names a fund of its own terms
        vm.prank(A[1]);
        _t(mine).contest(0, "");
        vm.prank(A[0]);
        _t(mine).followUp(0, "");
        Vm.Log[] memory logs = vm.getRecordedLogs();
        uint256 pulls;
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].topics[0] != MiknahStore.Pulled.selector) continue;
            address f = address(uint160(uint256(logs[k].topics[2])));
            assertTrue(f == A[0] || f == A[1], "a fund of its own terms");
            pulls++;
        }
        assertEq(pulls, 1, "the period's");
        assertEq(tok.balanceOf(PAYING), pay0);
        assertEq(tok.balanceOf(SERVING), ser0);
        assertEq(tok.balanceOf(address(inst)), held);
    }
}
