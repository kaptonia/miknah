// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {A6Feed} from "./FUZZ.a6.open.t.sol";
import {A6Coin} from "./FUZZ.a6.coin.t.sol";
import {ProgRouter} from "./Fuzz.Support.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahPanelBook} from "../src/MiknahPanelBook.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A token whose pull fails and says nothing.
contract A6Mute {
    function decimals() external pure returns (uint8) {
        return 18;
    }

    function balanceOf(address) external pure returns (uint256) {
        return 0;
    }

    function transferFrom(address, address, uint256) external pure returns (bool) {
        assembly ("memory-safe") {
            revert(0, 0)
        }
    }
}

/// Sentences of the standard no test had put to the code by name, each found by a mutant the suite let live.
contract FuzzA6Gaps is MiknahBase {
    address internal constant GUILD = address(0x6A60);

    function setUp() public {
        setUpBase();
    }

    function _panel(address a, address b) internal pure returns (address[] memory m, bytes32[] memory w) {
        (m, w) = (new address[](2), new bytes32[](2));
        (m[0], m[1], w[0], w[1]) = (a, b, WORD, WORD);
    }

    /// galeed.venue/1 s4: a router named is an account with code.
    function test_a6_aRouterNamedHasCode() public {
        (address[] memory m, bytes32[] memory w) = _panel(JUDGE_A, address(0xCAFE));
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        vm.expectRevert(MiknahPanelBook.RouterNoCode.selector);
        pbook.engage(key, m, w, bytes32(0), uint64(vm.getBlockTimestamp() + 1 days), address(0xBEEF));
    }

    /// s4: a router whose code is no longer the code frozen seats nobody, and a contract still activating is void.
    function test_a6_aRouterWhoseCodeChangedSeatsNobody() public {
        fundBoth();
        ProgRouter router = new ProgRouter();
        router.set(0, 0);
        (address[] memory m, bytes32[] memory w) = _panel(JUDGE_A, address(0xCAFE));
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(key, m, w, bytes32(0), uint64(vm.getBlockTimestamp() + 1 days), address(router));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        Miknah inst = deployProxy(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        vm.roll(vm.getBlockNumber() + 1);
        vm.etch(address(router), abi.encodePacked(address(router).code, hex"00"));
        inst.redraw(m, w);
        assertEq(bench(inst).status().phase, 3);
        assertEq(bench(inst).status().terminal, 2, "void");
        assertEq(bench(inst).status().seats, 0, "nobody was seated");
    }

    function bench(Miknah inst) internal pure returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    /// s7: a notice is one of two sides'.
    function test_a6_aNoticeIsOneOfTwoSides() public {
        (Miknah inst,,,) = openLive();
        vm.startPrank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        MiknahTerm(address(inst)).terminate(2, "");
        MiknahTerm(address(inst)).terminate(1, "");
        vm.stopPrank();
        assertTrue(bench(inst).status().lastSet);
    }

    /// s2: a pull the token refuses without a word is the token's refusal.
    function test_a6_aPullThatFailsWithoutAWord() public {
        A6Mute mute = new A6Mute();
        Q memory q = defaultQuote(true);
        q.token = address(mute);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(mute);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahStore.TransferFailed.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
    }

    /// s5, s7: the cap is brought into the settlement token once, with the fee, and holds every later link in that token.
    function test_a6_theCapOfALinkIsTheConvertedOne() public {
        fundBoth();
        (A6Feed ft, A6Feed fu, A6Coin unit) = (new A6Feed(), new A6Feed(), new A6Coin());
        ft.set(1, 0, vm.getBlockTimestamp(), 0);
        fu.set(3, 0, vm.getBlockTimestamp(), 0);
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale, q.amountCap) = (address(unit), address(ft), address(fu), 1 hours, 50 ether);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote); // dues of 100, under a cap of 150
        (Miknah inst,) = open(t, quote);
        Amendment memory a;
        (a.prev, a.seq) = (t.offer.termsHash, 1);
        a.items = new Item[](1);
        (a.depositPeriods, a.bond, a.notice, a.amendmentHash) = (3, 50 ether, 1, keccak256("a link"));
        a.items[0] = Item(50 ether + 1, 1, 0, 0);
        _register(inst, a, false);
        a.items[0].amount = 50 ether;
        _register(inst, a, true);
        (,, uint256 dues,,) = bench(inst).head();
        assertEq(dues, 150 ether);
    }

    function _register(Miknah inst, Amendment memory a, bool taken) internal {
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        if (!taken) vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, uint8(8)));
        MiknahTerm(address(inst)).register(a, ss, ps);
    }

    // ------------------------------------------------------------------ s5: every priced amount inside one word, to the unit

    /// What an opening answers where the fee is a fixed sum: nothing of it is there, so terms that pass every rule end at the
    /// token.
    function _answer(uint256 dues, int256 extra, uint256 bond, uint8 rowBy, uint256[4] memory f) internal returns (bytes4 w) {
        Q memory q = defaultQuote(true);
        (q.premiumBps, q.feeFixed, q.feeBps, q.feeMin, q.feeMax) = (0, f[0], uint16(f[1]), f[2], f[3]);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.fee, t.offer.depositPeriods, t.offer.depositExtra, t.offer.bond, t.offer.servingRowBy) = (dues, 1, extra, bond, rowBy);
        Miknah inst = deployProxy(t);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        (bool ok, bytes memory why) = address(inst).call(data);
        require(!ok, "nothing is there");
        return bytes4(why);
    }

    function test_a6_theSumsOfAnOpeningAtTheEndOfOneWord() public {
        uint256 max = type(uint256).max;
        bytes4 over = MiknahStore.FeeOverflow.selector;
        bytes4 token = MiknahStore.TransferFailed.selector;
        uint256 half = 1 << 254;
        // the paying side's part: the deposit and two rows
        assertEq(_answer(max - 2 * half, 0, 1, 0, [half, 0, 0, 0]), token, "to the last unit");
        assertEq(_answer(max - 2 * half + 1, 0, 1, 0, [half, 0, 0, 0]), over, "and one more");
        // the serving side's: the bond and its own row
        assertEq(_answer(1, 0, max - half, 1, [half, 0, 0, 0]), token);
        assertEq(_answer(1, 0, max - half + 1, 1, [half, 0, 0, 0]), over);
        // a fee whose two parts pass a word is refused, though the quote's most would have lowered it
        assertEq(_answer(10000, 0, 1, 1, [max - 1, 1, 0, 1]), token);
        assertEq(_answer(10000, 0, 1, 1, [max, 1, 0, 1]), over);
    }

    /// s7: a period whose dues and standby fee together pass one word is refused by name.
    function test_a6_aPeriodThatPassesOneWordIsRefusedByName() public {
        A6Coin coin = new A6Coin();
        coin.mint(SERVING, 1 << 200);
        coin.mint(PAYING, 1 << 252);
        vm.prank(SERVING);
        coin.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        coin.approve(address(logic), type(uint256).max);
        Q memory q = defaultQuote(true);
        q.token = address(coin);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.token, t.offer.inAdvance) = (address(coin), true);
        (Miknah inst,) = open(t, quote);
        Amendment memory a;
        (a.prev, a.seq) = (t.offer.termsHash, 1);
        a.items = new Item[](2);
        // two units of all but the whole word between them, each once in a hundred and thirty-six years
        for (uint256 i = 0; i < 2; i++) a.items[i] = Item(type(int256).max, 2, type(uint32).max, 0);
        (a.depositPeriods, a.bond, a.notice, a.amendmentHash) = (1, 50 ether, 1, keccak256("a link"));
        _register(inst, a, true);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.startPrank(PAYING);
        MiknahTerm(address(inst)).pay(0);
        vm.expectRevert(MiknahStore.FeeOverflow.selector);
        MiknahTerm(address(inst)).pay(1);
        vm.stopPrank();
    }
}
