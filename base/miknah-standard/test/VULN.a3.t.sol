// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ClaimType, ContractTerms, Item, Amendment, Rung} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

// =====================================================================================================
// VULN seat, audit round A3 (instances recorded by `init`), on proxyCodeHash 0x65935960…fcee. Classes 1 to 4,
// 6 and 8 here; class 5 in VULN.a3.words.t.sol, classes 7, 9 and 10 in VULN.a3.clocks.t.sol. `safe` in a name marks a property
// that holds, `bound` the limit one rests on. Every token, reader and account below is this file's.
// =====================================================================================================

/// A settlement token that calls the payer before it moves money out of it and the receiver after, where either
/// has registered; a refusal or a flood of return data from either is the token's own.
contract V3Token {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public listens;
    uint8 public constant decimals = 18;

    function listen(bool on) external {
        listens[msg.sender] = on;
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
        if (listens[to]) V3Listener(to).received(v);
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        uint256 a = allowance[f][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[f][msg.sender] = a - v;
        if (listens[f]) V3Listener(f).sending(v);
        _move(f, to, v);
        return true;
    }

    function _move(address f, address to, uint256 v) internal {
        require(balanceOf[f] >= v, "balance");
        balanceOf[f] -= v;
        balanceOf[to] += v;
    }
}

/// A party that is a contract: it does what the test tells it, and runs one planned call when the token calls it.
contract V3Listener {
    address public target;
    bytes public plan;
    uint8 public mode; // 0 the plan, 1 burns every gas, 2 reverts with as much data as the gas buys
    bool public onSending;
    bool public ran;
    bool public ok;
    bytes public answer;
    V3Reader public reader;

    function act(address to, bytes calldata data) external returns (bytes memory) {
        (bool done, bytes memory r) = to.call(data);
        if (!done) {
            assembly ("memory-safe") {
                revert(add(r, 32), mload(r))
            }
        }
        return r;
    }

    function setPlan(address to, bytes calldata data, bool onSending_) external {
        (target, plan, onSending, ran, ok) = (to, data, onSending_, false, false);
        delete answer;
    }

    function setMode(uint8 m) external {
        mode = m;
    }

    function setReader(V3Reader r) external {
        reader = r;
    }

    function received(uint256) external {
        if (mode == 1) {
            while (true) {}
        }
        if (mode == 2) {
            assembly {
                revert(0, 400000)
            }
        }
        if (address(reader) != address(0)) reader.read();
        if (!onSending) _run();
    }

    function sending(uint256) external {
        if (onSending) _run();
    }

    function _run() internal {
        if (target == address(0) || ran) return;
        ran = true;
        (ok, answer) = target.call(plan);
    }
}

/// Reads an instance through its views alone, as any third contract may in the middle of a transaction.
contract V3Reader {
    Miknah public inst;
    bytes32 public id;
    address public who;
    V3Token public tok;
    uint256 public reads;
    uint256 public balance;
    uint256 public held;
    uint256 public owedThen;
    uint256 public unpaidThen;
    uint8 public phase;
    uint8 public seat0State;
    uint256 public seat0Amount;

    function aim(Miknah i, bytes32 id_, address who_, V3Token t) external {
        (inst, id, who, tok, reads) = (i, id_, who_, t, 0);
    }

    function read() external {
        reads++;
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        balance = tok.balanceOf(address(inst));
        held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        unpaidThen = e.unpaid;
        owedThen = inst.owed(who, address(tok));
        phase = MiknahBench(address(inst)).status().phase;
        IGaleedVenue.Seat memory s = inst.seatOf(id, 0);
        (seat0State, seat0Amount) = (s.state, s.amount);
    }
}

abstract contract A3Base is MiknahBase {
    uint256 internal constant SERVING2_PK = 0x5EC02;
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    bytes32 internal constant TERMS = keccak256("terms document");

    function bench(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function heldBy(Miknah i) internal view returns (uint256) {
        MiknahStore.Escrow memory e = bench(i).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// Everything the instance answers about itself, as one word.
    function stateOf(Miknah i, bytes32 id) internal view returns (bytes32 h) {
        MiknahStore.Status memory s = bench(i).status();
        h = keccak256(abi.encode(s, bench(i).escrow()));
        h = _more(i, h, abi.encodeWithSignature("head()"));
        h = _more(i, h, abi.encodeWithSignature("items()"));
        h = _more(i, h, abi.encodeWithSignature("panel()"));
        h = _more(i, h, abi.encodeWithSignature("paidOut()"));
        for (uint256 k = 0; k < s.claims; k++) h = _more(i, h, abi.encodeWithSignature("claimOf(uint64)", uint64(k)));
        for (uint256 k = 0; k < 16; k++) h = _more(i, h, abi.encodeWithSignature("typeOf(uint8)", uint8(k)));
        for (uint256 k = 0; k < s.seats; k++) h = _more(i, h, abi.encodeCall(IGaleedVenue.seatOf, (id, uint64(k))));
    }

    function _more(Miknah i, bytes32 h, bytes memory data) private view returns (bytes32) {
        (bool ok, bytes memory r) = address(i).staticcall(data);
        return keccak256(abi.encode(h, ok, r));
    }

    function list1(uint8 a) internal pure returns (uint8[] memory r) {
        r = new uint8[](1);
        r[0] = a;
    }

    function slot1(bytes memory s) internal pure returns (bytes[] memory r) {
        r = new bytes[](1);
        r[0] = s;
    }

    function fileData(uint8 t, uint8 r, bytes memory s) internal pure returns (bytes memory) {
        return abi.encodeCall(MiknahTerm.fileClaim, (list1(t), list1(r), slot1(s)));
    }

    function amendOf(bytes32 prev, uint32 seq, Item[] memory items, uint256 bond_) internal pure returns (Amendment memory a) {
        (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice) = (prev, seq, items, 3, bond_, 1);
        a.amendmentHash = keccak256(abi.encode("amendment", seq, prev));
    }

    function sendAs(address who, address to, bytes memory data) internal returns (bool ok, bytes memory r) {
        vm.prank(who, who);
        (ok, r) = to.call(data);
    }

    function mustAs(address who, address to, bytes memory data, string memory why) internal {
        (bool ok, bytes memory r) = sendAs(who, to, data);
        if (!ok) emit log_named_bytes("answer", r);
        assertTrue(ok, why);
    }
}

// =====================================================================================================
// 1. Re-entrance: what a third contract reads in the middle, and two instances across one another
// =====================================================================================================

contract VULNa3Reentry is A3Base {
    V3Token internal vt;
    V3Listener internal payer;
    V3Reader internal reader;

    function setUp() public {
        setUpBase();
        vt = new V3Token();
        payer = new V3Listener();
        reader = new V3Reader();
        vt.mint(SERVING, 1_000_000 ether);
        vt.mint(address(payer), 1_000_000 ether);
        vm.prank(SERVING);
        vt.approve(address(logic), type(uint256).max);
        payer.act(address(vt), abi.encodeCall(V3Token.approve, (address(logic), type(uint256).max)));
        payer.act(address(vt), abi.encodeCall(V3Token.listen, (true)));
    }

    /// A live contract in the listening token whose paying side is the listening contract.
    function _live(address payout) internal returns (Miknah inst, bytes32 id) {
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(vt);
        t.offer.servingPayout = payout;
        (t.payingKey, t.payingFund) = (address(payer), address(payer));
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        payer.act(address(inst), abi.encodeCall(Miknah.init, (t, quote, servingSig(t), "", new address[](0), new bytes32[](0))));
    }

    /// In the middle of a push the ledger never shows a receiver more than it has coming, every step of the act is
    /// already decided, and the one figure that lags is `unpaid`, by exactly the sum in flight.
    function test_c1_safe_aThirdContractsReadInsideAPush() public {
        (Miknah inst, bytes32 id) = _live(SERVING_PAYOUT);
        bytes32 d = verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        payer.setReader(reader);
        reader.aim(inst, id, address(payer), vt);
        uint256 whole = vt.balanceOf(address(inst));
        uint256 before = vt.balanceOf(address(payer));
        payer.act(address(inst), abi.encodeCall(MiknahTerm.release, (sign(SERVING_PK, d), "")));
        uint256 sum = vt.balanceOf(address(payer)) - before;
        assertEq(reader.reads(), 1, "the callback read");
        assertEq(sum, 333 ether, "deposit, reserve and its own row");
        assertEq(reader.phase(), 3, "ended before any money left");
        assertEq(reader.seat0State(), 5);
        assertEq(reader.seat0Amount(), 0, "no escrow left to rule on");
        assertEq(reader.owedThen(), 0, "the sum in flight is owed no more");
        assertEq(reader.balance(), whole - sum);
        assertEq(reader.held(), reader.balance() + sum, "unpaid lags by the sum in flight and by nothing else");
        assertEq(vt.balanceOf(address(inst)), 0);
        assertEq(heldBy(inst), 0);
    }

    /// The same through a claim that ends by its clock, whoever runs it, and through a judge's `withdraw`.
    function test_c1_safe_aThirdContractsReadInsideAClaimsEnd() public {
        (Miknah inst, bytes32 id) = _live(SERVING_PAYOUT);
        payer.setReader(reader);
        reader.aim(inst, id, address(payer), vt);
        payer.act(address(inst), fileData(1, 2, ""));
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        vm.prank(STRANGER);
        inst.advance(id, 1);
        assertEq(reader.reads(), 1);
        assertEq(bench(inst).claimOf(0).executed, 50 ether);
        assertEq(reader.held(), reader.balance() + 50 ether);
        assertEq(reader.owedThen(), 0);
        assertEq(reader.seat0Amount(), 300 ether, "the bond is out of the escrow before it leaves");
        assertEq(heldBy(inst), vt.balanceOf(address(inst)));
    }

    /// B pays into A while A measures a push of its own: A counts less as gone, still owes the difference, and
    /// holds exactly that difference more. A stays whole, and nobody gains here, where the push is the paying side's
    /// own money after the end; a receiver of dues or fees that brings money in inside its push is credited that much
    /// again (FUZZ.a6.push).
    function test_c1_safe_oneInstancePaysIntoAnotherWhileItMeasuresAPush() public {
        (Miknah a,) = _live(SERVING_PAYOUT);
        (Miknah b,) = _live(address(a)); // B's dues go to A's address
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        // inside A's push to the paying side, the paying side pays B's first period
        payer.setPlan(address(b), abi.encodeCall(MiknahTerm.pay, (0)), false);
        bytes32 d = verifier.digest(address(a), keccak256(abi.encode(keccak256("Release()"))));
        uint256 before = vt.balanceOf(address(payer));
        payer.act(address(a), abi.encodeCall(MiknahTerm.release, (sign(SERVING_PK, d), "")));
        assertTrue(payer.ran() && payer.ok(), "B paid inside A's push");
        assertEq(a.owed(address(payer), address(vt)), 100 ether, "A reads the hundred that came as a hundred that stayed");
        assertEq(vt.balanceOf(address(a)), 100 ether);
        assertEq(heldBy(a), 100 ether, "A holds what it owes");
        payer.setPlan(address(0), "", false);
        vm.prank(STRANGER);
        MiknahBench(address(a)).sweep(address(payer), address(vt));
        // 333 back from A, 101 paid into B, and the 100 B sent to A are A's stray, which after the end is the paying side's
        assertEq(vt.balanceOf(address(payer)), before + 333 ether - 101 ether + 100 ether);
        assertEq(vt.balanceOf(address(a)), 0);
        assertEq(heldBy(b), vt.balanceOf(address(b)));
    }

    /// While the logic pulls for A no other instance is served, a push of B still runs, and what B sends A inside
    /// A's measurement is a surplus A never counts as the paying side's.
    function test_c1_safe_oneInstancesPullShutsTheLogicAndNotItsNeighbours() public {
        (Miknah a,) = _live(SERVING_PAYOUT);
        (Miknah b, bytes32 idB) = _live(address(a));
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        payer.setPlan(address(b), abi.encodeCall(MiknahTerm.pay, (0)), true);
        payer.act(address(a), abi.encodeCall(MiknahTerm.pay, (0)));
        assertTrue(payer.ran() && !payer.ok(), "B's pull inside A's pull");
        assertEq(payer.answer(), abi.encodeWithSelector(MiknahStore.Reentered.selector), "at the logic's own guard");
        assertEq(bench(b).status().settled, 0);
        assertEq(bench(a).status().settled, 1);
        // B's stray pays B's period from inside A's next pull: a push, no pull, and so it runs
        vt.mint(address(b), 101 ether);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        payer.setPlan(address(b), abi.encodeCall(MiknahTerm.credit, (0)), true);
        payer.act(address(a), abi.encodeCall(MiknahTerm.pay, (1)));
        assertTrue(payer.ran() && payer.ok(), "B's credit inside A's pull");
        assertEq(bench(b).status().settled, 1);
        assertEq(vt.balanceOf(address(a)), heldBy(a) + 100 ether, "the hundred is A's stray, credited to nobody");
        assertEq(b.seatOf(idB, 0).standbyCredited, 1 ether);
    }

    /// A receiver that burns every gas or answers with a flood costs a push its million and no more, and the act
    /// it hangs on is taken all the same.
    function test_c6_safe_aReceiverThatBurnsOrFloods() public {
        V3Listener bad = new V3Listener();
        bad.act(address(vt), abi.encodeCall(V3Token.listen, (true)));
        for (uint8 m = 1; m <= 2; m++) {
            (Miknah inst,) = _live(address(bad));
            bad.setMode(m);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
            uint256 g = gasleft();
            payer.act(address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
            g -= gasleft();
            assertLt(g, 1_500_000, "a push is worth its million");
            if (m == 1) assertGt(g, 1_000_000);
            assertEq(inst.owed(address(bad), address(vt)), 100 ether, "still owed");
            assertEq(bench(inst).status().settled, 1, "and paid");
            assertEq(heldBy(inst), vt.balanceOf(address(inst)));
            bad.setMode(0);
            MiknahBench(address(inst)).sweep(address(bad), address(vt));
            assertEq(inst.owed(address(bad), address(vt)), 0);
        }
    }
}

// =====================================================================================================
// 2. Integers: the two ends of the range, and no number taken for another
// =====================================================================================================

contract VULNa3Integers is A3Base {
    address internal constant PF = address(0xF0AD);

    function setUp() public {
        setUpBase();
    }

    /// Terms whose escrow is every unit of the token there is: 2^256 - 1 split over the five parts. The ledger's
    /// sum, the claim and the release run at the top of the range without an overflow and lose nothing.
    function testFuzz_c2_safe_aContractThatHoldsEveryUnitThereIs(uint256 fee, uint16 premium, uint256 lf, uint256 bond_, bool pays)
        public
    {
        fee = bound(fee, 1, 1 << 252);
        lf = bound(lf, 0, 1 << 252);
        bond_ = bound(bond_, 0, 1 << 252);
        V3Token vt = new V3Token();
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        (q.premiumBps, q.feeFixed, q.feeBps, q.feeMin, q.feeMax) = (uint16(bound(premium, 0, 10000)), lf, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond, t.offer.token) = (fee, 1, bond_, address(vt));
        uint256 reserve = fee / 10000 * q.premiumBps + (fee % 10000) * q.premiumBps / 10000;
        uint256 rest = type(uint256).max - fee - reserve - 2 * lf - bond_;
        if (rest > uint256(type(int256).max)) rest = uint256(type(int256).max);
        t.offer.depositExtra = int256(rest);
        uint256 paying = fee + rest + reserve + 2 * lf;
        vt.mint(PAYING, paying);
        vt.mint(SERVING, type(uint256).max - paying);
        vm.prank(PAYING);
        vt.approve(address(logic), type(uint256).max);
        vm.prank(SERVING);
        vt.approve(address(logic), type(uint256).max);
        (Miknah inst, bytes32 id) = open(t, quote);
        assertEq(vt.balanceOf(address(inst)), paying + bond_);
        assertEq(heldBy(inst), paying + bond_);
        assertEq(inst.seatOf(id, 0).amount, fee + rest + bond_);
        // the serving side's claim at the higher rung, its silence or the paying side's answer
        mustAs(SERVING, address(inst), fileData(0, 2, ""), "file");
        assertEq(bench(inst).claimOf(0).demand, 2 * fee, "a period unpaid and a period's notice");
        if (pays && vt.balanceOf(PAYING) == 0 && vt.balanceOf(SERVING) >= 2 * fee) {
            vm.prank(SERVING);
            vt.transfer(PAYING, 2 * fee);
            mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.respondPay, (0, "")), "pay");
        } else {
            vm.warp(vm.getBlockTimestamp() + 7 days + 1);
            MiknahTerm(address(inst)).advanceClaim(0);
        }
        assertEq(bench(inst).status().openClaims, 0);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        MiknahTerm(address(inst)).release("", "");
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, address(0x10D6E0));
        MiknahBench(address(inst)).sweep(JUDGE_A, address(vt));
        assertEq(vt.balanceOf(address(inst)), 0, "nothing stays");
        uint256 all = vt.balanceOf(PAYING) + vt.balanceOf(SERVING) + vt.balanceOf(SERVING_PAYOUT) + vt.balanceOf(address(0x10D6E0));
        assertEq(all, type(uint256).max, "and nothing is lost");
    }

    /// The least contract: one unit a period. Every share of it rounds to nothing, in the respondent's favour and
    /// the paying side's, and the ledger still closes at zero.
    function test_c2_safe_aContractOfOneUnit() public {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeFixed, q.feeBps, q.feeMin, q.feeMax) = (9999, 0, 9999, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond) = (1, 1, 1);
        t.offer.claimTypes[0].ladder[1].unpaidBps = 9999;
        t.offer.claimTypes[1].ladder[1].escrowBps = 9999;
        (Miknah inst, bytes32 id) = open(t, quote);
        assertEq(tok.balanceOf(address(inst)), 2, "a deposit of one, a bond of one; premium, reserve and rows floor to none");
        vm.prank(PAYING);
        MiknahTerm(address(inst)).pay(0);
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        mustAs(SERVING, address(inst), fileData(0, 1, ""), "file");
        mustAs(PAYING, address(inst), fileData(1, 1, ""), "file");
        assertEq(bench(inst).claimOf(0).demand, 0, "9999 parts of one unit are none");
        assertEq(bench(inst).claimOf(1).demand, 0);
        vm.warp(vm.getBlockTimestamp() + 31 days);
        MiknahTerm(address(inst)).advanceClaim(0);
        MiknahTerm(address(inst)).advanceClaim(1);
        MiknahTerm(address(inst)).release("", "");
        assertEq(tok.balanceOf(address(inst)), 0);
        assertEq(heldBy(inst), 0);
    }

    /// Every number a caller hands in and the store keeps narrower is refused past its range and never read as
    /// another: a claim, a seat, a rung, a claim type, a period, a one-time sum.
    function test_c2_safe_noNumberIsTakenForAnother() public {
        (Miknah inst, bytes32 id,,) = openLive();
        mustAs(SERVING, address(inst), fileData(0, 2, ""), "file");
        uint64[4] memory wraps = [uint64(1) << 32, (uint64(1) << 32) + 0, type(uint64).max, uint64(1) << 63];
        for (uint256 i = 0; i < 4; i++) {
            uint64 w = wraps[i];
            _refused(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (w, "")), MiknahStore.BadClaim.selector);
            _refused(PAYING, address(inst), abi.encodeCall(MiknahTerm.respondPay, (w, "")), MiknahStore.BadClaim.selector);
            _refused(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (w, "")), MiknahStore.BadClaim.selector);
            _refused(STRANGER, address(inst), abi.encodeCall(MiknahTerm.advanceClaim, (w)), MiknahStore.BadClaim.selector);
            _refused(SERVING, address(inst), abi.encodeCall(MiknahTerm.settle, (w, 0, type(uint256).max, "", "")), MiknahStore.BadClaim.selector);
            _refused(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (w)), MiknahStore.BadPeriod.selector);
            _refused(STRANGER, address(inst), abi.encodeCall(IGaleedVenue.seatOf, (id, w)), MiknahStore.UnknownSeat.selector);
            _refused(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.resign, (id, w, sha256(ENTRY), ENTRY)), MiknahStore.UnknownSeat.selector);
        }
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        // rung 256 is rung 0 in eight bits, 257 rung 1, 258 the rung filed
        for (uint64 r = 3; r < 1 << 34; r = r * 2 + 1) {
            _refused(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), r, ENTRY, "")), MiknahStore.RungOutOfRange.selector);
            _refused(STRANGER, address(inst), abi.encodeCall(IGaleedVenue.outcomeOf, (id, 1, r, "")), MiknahStore.RungOutOfRange.selector);
        }
        for (uint64 r = 256; r <= 258; r++) {
            _refused(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), r, ENTRY, "")), MiknahStore.RungOutOfRange.selector);
        }
        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 2, ENTRY, "")), "rule");
        // a dirty word where eight bits belong is refused by the decoder and not cut down
        bytes memory dirty = fileData(1, 1, "");
        dirty[4 + 32 * 4 + 30] = 0x01; // the claim type's word reads 0x0101
        (bool ok,) = sendAs(PAYING, address(inst), dirty);
        assertFalse(ok, "257 is no claim type 1");
        mustAs(PAYING, address(inst), fileData(1, 1, ""), "the clean word files");
    }

    function _refused(address who, address to, bytes memory data, bytes4 want) internal {
        (bool ok, bytes memory r) = sendAs(who, to, data);
        assertFalse(ok);
        assertEq(bytes4(r), want);
    }
}

