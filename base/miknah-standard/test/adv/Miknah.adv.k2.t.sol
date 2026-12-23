// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../../src/IGaleedVenue.sol";
import {Miknah} from "../../src/Miknah.sol";
import {MiknahTerm} from "../../src/MiknahTerm.sol";
import {MiknahBench} from "../../src/MiknahBench.sol";
import {MiknahStore} from "../../src/MiknahStore.sol";
import {MiknahVerifier} from "../../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../../src/interfaces.sol";
import {MiknahBase} from "../MiknahBase.sol";
import {GaleedSuccessionBook} from "../replay/GaleedSuccessionBook.sol";

/// An ERC-20 that calls the recipient's `onTokens` on every transfer to a contract, reverting where the hook does.
contract HookTokenK2 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public hooked;
    uint8 public decimals = 18;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function hook(address a) external {
        hooked[a] = true;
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
        require(balanceOf[f] >= v, "balance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
        if (hooked[to]) HookKeyK2(to).onTokens(f, v);
    }
}

/// A key that is a contract: on every receipt it tries to re-enter the instance, then hands its record on to
/// its twin and has the twin accede, inside the transfer; or it burns all its gas.
contract HookKeyK2 {
    GaleedSuccessionBook internal constant BOOK = GaleedSuccessionBook(0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c);
    address public instance;
    HookKeyK2 public twin;
    uint8 public mode; // 1 re-enter then move, 2 burn gas
    bool public reentered;

    function set(address i, HookKeyK2 t, uint8 m) external {
        (instance, twin, mode) = (i, t, m);
    }

    function accedeTo(address holder) external {
        BOOK.accede(holder);
    }

    function call_(address to, bytes calldata data) external returns (bool ok) {
        (ok,) = to.call(data);
    }

    function onTokens(address, uint256) external {
        if (mode == 2) {
            while (true) {}
        }
        if (mode == 1) {
            // re-enter: refused by the instance's lock, swallowed here
            (bool ok,) = instance.call(abi.encodeWithSignature("release(bytes,bytes)", "", ""));
            reentered = ok;
            if (address(twin) != address(0) && BOOK.current(address(this)) == address(this)) {
                BOOK.declare(address(twin));
                twin.accedeTo(address(this));
            }
        }
    }
}

