// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

contract Feed {
    int256 internal price;
    uint8 public decimals;

    constructor(int256 p, uint8 d) {
        (price, decimals) = (p, d);
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, price, block.timestamp, block.timestamp, 1);
    }
}

contract Unit {
    uint8 public decimals;

    constructor(uint8 d) {
        decimals = d;
    }
}

/// A token whose fee is laid on the sender beside the sum: what is sent arrives whole, and the sender is debited more.
contract FeeOnTheSender {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;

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

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        require(allowance[from][msg.sender] >= v, "allowance");
        _move(from, to, v);
        return true;
    }

    function _move(address from, address to, uint256 v) internal {
        require(balanceOf[from] >= v + v / 100, "balance");
        balanceOf[from] -= v + v / 100;
        balanceOf[to] += v;
    }
}

/// SEC, round A3: sentences of the standard's document read against the bytes, where no test stood beside them.
contract SECa3Doc is MiknahBase {
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    bytes internal constant NONE = "";
    bytes32 internal EH;
    bytes32 internal RH;
    Miknah internal inst;
    bytes32 internal id;
    ContractTerms internal T;

    function setUp() public {
        setUpBase();
        (EH, RH) = (sha256(ENTRY), sha256(RESIGNATION));
        fundBoth();
    }

    function _warp(uint256 dt) internal {
        vm.warp(vm.getBlockTimestamp() + dt);
    }

    /// The instance's logs since the last reading, spelled by the first letters of `KEYS`.
    function _spell() internal returns (string memory s) {
        Vm.Log[] memory l = vm.getRecordedLogs();
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].emitter != address(inst)) continue;
            s = string.concat(s, bytes(s).length == 0 ? "" : " ", _name(l[i].topics[0]));
        }
    }

    function _name(bytes32 t) internal pure returns (string memory) {
        if (t == IGaleedVenue.Seated.selector) return "Seated";
        if (t == IGaleedVenue.Committed.selector) return "Committed";
        if (t == IGaleedVenue.Anchored.selector) return "Anchored";
        if (t == MiknahStore.Opened.selector) return "Opened";
        if (t == MiknahStore.Priced.selector) return "Priced";
        if (t == MiknahStore.Activated.selector) return "Activated";
        if (t == MiknahStore.PeriodPaid.selector) return "PeriodPaid";
        if (t == MiknahStore.StandbySettled.selector) return "StandbySettled";
        if (t == MiknahStore.Registered.selector) return "Registered";
        if (t == MiknahStore.OnceCredited.selector) return "OnceCredited";
        if (t == MiknahStore.Noticed.selector) return "Noticed";
        if (t == MiknahStore.TermStopped.selector) return "TermStopped";
        if (t == MiknahStore.ClaimFiled.selector) return "ClaimFiled";
        if (t == MiknahStore.ClaimContested.selector) return "ClaimContested";
        if (t == MiknahStore.ClaimFollowedUp.selector) return "ClaimFollowedUp";
        if (t == MiknahStore.ClaimEnded.selector) return "ClaimEnded";
        if (t == MiknahStore.OverduePaid.selector) return "OverduePaid";
        if (t == MiknahStore.JudgeLeft.selector) return "JudgeLeft";
        if (t == MiknahStore.NoJudge.selector) return "NoJudge";
        if (t == MiknahStore.Closed.selector) return "Closed";
        if (t == MiknahStore.Swept.selector) return "Swept";
        return "?";
    }

    function _file(address by, uint8 ty_, uint8 ru_) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        (ty[0], ru[0]) = (ty_, ru_);
        vm.prank(by);
        term(inst).fileClaim(ty, ru, new bytes[](1));
    }

    /// s11's table on the named track, each call beside the logs it gives, in their order.
    function test_a3_s11_whatEachCallEmits() public {
        Q memory q = defaultQuote(true);
        q.feeUnit = address(new Unit(6));
        q.feedUnit = address(new Feed(1e8, 8));
        q.maxStale = 1 hours;
        (q.feeMin, q.feeMax) = (5e6, 500e6);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        vm.recordLogs();
        inst.init(t, quote, a, b, new address[](0), new bytes32[](0));
        assertEq(_spell(), "Priced Opened Seated Activated", "init");
        vm.prank(STRANGER);
        inst.commit(id, WORD);
        assertEq(_spell(), "Committed", "commit");
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(_spell(), "PeriodPaid Swept", "pay");
        Amendment memory m;
        (m.prev, m.seq, m.depositPeriods, m.bond, m.notice, m.amendmentHash) = (t.offer.termsHash, 1, 2, 40 ether, 1, keccak256("link"));
        m.items = new Item[](1);
        m.items[0] = Item(9 ether, 0, 0, uint64(vm.getBlockTimestamp() + 90 days));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(m));
        term(inst).register(m, sign(SERVING_PK, d), sign(PAYING_PK, d));
        // both sides' escrow came down: the bond's difference goes back; the deposit's, less the bonus, too
        assertEq(_spell(), "Registered Swept Swept", "register");
        _warp(PERIOD);
        tok.mint(address(inst), 101 ether);
        term(inst).credit(1);
        assertEq(_spell(), "StandbySettled PeriodPaid Swept", "credit");
        vm.prank(PAYING);
        term(inst).terminate(1, NONE);
        assertEq(_spell(), "Noticed", "terminate");
        _warp(PERIOD);
        _file(SERVING, 0, 1);
        assertEq(_spell(), "StandbySettled TermStopped ClaimFiled Seated", "fileClaim");
        _file(PAYING, 1, 2);
        assertEq(_spell(), "ClaimFiled Seated", "fileClaim, the term stopped");
        vm.prank(PAYING);
        term(inst).contest(0, NONE);
        assertEq(_spell(), "ClaimContested", "contest");
        vm.prank(SERVING);
        term(inst).followUp(0, NONE);
        assertEq(_spell(), "ClaimFollowedUp", "followUp");
        judgeCall();
        inst.rule(id, 1, EH, 1, ENTRY, NONE);
        assertEq(_spell(), "Anchored ClaimEnded Swept", "rule");
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        assertEq(_spell(), "Anchored JudgeLeft NoJudge", "resign");
        vm.prank(SERVING);
        term(inst).contest(1, NONE);
        assertEq(_spell(), "ClaimEnded", "contest, no judge: the default rung, which is 0");
        _warp(31 days);
        term(inst).release(NONE, NONE);
        assertEq(_spell(), "Closed Swept Swept Swept", "release");
        _warp(60 days);
        term(inst).claimOnce(0);
        assertEq(_spell(), "OnceCredited Swept", "claimOnce");
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, address(0xFEE));
        assertEq(_spell(), "Swept", "withdraw");
        assertEq(tok.balanceOf(address(inst)), 0);
    }

    /// s4: the panel book keeps what a guild hands in, a repeat and a zero address and a party among the members,
    /// and compares no member with another; the pool is where `init` leaves them out.
    function test_a3_s4_theBookKeepsMembersAsHandedIn_thePoolCompares() public {
        address[] memory m = new address[](5);
        bytes32[] memory w = new bytes32[](5);
        (m[0], m[1], m[2], m[3], m[4]) = (address(0xA1), address(0xA1), address(0), PAYING, address(0xA2));
        for (uint256 i = 0; i < 5; i++) w[i] = WORD;
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(key, m, w, WORD, uint64(vm.getBlockTimestamp() + 1 days), address(0));
        (bytes32 h,,,,,) = pbook.panelAt(GUILD, key, 0);
        assertEq(h, keccak256(abi.encode(m, w)), "as handed in");
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        (,,, uint256 size,) = MiknahBench(address(inst)).panel();
        assertEq(size, 2, "the pool holds the two judges, once each");
    }

    /// s5: `FeeOverflow` answers a power of ten past 256 bits only where some amount is to be converted; a quote by
    /// reference whose four amounts are all zero is priced without the product and opens.
    function test_a3_s5_aQuoteOfFourZeroAmounts_convertsNothing() public {
        Q memory q = defaultQuote(true);
        q.feeUnit = address(new Unit(0));
        q.feedToken = address(new Feed(1, 36));
        q.feedUnit = address(new Feed(1e30, 0));
        q.maxStale = 1 hours;
        (q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (0, 0, 0, 0);
        // 1e30 x 10^(36 + 18 - 0 - 0) = 1e84 passes 2^256 - 1
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (inst,) = open(t, quote);
        assertTrue(logic.opened(address(inst)), "opened");
        q.feeFixed = 1;
        quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        inst = deployProxy(t);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        vm.expectRevert(MiknahStore.FeeOverflow.selector);
        inst.init(t, quote, a, b, new address[](0), new bytes32[](0));
    }

    /// s6, s8, s10 at their seconds: the last second of each window belongs to the party, the next to anyone's
    /// clock, and no second to both or to neither.
    function test_a3_s8_theSecondsOfTheWindows() public {
        (inst, id,,) = openLive();
        _file(PAYING, 1, 2);
        uint256 by = MiknahBench(address(inst)).claimOf(0).respondBy;
        vm.warp(by);
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).advanceClaim(0);
        uint256 snap = vm.snapshotState();
        vm.prank(SERVING);
        term(inst).contest(0, NONE);
        assertTrue(vm.revertToState(snap));
        vm.warp(by + 1);
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        term(inst).contest(0, NONE);
        term(inst).advanceClaim(0);
        // the other type's window, to the second, and the release from the next on
        uint256 stop = MiknahBench(address(inst)).status().tStop;
        vm.warp(stop + 30 days);
        vm.prank(STRANGER);
        vm.expectRevert(MiknahStore.NotParty.selector);
        term(inst).release(NONE, NONE);
        snap = vm.snapshotState();
        _file(SERVING, 0, 1);
        assertTrue(vm.revertToState(snap));
        vm.warp(stop + 30 days + 1);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        ru[0] = 1;
        vm.prank(SERVING);
        vm.expectRevert(MiknahStore.WindowClosed.selector);
        term(inst).fileClaim(ty, ru, new bytes[](1));
        vm.prank(STRANGER);
        term(inst).release(NONE, NONE);
        assertEq(uint256(MiknahBench(address(inst)).status().phase), 3);
    }

    /// s2 says a token that takes a fee on transfer is refused at every pull. That is so of a fee taken out of the
    /// sum. One laid on the sender beside it lets every pull through, for the whole sum arrives, and each push
    /// then costs the instance more than the ledger writes off: the last to be paid finds less than it is owed.
    /// The token is the two sides' own choice and the judge's quote names it; the sentence is what is too wide.
    function test_a3_s2_aFeeLaidOnTheSender_passesThePulls() public {
        FeeOnTheSender f = new FeeOnTheSender();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            f.mint(who[i], 1_000_000 ether);
            vm.prank(who[i]);
            f.approve(address(logic), type(uint256).max);
        }
        Q memory q = defaultQuote(true);
        q.token = address(f);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(f);
        (inst, id) = open(t, quote);
        assertEq(f.balanceOf(address(inst)), _held(), "every pull is taken, the whole sum having arrived");
        for (uint64 n = 0; n < 3; n++) {
            vm.prank(PAYING);
            term(inst).pay(n);
            _warp(PERIOD);
        }
        // three pushes of 100, each debited 101
        assertEq(_held() - f.balanceOf(address(inst)), 3 ether, "the ledger stands above the balance");
        bytes32 h = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        bytes memory b = sign(PAYING_PK, h);
        vm.prank(SERVING);
        term(inst).release(NONE, b);
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        assertGt(e.unpaid, f.balanceOf(address(inst)), "someone is owed what is no longer there");
    }

    function _held() internal view returns (uint256) {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// s7: a link's one-time sum whose latest `at` is this very second is credited at once and held by nobody.
    function test_a3_s7_aOneTimeSumAtThisSecond_isCreditedAtOnce() public {
        (inst, id,,) = openLive();
        (bytes32 prev,,,,) = MiknahBench(address(inst)).head();
        Amendment memory m;
        (m.prev, m.seq, m.depositPeriods, m.bond, m.notice, m.amendmentHash) = (prev, 1, 3, 50 ether, 1, keccak256("link"));
        m.items = new Item[](1);
        m.items[0] = Item(7 ether, 0, 0, uint64(vm.getBlockTimestamp()));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(m));
        uint256 before = tok.balanceOf(SERVING_PAYOUT);
        term(inst).register(m, sign(SERVING_PK, d), sign(PAYING_PK, d));
        (,, MiknahStore.Once[] memory once) = MiknahBench(address(inst)).items();
        assertEq(once.length, 0, "nothing held");
        assertEq(tok.balanceOf(SERVING_PAYOUT) - before, 7 ether, "paid in the same call");
    }
}