// =====================================================================================================
// 3. Authorization: every entry by every sender, against the table the standard's document gives
// =====================================================================================================

contract VULNa3Senders is A3Base {
    address internal constant FUND = address(0xF00D);
    uint16 internal constant S = 1; // the serving side's key in office
    uint16 internal constant P = 2; // the paying side's key
    uint16 internal constant J = 4; // the judge
    uint16 internal constant ALL = 0x1FF;
    uint16 internal constant FORMER = 8;
    uint16 internal constant OTHER = 256;

    address[9] internal who;
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal offerHash;
    uint256 internal rows;

    function setUp() public {
        setUpBase();
        fundBoth();
        // another live contract, of the same two sides, before the serving side moves
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        (Miknah other,) = open(namedTerms(JUDGE_A, quote), quote);
        // this one: the paying side's money in an outside fund
        vm.prank(FUND);
        logic.acceptFunding(PAYING);
        tok.mint(FUND, 1_000_000 ether);
        vm.prank(FUND);
        tok.approve(address(logic), type(uint256).max);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.payingFund = FUND;
        (inst, id) = open(t, quote);
        (, offerHash) = contractIdOf(t);
        // the serving side hands its record on
        address next = vm.addr(SERVING2_PK);
        vm.prank(SERVING);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(SERVING);
        tok.mint(next, 1_000_000 ether);
        vm.prank(next);
        tok.approve(address(logic), type(uint256).max);
        who = [next, PAYING, JUDGE_A, SERVING, SERVING_PAYOUT, FUND, STRANGER, address(logic), address(other)];
    }

    function _row(string memory name, address to, bytes memory data, uint16 want) internal {
        for (uint256 k = 0; k < 9; k++) {
            uint256 snap = vm.snapshotState();
            (bool ok,) = sendAs(who[k], to, data);
            vm.revertToStateAndDelete(snap);
            assertEq(ok, want & (1 << k) != 0, string.concat(name, " by sender ", vm.toString(k)));
        }
        rows++;
    }

    function _in(string memory name, bytes memory data, uint16 want) internal {
        _row(name, address(inst), data, want);
    }

    function _s(bytes32 h) internal view returns (bytes memory) {
        return sign(SERVING2_PK, verifier.digest(address(inst), h));
    }

    function _p(bytes32 h) internal view returns (bytes memory) {
        return sign(PAYING_PK, verifier.digest(address(inst), h));
    }

    function test_c3_safe_everyEntryByEverySender_whileTheTermRuns() public {
        bytes32 rel = keccak256(abi.encode(keccak256("Release()")));
        bytes32 ter = keccak256(abi.encode(keccak256("Terminate()")));
        _in("pay", abi.encodeCall(MiknahTerm.pay, (0)), P);
        _in("credit, nothing there", abi.encodeCall(MiknahTerm.credit, (0)), 0);
        tok.mint(address(inst), 101 ether);
        _in("credit", abi.encodeCall(MiknahTerm.credit, (0)), ALL);
        _in("fileClaim, serving, own call", fileData(0, 1, ""), S);
        _in("fileClaim, paying, own call", fileData(1, 1, ""), P);
        _in("fileClaim, serving, signed", fileData(0, 1, _s(fileHash(0, 1))), S | P);
        _in("fileClaim, serving, signed by the former key", fileData(0, 1, sign(SERVING_PK, verifier.digest(address(inst), fileHash(0, 1)))), 0);
        _in("terminate 0, own call", abi.encodeCall(MiknahTerm.terminate, (0, "")), S);
        _in("terminate 1, own call", abi.encodeCall(MiknahTerm.terminate, (1, "")), P);
        _in("terminate 2", abi.encodeCall(MiknahTerm.terminate, (2, "")), 0);
        _in("terminate 0, signed", abi.encodeCall(MiknahTerm.terminate, (0, _s(ter))), S | P);
        _in("release, empty", abi.encodeCall(MiknahTerm.release, ("", "")), 0);
        _in("release, one signed", abi.encodeCall(MiknahTerm.release, (_s(rel), "")), P);
        _in("release, the other signed", abi.encodeCall(MiknahTerm.release, ("", _p(rel))), S);
        _in("release, both signed", abi.encodeCall(MiknahTerm.release, (_s(rel), _p(rel))), S | P);
        {
            Amendment memory a = amendOf(TERMS, 1, new Item[](0), 60 ether);
            bytes32 h = verifier.hashAmendment(a);
            _in("register, empty", abi.encodeCall(MiknahTerm.register, (a, "", "")), 0);
            _in("register, one signed", abi.encodeCall(MiknahTerm.register, (a, _s(h), "")), P);
            _in("register, both signed", abi.encodeCall(MiknahTerm.register, (a, _s(h), _p(h))), ALL);
        }
        _in("sweep", abi.encodeCall(MiknahBench.sweep, (STRANGER, address(tok))), ALL);
        _in("commit", abi.encodeCall(IGaleedVenue.commit, (id, bytes32(uint256(1)))), ALL);
        _in("commit, another case", abi.encodeCall(IGaleedVenue.commit, (bytes32(uint256(1)), bytes32(uint256(1)))), 0);
        _in("advance", abi.encodeCall(IGaleedVenue.advance, (id, 0)), ALL);
        _in("setPayout, the judge's", abi.encodeCall(IGaleedVenue.setPayout, (JUDGE_A, address(1))), J);
        _in("setPayout, the former key's", abi.encodeCall(IGaleedVenue.setPayout, (SERVING, address(1))), S);
        _in("withdraw, the judge's", abi.encodeCall(IGaleedVenue.withdraw, (address(tok), JUDGE_A, address(1))), J);
        _in("resign", abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)), J);
        _in("accept, accepted already", abi.encodeCall(IGaleedVenue.accept, (id, 0)), 0);
        _in("rule, a standing seat", abi.encodeCall(IGaleedVenue.rule, (id, 0, sha256(ENTRY), 0, ENTRY, "")), 0);
        _in("engage", abi.encodeCall(IGaleedVenue.engage, (bytes32(0), new address[](0), new bytes32[](0), bytes32(0), 0, address(0))), 0);
        _in("redraw", abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0))), 0);
        _in("claimOnce", abi.encodeCall(MiknahTerm.claimOnce, (0)), 0);
        _in("advanceClaim", abi.encodeCall(MiknahTerm.advanceClaim, (0)), 0);
        _in("consent on an instance", abi.encodeCall(Miknah.consent, (SERVING, bytes32(0))), 0);
        _in("acceptFunding on an instance", abi.encodeCall(Miknah.acceptFunding, (PAYING)), 0);
        _in("take on an instance", abi.encodeCall(Miknah.take, (id, offerHash)), 0);
        _in("pull on an instance", abi.encodeCall(Miknah.pull, (PAYING, FUND, address(tok), 1)), 0);
        assertEq(rows, 36);
    }

    function test_c3_safe_everyEntryByEverySender_onTheLogicAndTheBook() public {
        address l = address(logic);
        _row("consent, the moved record", l, abi.encodeCall(Miknah.consent, (SERVING, bytes32(uint256(1)))), S);
        _row("consent, the new key's own", l, abi.encodeCall(Miknah.consent, (who[0], bytes32(uint256(1)))), S);
        _row("consent, paying", l, abi.encodeCall(Miknah.consent, (PAYING, bytes32(uint256(1)))), P);
        _row("acceptFunding", l, abi.encodeCall(Miknah.acceptFunding, (PAYING)), ALL);
        _row("take", l, abi.encodeCall(Miknah.take, (id, offerHash)), 0);
        _row("take, a fresh offer", l, abi.encodeCall(Miknah.take, (id, bytes32(uint256(7)))), 0);
        // the recorded instance is served whatever it asks: what it asks is its own code's (test_c3_bound of A2)
        _row("pull", l, abi.encodeCall(Miknah.pull, (PAYING, FUND, address(tok), 1)), OTHER);
        _row("setPayout on the logic", l, abi.encodeCall(IGaleedVenue.setPayout, (JUDGE_A, address(1))), 0);
        _row("withdraw on the logic", l, abi.encodeCall(IGaleedVenue.withdraw, (address(tok), JUDGE_A, address(1))), 0);
        _row("sweep on the logic", l, abi.encodeCall(MiknahBench.sweep, (STRANGER, address(tok))), 0);
        _row("pay on the logic", l, abi.encodeCall(MiknahTerm.pay, (0)), 0);
        _row("commit on the logic", l, abi.encodeCall(IGaleedVenue.commit, (bytes32(0), bytes32(0))), 0);
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (J1, WORD);
        // a key that handed its record on records nothing; everybody else records under its own root alone
        _row("engage on the book", address(pbook), abi.encodeCall(IPanelBook.engage, (bytes32(0), m, w, 0, type(uint64).max, address(0))), ALL & ~FORMER);
    }

    function test_c3_safe_everyEntryByEverySender_alongAClaim() public {
        mustAs(who[0], address(inst), fileData(0, 2, ""), "file");
        bytes32 set = settleHash(0, 1 ether, vm.getBlockTimestamp());
        _in("respondPay", abi.encodeCall(MiknahTerm.respondPay, (0, "")), P);
        _in("respondPay, signed", abi.encodeCall(MiknahTerm.respondPay, (0, _p(claimHash("RespondPay", 0)))), S | P);
        _in("contest", abi.encodeCall(MiknahTerm.contest, (0, "")), P);
        _in("contest, signed", abi.encodeCall(MiknahTerm.contest, (0, _p(claimHash("Contest", 0)))), S | P);
        _in("followUp, too early", abi.encodeCall(MiknahTerm.followUp, (0, "")), 0);
        _in("settle, empty", abi.encodeCall(MiknahTerm.settle, (0, 1 ether, vm.getBlockTimestamp(), "", "")), 0);
        _in("settle, one signed", abi.encodeCall(MiknahTerm.settle, (0, 1 ether, vm.getBlockTimestamp(), _s(set), "")), P);
        _in("settle, both signed", abi.encodeCall(MiknahTerm.settle, (0, 1 ether, vm.getBlockTimestamp(), _s(set), _p(set))), S | P);
        _in("advanceClaim, too early", abi.encodeCall(MiknahTerm.advanceClaim, (0)), 0);
        _in("rule, not yet disputed", abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 0, ENTRY, "")), 0);
        uint256 snap = vm.snapshotState();
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        _in("advanceClaim, run out", abi.encodeCall(MiknahTerm.advanceClaim, (0)), ALL);
        _in("advance, run out", abi.encodeCall(IGaleedVenue.advance, (id, 1)), ALL);
        _in("contest, run out", abi.encodeCall(MiknahTerm.contest, (0, "")), 0);
        vm.revertToState(snap);
        mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _in("contest twice", abi.encodeCall(MiknahTerm.contest, (0, "")), 0);
        _in("respondPay, contested", abi.encodeCall(MiknahTerm.respondPay, (0, "")), 0);
        _in("followUp", abi.encodeCall(MiknahTerm.followUp, (0, "")), S);
        mustAs(who[0], address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        _in("rule", abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), J);
        _in("rule, other bytes", abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 1, RESIGNATION, "")), 0);
        _in("resign on the claim's seat", abi.encodeCall(IGaleedVenue.resign, (id, 1, sha256(ENTRY), ENTRY)), J);
        _in("release with a claim open", abi.encodeCall(MiknahTerm.release, (_s(keccak256(abi.encode(keccak256("Release()")))), _p(keccak256(abi.encode(keccak256("Release()")))))), S);
        // the judge's own key, but through another's transaction
        bytes32 h = sha256(ENTRY);
        vm.prank(JUDGE_A, STRANGER);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.rule(id, 1, h, 1, ENTRY, "");
        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), 1, ENTRY, "")), "rule");
        vm.warp(vm.getBlockTimestamp() + 30 days);
        _in("release, not yet due", abi.encodeCall(MiknahTerm.release, ("", "")), 0);
        vm.warp(vm.getBlockTimestamp() + 1);
        _in("release, due", abi.encodeCall(MiknahTerm.release, ("", "")), ALL);
    }
}