/// ADV seat, key-move revision, round K2. Every adversary stands after the boundary: the holder of a key that has
/// handed its record on and did nothing in office, the other side moving its own key, a third party choosing its
/// moment.
contract MiknahAdvK2 is MiknahBase {
    Miknah internal inst;
    bytes32 internal id;

    uint256 internal constant S1_PK = 0xBEEF12;
    uint256 internal constant P1_PK = 0xBEEF11;

    function setUp() public {
        setUpBase();
    }

    function _t() internal view returns (MiknahTerm) {
        return MiknahTerm(address(inst));
    }

    function _b() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function _one(uint8 t_, uint8 r_, bytes memory sig) internal pure returns (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) {
        ty = new uint8[](1);
        rg = new uint8[](1);
        sg = new bytes[](1);
        (ty[0], rg[0], sg[0]) = (t_, r_, sig);
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _b().escrow();
        uint256 held =
            e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "solvent");
    }

    function _live() internal returns (ContractTerms memory t) {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = SERVING; // every end of both sides written as its own key
        (inst, id) = open(t, quote);
    }

    // ==================================================================
    // (a) the holder of a key that has handed its record on, with nothing prepared in office
    // ==================================================================

    /// After the accession the former key tries every route: the registry, the book, each party's act, its
    /// signature on every message, opening a contract in the side's name, binding itself as a fund, the open
    /// entries. Each is refused or moves nothing to it; every new credit of the side goes to the key in office.
    function test_K2_held_aRetiredKeyWithNothingPreparedReachesNothing() public {
        ContractTerms memory t = _live();
        address s1 = vm.addr(S1_PK);
        _move(SERVING, s1);
        bytes32 rel = keccak256(abi.encode(keccak256("Release()")));
        bytes32 relD = actionDigest(address(inst), rel);
        bytes memory relSig = sign(SERVING_PK, relD);
        // the registry and the book
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotCurrent.selector);
        logic.consent(SERVING, relD);
        vm.prank(SERVING);
        vm.expectRevert();
        sbook.declare(address(0xD00D));
        // the party's acts, by call
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 1, "");
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        _t().fileClaim(ty, rg, sg);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.NotParty.selector);
        _t().terminate(0, "");
        // its signatures, delivered by the other side
        bytes32 fd = actionDigest(address(inst), fileHash(0, 1));
        (ty, rg, sg) = _one(0, 1, sign(SERVING_PK, fd));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        _t().fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        _t().release(relSig, "");
        // a new contract in the side's name, signed by the former key or sent by it
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        t2.offer.servingPayout = SERVING;
        Miknah i2 = deployProxy(t2);
        bytes memory ss2 = servingSig(t2);
        bytes memory ps2 = payingSig(t2);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        i2.init(t2, quote, ss2, ps2, new address[](0), new bytes32[](0));
        vm.prank(SERVING);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        i2.init(t2, quote, "", ps2, new address[](0), new bytes32[](0));
        // binding itself as a fund of the side's new key gives it nothing: any contract that names it needs
        // the new key's consent, and would pull the former key's own money
        vm.prank(SERVING);
        logic.acceptFunding(s1);
        assertTrue(logic.funds(s1, SERVING));
        // the open entries: every credit of the side lands on the key in office
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 s1b = tok.balanceOf(s1);
        vm.prank(PAYING);
        _t().pay(0);
        assertEq(tok.balanceOf(SERVING), s0, "nothing new reaches the former key");
        assertEq(tok.balanceOf(s1) - s1b, 100 ether, "the dues, at the key in office");
        _solvent();
        t;
    }

    // ==================================================================
    // (b) the other side's own move as a weapon
    // ==================================================================

    /// The serving side moves around the paying side's acts in one block: declare, the paying side pays, accede,
    /// the paying side pays again, then a second move. Each payment lands at the serving side's key then current;
    /// the paying side pays each period once and its own acts never fail.
    function test_K2_held_theOtherSidesMovesInsideABlockChangeOnlyWhereItsOwnMoneyLands() public {
        _live();
        address s1 = vm.addr(S1_PK);
        address s2 = address(0x5E2);
        vm.prank(SERVING);
        sbook.declare(s1);
        vm.prank(PAYING);
        _t().pay(0); // between the two calls: the former key is still current
        vm.prank(s1);
        sbook.accede(SERVING);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        _t().pay(1);
        _move(s1, s2);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.prank(PAYING);
        _t().pay(2);
        assertEq(inst.owed(SERVING, address(tok)) + tok.balanceOf(SERVING), 1_000_000 ether - 50 ether + 100 ether);
        assertEq(tok.balanceOf(s1), 100 ether);
        assertEq(tok.balanceOf(s2), 100 ether);
        assertEq(_b().status().settled, 3, "three periods, each paid once");
        // the serving side moving onto the paying side's address needs the paying side's own accede: alone it
        // changes nothing
        vm.prank(s2);
        sbook.declare(PAYING);
        assertEq(sbook.current(SERVING), s2);
        _solvent();
    }

    /// The serving side's key is a contract that, on each receipt of a token that calls its recipients, re-enters
    /// the instance and hands its record on to a twin inside the transfer. The paying side's payment and release
    /// complete; the re-entry is refused; the money lands where the serving side's key read at each transfer.
    /// Where the key burns all the gas it is handed, its credit stays owed and the paying side's call completes.
    function test_K2_held_aCallbackKeyReentersNothingAndStopsNoOne() public {
        HookTokenK2 ht = new HookTokenK2();
        HookKeyK2 c1 = new HookKeyK2();
        HookKeyK2 c2 = new HookKeyK2();
        Q memory q = defaultQuote(true);
        q.token = address(ht);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(ht);
        t.offer.servingPayout = SERVING;
        ht.mint(SERVING, 1000 ether);
        ht.mint(PAYING, 1000 ether);
        vm.prank(SERVING);
        ht.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        ht.approve(address(logic), type(uint256).max);
        (inst, id) = open(t, quote);
        // the serving side moves to its contract key c1, which will move on to c2 inside a transfer
        vm.prank(SERVING);
        sbook.declare(address(c1));
        c1.accedeTo(SERVING);
        c1.set(address(inst), c2, 1);
        ht.hook(address(c1));
        ht.hook(address(c2));
        vm.prank(PAYING);
        _t().pay(0);
        assertFalse(c1.reentered(), "the re-entry was refused");
        assertEq(sbook.current(SERVING), address(c2), "the record moved inside the transfer");
        assertEq(ht.balanceOf(address(c1)), 100 ether, "the dues landed where the key read at the transfer");
        // c2 burns every unit of gas it is handed: the paying side's release still completes
        c2.set(address(inst), HookKeyK2(address(0)), 2);
        bytes memory rs;
        {
            bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
            vm.prank(address(c2));
            logic.consent(SERVING, d);
        }
        vm.prank(PAYING);
        _t().release(rs, "");
        assertEq(_b().status().phase, 3);
        assertGt(inst.owed(address(c2), address(ht)), 0, "the serving side's credits wait at its key, owed");
    }

    // ==================================================================
    // (c) a third party's timing
    // ==================================================================

    /// A sum that fell due long before the move is credited in the window by whoever calls first: the text says
    /// "a sum that falls due in between"; the code credits any sum made in between, whenever it fell due.
    function test_K2_note_aSumDueBeforeTheWindowIsCreditedInItByAThirdParty() public {
        _live();
        vm.prank(SERVING);
        _t().terminate(0, "");
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 30 days + 1); // the release fell due a while ago
        address s1 = vm.addr(S1_PK);
        vm.prank(SERVING);
        sbook.declare(s1);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(address(0x3D));
        _t().release("", "");
        vm.prank(s1);
        sbook.accede(SERVING);
        assertGt(tok.balanceOf(SERVING), s0, "credited at the former key, in the window");
        assertEq(tok.balanceOf(s1), 0);
    }

    /// Right after the accession, in the same block, a third party's call credits the key in office.
    function test_K2_held_rightAfterTheAccessionCreditsGoToTheNewKey() public {
        _live();
        vm.prank(SERVING);
        _t().terminate(0, "");
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 30 days + 1);
        address s1 = vm.addr(S1_PK);
        _move(SERVING, s1);
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(address(0x3D));
        _t().release("", "");
        assertEq(tok.balanceOf(SERVING), s0);
        assertGt(tok.balanceOf(s1), 0);
    }

    // ==================================================================
    // (d) what a record reaches beside money (an act in office: for the judge, pinned here)
    // ==================================================================

    /// A digest recorded while the key was in office reaches more than money: `Settle(k, 0, far)` ends the side's
    /// own future claim number k at nothing, delivered by the other side, after the move.
    function test_K2_note_aRecordedSettleEndsALaterClaimAtNothing() public {
        _live();
        bytes32 st = keccak256(abi.encode(keccak256("Settle(uint64 claim,uint256 amount,uint256 expiry)"), uint256(0), uint256(0), uint256(type(uint64).max)));
        bytes32 d = actionDigest(address(inst), st);
        vm.prank(SERVING); // in office
        logic.consent(SERVING, d);
        address s1 = vm.addr(S1_PK);
        _move(SERVING, s1);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1);
        (uint8[] memory ty, uint8[] memory rg, bytes[] memory sg) = _one(0, 2, "");
        vm.prank(s1);
        _t().fileClaim(ty, rg, sg); // the serving side's claim, number 0
        vm.prank(PAYING);
        _t().settle(0, 0, type(uint64).max, "", "");
        assertEq(_b().claimOf(0).outcome, 4, "settled");
        assertEq(_b().claimOf(0).executed, 0, "at nothing");
    }
}
