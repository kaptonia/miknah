// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V5Kit} from "./VULN.a5.kit.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, ClaimType, Rung} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A5, classes 1 to 8 on the two lines this round changed: a settlement reached from inside a
// token, at the ends of a word, by every sender, through every door, on a copy of the instance, under tokens that
// fail, on either side of every window, and under words meant for something else.
// =====================================================================================================

/// A token that tells the address it pays, can refuse to pay one address, and can take a cut of what it moves.
contract V5Token {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    address public told;
    address public refused;
    uint256 public cut;

    function set(address told_, address refused_, uint256 cut_) external {
        (told, refused, cut) = (told_, refused_, cut_);
    }

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        require(to != refused, "refused");
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v - cut;
        if (to == told) V5Party(to).paid();
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        allowance[f][msg.sender] -= v;
        balanceOf[f] -= v;
        balanceOf[to] += v;
        return true;
    }
}

/// A serving side that is a contract: its key, its fund and its payout in one, which acts again from inside each payment.
contract V5Party {
    Miknah public inst;
    bytes32 public id;
    bytes[] public tries;
    bytes4[] public answers;
    uint256 public step;
    uint256 public deposit;
    uint256 public settled;
    uint256 public executed;
    uint256 public owed;
    address public token;

    function aim(Miknah i, bytes32 id_, address t, bytes[] calldata d) external {
        (inst, id, token) = (i, id_, t);
        delete tries;
        for (uint256 k = 0; k < d.length; k++) tries.push(d[k]);
    }

    function act(address to, bytes calldata data) external returns (bool ok, bytes memory r) {
        (ok, r) = to.call(data);
    }

    function paid() external {
        MiknahStore.Claim memory c = MiknahBench(address(inst)).claimOf(0);
        (step, executed) = (c.step, c.executed);
        deposit = MiknahBench(address(inst)).escrow().deposit;
        settled = MiknahBench(address(inst)).status().settled;
        owed = inst.owed(address(this), token);
        for (uint256 k = 0; k < tries.length; k++) {
            (bool ok, bytes memory r) = address(inst).call(tries[k]);
            answers.push(ok ? bytes4(0x11111111) : bytes4(r));
        }
    }

    function count() external view returns (uint256) {
        return answers.length;
    }
}