// =====================================================================================================
// 4. Proxies and modules: what a call can write, watched slot by slot
// =====================================================================================================

contract VULNa3Doors is A3Base {
    /// Every selector of the five contracts, sixty-nine of them (tools/sel.py works them out of the signatures).
    bytes internal constant ALL =
        hex"091dc3e209aa2b130a08a9171137957f117324ee12af1cc1170082751fc33329200d2ed228079e4a31d938ac3a8ed99244f09dd84c04d1355403ae4654631bfa55929b7e5c76ca2d5cf785805ecc1bac60c216df64b965e6650c7d4868f165f06aeb81c86d390ebd6d743974706e960e71fd6893725d0b8e7d1d46be88497a1b89655e7d89be48658abc4d938f7dcfa396d0ebee9c28b1999ed554039f61f4ffa115280ca7257fd6aa30d53aad7c759bb14342d6b2131b50b3726673b39f1c58b8dc491bbcab15ecc06fad06c1daa9f0c2fb1cebc85735e7d0dc0551d185dd4ed51c1ca8dc772e94e0bb8b3be2fdcc17e3ce094de8094d0fee14b0edf57c3db5f5ae8080f7e80e98fde16127ff7885e8ffadc646";
    uint256 internal constant GUARD = 1; // the slot of `_entered`

    address[6] internal doors;
    uint256[12] internal palette;

    function setUp() public {
        setUpBase();
        (Miknah inst, bytes32 id, ContractTerms memory t, Q memory q) = openLive();
        Miknah virgin = deployProxy(namedTerms(JUDGE_A, encodeQuote(q)));
        t;
        doors = [address(logic), address(termModule), address(benchModule), address(verifier), address(virgin), address(pbook)];
        palette = [
            0, 1, 2, 0x20, 0x40, 0x60, uint256(id), uint256(uint160(PAYING)), uint256(uint160(SERVING)),
            uint256(uint160(address(tok))), uint256(uint160(address(inst))), type(uint64).max
        ];
    }

    /// Whoever calls whatever member with whatever words, directly or behind the prefix: a module and the
    /// verifier keep nothing, the logic keeps a consent or a binding of the sender's own, an instance nobody has
    /// opened keeps a sender's own payout address, the panel book a sender's own record.
    function testFuzz_c4_safe_whatEachDoorCanWrite(uint256 seed) public {
        _round(seed);
        for (uint256 s = 0; s < 65; s++) {
            assertEq(vm.load(address(termModule), bytes32(s)), 0);
            assertEq(vm.load(address(benchModule), bytes32(s)), 0);
            assertEq(vm.load(address(logic), bytes32(s)), 0, "the logic's own words are mappings and its guard");
        }
    }

    /// The watch has something to see: calls that land at every door but the term module's, and words kept at the
    /// logic and at an instance nobody has opened.
    function test_c4_safe_theWatchSees() public {
        uint256[6] memory landed;
        uint256[6] memory kept;
        for (uint256 r = 0; r < 20; r++) {
            (uint256[6] memory l, uint256[6] memory k) = _round(r);
            for (uint256 d = 0; d < 6; d++) (landed[d], kept[d]) = (landed[d] + l[d], kept[d] + k[d]);
        }
        for (uint256 d = 0; d < 6; d++) {
            emit log_named_uint(string.concat("door ", vm.toString(d), " calls that landed"), landed[d]);
            emit log_named_uint(string.concat("door ", vm.toString(d), " words kept"), kept[d]);
            if (d == 1) assertEq(landed[d], 0, "every member of the term module needs a live contract, and it is none");
            else assertGt(landed[d], 0);
        }
        assertTrue(kept[0] > 0 && kept[4] > 0, "the logic and an unopened instance");
        assertTrue(kept[1] == 0 && kept[2] == 0 && kept[3] == 0, "the modules and the verifier");
    }

    function _round(uint256 seed) internal returns (uint256[6] memory landed, uint256[6] memory kept) {
        address[4] memory from = [STRANGER, PAYING, SERVING, JUDGE_A];
        for (uint256 k = 0; k < ALL.length / 4; k++) {
            bytes4 sel;
            for (uint256 b = 0; b < 4; b++) sel |= bytes4(ALL[4 * k + b]) >> (8 * b);
            for (uint256 d = 0; d < 6; d++) {
                seed = uint256(keccak256(abi.encode(seed, k, d)));
                bytes memory data = abi.encodePacked(seed % 5 == 0 ? bytes(hex"ffffffff") : bytes(""), sel);
                for (uint256 i = 0; i < 9; i++) {
                    uint256 pick = (seed >> (8 + 8 * i)) & 0xff;
                    data = abi.encodePacked(data, pick < 240 ? palette[pick % 12] : uint256(keccak256(abi.encode(seed, i))));
                }
                vm.record();
                vm.prank(from[(seed >> 3) % 4]);
                (bool ok,) = doors[d].call{gas: 3_000_000}(data);
                if (ok) {
                    landed[d]++;
                    kept[d] += _watch(d, sel);
                }
            }
        }
    }

    function _watch(uint256 d, bytes4 sel) internal returns (uint256 n) {
        (, bytes32[] memory w) = vm.accesses(doors[d]);
        for (uint256 i = 0; i < w.length; i++) {
            if (uint256(w[i]) == GUARD) {
                assertEq(vm.load(doors[d], w[i]), 0, "a guard left shut");
                continue;
            }
            bool own;
            if (d == 0) own = sel == Miknah.consent.selector || sel == Miknah.acceptFunding.selector;
            if (d == 4) own = sel == Miknah.setPayout.selector || sel == Miknah.withdraw.selector;
            if (d == 5) own = sel == IPanelBook.engage.selector;
            n++;
            assertTrue(own, string.concat("door ", vm.toString(d), " wrote for ", vm.toString(abi.encodePacked(sel))));
        }
    }
}

