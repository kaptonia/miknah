// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// The adversary's own settlement token: inside its `transferFrom` it runs the calls armed for it.
contract HookTokenA3 {
    mapping(address => uint256) public balanceOf;
    uint8 public decimals = 18;
    address[] internal to_;
    bytes[] internal data_;
    bool[] public oks;
    bytes[] internal rets_;

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function arm(address to, bytes calldata data) external {
        to_.push(to);
        data_.push(data);
    }

    function ret(uint256 i) external view returns (bytes memory) {
        return rets_[i];
    }

    function ran() external view returns (uint256) {
        return oks.length;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        balanceOf[f] -= v;
        balanceOf[to] += v;
        for (uint256 i = oks.length; i < to_.length; i++) {
            (bool ok, bytes memory r) = to_[i].call(data_[i]);
            oks.push(ok);
            rets_.push(r);
        }
        return true;
    }
}

/// ADV seat, round A3 (bytes `proxyCodeHash` 0x65935960...fcee).
contract AdvA3 is MiknahBase {
    uint256 internal constant FOE_S = 0xF0E5;
    uint256 internal constant FOE_P = 0xF0E9;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant STRANGER = address(0x57A6);

    function setUp() public {
        setUpBase();
    }

    // ------------------------------------------------------------------ helpers

    function _bn(Miknah i) internal pure returns (MiknahBench) {
        return MiknahBench(address(i));
    }

    function _sel(bytes memory r) internal pure returns (bytes4 s) {
        if (r.length < 4) return bytes4(0);
        assembly {
            s := mload(add(r, 32))
        }
    }

    function _file(uint8 ct, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory r = new uint8[](1);
        (ty[0], r[0]) = (ct, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, r, new bytes[](1)));
    }

    function _as(address who, address to, bytes memory data) internal returns (bool ok, bytes memory r) {
        vm.prank(who, who);
        (ok, r) = to.call(data);
    }

    function _must(address who, address to, bytes memory data) internal {
        (bool ok, bytes memory r) = _as(who, to, data);
        if (!ok) console2.logBytes(r);
        require(ok, "act");
    }

    /// Everything an instance reports and every balance around it, in one word.
    function _image(Miknah i, address[4] memory who) internal view returns (bytes32 h) {
        h = keccak256(abi.encode(_bn(i).status(), _bn(i).escrow(), tok.balanceOf(address(i))));
        for (uint256 k = 0; k < 4; k++) {
            (, uint256 c) = i.accountOf(who[k], address(tok));
            h = keccak256(abi.encode(h, tok.balanceOf(who[k]), i.owed(who[k], address(tok)), c));
        }
    }

    /// The adversary's real contract, both sides its own, on its own token.
    function _foeContract(HookTokenA3 ht) internal returns (Miknah inst) {
        Q memory q = defaultQuote(true);
        q.token = address(ht);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (address s, address p) = (vm.addr(FOE_S), vm.addr(FOE_P));
        (t.offer.servingKey, t.offer.servingFund, t.offer.servingPayout) = (s, s, s);
        (t.payingKey, t.payingFund) = (p, p);
        t.offer.token = address(ht);
        ht.mint(s, 1_000_000 ether);
        ht.mint(p, 1_000_000 ether);
        inst = deployProxy(t);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        inst.init(
            t,
            quote,
            sign(FOE_S, verifier.digest(address(logic), oh)),
            sign(FOE_P, verifier.digest(address(inst), cid)),
            new address[](0),
            new bytes32[](0)
        );
        require(logic.opened(address(inst)), "a real instance");
    }

    // ==================================================================
    // Script 1: a real contract as a weapon. The adversary's instance pulls its own token, whose hook runs while
    // the logic's guard and the adversary's instance are held, and there makes every call anyone may make on a
    // stranger's contract. Each act that pulls nothing ends as it would outside; each that pulls is refused whole
    // and is made afterwards as if nothing had been tried.
    // ==================================================================

    struct Held {
        Miknah b; // the strangers' contract
        bytes32 bid;
        address[4] who;
        bytes[] acts;
        bool[] pulls;
    }

    function _strangers() internal returns (Held memory h) {
        ContractTerms memory t;
        (h.b, h.bid, t,) = openLive();
        h.who = [SERVING_PAYOUT, PAYING, SERVING, JUDGE_A];
        address b = address(h.b);
        // a link both sides signed, in anyone's hands
        Amendment memory a;
        a.prev = t.offer.termsHash;
        a.seq = 1;
        a.items = new Item[](1);
        a.items[0] = Item(10 ether, 0, 0, uint64(vm.getBlockTimestamp() + 1 days));
        a.depositPeriods = 4;
        a.bond = 60 ether;
        a.notice = 1;
        a.amendmentHash = keccak256("link");
        bytes32 d = verifier.digest(b, verifier.hashAmendment(a));
        bytes memory link = abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d)));
        // a period's dues lie in the instance beyond the ledger
        tok.mint(b, 101 ether);
        h.acts = new bytes[](6);
        h.pulls = new bool[](6);
        h.acts[0] = abi.encodeCall(MiknahTerm.credit, (0));
        h.acts[1] = link;
        h.pulls[1] = true;
        h.acts[2] = abi.encodeCall(Miknah.sweep, (SERVING_PAYOUT, address(tok)));
        h.acts[3] = abi.encodeCall(Miknah.commit, (h.bid, bytes32(uint256(7))));
        h.acts[4] = abi.encodeCall(Miknah.advance, (h.bid, 0));
        h.acts[5] = abi.encodeCall(Miknah.accept, (h.bid, 0));
    }

    function _inside(HookTokenA3 ht, Miknah foe, Held memory h, uint256 i) internal {
        uint256 snap = vm.snapshotState();
        (bool okOut, bytes memory rOut) = address(h.b).call(h.acts[i]);
        bytes32 outside = _image(h.b, h.who);
        vm.revertToState(snap);
        bytes32 before = _image(h.b, h.who);
        ht.arm(address(h.b), h.acts[i]);
        _must(vm.addr(FOE_P), address(foe), abi.encodeCall(MiknahTerm.pay, (0)));
        assertEq(ht.ran(), 1, "the hook ran");
        if (h.pulls[i]) {
            assertTrue(okOut, "outside, the link goes in");
            assertFalse(ht.oks(0));
            assertEq(_sel(ht.ret(0)), MiknahStore.Reentered.selector, "the logic's guard");
            assertEq(_image(h.b, h.who), before, "a refused act leaves nothing");
            (bool again,) = address(h.b).call(h.acts[i]);
            assertTrue(again, "and is made afterwards");
        } else {
            assertEq(ht.oks(0), okOut, "the same fate");
            if (!okOut) assertEq(ht.ret(0), rOut, "for the same reason");
        }
        assertEq(_image(h.b, h.who), outside, "the same state as outside");
        vm.revertToStateAndDelete(snap);
    }

    function test_W1_theLogicsGuardInTheAdversarysHand() public {
        Held memory h = _strangers();
        HookTokenA3 ht = new HookTokenA3();
        Miknah foe = _foeContract(ht);
        for (uint256 i = 0; i < h.acts.length; i++) _inside(ht, foe, h, i);
    }

    /// The same from inside the adversary's pull while a claim of the strangers' contract is past its window, and
    /// while that contract is due for release: acts with a push to the strangers' own ends.
    function test_W1b_claimsAndReleaseUnderTheGuard() public {
        Held memory h = _strangers();
        HookTokenA3 ht = new HookTokenA3();
        Miknah foe = _foeContract(ht);
        _must(SERVING, address(h.b), _file(0, 1));
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        h.acts[1] = abi.encodeCall(MiknahTerm.advanceClaim, (0));
        h.pulls[1] = false;
        h.acts[4] = abi.encodeCall(Miknah.advance, (h.bid, 1));
        _inside(ht, foe, h, 1);
        _inside(ht, foe, h, 4);
        term(h.b).advanceClaim(0);
        vm.warp(vm.getBlockTimestamp() + 40 days);
        h.acts[1] = abi.encodeCall(MiknahTerm.release, ("", ""));
        _inside(ht, foe, h, 1);
        assertEq(_bn(h.b).status().phase, 2);
    }

    // ==================================================================
    // Script 6: what a real instance can make a desk read. One hand is both sides and names a guild it has nothing
    // to do with, by that guild's own panel and covenant word, under quote bytes of its own making: consent
    // carried, no fee, a ruling window of zero. Every member of the pool is seated, disputed and lapsed.
    // The seats' `quoteHash` is the one word that gives it away.
    // ==================================================================

    function test_D1_aQuoteNobodyPublishedLapsesAWholePool() public {
        uint256 n = 12;
        address[] memory members = new address[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) (members[i], words[i]) = (vm.addr(0x9100 + i), WORD);
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, keccak256("roster"), uint64(vm.getBlockTimestamp() + 365 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes32 published = keccak256(encodeQuote(defaultQuote(false)));
        // the adversary's own quote bytes, on the guild's token
        Q memory q;
        q.token = address(tok);
        q.autoAccept = true;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        (address s, address p) = (vm.addr(FOE_S), vm.addr(FOE_P));
        (t.offer.servingKey, t.offer.servingFund, t.offer.servingPayout) = (s, s, s);
        (t.payingKey, t.payingFund) = (p, p);
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond) = (1, 1, 0);
        tok.mint(p, 1);
        vm.prank(p);
        tok.approve(address(logic), 1);
        Miknah inst = deployProxy(t);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        bytes memory ss = sign(FOE_S, verifier.digest(address(logic), oh));
        bytes memory sp = sign(FOE_P, verifier.digest(address(inst), cid));
        uint256 g0 = gasleft();
        inst.init(t, quote, ss, sp, members, words);
        _roll();
        inst.redraw(members, words);
        _must(s, address(inst), _file(0, 1));
        _must(p, address(inst), abi.encodeCall(MiknahTerm.contest, (0, "")));
        _must(s, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, "")));
        uint64 seat = 1;
        for (uint256 i = 0; i < n; i++) {
            _roll();
            inst.advance(cid, seat);
            IGaleedVenue.Seat memory v = inst.seatOf(cid, seat);
            assertEq(v.state, 4, "lapsed: the judge's own silence, says the seat");
            assertTrue(v.accepted != 0, "consent carried, says the seat");
            assertEq(v.amanahHash, WORD, "the guild's own word");
            assertTrue(v.quoteHash != published, "and a quote no guild published");
            _roll();
            if (i + 1 < n) inst.redraw(members, words);
            seat += 2;
        }
        inst.redraw(members, words);
        assertTrue(_bn(inst).status().noJudge, "the pool is spent");
        term(inst).advanceClaim(0);
        uint256 used = g0 - gasleft();
        console2.log("judges lapsed", n);
        console2.log("execution gas, all of it", used);
        assertEq(tok.balanceOf(s) + tok.balanceOf(p) + tok.balanceOf(address(inst)), 1, "the stake is one unit, still the adversary's");
    }

    /// A claim's seat reports the demand, which nothing bounds at the filing: a real instance holding one unit of the
    /// token reports a case of 2^256 - 1. What a ruling can move is `outcomeOf`'s answer and no more.
    function test_D2_aSeatsAmountIsTheDemandAndNotTheStake() public {
        Q memory q = defaultQuote(true);
        (q.feeBps, q.feeMin, q.feeMax, q.feeFixed) = (0, 0, 0, 0);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond) = (1, 1, 0);
        t.offer.claimTypes[0].ladder[2].fixed_ = type(uint256).max;
        fundBoth();
        (Miknah inst, bytes32 cid) = open(t, quote);
        assertEq(tok.balanceOf(address(inst)), 1, "the whole stake");
        _must(SERVING, address(inst), _file(0, 2));
        assertEq(inst.seatOf(cid, 1).amount, type(uint256).max, "what the seat reports");
        IGaleedVenue.Outcome memory o = inst.outcomeOf(cid, 1, 2, "");
        assertEq(o.shares[0], 1, "what the ruling moves");
        assertEq(o.rulingFee, 0);
    }

    function _roll() internal {
        vm.roll(vm.getBlockNumber() + 1);
        vm.warp(vm.getBlockTimestamp() + 12);
    }

    // ==================================================================
    // Script 5: two chains. One and the same contract, the same address and case on both. Every word both sides
    // gave on chain 1 is tried on chain 11155111, and every word for that chain is good there.
    // ==================================================================

    struct Words {
        bytes[] data;
        address[] from;
    }

    function _dg(address inst, bytes32 h) internal view returns (bytes32) {
        return verifier.digest(inst, h);
    }

    /// Each act with the other side's word as a signature, or both.
    function _words(address inst, bytes32 terms_) internal view returns (Words memory w) {
        w.data = new bytes[](7);
        w.from = new address[](7);
        Amendment memory a;
        a.prev = terms_;
        a.seq = 1;
        a.items = new Item[](1);
        a.items[0] = Item(5 ether, 1, 0, 0);
        a.depositPeriods = 3;
        a.bond = 50 ether;
        a.notice = 1;
        a.amendmentHash = keccak256("link");
        bytes32 d = _dg(inst, verifier.hashAmendment(a));
        (w.data[0], w.from[0]) = (abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d))), STRANGER);
        d = _dg(inst, keccak256(abi.encode(keccak256("Release()"))));
        (w.data[1], w.from[1]) = (abi.encodeCall(MiknahTerm.release, ("", sign(PAYING_PK, d))), SERVING);
        d = _dg(inst, keccak256(abi.encode(keccak256("Terminate()"))));
        (w.data[2], w.from[2]) = (abi.encodeCall(MiknahTerm.terminate, (1, sign(PAYING_PK, d))), SERVING);
        d = _dg(inst, claimHash("RespondPay", 0));
        (w.data[3], w.from[3]) = (abi.encodeCall(MiknahTerm.respondPay, (0, sign(PAYING_PK, d))), SERVING);
        d = _dg(inst, claimHash("Contest", 0));
        (w.data[4], w.from[4]) = (abi.encodeCall(MiknahTerm.contest, (0, sign(PAYING_PK, d))), SERVING);
        d = _dg(inst, settleHash(0, 7 ether, type(uint256).max));
        (w.data[5], w.from[5]) =
            (abi.encodeCall(MiknahTerm.settle, (0, 7 ether, type(uint256).max, "", sign(PAYING_PK, d))), SERVING);
        d = _dg(inst, claimHash("FollowUp", 0));
        (w.data[6], w.from[6]) = (abi.encodeCall(MiknahTerm.followUp, (0, sign(SERVING_PK, d))), PAYING);
    }

    /// The state in which act `k` can land.
    function _ready(address inst, uint256 k) internal {
        if (k >= 3) _must(SERVING, inst, _file(0, 1));
        if (k == 6) _must(PAYING, inst, abi.encodeCall(MiknahTerm.contest, (0, "")));
    }

    function test_X1_noWordCrossesTheChains() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        uint256 snap = vm.snapshotState();
        vm.chainId(1);
        (bytes memory s1, bytes memory p1) = (servingSig(t), payingSig(t));
        Words memory w1 = _words(address(inst), t.offer.termsHash);
        inst.init(t, quote, s1, p1, new address[](0), new bytes32[](0));
        for (uint256 k = 0; k < 7; k++) {
            uint256 at = vm.snapshotState();
            _ready(address(inst), k);
            _must(w1.from[k], address(inst), w1.data[k]);
            vm.revertToStateAndDelete(at);
        }
        vm.revertToState(snap);
        vm.chainId(11155111);
        (bytes memory s2, bytes memory p2) = (servingSig(t), payingSig(t));
        Words memory w2 = _words(address(inst), t.offer.termsHash);
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        inst.init(t, quote, s1, p2, new address[](0), new bytes32[](0));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        inst.init(t, quote, s2, p1, new address[](0), new bytes32[](0));
        inst.init(t, quote, s2, p2, new address[](0), new bytes32[](0));
        for (uint256 k = 0; k < 7; k++) {
            uint256 at = vm.snapshotState();
            _ready(address(inst), k);
            (bool ok,) = _as(w1.from[k], address(inst), w1.data[k]);
            assertFalse(ok, "a word of chain 1 on the other chain");
            _must(w2.from[k], address(inst), w2.data[k]);
            vm.revertToStateAndDelete(at);
        }
    }

    /// The paying side moved its key on chain 1 and not yet on the other. On chain 1 the former key opens nothing
    /// and acts in nothing; on the other it is still the side, and the new key is a stranger there.
    function test_X2_aMoveLandsWhereItWasMade() public {
        fundBoth();
        uint256 newPk = 0x4E44;
        address nk = vm.addr(newPk);
        tok.mint(nk, 1000 ether);
        vm.prank(nk);
        tok.approve(address(logic), type(uint256).max);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        uint256 common = vm.snapshotState();
        // chain 1: opened, then moved
        vm.chainId(1);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        vm.prank(PAYING);
        sbook.declare(nk);
        vm.prank(nk);
        sbook.accede(PAYING);
        (bool ok, bytes memory r) = _as(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
        assertEq(_sel(r), MiknahStore.NotCurrent.selector);
        (, r) = _as(PAYING, address(inst), abi.encodeCall(MiknahTerm.terminate, (1, "")));
        assertEq(_sel(r), MiknahStore.NotParty.selector);
        bytes32 d = _dg(address(inst), keccak256(abi.encode(keccak256("Terminate()"))));
        (, r) = _as(SERVING, address(inst), abi.encodeCall(MiknahTerm.terminate, (1, sign(PAYING_PK, d))));
        assertEq(_sel(r), MiknahStore.BadConsent.selector);
        uint256 b = tok.balanceOf(PAYING);
        _must(nk, address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
        assertEq(tok.balanceOf(PAYING), b, "nothing from the former key");
        // a second contract under the former key's name: refused on chain 1
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        Miknah i2 = deployProxy(t2);
        (bytes memory s, bytes memory p) = (servingSig(t2), payingSig(t2));
        vm.expectRevert(MiknahVerifier.BadPayingSig.selector);
        i2.init(t2, quote, s, p, new address[](0), new bytes32[](0));
        vm.revertToState(common);
        // the other chain: the move has not landed
        vm.chainId(11155111);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        (ok, r) = _as(nk, address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
        assertEq(_sel(r), MiknahStore.NotCurrent.selector);
        d = _dg(address(inst), keccak256(abi.encode(keccak256("Terminate()"))));
        (, r) = _as(SERVING, address(inst), abi.encodeCall(MiknahTerm.terminate, (1, sign(newPk, d))));
        assertEq(_sel(r), MiknahStore.BadConsent.selector);
        _must(PAYING, address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
    }
}