contract VULNa5Rest is V5Kit {
    V5Token internal vt;

    function setUp() public {
        setUpBase();
        fundBoth();
        vt = new V5Token();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            vt.mint(who[i], 1e30);
            vm.prank(who[i]);
            vt.approve(address(logic), MAX);
        }
    }

    function _open(address token_, address payout) internal {
        Q memory q = defaultQuote(true);
        q.token = token_;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = token_;
        if (payout != address(0)) t.offer.servingPayout = payout;
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
    }

    // ---- 1. reentrancy

    /// A settlement is written whole before its payment leaves: the party paid sees the claim ended, the deposit and the
    /// periods as they stay, nothing owed, and none of its acts gets in.
    function test_c1_safe_aPartyThatActsFromInsideItsSettlement() public {
        V5Party me = new V5Party();
        vt.mint(address(me), 1e30);
        me.act(address(vt), abi.encodeCall(vt.approve, (address(logic), MAX)));
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingKey, t.offer.servingFund, t.offer.servingPayout, t.offer.token) =
            (address(me), address(me), address(me), address(vt));
        t.offer.claimTypes = _pair(0, _ladder(10000, 0, 0, 0), _ladder(10000, 0, 0, 25 ether));
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory pw = payingSig(t);
        (, bytes32 oh) = contractIdOf(t);
        me.act(address(logic), abi.encodeCall(Miknah.consent, (address(me), verifier.digest(address(logic), oh))));
        inst.init(t, quote, "", pw, new address[](0), new bytes32[](0));
        vm.warp(vm.getBlockTimestamp() + 2 * uint256(PERIOD) - 1 days);
        me.act(address(inst), _file(0, 1));
        me.act(address(inst), _file(1, 1));
        assertEq(_bn().status().openClaims, 2);
        vt.set(address(me), address(0), 0);
        this.insideExt(me);
    }

    function _bySide(uint64 c, uint256 amount) internal view returns (bytes memory) {
        return abi.encodeCall(MiknahTerm.settle, (c, amount, MAX, "", _word(PAYING_PK, settleHash(c, amount, MAX))));
    }

    function insideExt(V5Party me) external {
        bytes[] memory d = new bytes[](9);
        d[0] = _bySide(0, 150 ether);
        d[1] = _bySide(1, 25 ether);
        d[2] = abi.encodeCall(MiknahTerm.credit, (0));
        d[3] = abi.encodeCall(MiknahTerm.advanceClaim, (1));
        d[4] = abi.encodeCall(MiknahTerm.release, ("", _word(PAYING_PK, keccak256(abi.encode(keccak256("Release()"))))));
        d[5] = abi.encodeCall(MiknahTerm.claimOnce, (0));
        d[6] = abi.encodeCall(Miknah.sweep, (address(me), address(vt)));
        d[7] = abi.encodeCall(Miknah.withdraw, (address(vt), address(me), address(me)));
        d[8] = abi.encodeCall(IGaleedVenue.advance, (id, 1));
        me.aim(inst, id, address(vt), d);
        uint256 had = vt.balanceOf(address(me));
        (bool ok,) = me.act(address(inst), _bySide(0, 150 ether));
        assertTrue(ok, "settle");
        assertEq(vt.balanceOf(address(me)) - had, 150 ether);
        assertEq(me.count(), 9);
        for (uint256 k = 0; k < 9; k++) assertEq(me.answers(k), MiknahStore.Reentered.selector, "every door is shut");
        assertEq(me.step(), 4, "the claim has ended");
        assertEq(me.executed(), 150 ether);
        assertEq(me.deposit(), 150 ether, "the deposit as it stays");
        assertEq(me.settled(), 2, "the periods too");
        assertEq(me.owed(), 0, "and nothing owed");
        // the second claim on the same dues is worth what stands beside them
        (ok,) = me.act(address(inst), _bySide(1, 25 ether));
        assertTrue(ok);
        assertEq(vt.balanceOf(address(me)) - had, 175 ether);
    }

    // ---- 2. numbers

    struct Big {
        uint256 dues;
        uint256 bond;
        uint256 fixed_;
        uint32 notice;
        uint32 periods;
        uint16 a;
        uint16 b;
        uint16 e;
    }

    Big internal g;

    /// floor(x * bps / 10000) by long division on halves of 128 bits.
    function _share(uint256 x, uint256 bps) internal pure returns (uint256) {
        uint256 hi = (x >> 128) * bps;
        uint256 lo = ((hi % 10000) << 128) + (x & type(uint128).max) * bps;
        return ((hi / 10000) << 128) + lo / 10000;
    }

    function _times(uint256 x, uint256 n) internal pure returns (uint256) {
        if (n == 0 || x == 0) return 0;
        return x > MAX / n ? MAX : x * n;
    }

    function _plus(uint256 x, uint256 y) internal pure returns (uint256) {
        return x > MAX - y ? MAX : x + y;
    }

    /// A contract opened at figures up to the edge of a word: the demand, a ruling, silence and a settlement at each of
    /// four figures, against section 8 on halves of words.
    function testFuzz_c2_safe_aClaimAtTheEdgesOfAWord(uint256 s) public {
        uint256 h = uint256(keccak256(abi.encode(s)));
        g.dues = 1 + (s % 3 == 0 ? h >> 4 : s % 3 == 1 ? h >> (4 + h % 200) : (uint256(1) << (h % 252)) - 1);
        g.bond = 1 + (uint256(keccak256(abi.encode(h))) >> (3 + h % 7));
        g.fixed_ = s % 5 == 0 ? MAX - h % 3 : h % 7 == 0 ? 0 : uint256(keccak256(abi.encode(h, 1))) >> (h % 256);
        (g.notice, g.periods) = (uint32(1 + (h >> 16) % (s % 2 == 0 ? 5 : type(uint32).max)), uint32((h >> 64) % (s % 7 == 0 ? type(uint32).max : 3)));
        (g.a, g.b, g.e) = (uint16((h >> 96) % 10001), uint16((h >> 112) % 10001), uint16((h >> 128) % 10001));
        if (h % 4 == 0) (g.a, g.b, g.e) = (10000, 10000, 10000);
        this.bigExt(s % 7 + 1);
    }

    function bigExt(uint256 unpaid) external {
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeBps, q.feeMin, q.feeFixed) = (0, 0, 0, 1);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond, t.offer.notice) = (g.dues, 1, g.bond, g.notice);
        Rung[] memory l = new Rung[](2);
        l[1] = rung(g.a, g.b, g.periods, g.e, 0, g.fixed_, 1);
        if (g.a == 0 && g.b == 0 && g.periods == 0 && g.e == 0 && g.fixed_ == 0) l[1].fixed_ = 1;
        ClaimType[] memory c = new ClaimType[](1);
        c[0] = ClaimType(0, 30 days, keccak256("class"), 1, l);
        t.offer.claimTypes = c;
        tok.mint(SERVING, g.bond);
        tok.mint(PAYING, g.dues + 2);
        _begin(t, quote);
        vm.warp(vm.getBlockTimestamp() + (unpaid - 1) * PERIOD);
        _must(SERVING, _file(0, 1), "file");
        uint256 want = _plus(_share(_times(g.dues, unpaid), g.a), _share(_times(g.dues, g.notice), g.b));
        want = _plus(_plus(want, _times(g.dues, g.periods)), _plus(_share(g.dues, g.e), l[1].fixed_));
        assertEq(_bn().claimOf(0).demand, want, "the demand");
        uint256 part = want < g.dues ? want : g.dues;
        assertEq(inst.outcomeOf(id, 1, 1, "").shares[0], part, "a ruling");
        uint256 snap = vm.snapshotState();
        for (uint256 k = 0; k < 4; k++) {
            uint256 x = k == 0 ? 0 : k == 1 ? want : k == 2 ? part : part == 0 ? 0 : part - 1;
            _must(PAYING, _paper(0, x, MAX), "settle");
            assertEq(_bn().claimOf(0).executed, x < part ? x : part, "a settlement");
            assertEq(tok.balanceOf(SERVING_PAYOUT), x < part ? x : part, "paid");
            vm.revertToState(snap);
        }
        if (want != MAX) _not(PAYING, _paper(0, want + 1, MAX), MiknahStore.BadClaim.selector, "past the demand");
    }

    // ---- 3. who, and when

    /// A settlement is landed by either side's key in office and by nobody else, whoever signed what; an empty slot is the
    /// sender's own, or a digest recorded.
    function test_c3_safe_whoLandsASettlement() public {
        _open(address(tok), address(0));
        _must(SERVING, _file(0, 1), "file");
        bytes32 h = settleHash(0, 150 ether, MAX);
        bytes[2] memory a = [bytes(""), _word(SERVING_PK, h)];
        bytes[2] memory b = [bytes(""), _word(PAYING_PK, h)];
        address[5] memory who = [SERVING, PAYING, JUDGE_A, STRANGER, SERVING_PAYOUT];
        for (uint256 r = 0; r < 4; r++) {
            uint256 snap = vm.snapshotState();
            bytes32 d = verifier.digest(address(inst), h);
            if (r & 1 != 0) _onLogic(SERVING, d);
            if (r & 2 != 0) _onLogic(PAYING, d);
            for (uint256 w = 0; w < 5; w++) {
                for (uint256 k = 0; k < 4; k++) {
                    bytes memory data = abi.encodeCall(MiknahTerm.settle, (0, 150 ether, MAX, a[k & 1], b[k >> 1]));
                    bytes4 want;
                    if (w > 1) want = MiknahStore.NotParty.selector;
                    else if (k & 1 == 0 && w != 0 && r & 1 == 0) want = MiknahVerifier.BadServingSig.selector;
                    else if (k >> 1 == 0 && w != 1 && r & 2 == 0) want = MiknahVerifier.BadPayingSig.selector;
                    if (want != 0) {
                        _not(who[w], data, want, "refused");
                    } else {
                        uint256 s2 = vm.snapshotState();
                        _must(who[w], data, "taken");
                        assertEq(_bn().claimOf(0).executed, 150 ether);
                        vm.revertToStateAndDelete(s2);
                    }
                }
            }
            vm.revertToState(snap);
        }
    }

    function _onLogic(address who, bytes32 d) internal {
        vm.prank(who);
        logic.consent(who, d);
    }

    /// Whoever holds a settlement and sits on it gains nothing but the claim's own clocks: landed at any later second
    /// before its expiry it moves no more than at once, and until it lands every window runs as if it were not there.
    function test_c3_safe_aSettlementHeldBackStopsNoClock() public {
        _open(address(tok), address(0));
        _must(SERVING, _file(0, 1), "file");
        uint256 exp = vm.getBlockTimestamp() + 5 days;
        bytes memory p = _paper(0, 150 ether, exp);
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        // the respondent holds both words and lands neither; the claimant, relying on them, does not follow up
        vm.warp(exp + 1);
        _not(SERVING, p, MiknahStore.SettleExpired.selector, "past its second");
        vm.warp(vm.getBlockTimestamp() + 2 days);
        _must(PAYING, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the follow-up window ran out");
        assertEq(_bn().claimOf(0).outcome, 5);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 0);
    }

    // ---- 4. the doors

    /// `settle` through every door: the instance alone has a claim to settle; the module at its own address, the logic, a
    /// proxy not opened and the bench's prefix have none.
    function test_c4_safe_everyDoorToASettlement() public {
        _open(address(tok), address(0));
        _must(SERVING, _file(0, 1), "file");
        bytes memory p = _paper(0, 150 ether, MAX);
        address blank = deployThrough(keccak256("no contract"), proxyInitcode());
        address[3] memory at = [address(termModule), address(logic), blank];
        for (uint256 i = 0; i < 3; i++) {
            vm.prank(SERVING, SERVING);
            (bool ok, bytes memory r) = at[i].call(p);
            assertFalse(ok);
            assertEq(bytes4(r), MiknahStore.WrongPhase.selector);
        }
        vm.prank(SERVING, SERVING);
        (bool ok2, bytes memory r2) = address(benchModule).call(p);
        assertTrue(!ok2 && r2.length == 0, "the bench knows no such member");
        (ok2, r2) = _send(SERVING, abi.encodePacked(bytes4(0xffffffff), p));
        assertTrue(!ok2 && r2.length == 0, "nor by its prefix");
        // the logic tests the module's hash before it hands the call on
        bytes memory code = address(termModule).code;
        vm.etch(address(termModule), abi.encodePacked(code, hex"00"));
        _not(SERVING, p, MiknahStore.ModuleMissing.selector, "one byte more");
        vm.etch(address(termModule), code);
        _must(SERVING, p, "settle");
        assertEq(_bn().claimOf(0).executed, 150 ether);
    }

    // ---- 5. identity

    /// A settlement on another account of the same code over a copy of every word: the two sides' signatures are the
    /// instance's and are refused; their own calls end the copy's claim and move no token, for it holds none and a
    /// settlement pulls none.
    function test_c5_safe_aSettlementOnACopyOfTheInstance() public {
        _open(address(tok), address(0));
        _must(SERVING, _file(0, 1), "file");
        bytes memory p = _paper(0, 150 ether, MAX);
        Miknah true_ = inst;
        address copy = address(0xC0);
        vm.etch(copy, address(inst).code);
        vm.copyStorage(address(inst), copy);
        assertEq(copy.codehash, logic.PROXY_CODEHASH());
        inst = Miknah(copy);
        _not(SERVING, p, MiknahVerifier.BadServingSig.selector, "the instance's words");
        bytes32 h = settleHash(0, 150 ether, MAX);
        _must(SERVING, abi.encodeCall(MiknahTerm.settle, (0, 150 ether, MAX, "", _word(PAYING_PK, h))), "words for the copy");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 0, "nothing moved");
        assertEq(inst.owed(SERVING_PAYOUT, address(tok)), 150 ether, "owed by an account that holds nothing");
        inst = true_;
        assertEq(_bn().claimOf(0).step, 1, "the instance's claim stands");
        _must(SERVING, p, "and is settled there");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 150 ether);
    }

    // ---- 6. tokens

    /// A payout the token will not pay, and a token that delivers less than it takes: the settlement ends the claim and
    /// counts by what it executed; what did not leave stays owed.
    function test_c6_safe_aSettlementWhosePushFailsOrFallsShort() public {
        _open(address(vt), address(0));
        _must(SERVING, _file(0, 1), "file");
        uint256 snap = vm.snapshotState();
        vt.set(address(0), SERVING_PAYOUT, 0);
        _must(PAYING, _paper(0, 200 ether, MAX), "settle in full");
        assertEq(inst.owed(SERVING_PAYOUT, address(vt)), 200 ether);
        assertGe(_bn().escrow().unpaid, 200 ether);
        assertGt(_bn().status().paidThrough, _bn().status().lastPeriod, "collected in full, whoever holds it");
        _solvent();
        vt.set(address(0), address(0), 0);
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(vt))), "sweep");
        assertEq(vt.balanceOf(SERVING_PAYOUT), 200 ether);
        vm.revertToState(snap);
        vt.set(address(0), address(0), 1 ether);
        _must(PAYING, _paper(0, 150 ether, MAX), "a token with a cut");
        assertEq(vt.balanceOf(SERVING_PAYOUT), 149 ether);
        assertEq(inst.owed(SERVING_PAYOUT, address(vt)), 0, "it left");
        _solvent();
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = _bn().escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertEq(vt.balanceOf(address(inst)), held);
    }

    // ---- 7. clocks

    /// A settlement asks after its own second and no window of the claim: on the last second of each window and on the one
    /// after, it lands where nobody has sent the claim's clock, and after the clock it finds no claim.
    function test_c7_safe_aSettlementOnEitherSideOfEachWindow() public {
        _open(address(tok), address(0));
        _must(SERVING, _file(0, 1), "file");
        _edge(_bn().claimOf(0).respondBy, abi.encodeCall(MiknahTerm.advanceClaim, (0)), 200 ether);
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _edge(_bn().claimOf(0).followBy, abi.encodeCall(MiknahTerm.advanceClaim, (0)), 0);
        _must(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        uint64 by = inst.seatOf(id, 1).windowEnd;
        uint256 snap = vm.snapshotState();
        vm.warp(by);
        _landed();
        vm.warp(uint256(by) + 1);
        _not(JUDGE_A, _rule(1, 1), MiknahStore.WindowClosed.selector, "the judge's second has gone");
        _landed();
        vm.revertToState(snap);
        // its own second: taken on it, refused after it
        bytes memory p = _paper(0, 150 ether, vm.getBlockTimestamp() + 1 days);
        vm.warp(vm.getBlockTimestamp() + 1 days);
        uint256 s2 = vm.snapshotState();
        _must(SERVING, p, "on its last second");
        vm.revertToState(s2);
        vm.warp(vm.getBlockTimestamp() + 1);
        _not(SERVING, p, MiknahStore.SettleExpired.selector, "one later");
    }

    function _landed() internal {
        uint256 snap = vm.snapshotState();
        _must(SERVING, _paper(0, 150 ether, MAX), "settle");
        assertEq(_bn().claimOf(0).executed, 150 ether);
        assertEq(_bn().claimOf(0).outcome, 4);
        vm.revertToStateAndDelete(snap);
    }

    function _edge(uint64 by, bytes memory clock, uint256 byClock) internal {
        uint256 snap = vm.snapshotState();
        vm.warp(by);
        _landed();
        _not(STRANGER, clock, MiknahStore.NotYet.selector, "the clock waits out the window's last second");
        vm.warp(uint256(by) + 1);
        _landed();
        _must(STRANGER, clock, "the clock");
        assertEq(_bn().claimOf(0).executed, byClock);
        _not(SERVING, _paper(0, 150 ether, MAX), MiknahStore.NotOpen.selector, "no claim is left");
        vm.revertToStateAndDelete(snap);
    }

    // ---- 8. words

    /// The paying side's word on a settlement is for one claim, one figure, one second, one contract, one chain and the key
    /// in office; each changed alone is refused.
    function test_c8_safe_aSettlementsWordFitsOnePlace() public {
        _open(address(tok), address(0));
        Miknah other = inst;
        bytes memory quote = encodeQuote(defaultQuote(true));
        _begin(namedTerms(JUDGE_A, quote), quote);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _must(SERVING, _file(0, 1), "file");
        _must(PAYING, _file(1, 1), "file the other side's");
        uint256 exp = vm.getBlockTimestamp() + 1 days;
        bytes memory w = _word(PAYING_PK, settleHash(0, 10 ether, exp));
        _word8(1, 10 ether, exp, w);
        _word8(0, 10 ether + 1, exp, w);
        _word8(0, 10 ether, exp + 1, w);
        _word8(0, 10 ether, exp, _word(SERVING_PK, settleHash(0, 10 ether, exp)));
        _word8(0, 10 ether, exp, sign(PAYING_PK, verifier.digest(address(other), settleHash(0, 10 ether, exp))));
        _word8(0, 10 ether, exp, sign(PAYING_PK, verifier.digest(address(logic), settleHash(0, 10 ether, exp))));
        uint256 snap = vm.snapshotState();
        vm.chainId(11155111);
        _word8(0, 10 ether, exp, w);
        vm.chainId(31337);
        // the record moves: the former key's word is no word, the new key's is
        address next = vm.addr(0xA5A6);
        vm.prank(PAYING);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(PAYING);
        _word8(0, 10 ether, exp, w);
        _must(SERVING, abi.encodeCall(MiknahTerm.settle, (0, 10 ether, exp, "", _word(0xA5A6, settleHash(0, 10 ether, exp)))), "the new key's");
        vm.revertToState(snap);
        _must(SERVING, abi.encodeCall(MiknahTerm.settle, (0, 10 ether, exp, "", w)), "in its place");
        _not(SERVING, abi.encodeCall(MiknahTerm.settle, (0, 10 ether, exp, "", w)), MiknahStore.NotOpen.selector, "once");
    }

    function _word8(uint64 c, uint256 amount, uint256 exp, bytes memory w) internal {
        _not(SERVING, abi.encodeCall(MiknahTerm.settle, (c, amount, exp, "", w)), MiknahVerifier.BadPayingSig.selector, "another place");
    }

    /// Words given under the logics of every generation before this one open nothing here.
    function test_c8_safe_offersUnderTheFormerLogics() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        address[5] memory former = [
            0x8F6979B80381233CE78440A8Bc06b325093cF7C4,
            0x70Db9b682e79b1A68C88599E02fc8bf68E9E0387,
            0x41C6E5177515628CBAe7DA9Cc86a6952b5E07264,
            0x0Db9605E7680a730C392137fC9e2Bebb85e86296,
            0x0B282A9D2E6612183b5FA7C6E8e49F2C9B1a1F2A
        ];
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah i = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        bytes memory pw = payingSig(t);
        for (uint256 k = 0; k < 5; k++) {
            assertTrue(former[k] != address(logic));
            bytes memory w = sign(SERVING_PK, verifier.digest(former[k], oh));
            vm.expectRevert(MiknahVerifier.BadServingSig.selector);
            i.init(t, quote, w, pw, new address[](0), new bytes32[](0));
        }
        bytes memory sw = servingSig(t);
        i.init(t, quote, sw, pw, new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(i)));
    }
}