interface IPanelBook {
    function engage(bytes32, address[] calldata, bytes32[] calldata, bytes32, uint64, address) external;
}

// =====================================================================================================
// 8. Signatures: every message in every slot
// =====================================================================================================

contract VULNa3Signatures is A3Base {
    Miknah internal inst;
    Miknah internal twin;
    bytes32 internal id;
    ContractTerms internal fresh;
    bytes internal quote;
    uint256 internal start;
    Amendment internal link;

    uint256 internal constant N = 10;

    function setUp() public {
        setUpBase();
        fundBoth();
        quote = encodeQuote(defaultQuote(true));
        (inst, id) = open(namedTerms(JUDGE_A, quote), quote);
        (twin,) = open(namedTerms(JUDGE_A, quote), quote);
        fresh = namedTerms(JUDGE_A, quote);
        deployProxy(fresh);
        Amendment memory a = amendOf(TERMS, 1, new Item[](0), 60 ether);
        (link.prev, link.seq, link.depositPeriods, link.bond, link.notice, link.amendmentHash) =
            (a.prev, a.seq, a.depositPeriods, a.bond, a.notice, a.amendmentHash);
        start = vm.snapshotState();
    }

    function _to(uint256 stage) internal {
        vm.revertToState(start);
        if (stage > 0) mustAs(SERVING, address(inst), fileData(0, 1, ""), "file");
        if (stage > 1) mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
    }

    /// The message slot `f` asks for: its struct hash and the contract of its domain.
    function _message(uint256 f) internal view returns (bytes32 h, address domain) {
        domain = address(inst);
        if (f == 0) h = fileHash(0, 1);
        if (f == 1) h = claimHash("RespondPay", 0);
        if (f == 2) h = claimHash("Contest", 0);
        if (f == 3) h = claimHash("FollowUp", 0);
        if (f == 4) h = settleHash(0, 1 ether, 1_900_000_000);
        if (f == 5) h = keccak256(abi.encode(keccak256("Terminate()")));
        if (f == 6) h = keccak256(abi.encode(keccak256("Release()")));
        if (f == 7) h = verifier.hashAmendment(link);
        if (f == 8) (, h) = contractIdOf(fresh);
        if (f == 9) (h,) = contractIdOf(fresh);
        if (f == 8) domain = address(logic);
        if (f == 9) domain = instanceOf(fresh);
    }

    /// Slot `f` filled with `sig`, sent by the side whose signature it is not (or by a stranger where anyone may).
    function _try(uint256 f, bytes memory sig) internal returns (bool ok) {
        _to(f == 1 || f == 2 || f == 4 ? 1 : (f == 3 ? 2 : 0));
        address from = f == 1 || f == 2 ? SERVING : PAYING;
        bytes memory data;
        address to = address(inst);
        if (f == 0) data = fileData(0, 1, sig);
        if (f == 1) data = abi.encodeCall(MiknahTerm.respondPay, (0, sig));
        if (f == 2) data = abi.encodeCall(MiknahTerm.contest, (0, sig));
        if (f == 3) data = abi.encodeCall(MiknahTerm.followUp, (0, sig));
        if (f == 4) data = abi.encodeCall(MiknahTerm.settle, (0, 1 ether, 1_900_000_000, sig, ""));
        if (f == 5) data = abi.encodeCall(MiknahTerm.terminate, (0, sig));
        if (f == 6) data = abi.encodeCall(MiknahTerm.release, (sig, ""));
        if (f == 7) data = abi.encodeCall(MiknahTerm.register, (link, sig, ""));
        if (f == 8) (data, to) = (abi.encodeCall(Miknah.init, (fresh, quote, sig, "", new address[](0), new bytes32[](0))), instanceOf(fresh));
        if (f == 9) {
            (data, to, from) = (
                abi.encodeCall(Miknah.init, (fresh, quote, servingSig(fresh), sig, new address[](0), new bytes32[](0))),
                instanceOf(fresh),
                STRANGER
            );
        }
        (ok,) = sendAs(from, to, data);
    }

    function _pk(uint256 f) internal pure returns (uint256) {
        return f == 1 || f == 2 || f == 9 ? PAYING_PK : SERVING_PK;
    }

    /// Ten slots, ten messages: a signature passes in the slot of its own message and in no other, and there only
    /// by its own key, under its own contract's domain, on its own chain.
    function test_c8_safe_everyMessageInEverySlot() public {
        for (uint256 f = 0; f < N; f++) {
            for (uint256 m = 0; m < N; m++) {
                _to(0);
                (bytes32 h, address domain) = _message(m);
                assertEq(_try(f, sign(_pk(f), verifier.digest(domain, h))), f == m, string.concat(vm.toString(f), " with ", vm.toString(m)));
            }
        }
    }

    function test_c8_safe_theRightMessageUnderAnotherKeyDomainOrChain() public {
        for (uint256 f = 0; f < N; f++) {
            _to(0);
            (bytes32 h, address domain) = _message(f);
            assertTrue(_try(f, sign(_pk(f), verifier.digest(domain, h))), "the control");
            assertFalse(_try(f, sign(_pk(f) == PAYING_PK ? SERVING_PK : PAYING_PK, verifier.digest(domain, h))), "the other side's key");
            assertFalse(_try(f, sign(_pk(f), verifier.digest(address(twin), h))), "a twin contract's domain");
            assertFalse(_try(f, sign(_pk(f), verifier.digest(domain == address(logic) ? address(inst) : address(logic), h))), "the logic's for the instance's");
            assertFalse(_try(f, sign(_pk(f), verifier.digest(address(verifier), h))), "the verifier's domain");
            _to(0);
            vm.chainId(11155111);
            bytes memory abroad = sign(_pk(f), verifier.digest(domain, h));
            vm.chainId(31337);
            assertFalse(_try(f, abroad), "another chain's");
        }
    }

    /// The same terms on two chains are two contracts at one address: each opens under that chain's signatures
    /// alone, one record on each chain, and a signature of the one is refused on the other.
    function test_c8_safe_oneContractOnTwoChains() public {
        _to(0);
        address at = instanceOf(fresh);
        vm.chainId(1);
        (bytes memory s1, bytes memory p1) = (servingSig(fresh), payingSig(fresh));
        vm.chainId(11155111);
        assertEq(instanceOf(fresh), at, "one address");
        (bytes memory s2, bytes memory p2) = (servingSig(fresh), payingSig(fresh));
        bytes4 badS = MiknahVerifier.BadServingSig.selector;
        bytes4 badP = MiknahVerifier.BadPayingSig.selector;
        vm.expectRevert(badS);
        Miknah(at).init(fresh, quote, s1, p1, new address[](0), new bytes32[](0));
        vm.expectRevert(badP);
        Miknah(at).init(fresh, quote, s2, p1, new address[](0), new bytes32[](0));
        uint256 clean = vm.snapshotState();
        Miknah(at).init(fresh, quote, s2, p2, new address[](0), new bytes32[](0));
        vm.revertToState(clean);
        vm.chainId(1);
        vm.expectRevert(badS);
        Miknah(at).init(fresh, quote, s2, p2, new address[](0), new bytes32[](0));
        Miknah(at).init(fresh, quote, s1, p1, new address[](0), new bytes32[](0));
        // a chain that takes another id in the middle of a contract's life: the signatures made for the old id stop
        (bytes32 fid,) = contractIdOf(fresh);
        bytes memory old = sign(SERVING_PK, verifier.digest(at, fileHash(0, 1)));
        vm.chainId(999);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.BadConsent.selector);
        MiknahTerm(at).fileClaim(list1(0), list1(1), slot1(old));
        mustAs(PAYING, at, fileData(0, 1, sign(SERVING_PK, verifier.digest(at, fileHash(0, 1)))), "under the new id");
        assertEq(Miknah(at).seatOf(fid, 1).judge, JUDGE_A);
    }
}

