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
import {Rung, ContractTerms} from "../src/interfaces.sol";

/// Writes an instance's storage under the layout's own names. Etched at an address for the time of the writing
/// (the assumption "a collision has been found"), or run by `delegatecall` from a constructor.
contract PlantA1 is MiknahStore {
    function owed_(address who, address tk, uint256 v) external {
        _owed[who][tk] = v;
        unpaid += v;
    }

    function payout_(address j, address p) external {
        _payoutOf[j] = p;
    }

    function own_(uint256 amount, uint32 per, uint64 start) external {
        _own.push(Own({amount: amount, period: per, start: start}));
    }

    function settled_(uint64 n) external {
        settled = n;
    }

    /// A claim type of one's own ladder at index 0, and a claim filed on it whose response window ran out long ago.
    function claim_(uint256 sum) external {
        TypeRec storage r = _types.push();
        (r.claimWindow, r.classHash, r.filed) = (1, bytes32(uint256(1)), true);
        r.ladder.push();
        r.ladder.push(Rung(0, 0, 0, 0, 0, sum, 0));
        Claim storage c = _claims.push();
        (c.rung, c.step, c.respondBy, c.demand) = (1, 1, 1, sum);
        openClaims++;
    }

    function seat_(address j, uint8 state) external {
        SeatRec storage s = _seats.push();
        (s.judge, s.accepted, s.state, s.windowStart, s.windowEnd) = (j, 1, state, 1, 2);
    }

    function draw_(address[] calldata members, bytes32[] calldata words) external {
        pendingDraw = true;
        drawBlock = uint64(block.number);
        panelHash = keccak256(abi.encode(members, words));
        panelSize = members.length;
        _eligible.push((1 << members.length) - 1);
        _drawn.push(0);
    }

    /// A whole live contract nobody opened, with an honest judge's claim seat disputed under a ruling window that
    /// has run out.
    function live_(bytes32 id_, address logic_, address token_, address payer, address fund, address payout, address judge, uint256 sum)
        external
    {
        caseId = id_;
        _phase = 2;
        _logic = logic_;
        (servingKey, payingKey) = (payer, payer);
        (servingPayout, servingFund, payingFund) = (payout, payer, fund);
        _token = token_;
        (period, rulingWindow, responseWindow) = (30 days, 1, 1 days);
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: sum}));
        TypeRec storage r = _types.push();
        (r.claimWindow, r.classHash) = (30 days, bytes32(uint256(1)));
        r.ladder.push();
        r.ladder.push(Rung(0, 0, 0, 0, 0, sum, 0));
        SeatRec storage s = _seats.push();
        (s.judge, s.accepted) = (judge, 1);
        standing = 1;
        TypeRec storage q = _types.push();
        (q.claimWindow, q.classHash, q.filed) = (30 days, bytes32(uint256(2)), true);
        q.ladder.push();
        q.ladder.push(Rung(0, 0, 0, 0, 0, sum, 0));
        Claim storage c = _claims.push();
        (c.ctype, c.rung, c.step, c.demand, c.seat) = (1, 1, 3, sum, 2);
        openClaims = 1;
        s = _seats.push();
        (s.judge, s.accepted, s.state, s.claim, s.windowStart, s.windowEnd) = (judge, 1, 1, 1, 1, 2);
    }

    function word(uint256 slot, uint256 v) external {
        assembly {
            sstore(slot, v)
        }
    }

    function nothing() external {}
}

/// An account of the standard's proxy runtime over storage its own constructor wrote.
contract ForgedA1 {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// A logic of the attacker's own behind the same forty-five bytes: it writes its storage and hands the standard's
/// bench module every other call.
contract OwnLogicA1 {
    address internal immutable BENCH;
    address internal immutable PLANT;

    constructor(address b, address p) {
        (BENCH, PLANT) = (b, p);
    }

    function plant(bytes calldata data) external {
        (bool ok,) = PLANT.delegatecall(data);
        require(ok, "plant");
    }

    fallback() external {
        address b = BENCH;
        assembly {
            calldatacopy(0, 0, calldatasize())
            let ok := delegatecall(gas(), b, 0, calldatasize(), 0, 0)
            returndatacopy(0, 0, returndatasize())
            if iszero(ok) { revert(0, returndatasize()) }
            return(0, returndatasize())
        }
    }
}

/// A token whose `transferFrom` runs the calls it is armed with, and keeps what each answered.
contract CallTokenA1 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    uint8 public decimals = 18;
    address[] internal to_;
    bytes[] internal data_;
    bool[] public oks;
    bytes[] public rets;
    bool internal fired;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function arm(address to, bytes calldata data) external {
        to_.push(to);
        data_.push(data);
    }

    function disarm() external {
        delete to_;
        delete data_;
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
            for (uint256 i = 0; i < to_.length; i++) {
                (bool ok, bytes memory r) = to_[i].call(data_[i]);
                oks.push(ok);
                rets.push(r);
            }
        }
        return true;
    }
}

