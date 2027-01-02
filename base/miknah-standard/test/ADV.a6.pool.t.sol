// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A6, script 2: one key, one fund, several contracts. The other side of one of them tries to spend
/// the money that stands there for the others, or to profit from its absence.
contract AdvA6Pool is AdvA6Kit {
    uint256 internal constant V = 0xF1C71; // the key whose fund is shared
    uint256 internal constant A = 0xBAD01; // the other side of every contract of it
    address internal constant VPAY = address(0x7A11);

    uint256 internal nodes;
    uint256 internal low; // what V had when the play began

    function setUp() public {
        _setUpKit(address(0));
        _purse(V, 1_000_000 ether);
        _purse(A, 1_000_000 ether);
    }

    /// Four types of the serving side, two of the paying side; every default rung is 0.
    function _claimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](6);
        for (uint256 i = 0; i < 6; i++) {
            Rung[] memory l = new Rung[](2);
            if (i == 0) l[1] = rung(10000, 10000, 0, 0, 0, 0, 1);
            if (i == 1) l[1] = rung(0, 0, 3, 0, 0, 0, 1);
            if (i == 2) l[1] = rung(0, 0, 0, 10000, 0, 0, 1);
            if (i == 3) l[1] = rung(0, 0, 0, 0, 0, 300 ether, 1);
            if (i == 4) l[1] = rung(0, 0, 0, 10000, 0, 0, 1);
            if (i == 5) l[1] = rung(0, 0, 0, 0, 0, 300 ether, 1);
            cts[i] = ClaimType(i < 4 ? 0 : 1, 30 days, keccak256(abi.encode("type", i)), 0, l);
        }
    }

    function _open(bool vServes, bool guild_) internal returns (uint256 i) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guild_ ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        (uint256 s, uint256 p) = vServes ? (V, A) : (A, V);
        (t.offer.servingKey, t.offer.servingFund) = (vm.addr(s), vm.addr(s));
        t.offer.servingPayout = vServes ? VPAY : vm.addr(s);
        (t.payingKey, t.payingFund) = (vm.addr(p), vm.addr(p));
        (t.offer.bond, t.offer.claimTypes) = (300 ether, _claimTypes());
        i = _openCase(t, quote, s, p);
        if (guild_) _draw(i);
    }

    function _has() internal view returns (uint256) {
        return tok.balanceOf(vm.addr(V)) + tok.balanceOf(VPAY);
    }

    function _allEnds() internal view override returns (address[] memory a) {
        a = new address[](3);
        (a[0], a[1], a[2]) = (vm.addr(V), vm.addr(A), VPAY);
    }

    // ---- what the other side can do with nobody's word but its own ----

    uint256 internal constant ACTS = 19;

    /// Act `k` of the other side, a stranger or the judge on case `i`; V has signed nothing and is away.
    function _foe(uint256 i, uint256 k) internal returns (bool ok) {
        bool vServes = cases[i].spk == V;
        address a = vm.addr(A);
        bytes memory none = "";
        if (k < 3) (ok,) = _as(i, a, _file(vServes ? uint8(k + 4) : uint8(k), 1));
        else if (k == 3) (ok,) = _as(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        else if (k == 4) (ok,) = _as(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)));
        else if (k == 5) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.terminate, (vServes ? 1 : 0, none)));
        else if (k == 6) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.terminate, (vServes ? 0 : 1, none)));
        else if (k == 7) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.release, (none, none)));
        else if (k == 8) (ok,) = _as(i, STRANGER, abi.encodeCall(Miknah.sweep, (vm.addr(V), address(tok))));
        else if (k == 9) ok = _st(i).seats != 0 && _st(i).standing != 0 && _resign(i, _st(i).standing - 1);
        else if (k == 10) ok = _st(i).pendingDraw && _draw(i);
        else if (k == 11 && vServes) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.pay, (_st(i).settled)));
        else ok = _foeMore(i, k, a, none);
    }

    function _foeMore(uint256 i, uint256 k, address a, bytes memory none) internal returns (bool ok) {
        if (k == 12) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.respondPay, (0, none)));
        else if (k == 13) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.contest, (0, none)));
        else if (k == 14) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.followUp, (0, none)));
        else if (k == 15) (ok,) = _as(i, a, abi.encodeCall(MiknahTerm.settle, (0, 0, type(uint256).max, none, none)));
        else if (k == 16) ok = _link(i);
        else if (k == 17) (ok,) = _as(i, a, _file(cases[i].spk == V ? 0 : 4, 1)); // V's own type
        else if (k == 18) {
            vm.warp(vm.getBlockTimestamp() + 31 days);
            vm.roll(vm.getBlockNumber() + 300);
            ok = true;
        }
    }

    /// A link that asks V for more, under the other side's signature alone.
    function _link(uint256 i) internal returns (bool ok) {
        _newLink(i, 9, 0, 900 ether, 1);
        bytes32 d = verifier.digest(address(cases[i].inst), verifier.hashAmendment(lk));
        bytes memory g = sign(A, d);
        (ok,) = _as(i, vm.addr(A), abi.encodeCall(MiknahTerm.register, (lk, cases[i].spk == V ? bytes("") : g, cases[i].spk == V ? g : bytes(""))));
    }

    function _walk(uint256 depth) internal {
        for (uint256 x = 0; x < 2 * ACTS; x++) {
            uint256 snap = vm.snapshotState();
            (bool ok, uint256 n) = this.nodeX(x / ACTS, x % ACTS, depth);
            vm.revertToStateAndDelete(snap);
            if (ok) nodes += n;
        }
    }

    function nodeX(uint256 i, uint256 k, uint256 depth) external returns (bool ok, uint256 n) {
        uint256 before = tok.balanceOf(vm.addr(V)); // the fund itself; the payout is no fund
        nodes = 0;
        ok = _foe(i, k);
        assertGe(tok.balanceOf(vm.addr(V)), before, "V's fund pays under V's word and no other");
        assertGe(_has(), low, "nor is V ever poorer than when it opened them");
        if (!ok) return (false, 0);
        if (depth > 1) _walk(depth - 1);
        n = nodes + 1;
    }

    /// V pays in one contract and serves in the other; it is away, its allowance without limit.
    function test_A6_pool_nobodyElsesActTouchesTheFund() public {
        _open(false, false);
        _open(true, true);
        low = _has();
        _walk(vm.envOr("DEPTH", uint256(2)));
        emit log_named_uint("lines of play", nodes);
        assertGt(nodes, 150);
    }

    // ---- how much a fund must hold to answer ----

    /// One row answers one claim. The serving side files its four types at once, all four false; the paying side has
    /// contested when it has locked four fees, and the row it put up at the opening holds one of them at most.
    function test_A6_note_everyTypeAtOnceAsksForAFeeEach() public {
        for (uint256 money = 0; money <= 70 ether; money += 35 ether) {
            uint256 snap = vm.snapshotState();
            this.answerX(money);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// The row is spent first and the fund makes up what it lacks, to the unit; what came from the fund is home at the
    /// release with the rest.
    function test_A6_pool_theRowIsSpentBeforeTheFund() public {
        uint256 i = _open(false, false);
        _must(i, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)), "paid");
        _keep(100 ether);
        for (uint8 ty = 0; ty < 4; ty++) _must(i, vm.addr(A), _file(ty, 1), "file");
        uint256[4] memory out = [uint256(0), 10 ether, 40 ether, 70 ether]; // 10, 30, 30 and 30 against a row of 30
        for (uint64 c = 0; c < 4; c++) {
            _must(i, vm.addr(V), abi.encodeCall(MiknahTerm.contest, (c, "")), "contest");
            assertEq(100 ether - tok.balanceOf(vm.addr(V)), out[c], "the row, then the fund");
        }
        uint256 b = tok.balanceOf(vm.addr(V));
        _finish(i);
        // the deposit, the reserve, its own row and the seventy, but not the row it gave
        assertEq(tok.balanceOf(vm.addr(V)) - b, 300 ether + 3 ether + 30 ether + 70 ether);
    }

    function answerX(uint256 money) external {
        uint256 i = _open(false, false);
        _must(i, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)), "the period is paid: nothing is owed");
        _keep(money);
        for (uint8 ty = 0; ty < 4; ty++) _must(i, vm.addr(A), _file(ty, 1), "file");
        uint256 answered;
        for (uint64 c = 0; c < 4; c++) {
            // the dearest first
            (bool ok,) = _as(i, vm.addr(V), abi.encodeCall(MiknahTerm.contest, (3 - c, "")));
            if (ok) answered++;
        }
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        uint256 a0 = tok.balanceOf(vm.addr(A));
        for (uint64 c = 0; c < 4; c++) _as(i, STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        uint256 got = tok.balanceOf(vm.addr(A)) - a0;
        emit log_named_decimal_uint("money in the fund", money, 18);
        emit log_named_uint("  claims answered of four", answered);
        emit log_named_decimal_uint("  executed on silence", got, 18);
        // fees: 10 on the first type's 100, 30 on each of the others' 300; the row holds 30
        assertEq(answered, money == 0 ? 1 : (money == 35 ether ? 2 : 4));
        assertEq(got, money == 70 ether ? 0 : 300 ether, "the whole deposit, or nothing");
    }

    /// Leaves V's fund `money` and no more.
    function _keep(uint256 money) internal {
        uint256 b = tok.balanceOf(vm.addr(V));
        vm.prank(vm.addr(V));
        tok.transfer(address(0x5AFE), b - money);
    }

    /// The money is there when the claims are filed; the other side then opens the offers V had out, each under V's
    /// own word, and the bonds take it.
    function test_A6_note_offersStillOutDrawOnTheSameFund() public {
        uint256 i = _open(false, false);
        _must(i, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)), "paid");
        _keep(240 ether);
        bytes memory quote = encodeQuote(defaultQuote(true));
        bytes[3] memory data;
        address[3] memory at;
        for (uint256 k = 0; k < 3; k++) {
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            (t.offer.servingKey, t.offer.servingFund, t.offer.servingRowBy) = (vm.addr(V), vm.addr(V), 1);
            (t.payingKey, t.payingFund) = (vm.addr(A), vm.addr(A)); // an offer that names nobody: A takes it
            (data[k], at[k]) = (_initData(t, quote, V, A), address(deployProxy(t)));
        }
        for (uint8 ty = 0; ty < 4; ty++) _must(i, vm.addr(A), _file(ty, 1), "file");
        uint256 snap = vm.snapshotState();
        assertEq(_contestAll(i), 4, "240 answers all four");
        vm.revertToState(snap);
        for (uint256 k = 0; k < 3; k++) {
            (bool ok,) = at[k].call(data[k]);
            assertTrue(ok);
        }
        assertEq(tok.balanceOf(vm.addr(V)), 0, "a bond of 50 and a row of 30, three times");
        assertEq(_contestAll(i), 1, "one row, one answer");
    }

    function _contestAll(uint256 i) internal returns (uint256 n) {
        for (uint64 c = 0; c < 4; c++) {
            (bool ok,) = _as(i, vm.addr(V), abi.encodeCall(MiknahTerm.contest, (3 - c, "")));
            if (ok) n++;
        }
    }

    // ---- a payment made to fail ----

    /// V keeps what the next payment on the second contract needs. The other side registers, on the first, a link V
    /// had signed and it had held back: the deposit rises by a period and the payment fails. What the failure is
    /// worth: nothing before the claim is ruled, since V, given the money, still pays inside the response window.
    function test_A6_pool_aHeldLinkEmptiesTheNextPayment() public {
        uint256 i = _open(false, false);
        uint256 k = _open(false, true);
        _must(i, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)), "paid");
        _newLink(i, 4, 0, 300 ether, 1);
        bytes memory held = _linkData(i);
        _keep(121 ether); // the link asks for 100 of deposit, 1 of reserve and 10 for each row
        uint256 snap = vm.snapshotState();
        _must(k, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)), "the money is there");
        vm.revertToState(snap);
        _must(i, vm.addr(A), held, "the held link");
        (bool ok,) = _as(k, vm.addr(V), abi.encodeCall(MiknahTerm.pay, (0)));
        assertFalse(ok, "and now it is not");
        _must(k, vm.addr(A), _file(0, 1), "the dues and the notice");
        // money from anywhere pays the period inside the window; the claim is then false in its dues
        uint256 d = 101 ether;
        tok.mint(address(cases[k].inst), d);
        _must(k, STRANGER, abi.encodeCall(MiknahTerm.credit, (0)), "credit");
        _must(k, vm.addr(V), abi.encodeCall(MiknahTerm.contest, (0, "")), "the row answers this one");
        _must(k, vm.addr(A), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        assertTrue(_rule(k, 1, 0));
        _finish(k);
        assertEq(_bn(k).claimOf(0).executed, 0);
    }
}