// =====================================================================================================
// 6. Tokens: both sides over one address
// =====================================================================================================

contract VULNa3OneFund is A3Base {
    address internal constant F = address(0xF00D);
    address internal constant JP = address(0x10D6E0);

    function setUp() public {
        setUpBase();
        tok.mint(F, 1_000_000 ether);
        vm.startPrank(F);
        tok.approve(address(logic), type(uint256).max);
        logic.acceptFunding(SERVING);
        logic.acceptFunding(PAYING);
        vm.stopPrank();
    }

    /// One address as both funds and the payout: whichever way the contract runs, every credit lands on it once,
    /// the ledger closes, and only the judge's fees are gone from it.
    function testFuzz_c6_safe_oneAddressAtEveryEnd(uint8 path, uint8 rowBy, uint96 bond_, uint96 extra, bool advance_, uint8 rung_) public {
        Q memory q = defaultQuote(path % 6 != 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingFund, t.offer.servingPayout, t.payingFund) = (F, F, F);
        (t.offer.bond, t.offer.depositExtra) = (bound(bond_, 1, 100 ether), int256(bound(extra, 0, 100 ether)));
        (t.offer.servingRowBy, t.offer.inAdvance) = (rowBy % 2, advance_);
        (Miknah inst, bytes32 id) = open(t, quote);
        assertEq(tok.balanceOf(address(inst)), heldBy(inst));
        rung_ = 1 + rung_ % 2;
        path %= 6;
        if (path == 0) {
            mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)), "decline");
            assertEq(bench(inst).status().terminal, 2);
            assertEq(tok.balanceOf(F), 1_000_000 ether, "a void contract cost nobody a unit");
        } else {
            mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)), "pay");
            if (path == 1) {
                Item[] memory items = new Item[](2);
                items[0] = Item(-40 ether, 1, 0, 0);
                items[1] = Item(-3 ether, 0, 0, uint64(vm.getBlockTimestamp() + 9 days));
                Amendment memory a = amendOf(TERMS, 1, items, t.offer.bond / 2 + 1);
                bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
                MiknahTerm(address(inst)).register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
                assertEq(inst.owed(F, address(tok)), 0, "both nets and the payout in one push each");
                vm.warp(vm.getBlockTimestamp() + 9 days);
                MiknahTerm(address(inst)).claimOnce(0);
            } else {
                mustAs(SERVING, address(inst), fileData(0, rung_, ""), "file");
                if (path == 2) mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.respondPay, (0, "")), "answer");
                if (path == 3 || path == 4) {
                    mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
                    mustAs(SERVING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
                    if (path == 3) {
                        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.rule, (id, 1, sha256(ENTRY), rung_, ENTRY, "")), "rule");
                    } else {
                        mustAs(JUDGE_A, address(inst), abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)), "leave");
                        MiknahTerm(address(inst)).advanceClaim(0);
                    }
                }
                if (path == 5) {
                    vm.warp(vm.getBlockTimestamp() + 7 days + 1);
                    MiknahTerm(address(inst)).advanceClaim(0);
                }
            }
            bytes32 r = verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
            mustAs(PAYING, address(inst), abi.encodeCall(MiknahTerm.release, (sign(SERVING_PK, r), "")), "release");
        }
        judgeCall();
        inst.setPayout(JUDGE_A, JP);
        MiknahBench(address(inst)).sweep(JUDGE_A, address(tok));
        assertEq(tok.balanceOf(address(inst)), 0, "empty");
        assertEq(heldBy(inst), 0, "and closed");
        (,, uint256 seats) = bench(inst).paidOut();
        assertEq(tok.balanceOf(JP), seats);
        assertEq(tok.balanceOf(F), 1_000_000 ether - seats, "the judge's fees and nothing else");
    }
}
