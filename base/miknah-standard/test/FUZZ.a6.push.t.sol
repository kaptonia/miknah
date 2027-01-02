// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {A6Coin, IA6Hook} from "./FUZZ.a6.coin.t.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// Whoever is paid by a token that tells its receivers (ERC-777's `tokensReceived`), and what it does when told: one call,
/// open to anyone, that makes somebody else's money arrive at the contract that is paying it.
contract A6Told is IA6Hook {
    address internal at;
    bytes internal data;

    function aim(address to, bytes calldata d) external {
        (at, data) = (to, d);
    }

    function touched(address, address to, uint256) external {
        if (at == address(0) || to != address(this)) return;
        (address a, bytes memory d) = (at, data);
        at = address(0);
        (bool ok,) = a.call(d);
        require(ok, "the call it makes");
    }

}

/// A stream that pays into an address whatever has run, at anybody's word.
contract A6Stream {
    A6Coin internal coin;
    address internal to;
    uint256 internal left;

    constructor(A6Coin c, address to_, uint256 v) {
        (coin, to, left) = (c, to_, v);
    }

    function release() external {
        uint256 v = left;
        left = 0;
        coin.transfer(to, v);
    }
}

/// What an instance counts of a payment is its balance before less its balance after (`MiknahStore._transfer`). A payment
/// into the instance that lands between the two is counted as a part of the payment that never left: the receiver has the
/// whole sum and is owed that part once more. Money sent past the ledger is otherwise the paying side's alone: any `credit`
/// settles its dues with it (s2), and after the end `sweep` sends it to its fund.
contract FuzzA6Push is MiknahBase {
    A6Coin internal coin;
    A6Told internal told;
    address internal constant OTHER = address(0x07E6); // the paying side of the second contract
    Miknah internal a;
    Miknah internal b;

    function setUp() public {
        setUpBase();
        coin = new A6Coin();
        told = new A6Told();
        coin.calls(address(told));
        address[3] memory who = [SERVING, PAYING, OTHER];
        for (uint256 i = 0; i < 3; i++) {
            coin.mint(who[i], 1e30);
            vm.prank(who[i]);
            coin.approve(address(logic), type(uint256).max);
        }
    }

    /// A contract in the coin: dues of 100 a period and a hundredth of it for the judge standing by.
    function _live(address sKey, address payout, address pKey) internal returns (Miknah inst) {
        Q memory q = defaultQuote(true);
        q.token = address(coin);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(coin);
        (t.offer.servingKey, t.offer.servingFund, t.offer.servingPayout) = (sKey, sKey, payout);
        (t.payingKey, t.payingFund) = (pKey, pKey);
        inst = deployProxy(t);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        _say(sKey, verifier.digest(address(logic), oh));
        _say(pKey, verifier.digest(address(inst), id));
        inst.init(t, quote, "", "", new address[](0), new bytes32[](0));
    }

    function _say(address key, bytes32 d) internal {
        vm.prank(key);
        logic.consent(key, d);
    }

    /// In the first contract SERVING is paid at `told` and PAYING owes the dues. In the second PAYING serves, and has its
    /// income paid into the first, where it settles what it owes there. A one-time sum of 101 falls due to it in the second.
    function _two() internal {
        a = _live(SERVING, address(told), PAYING);
        b = _live(PAYING, address(a), OTHER);
        Amendment memory x;
        (x.prev, x.seq,,,) = MiknahBench(address(b)).head();
        x.seq++;
        x.items = new Item[](1);
        x.items[0] = Item(101 ether, 0, 0, uint64(vm.getBlockTimestamp() + 10 days));
        (x.depositPeriods, x.bond, x.notice, x.amendmentHash) = (3, 50 ether, 1, keccak256("a link"));
        bytes32 d = verifier.digest(address(b), verifier.hashAmendment(x));
        _say(OTHER, d);
        _say(PAYING, d);
        MiknahTerm(address(b)).register(x, "", "");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
    }

    function _held(Miknah inst) internal view returns (uint256) {
        return coin.held(address(inst));
    }

    function _owed() internal view returns (uint256) {
        return a.owed(address(told), address(coin));
    }

    /// As the text has it: the sum the second contract owes PAYING goes into the first, and settles PAYING's next period.
    function test_a6_theIncomePaysTheDues() public {
        _two();
        uint256 was = coin.moved(PAYING, address(a));
        MiknahTerm(address(b)).claimOnce(0);
        MiknahTerm(address(a)).credit(0);
        assertEq(MiknahBench(address(a)).status().settled, 1, "PAYING's first period is paid out of its income");
        assertEq(coin.moved(PAYING, address(a)), was, "and it brought in nothing more");
        assertEq(coin.held(address(told)), 100 ether);
    }

    /// PAYING pays its first period by its own hand; SERVING, told of the hundred, has the second contract pay its hundred and
    /// one just then. SERVING has the hundred, is owed a hundred more, and takes it; one is left to PAYING of its income, and
    /// its second period stands unpaid.
    function test_a6_whatArrivesInsideAPaymentIsPaidOutTwice() public {
        _two();
        told.aim(address(b), abi.encodeCall(MiknahTerm.claimOnce, (0)));
        vm.prank(PAYING);
        MiknahTerm(address(a)).pay(0);
        assertEq(coin.held(address(told)), 100 ether, "the dues of one period");
        assertEq(_owed(), 100 ether, "and owed once more");
        MiknahBench(address(a)).sweep(address(told), address(coin));
        assertEq(coin.held(address(told)), 200 ether, "two hundred for one period's dues");
        assertEq(MiknahBench(address(a)).status().settled, 1);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        vm.expectRevert(MiknahStore.Underfunded.selector);
        MiknahTerm(address(a)).credit(1);
        // the contract itself is whole: it holds its parts and the one that was left
        assertEq(_held(a), _parts(a) + 1 ether);
        assertEq(_held(b), _parts(b));
    }

    function _parts(Miknah inst) internal view returns (uint256 v) {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        v = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// The same with no second contract, from any sum anybody sends PAYING's way, and for a judge that takes its fees.
    function testFuzz_a6_whoeverIsPaidAndWhateverArrives(uint96 v, bool judge) public {
        // a judge's `withdraw` that finds nothing gone is refused whole, so what arrives there is less than the fee
        uint256 x = uint256(v) % (judge ? 1 ether - 1 : type(uint96).max) + 1;
        a = _live(SERVING, address(told), PAYING);
        A6Stream s = new A6Stream(coin, address(a), x);
        coin.mint(address(s), x);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        uint256 due = judge ? 1 ether : 100 ether;
        if (!judge) told.aim(address(s), abi.encodeCall(A6Stream.release, ()));
        vm.prank(PAYING);
        MiknahTerm(address(a)).pay(0);
        if (judge) {
            told.aim(address(s), abi.encodeCall(A6Stream.release, ()));
            uint256 had = coin.held(address(told));
            vm.prank(JUDGE_A);
            a.withdraw(address(coin), JUDGE_A, address(told));
            assertEq(coin.held(address(told)) - had, 1 ether);
            (, uint256 again) = a.accountOf(JUDGE_A, address(coin));
            assertEq(again, x < due ? x : due, "claimable once more, up to what arrived");
        } else {
            assertEq(_owed(), x < due ? x : due, "owed once more, up to what arrived");
        }
        assertEq(_held(a), _parts(a) + (x < due ? 0 : x - due), "and what is left past it is PAYING's still");
    }

    /// While a token answers no balance a push of one contract moves the money and counts as not made (s2). It is made
    /// again out of what that contract holds, and out of nothing another contract holds between the same two sides.
    function test_a6_aTokenThatAnswersNoBalanceCostsItsOwnContractAlone() public {
        a = _live(SERVING, address(told), PAYING);
        b = _live(SERVING, address(told), PAYING);
        uint256 whole = _held(a);
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        bytes32 d = verifier.digest(address(a), keccak256(abi.encode(keccak256("Release()"))));
        _say(SERVING, d);
        _say(PAYING, d);
        bytes32 was = _state(b);
        coin.dress(coin.BLIND());
        vm.prank(PAYING);
        MiknahTerm(address(a)).release("", "");
        assertEq(_held(a), 0, "everything left");
        assertEq(MiknahBench(address(a)).escrow().unpaid, whole, "and is owed as before");
        coin.dress(coin.PLAIN());
        MiknahBench(address(a)).sweep(PAYING, address(coin));
        assertEq(a.owed(PAYING, address(coin)), 333 ether, "with nothing there, nothing goes");
        assertEq(_state(b), was, "the other contract stands as it stood");
        assertEq(_held(b), _parts(b));
    }

    /// A token that took one unit of the balance by itself: the address whose turn comes last is not one unit short, it is
    /// paid nothing, for no push asks for less than all it owes; whoever sends the unit in frees the whole.
    function test_a6_shortByOneUnitTheLastIsPaidNothingUntilItIsSentIn() public {
        a = _live(SERVING, address(told), PAYING);
        bytes32 d = verifier.digest(address(a), keccak256(abi.encode(keccak256("Release()"))));
        _say(SERVING, d);
        _say(PAYING, d);
        coin.shrink(address(a), 1);
        vm.prank(PAYING);
        MiknahTerm(address(a)).release("", "");
        uint256 left = a.owed(address(told), address(coin));
        assertGt(left, 1, "the serving side's row, the last to be paid");
        assertEq(_held(a), left - 1);
        assertEq(coin.held(address(told)), 0, "paid nothing");
        MiknahBench(address(a)).sweep(address(told), address(coin));
        assertEq(coin.held(address(told)), 0, "and nothing when asked again");
        coin.mint(address(a), 1);
        MiknahBench(address(a)).sweep(address(told), address(coin));
        assertEq(coin.held(address(told)), left);
        assertEq(_held(a), 0);
    }

    function _state(Miknah inst) internal view returns (bytes32) {
        return keccak256(abi.encode(MiknahBench(address(inst)).status(), MiknahBench(address(inst)).escrow(), _held(inst)));
    }
}
