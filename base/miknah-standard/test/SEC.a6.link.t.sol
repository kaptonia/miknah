// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Amendment, ContractTerms, Item} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// `register` on a live contract: every condition of every guard of `amend` by its number, sent by a stranger with
/// both slots empty, so that a link no guard refuses is one that waits for the two consents alone.
contract SECa6Link is SECa6Kit {
    uint256 internal constant M = type(uint256).max;
    int256 internal constant TOP = type(int256).max;

    struct F {
        uint256 fee;
        uint256 bond;
        bool adv;
        uint8 rowBy;
        uint16 premium;
        uint256 feeFixed;
        uint256 feeMin;
        uint256 cap;
    }

    bytes32 internal prev;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _open(F memory f) internal {
        Q memory q = _q6(true);
        (q.premiumBps, q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (f.premium, f.feeFixed, f.feeMin, 0, f.cap);
        q.feeBps = f.feeFixed == 0 ? 0 : 10000;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        (t.offer.fee, t.offer.bond, t.offer.inAdvance, t.offer.servingRowBy) = (f.fee, f.bond, f.adv, f.rowBy);
        t.offer.depositPeriods = 1;
        inst = deployProxy(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        prev = t.offer.termsHash;
    }

    /// The next link with `n` items, one period's deposit, the bond as it stood.
    function _a(uint256 n) internal view returns (Amendment memory a) {
        a.items = new Item[](n);
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice) = (prev, 1, 1, bn.escrow().bond, 1);
        a.amendmentHash = keccak256("a6 link");
    }

    function _one(int256 v, uint8 form, uint32 per, uint64 at) internal view returns (Amendment memory a) {
        a = _a(1);
        a.items[0] = Item(v, form, per, at);
    }

    function _no(Amendment memory a, uint8 guard, string memory what) internal {
        vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, guard));
        vm.prank(STRANGER);
        tm.register(a, "", "");
        what;
    }

    /// No guard refuses it: the call stops at the serving side's empty slot.
    function _yes(Amendment memory a) internal {
        vm.expectRevert(MiknahVerifier.BadServingSig.selector);
        vm.prank(STRANGER);
        tm.register(a, "", "");
    }

    function test_a6_link_theFormOfALink() public {
        _open(F(100 ether, 200 ether, false, 0, 1000, 0, 10 ether, 0));
        _yes(_a(0));
        Amendment memory a = _a(0);
        a.seq = 0;
        _no(a, 1, "seq below");
        a.seq = 2;
        _no(a, 1, "seq above");
        a = _a(0);
        a.prev = keccak256("elsewhere");
        _no(a, 2, "prev");
        a = _a(0);
        a.notice = 0;
        _no(a, 3, "notice");
        a = _a(0);
        a.amendmentHash = 0;
        _no(a, 3, "hash");
        // the forms of an item: 0 one-time with its second, 1 on the base period, 2 on a period of its own
        _no(_one(0, 0, 0, 0), 3, "nothing");
        _no(_one(1, 3, 0, 0), 3, "form");
        _no(_one(1, 2, 0, 0), 3, "own period of nothing");
        _no(_one(1, 1, 1, 0), 3, "a period on the base form");
        _no(_one(1, 0, 1, 0), 3, "a period on the one-time form");
        _no(_one(1, 1, 0, 1), 3, "a second on the base form");
        _no(_one(1, 2, 1, 1), 3, "a second on the own form");
        _no(_one(1, 0, 0, 2 ** 53), 3, "a second past 2^53 - 1");
        _no(_one(-1, 2, 1, 0), 3, "an own-period item below zero");
        _yes(_one(1, 0, 0, 2 ** 53 - 1));
        _yes(_one(-1, 0, 0, 0));
        _yes(_one(-1, 1, 0, 0));
        _yes(_one(1, 2, 1, 0));
        // sixteen items of their own period over the chain
        _no(_own(17), 4, "seventeen");
        _yes(_own(16));
    }

    function _own(uint256 n) internal view returns (Amendment memory a) {
        a = _a(n);
        for (uint256 i = 0; i < n; i++) {
            a.items[i] = Item(1, 2, 1 days, 0);
        }
    }

    function _two(int256 x, uint8 fx, int256 y, uint8 fy) internal view returns (Amendment memory a) {
        a = _a(2);
        (a.items[0], a.items[1]) = (Item(x, fx, fx == 2 ? P_ : 0, 0), Item(y, fy, fy == 2 ? P_ : 0, 0));
    }

    function test_a6_link_theFiguresOfALink() public {
        _open(F(100 ether, 200 ether, false, 0, 1000, 0, 10 ether, 0));
        // the dues
        _no(_one(-100 ether - 1, 1, 0, 0), 5, "dues below zero");
        _yes(_one(-100 ether, 1, 0, 0));
        // the deposit rule
        Amendment memory a = _two(TOP, 1, TOP, 1); // 2^256 - 2 above 100 ether
        a.depositPeriods = 0;
        _no(a, 6, "dues past a word");
        a = _two(TOP, 2, TOP, 2);
        a.depositPeriods = 0;
        _no(a, 6, "the dues counted past a word");
        a = _one(1, 0, 0, 0);
        (a.depositPeriods, a.depositExtra) = (0, 100 ether - 1);
        _no(a, 6, "a deposit below a period's dues");
        a.depositExtra = 100 ether;
        _yes(a);
        (a.depositPeriods, a.depositExtra) = (1, -1);
        _no(a, 6, "taken from below");
        a.depositExtra = -100 ether - 1;
        _no(a, 6, "below zero");
        (a.depositPeriods, a.depositExtra) = (2, -100 ether);
        _yes(a);
        a = _one(TOP, 1, 0, 0);
        a.depositPeriods = 2;
        _no(a, 6, "two periods past a word");
        // the one-time sum inside a signed word, net of both signs
        a = _two(TOP, 0, 1, 0);
        _no(a, 9, "above the signed range");
        a.items[1].amount = -1;
        _yes(a);
        a = _two(type(int256).min, 0, -1, 0);
        _no(a, 9, "below the signed range");
        // at its lowest value it is what the serving side brings, beside a bond that did not move
        _yes(_one(type(int256).min, 0, 0, 0));
        a = _one(type(int256).min, 0, 0, 0);
        a.bond = M;
        _no(a, 9, "what comes in past a word");
    }

    function test_a6_link_theCapTheBondAndTheSums() public {
        _open(F(100, 1, true, 1, 10000, 0, 5, 150));
        Amendment memory a = _a(0);
        a.bond = 0;
        _no(a, 7, "a bond under payment in advance");
        _no(_one(51, 1, 0, 0), 8, "past the cap");
        _yes(_one(50, 1, 0, 0));
        a = _a(0);
        a.bond = M - 4;
        _no(a, 9, "the bond and the serving side's row");
        a.bond = M - 5;
        _yes(a);
        // no cap from here on: the dues with the standby fee over them, and the paying side's three parts
        _open(F(2, 1, false, 0, 10000, 0, 0, 0));
        a = _one(TOP, 1, 0, 0);
        a.bond = 1;
        _no(a, 9, "dues and standby"); // 2^255 + 1 twice
        a.items[0].amount = TOP - 2;
        _yes(a); // 2^255 - 1 twice, the deposit and the reserve
        a.depositExtra = 2;
        _no(a, 9, "deposit and reserve");
        a.depositExtra = 1;
        _yes(a);
        // the deposit and two rows of the least fee
        _open(F(2, 1, false, 0, 0, 0, 5, 0));
        a = _two(TOP, 1, TOP - 9, 1); // the dues and the deposit 2^256 - 9
        _no(a, 9, "the deposit and the rows"); // eight left for two rows of five
        a.items[1].amount = TOP - 11;
        _yes(a); // ten left
        // the fee: raw past a word
        _open(F(2, 1, false, 0, 0, 1, 0, 0));
        a = _two(TOP, 1, TOP - 1, 1); // the dues and the deposit 2^256 - 1
        _no(a, 9, "raw fee");
    }

    /// A bond of nothing under arrears is a link like any other, and the same link lands once both sides consent.
    function test_a6_link_landsOnceConsented() public {
        _open(F(100 ether, 200 ether, false, 0, 1000, 0, 10 ether, 0));
        Amendment memory a = _own(16);
        a.bond = 0;
        _yes(a);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        uint256 s0 = tok.balanceOf(SERVING);
        vm.prank(STRANGER);
        tm.register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
        assertEq(tok.balanceOf(SERVING) - s0, 200 ether, "the bond went back");
        (, uint32 seq, uint256 dues, uint256 counted,) = bn.head();
        assertEq(seq, 1);
        assertEq(dues, 100 ether);
        assertEq(counted, 100 ether + 160, "sixteen units of a day, ten to a period");
        // the seventeenth over the chain
        a = _own(1);
        (a.seq, a.prev) = (2, keccak256("a6 link"));
        _no(a, 4, "over the chain");
        _solvent("solvent");
    }
}