/// Runs a call and swallows its failure.
contract CatcherA1 {
    function run(address to, bytes calldata data) external returns (bool ok) {
        (ok,) = to.call(data);
    }
}

/// ADV2 seat, round A1, part two: the correction already decided (the record `take` makes, `pull` for recorded
/// accounts alone, the judge's face proving its own address), attacked in a tree of its own.
contract MiknahAdv2FoldA1 is MiknahBase {
    address internal constant V = address(0xF00D01);
    address internal constant LOOT = address(0x1007);
    address internal constant THIEF = address(0xBAD);
    address internal constant STRANGER = address(0x57A9);
    PlantA1 internal plant;

    function setUp() public {
        setUpBase();
        plant = new PlantA1();
    }

    // ------------------------------------------------------------------ helpers

    function _t(address i) internal pure returns (MiknahTerm) {
        return MiknahTerm(i);
    }

    function _b(address i) internal pure returns (MiknahBench) {
        return MiknahBench(i);
    }

    function _runtime() internal view returns (bytes memory) {
        return abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3");
    }

    function _forge(bytes memory data) internal returns (address f) {
        f = address(new ForgedA1(address(logic), address(plant), data));
        assertEq(f.codehash, logic.PROXY_CODEHASH());
    }

    function _forgeLive(bytes32 id_, address judge) internal returns (address f) {
        return _forge(
            abi.encodeCall(PlantA1.live_, (id_, address(logic), address(tok), THIEF, V, LOOT, judge, 1000 ether))
        );
    }

    /// The assumption "a collision has been found": `data` run on the storage of the account at the address of
    /// `t`'s contract before the standard's code stands there.
    function _collide(ContractTerms memory t, bytes[] memory data) internal returns (Miknah i) {
        address at = instanceOf(t);
        vm.etch(at, address(plant).code);
        for (uint256 k = 0; k < data.length; k++) {
            (bool ok,) = at.call(data[k]);
            require(ok, "plant");
        }
        vm.etch(at, _runtime());
        assertEq(at.codehash, logic.PROXY_CODEHASH());
        return Miknah(at);
    }

    function _collideOpen(bytes memory data) internal returns (Miknah i, bytes32 cid) {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes[] memory d = new bytes[](1);
        d[0] = data;
        i = _collide(t, d);
        (cid,) = contractIdOf(t);
        i.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(i)));
    }

    function _file(address i, address from, uint8 t_, uint8 r_) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (t_, r_);
        vm.prank(from);
        _t(i).fileClaim(ty, rg, sg);
    }

    // ==================================================================
    // 1. what each of the two tests of `take` stops by itself
    // ==================================================================

    function test_F1_theCodeAloneIsRefused() public {
        tok.mint(V, 1000 ether);
        vm.prank(V);
        tok.approve(address(logic), type(uint256).max);
        bytes32 salt = keccak256("any");
        address f = _forgeLive(salt, JUDGE_A);
        // its own code never sends `take` but from `init`, and there the verifier's proof stands first
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, bytes32(uint256(1)));
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(THIEF, V, address(tok), 1 ether);
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        _t(f).pay(0);
        assertFalse(logic.opened(f));
        assertEq(tok.balanceOf(V), 1000 ether);
    }

    /// The address without the code: what a birthday collision over salts of one's own choosing yields. The first
    /// test refuses it, whatever code stands there, or none (a key whose address is one of the family).
    function test_F1_theAddressAloneIsRefused() public {
        tok.mint(V, 1000 ether);
        vm.prank(V);
        tok.approve(address(logic), type(uint256).max);
        bytes32 salt = keccak256("a salt of the attacker's");
        address at = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(proxyInitcode()))))));
        bytes memory take_ = abi.encodeCall(Miknah.take, (salt, bytes32(uint256(1))));
        bytes memory pull_ = abi.encodeCall(Miknah.pull, (V, V, address(tok), 1000 ether));
        // a key at the address
        vm.startPrank(at);
        (bool ok, bytes memory r) = address(logic).call(take_);
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.NotInstance.selector);
        (ok,) = address(logic).call(pull_);
        assertFalse(ok);
        vm.stopPrank();
        // free code at the address
        vm.etch(at, address(new CatcherA1()).code);
        assertFalse(CatcherA1(at).run(address(logic), take_));
        assertFalse(CatcherA1(at).run(address(logic), pull_));
        assertFalse(logic.opened(at));
        assertEq(tok.balanceOf(V), 1000 ether);
    }

    /// Both, and no `init` that passed: the account is a true proxy under a salt of anyone's choosing. Nothing it
    /// can be made to do records it, so that `pull` knows it no more than the others.
    function testFuzz_F1_aVirginProxyIsNeverRecorded(bytes32 salt, uint256 seed, uint256[12] memory w) public {
        address p = deployThrough(salt, proxyInitcode());
        bytes4[16] memory s = [
            Miknah.take.selector, Miknah.pull.selector, Miknah.init.selector, Miknah.redraw.selector, Miknah.sweep.selector,
            Miknah.withdraw.selector, Miknah.setPayout.selector, Miknah.advance.selector, MiknahTerm.pay.selector,
            MiknahTerm.credit.selector, MiknahTerm.register.selector, MiknahTerm.claimOnce.selector,
            MiknahTerm.release.selector, MiknahTerm.respondPay.selector, Miknah.accept.selector, Miknah.commit.selector
        ];
        for (uint256 k = 0; k < 16; k++) {
            for (uint256 j = 0; j < 12; j++) {
                uint256 m = uint256(keccak256(abi.encode(seed, k, j))) % 6;
                if (m == 0) w[j] = 0;
                if (m == 1) w[j] = 32 * (j + 1);
                if (m == 2) w[j] = uint160(address(tok));
                if (m == 3) w[j] = uint256(salt);
            }
            (bool ok,) = p.call(abi.encodePacked(s[k], abi.encode(w)));
            ok;
        }
        assertFalse(logic.opened(p));
        for (uint256 k = 0; k < 90; k++) {
            assertEq(vm.load(p, bytes32(k)), bytes32(0), "a word of a virgin proxy");
        }
    }

    // ==================================================================
    // 2. an `init` that fails after `take`
    // ==================================================================

    /// Every place `init` can still fail behind `take`: a price that does not answer, the cap, the panel, the
    /// second side's pull after the first side's went through. The record, the offer's mark and the money go back
    /// with it, a caller that swallows the failure included; and the same instance opens afterwards.
    function test_F2_aFailedInitLeavesNoRecord() public {
        fundBoth();
        CatcherA1 c = new CatcherA1();
        // the serving side's allowance is gone: the paying side's pull, the first, went through
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah i = deployProxy(t);
        vm.prank(SERVING);
        tok.approve(address(logic), 0);
        bytes memory call_ =
            abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        uint256 p0 = tok.balanceOf(PAYING);
        assertFalse(c.run(address(i), call_));
        _notOpened(i, t);
        assertEq(tok.balanceOf(PAYING), p0);
        vm.prank(address(i));
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        assertTrue(c.run(address(i), call_));
        assertTrue(logic.opened(address(i)));
        // the price
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken) = (address(tok), address(0xDEAD));
        _failsUnrecorded(c, encodeQuote(q), address(0));
        // the cap
        q = defaultQuote(true);
        q.amountCap = 1;
        _failsUnrecorded(c, encodeQuote(q), address(0));
        // the panel
        _failsUnrecorded(c, encodeQuote(defaultQuote(true)), address(0x6000));
    }

    function _failsUnrecorded(CatcherA1 c, bytes memory quote, address guild_) internal {
        ContractTerms memory t = guild_ == address(0) ? namedTerms(JUDGE_A, quote) : guildTerms(guild_, WORD, quote);
        Miknah i = deployProxy(t);
        assertFalse(
            c.run(
                address(i),
                abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)))
            )
        );
        _notOpened(i, t);
    }

    function _notOpened(Miknah i, ContractTerms memory t) internal view {
        (, bytes32 oh) = contractIdOf(t);
        assertFalse(logic.opened(address(i)), "no record");
        assertFalse(logic.taken(oh), "no mark");
        assertEq(_b(address(i)).status().phase, 0);
    }

    /// Whatever gas `init` is sent with: recorded exactly where the contract opened and the money came in.
    function testFuzz_F2_aStarvedInitIsAllOrNothing(uint256 g) public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah i = deployProxy(t);
        bytes memory call_ =
            abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        g = bound(g, 100_000, 3_000_000);
        (bool ok,) = address(i).call{gas: g}(call_);
        (, bytes32 oh) = contractIdOf(t);
        assertEq(logic.opened(address(i)), ok);
        assertEq(logic.taken(oh), ok);
        assertEq(_b(address(i)).status().phase, ok ? 2 : 0);
        assertEq(tok.balanceOf(address(i)), ok ? 413 ether : 0);
    }

    // ==================================================================
    // 3. re-entry between `take` and the pulls
    // ==================================================================

    /// Inside the first pull of its `init` an instance is recorded and not yet live. From the token's callback:
    /// `take` and `pull` by anyone else, `init` again, the instance's acts, and a second contract's whole `init`.
    /// All are refused; what the second contract's `init` marked goes back with it, and it opens afterwards.
    function test_F3_insideTheFirstPull() public {
        CallTokenA1 c = new CallTokenA1();
        for (uint256 k = 0; k < 2; k++) {
            address who = k == 0 ? SERVING : PAYING;
            c.mint(who, 100_000 ether);
            vm.prank(who);
            c.approve(address(logic), type(uint256).max);
        }
        c.mint(V, 1000 ether);
        vm.prank(V);
        c.approve(address(logic), type(uint256).max);
        Q memory q = defaultQuote(true);
        q.token = address(c);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(c);
        Miknah i = deployProxy(t);
        (bytes32 cid,) = contractIdOf(t);
        ContractTerms memory u = namedTerms(JUDGE_A, quote);
        u.offer.token = address(c);
        Miknah j = deployProxy(u);
        (, bytes32 uh) = contractIdOf(u);
        bytes memory initI =
            abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        bytes memory initJ =
            abi.encodeCall(Miknah.init, (u, quote, servingSig(u), payingSig(u), new address[](0), new bytes32[](0)));
        c.arm(address(logic), abi.encodeCall(Miknah.take, (cid, bytes32(uint256(7)))));
        c.arm(address(logic), abi.encodeCall(Miknah.pull, (V, V, address(c), 1000 ether)));
        c.arm(address(i), initI);
        c.arm(address(i), abi.encodeCall(MiknahTerm.credit, (0)));
        c.arm(address(i), abi.encodeCall(Miknah.sweep, (LOOT, address(c))));
        c.arm(address(i), abi.encodeCall(Miknah.commit, (cid, bytes32(uint256(1)))));
        c.arm(address(j), initJ);
        (bool ok,) = address(i).call(initI);
        assertTrue(ok);
        uint256 n = c.count();
        assertEq(n, 7, "one callback pass, at the first pull");
        bytes4[7] memory want = [
            MiknahStore.NotInstance.selector, MiknahStore.Reentered.selector, MiknahStore.Reentered.selector,
            MiknahStore.Reentered.selector, MiknahStore.Reentered.selector, MiknahStore.NotOpen.selector,
            MiknahStore.Reentered.selector
        ];
        for (uint256 k = 0; k < 7; k++) {
            assertFalse(c.oks(k));
            assertEq(bytes4(c.rets(k)), want[k]);
        }
        assertEq(c.balanceOf(V), 1000 ether);
        assertFalse(logic.opened(address(j)));
        assertFalse(logic.taken(uh));
        c.disarm();
        (ok,) = address(j).call(initJ);
        assertTrue(ok);
        assertTrue(logic.opened(address(j)));
    }

    // ==================================================================
    // 4. words `init` does not write, the collision assumed
    // ==================================================================
    // One collision between the addresses of contracts of the attacker's own drafting and those of its creation
    // codes (some 2^80 hashes of its own) puts a true-looking account at one contract's address. `init` proves the
    // address, reads both consents and records it. What follows is what the words it does not write then do.

    /// `_owed`, `unpaid`: the other side's whole escrow, by one `sweep`.
    function test_F4_collided_aPlantedCreditTakesTheOtherSidesEscrow() public {
        uint256 p0 = tok.balanceOf(PAYING);
        (Miknah i,) = _collideOpen(abi.encodeCall(PlantA1.owed_, (LOOT, address(tok), 413 ether)));
        i.sweep(LOOT, address(tok));
        assertEq(tok.balanceOf(LOOT), 413 ether, "both sides' escrow, 363 of it the paying side's");
        assertEq(tok.balanceOf(address(i)), 0);
        assertEq(p0 + 1_000_000 ether - tok.balanceOf(PAYING), 363 ether);
    }

    /// `_own`: dues the terms do not name, pulled from the paying side's fund on its own call.
    function test_F4_collided_aPlantedItemRaisesTheDuesPastTheTerms() public {
        (Miknah i,) =
            _collideOpen(abi.encodeCall(PlantA1.own_, (10_000 ether, uint32(30 days), uint64(vm.getBlockTimestamp()))));
        uint256 p0 = tok.balanceOf(PAYING);
        (uint256 d,,) = _b(address(i)).dueOf(0);
        assertEq(d, 10_100 ether, "the paying side's client can read it before it pays");
        vm.prank(PAYING);
        _t(address(i)).pay(0);
        assertEq(p0 - tok.balanceOf(PAYING), 10_201 ether, "beyond the escrow, out of the standing allowance");
        assertEq(tok.balanceOf(SERVING_PAYOUT), 10_100 ether);
    }

    /// `_types`, `_claims`, `openClaims`: a claim nobody filed, executed in the block of the opening.
    function test_F4_collided_aPlantedClaimExecutesTheDepositAtOnce() public {
        (Miknah i,) = _collideOpen(abi.encodeCall(PlantA1.claim_, (300 ether)));
        vm.prank(STRANGER);
        _t(address(i)).advanceClaim(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 300 ether);
    }

    /// `settled`: periods the serving side is never paid for (here the paying side drafted the collision).
    function test_F4_collided_plantedSettledPeriodsAreOwedByNobody() public {
        (Miknah i,) = _collideOpen(abi.encodeCall(PlantA1.settled_, (12)));
        vm.warp(vm.getBlockTimestamp() + 6 * uint256(PERIOD));
        _file(address(i), SERVING, 0, 1);
        assertEq(_b(address(i)).claimOf(0).demand, 0, "six periods served, nothing to claim");
    }

    /// `_payoutOf`: the honest judge's fees, swept to the attacker by anyone; the judge can register no other.
    function test_F4_collided_aPlantedPayoutTakesTheJudgesFees() public {
        (Miknah i,) = _collideOpen(abi.encodeCall(PlantA1.payout_, (JUDGE_A, LOOT)));
        vm.prank(PAYING);
        _t(address(i)).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        i.sweep(JUDGE_A, address(tok));
        assertEq(tok.balanceOf(LOOT), 1 ether, "the standby fee");
        vm.prank(JUDGE_A);
        vm.expectRevert(MiknahStore.PayoutSet.selector);
        i.setPayout(JUDGE_A, JUDGE_A);
    }

    /// `_seats`: a lapse on an honest judge's record at an address and a code hash that both prove, for as many
    /// judges as the creation code cares to write.
    function test_F4_collided_plantedSeatsAreAJudgesLapse() public {
        (Miknah i, bytes32 cid) = _collideOpen(abi.encodeCall(PlantA1.seat_, (address(0x1D6E), 4)));
        IGaleedVenue.Seat memory s = i.seatOf(cid, 0);
        assertEq(s.judge, address(0x1D6E));
        assertEq(s.state, 4);
        assertEq(i.seatOf(cid, 1).judge, JUDGE_A, "the picked judge sits behind it");
    }

    /// `pendingDraw`, `panelHash`, `_eligible`: a draw on a contract with a named judge, seating the attacker's.
    function test_F4_collided_aPlantedDrawReplacesTheNamedJudge() public {
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (THIEF, WORD);
        bytes memory data = abi.encodeCall(PlantA1.draw_, (m, w));
        (Miknah i, bytes32 cid) = _collideOpen(data);
        assertEq(i.seatOf(cid, 0).judge, JUDGE_A);
        vm.roll(vm.getBlockNumber() + 1);
        i.redraw(m, w);
        _file(address(i), SERVING, 0, 2);
        assertEq(i.seatOf(cid, 2).judge, THIEF, "the claim's seat is the attacker's judge's");
    }

    /// The other half: whatever words stand, no allowance but the two funds' of the signed terms is reached.
    /// `init` writes every word `pull`'s arguments are read from (`_logic`, both keys, both funds, `_token`).
    function testFuzz_F4_collided_noWordReachesAThirdAllowance(uint256 seed) public {
        _words(seed);
    }

    /// Of sixty-four storages at random, how many `init` opens over and how many pulls follow.
    function test_F4_collided_randomWordsOpenOftenEnough() public {
        uint256 opened;
        uint256 pulls;
        for (uint256 k = 0; k < 64; k++) {
            uint256 snap = vm.snapshotState();
            (bool o, uint256 n) = _words(uint256(keccak256(abi.encode("words", k))));
            vm.revertToState(snap);
            if (o) opened++;
            pulls += n;
        }
        emit log_named_uint("opened over random words, of 64", opened);
        emit log_named_uint("pulls", pulls);
        assertGt(opened, 8);
        assertGt(pulls, 2 * opened, "acts after init pull too");
    }

    function _words(uint256 seed) internal returns (bool opened, uint256 pulls) {
        fundBoth();
        tok.mint(V, 1000 ether);
        vm.prank(V);
        tok.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes[] memory d = new bytes[](88);
        for (uint256 k = 0; k < 88; k++) {
            uint256 r = uint256(keccak256(abi.encode(seed, k)));
            uint256 v;
            uint256 m = r % 8;
            // slots 0 and 1 carry `_phase` and `_entered`, which `init` refuses unless zero; every other as it falls
            if (k > 1) {
                if (m == 1) v = uint160(V);
                else if (m == 2) v = 1 + ((r >> 8) % 3);
                else if (m == 3 && r % 5 == 0) v = r >> 8;
                else if (m == 4) v = uint256(uint160(V)) << 96 | uint160(V);
            }
            d[k] = abi.encodeCall(PlantA1.word, (k, v));
        }
        Miknah i = _collide(t, d);
        vm.recordLogs();
        try i.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)) {} catch {}
        for (uint256 n = 0; n < 3; n++) {
            uint64 p = _b(address(i)).status().settled;
            vm.prank(PAYING);
            try _t(address(i)).pay(p) {} catch {}
            uint8[] memory ty = new uint8[](1);
            uint8[] memory rg = new uint8[](1);
            bytes[] memory sg = new bytes[](1);
            (ty[0], rg[0]) = (uint8(n), 1);
            vm.prank(n == 1 ? PAYING : SERVING);
            try _t(address(i)).fileClaim(ty, rg, sg) {} catch {}
            vm.prank(PAYING);
            try _t(address(i)).respondPay(uint64(n), "") {} catch {}
            vm.prank(PAYING);
            try _t(address(i)).contest(uint64(n), "") {} catch {}
            vm.warp(vm.getBlockTimestamp() + 9 days);
        }
        Vm.Log[] memory logs = vm.getRecordedLogs();
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].topics[0] != MiknahStore.Pulled.selector) continue;
            assertEq(logs[k].emitter, address(logic));
            address f = address(uint160(uint256(logs[k].topics[2])));
            assertTrue(f == SERVING || f == PAYING, "a fund of the signed terms");
            pulls++;
        }
        opened = logic.opened(address(i));
        if (opened) assertGt(pulls, 1);
        assertEq(tok.balanceOf(V), 1000 ether);
    }

    /// The collision not assumed: every way to have words standing at the contract's address before `init`. Other
    /// creation code through the public deployer lands elsewhere, under the contract's own salt too; a creation
    /// code that runs first and ends in the proxy's bytes is other creation code; a taken address takes no second
    /// account; and the virgin proxy starts with every word zero.
    function test_F5_withoutTheCollisionNothingStands() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 cid,) = contractIdOf(t);
        address at = instanceOf(t);
        bytes memory data = abi.encodeCall(PlantA1.owed_, (LOOT, address(tok), 413 ether));
        address f = deployThrough(
            cid, abi.encodePacked(vm.getCode("ADV2.a1.fold.t.sol:ForgedA1"), abi.encode(address(logic), address(plant), data))
        );
        assertEq(f.codehash, logic.PROXY_CODEHASH());
        assertTrue(f != at);
        address g = deployThrough(cid, abi.encodePacked(proxyInitcode(), hex"00")); // one byte more
        assertEq(g.codehash, logic.PROXY_CODEHASH(), "the same runtime");
        assertTrue(g != at, "at another address");
        fundBoth();
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        address[2] memory no = [f, g];
        for (uint256 k = 0; k < 2; k++) {
            vm.expectRevert(MiknahVerifier.WrongAddress.selector);
            Miknah(no[k]).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        }
        Miknah i = deployProxy(t);
        for (uint256 k = 0; k < 90; k++) {
            assertEq(vm.load(at, bytes32(k)), bytes32(0));
        }
        (bool ok,) = DEPLOYER.call(abi.encodePacked(cid, proxyInitcode()));
        assertFalse(ok);
        i.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(at), 413 ether);
        i.sweep(LOOT, address(tok));
        assertEq(tok.balanceOf(LOOT), 0);
    }

    // ==================================================================
    // 5. the judge's face proves its own address
    // ==================================================================

    /// An account of the right code hash over forged storage, under a real contract's id and under one of its own:
    /// every member of the case face that names a seat finds none, by the member, by the view prefix, and
    /// `advance` moves nothing.
    function test_F6_aForgedAccountHasNoSeat() public {
        (Miknah real, bytes32 rid,,) = openLive();
        bytes32[2] memory ids = [rid, keccak256("nobody's contract")];
        bytes32 e = sha256(ENTRY);
        for (uint256 k = 0; k < 2; k++) {
            address f = _forgeLive(ids[k], JUDGE_A);
            assertEq(_b(f).status().seats, 2, "the storage says two seats, one of them disputed");
            bytes[7] memory d = [
                abi.encodeCall(IGaleedVenue.seatOf, (ids[k], 1)),
                abi.encodeCall(IGaleedVenue.outcomeOf, (ids[k], 1, 0, "")),
                abi.encodeCall(IGaleedVenue.advanceOf, (ids[k], 1)),
                abi.encodeCall(IGaleedVenue.accept, (ids[k], 0)),
                abi.encodeCall(IGaleedVenue.rule, (ids[k], 1, e, 1, ENTRY, "")),
                abi.encodeCall(IGaleedVenue.resign, (ids[k], 0, e, ENTRY)),
                abi.encodeCall(IGaleedVenue.seatOf, (ids[k], 0))
            ];
            for (uint256 j = 0; j < 7; j++) {
                vm.prank(JUDGE_A, JUDGE_A);
                (bool ok, bytes memory r) = f.call(d[j]);
                assertFalse(ok);
                assertEq(bytes4(r), MiknahStore.UnknownSeat.selector);
                if (j == 1 || j == 2 || j == 4 || j == 5) {
                    vm.prank(JUDGE_A, JUDGE_A);
                    (ok, r) = f.call(abi.encodePacked(bytes4(0xffffffff), d[j]));
                    assertFalse(ok);
                    assertEq(bytes4(r), MiknahStore.UnknownSeat.selector);
                }
            }
            bytes32 before = keccak256(abi.encode(_b(f).status(), _b(f).claimOf(0)));
            vm.recordLogs();
            Miknah(f).advance(ids[k], 1);
            (bool ok2,) = f.call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(IGaleedVenue.advance, (ids[k], 1))));
            assertTrue(ok2);
            assertEq(vm.getRecordedLogs().length, 0, "no lapse, no JudgeLeft");
            assertEq(keccak256(abi.encode(_b(f).status(), _b(f).claimOf(0))), before);
        }
        // the real one answers as before
        assertEq(real.seatOf(rid, 0).judge, JUDGE_A);
        real.advance(rid, 0);
    }

    /// The members that keep no proof of the address, on a forged account: what each still does there. None moves
    /// anything but the forged account's own balance; two of them can still make the account emit `Seated` and
    /// `Committed`, which its creation code could have emitted by itself.
    function test_F6_whatAForgedAccountCanStillDo() public {
        tok.mint(V, 1000 ether);
        vm.prank(V);
        tok.approve(address(logic), type(uint256).max);
        bytes32 rid = keccak256("a case");
        address f = _forgeLive(rid, JUDGE_A);
        // commit: an event of the forged account's own
        vm.expectEmit(true, true, true, true, f);
        emit IGaleedVenue.Committed(rid, STRANGER, bytes32(uint256(5)));
        vm.prank(STRANGER);
        Miknah(f).commit(rid, bytes32(uint256(5)));
        // a filing on forged storage seats the forged standing judge, by event; the seat has no reading
        vm.expectEmit(true, true, true, true, f);
        emit IGaleedVenue.Seated(JUDGE_A, rid, 2);
        _file(f, THIEF, 0, 1);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(rid, 2);
        // accountOf reads forged words, setPayout and withdraw write the judge's own payout there, and nothing comes
        assertEq(tok.balanceOf(f), 0);
        vm.startPrank(JUDGE_A);
        Miknah(f).setPayout(JUDGE_A, address(0x9A1));
        Miknah(f).withdraw(address(tok), JUDGE_A, address(0));
        vm.stopPrank();
        assertEq(tok.balanceOf(address(0x9A1)), 0);
        // every way to a fund is `pull`, which knows the account by no record
        vm.startPrank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        _t(f).pay(0);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        _t(f).respondPay(1, "");
        vm.stopPrank();
        // its own money it can move: that is all it has
        tok.mint(f, 7 ether);
        Miknah(f).sweep(LOOT, address(tok));
        assertEq(tok.balanceOf(V), 1000 ether);
    }

    /// A draw on forged storage seats whomever it names, by event alone.
    function test_F6_aForgedDrawSeatsByEventAlone() public {
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (JUDGE_A, WORD);
        address f = _forge(abi.encodeCall(PlantA1.draw_, (m, w)));
        vm.roll(vm.getBlockNumber() + 1);
        vm.expectEmit(true, true, true, true, f);
        emit IGaleedVenue.Seated(JUDGE_A, bytes32(0), 0);
        Miknah(f).redraw(m, w);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(f).seatOf(bytes32(0), 0);
    }

    /// The logic and the two modules called at their own addresses: no seat there, `advance` does nothing.
    function test_F6_theLogicAndTheModulesThemselves() public {
        address[3] memory at = [address(logic), address(benchModule), address(termModule)];
        for (uint256 k = 0; k < 3; k++) {
            (bool ok, bytes memory r) = at[k].call(abi.encodeCall(IGaleedVenue.advanceOf, (bytes32(0), 0)));
            assertFalse(ok);
            if (k < 2) assertEq(bytes4(r), MiknahStore.UnknownSeat.selector);
            vm.recordLogs();
            (ok,) = at[k].call(abi.encodeCall(IGaleedVenue.advance, (bytes32(0), 0)));
            assertEq(ok, k < 2, "the term module knows no such member");
            assertEq(vm.getRecordedLogs().length, 0);
            (ok,) = at[k].call(abi.encodeCall(Miknah.sweep, (LOOT, address(tok))));
            assertFalse(ok);
        }
    }

    /// Forty-five bytes that name another logic, created through the public deployer under a real contract's own
    /// salt: the bench module run by that logic finds its address proof satisfied, since the proof is of the
    /// account's own code. The code hash is another, and the other code hash is what a judge's desk reads first:
    /// the two tests together leave the instance alone.
    function test_F6_anotherLogicPassesTheProofAndNotTheCodeHash() public {
        (Miknah real, bytes32 rid,,) = openLive();
        OwnLogicA1 mine = new OwnLogicA1(address(benchModule), address(plant));
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", address(mine), hex"5af43d82803e903d91602b57fd5bf3");
        address p = deployThrough(rid, abi.encodePacked(hex"3d602d80600a3d3981f3", rt));
        OwnLogicA1(p).plant(
            abi.encodeCall(PlantA1.live_, (rid, address(logic), address(tok), THIEF, V, LOOT, JUDGE_A, 1000 ether))
        );
        assertEq(IGaleedVenue(p).advanceOf(rid, 1).state, 4, "the proof holds for the code that stands there");
        assertTrue(p.codehash != logic.PROXY_CODEHASH(), "and that code is not the standard's");
        assertEq(address(real).codehash, logic.PROXY_CODEHASH());
        // the logic knows neither its code nor its address
        vm.prank(p);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(rid, bytes32(uint256(1)));
        vm.prank(p);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
    }

    // ==================================================================
    // 6. a true instance through its whole life, and after it
    // ==================================================================

    /// Opening, a move of both keys, a claim to its ruling, the release, and what is still called after the end:
    /// `seatOf` on every seat, `advance`, `sweep`, `withdraw`, a second release refused; the record stays.
    function test_F7_aTrueInstanceThroughItsLife() public {
        (Miknah i, bytes32 cid,,) = openLive();
        assertTrue(logic.opened(address(i)));
        assertFalse(i.opened(address(i)), "the record is the logic's: an instance's own storage is empty");
        address s1 = address(0x5151);
        address p1 = address(0x9191);
        tok.mint(s1, 1000 ether);
        tok.mint(p1, 1000 ether);
        _move(SERVING, s1);
        _move(PAYING, p1);
        vm.prank(s1);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(p1);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(p1);
        _t(address(i)).pay(0);
        assertEq(tok.balanceOf(p1), 899 ether, "pulled at the key in office");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _file(address(i), s1, 0, 2);
        vm.prank(p1);
        _t(address(i)).contest(0, "");
        vm.prank(s1);
        _t(address(i)).followUp(0, "");
        assertEq(i.outcomeOf(cid, 1, 1, "").shares[0], 100 ether);
        bytes32 e = sha256(ENTRY);
        judgeCall();
        i.rule(cid, 1, e, 1, ENTRY, "");
        vm.warp(vm.getBlockTimestamp() + 31 days);
        _t(address(i)).release("", "");
        assertEq(_b(address(i)).status().phase, 3);
        assertEq(i.seatOf(cid, 0).state, 5);
        assertEq(i.seatOf(cid, 1).state, 2);
        assertEq(i.outcomeOf(cid, 1, 1, "").shares[0], 100 ether);
        i.advance(cid, 0);
        i.advance(cid, 1);
        vm.prank(JUDGE_A);
        i.withdraw(address(tok), JUDGE_A, JUDGE_A);
        assertEq(tok.balanceOf(JUDGE_A), 1 ether + 1 ether + 20 ether, "two standby fees and the ruling fee");
        tok.mint(address(i), 5 ether);
        i.sweep(p1, address(tok));
        assertEq(tok.balanceOf(address(i)), 0);
        assertTrue(logic.opened(address(i)));
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }
}
