// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {A5Coin} from "./FUZZ.a5.books.t.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, ContractTerms} from "../src/interfaces.sol";

/// Every order, not a random one: from three states of a contract with claims filed and a settlement signed for each,
/// all sequences of the acts below up to a depth, each act that lands followed by all of them again. After every act two
/// sums: the serving side has the dues of the term's periods once and what its claims carry besides; the paying side was
/// given back the prepaid period once, and only what it had paid.
contract FuzzA5Orders is MiknahBase {
    address internal constant PAY_FUND = address(0x5A5F01);
    address internal constant SERVE_FUND = address(0x5A5F00);
    uint256 internal constant ACTS = 17;
    uint256 internal constant FEE = 100;

    A5Coin internal coin;
    Miknah internal inst;
    MiknahBench internal bn;
    bytes32 internal id;
    bytes[4] internal paper;
    uint8 internal state; // 0 dues in arrears claimed twice over; 1 a prepayment claimed twice over; 2 dues in advance, then both

    function setUp() public {
        setUpBase();
        coin = new A5Coin();
        address[2] memory f = [SERVE_FUND, PAY_FUND];
        for (uint256 i = 0; i < 2; i++) {
            coin.mint(f[i], 1e9);
            vm.startPrank(f[i]);
            coin.approve(address(logic), type(uint256).max);
            logic.acceptFunding(i == 0 ? SERVING : PAYING);
            vm.stopPrank();
        }
    }

    /// Two types of the serving side's for the dues unpaid, the second with one unit more; two of the paying side's for
    /// the prepaid period, the second with one unit more.
    function _types(bool adv) internal pure returns (ClaimType[] memory t) {
        t = new ClaimType[](4);
        for (uint8 i = 0; i < 4; i++) {
            Rung[] memory l = new Rung[](2);
            l[1] = rung(i < 2 ? 10000 : 0, 0, 0, 0, i > 1 && adv ? 10000 : 0, i % 2 == 1 || (i == 2 && !adv) ? 1 : 0, 1);
            t[i] = ClaimType(i < 2 ? 0 : 1, 60 days, keccak256(abi.encode("order", i)), 1, l);
        }
    }

    function _begin(uint8 s) internal {
        state = s;
        Q memory q = defaultQuote(true);
        (q.token, q.premiumBps, q.feeMin, q.feeMax, q.rulingWindow) = (address(coin), 0, 5, 50, 4 days);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.token, t.offer.fee, t.offer.bond, t.offer.servingFund, t.payingFund) = (address(coin), FEE, 1000, SERVE_FUND, PAY_FUND);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance, t.offer.depositPeriods) = (10 days, 1 days, s != 0, 12);
        (t.offer.responseWindow, t.offer.followUpWindow, t.offer.servingRowBy) = (3 days, 3 days, 1);
        t.offer.claimTypes = _types(s != 0);
        (inst, id) = open(t, quote);
        bn = MiknahBench(address(inst));
        vm.warp(vm.getBlockTimestamp() + 14 days);
        // two periods begun: unpaid, but where the prepayment is what is claimed
        if (s == 1) for (uint64 n = 0; n < 2; n++) require(_as(PAYING, abi.encodeCall(MiknahTerm.pay, (n))));
        uint8 a = s == 1 ? 2 : 0;
        require(_file(a) && _file(a + 1));
        for (uint64 c = 0; c < 4; c++) paper[c] = _settlement(c, c < 2 ? 150 : 80);
    }

    function _as(address who, bytes memory data) internal returns (bool ok) {
        vm.prank(who, who);
        (ok,) = address(inst).call(data);
    }

    function _file(uint8 ty) internal returns (bool) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, 1);
        return _as(ty < 2 ? SERVING : PAYING, abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1))));
    }

    /// A settlement signed before any act, by both sides and for good. Its sum is what the sides settled at while the
    /// whole stood open: the demand is what bounds it at the call.
    function _settlement(uint64 c, uint256 v) internal view returns (bytes memory) {
        uint256 d = c < bn.status().claims ? bn.claimOf(c).demand : v;
        if (v > d) v = d;
        bytes32 h = actionDigest(address(inst), settleHash(c, v, type(uint256).max));
        return abi.encodeCall(MiknahTerm.settle, (c, v, type(uint256).max, sign(SERVING_PK, h), sign(PAYING_PK, h)));
    }

    /// The other party of claim `c`, and its claimant.
    function _sides(uint64 c) internal view returns (address respondent, address claimant) {
        if (c >= bn.status().claims) return (PAYING, SERVING);
        (uint8 s,,,,,) = bn.typeOf(bn.claimOf(c).ctype);
        return s == 0 ? (PAYING, SERVING) : (SERVING, PAYING);
    }

    function act(uint256 k) public returns (bool ok) {
        uint64 c = uint64(k % 2);
        (address respondent, address claimant) = _sides(c);
        if (k < 4) return _as(SERVING, paper[k]); // the settlements, those of claims not yet filed among them
        if (k < 6) return _as(respondent, abi.encodeCall(MiknahTerm.respondPay, (c, "")));
        if (k < 8) return _as(address(this), abi.encodeCall(MiknahTerm.advanceClaim, (c)));
        if (k == 8) return _as(PAYING, abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        if (k == 9) return _as(JUDGE_A, abi.encodeCall(Miknah.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)));
        if (k < 12) return _as(respondent, abi.encodeCall(MiknahTerm.contest, (c, ""))) && _as(claimant, abi.encodeCall(MiknahTerm.followUp, (c, "")));
        if (k == 12) return _as(JUDGE_A, abi.encodeCall(Miknah.rule, (id, uint64(1), sha256(ENTRY), 1, ENTRY, "")));
        if (k == 13) return _as(address(this), abi.encodeCall(Miknah.advance, (id, uint64(1)))) && bn.status().noJudge;
        if (k == 14) {
            vm.warp(vm.getBlockTimestamp() + 5 days);
            return true;
        }
        if (k == 15) return _file(state == 1 ? 0 : 2);
        return _file(state == 1 ? 1 : 3);
    }

    /// The first sum that does not hold, or nothing.
    function wrong() public view returns (string memory) {
        MiknahStore.Status memory s = bn.status();
        uint256 last = s.lastSet ? s.lastPeriod : (vm.getBlockTimestamp() - s.t0) / 10 days;
        // in arrears two of the paying side's claims carry one unit each, in advance one of them
        if (coin.moved(address(inst), SERVING_PAYOUT) > (last + 1) * FEE + 1) return "the dues of a period collected twice";
        if (coin.moved(address(inst), PAY_FUND) > (state == 0 ? 2 : FEE + 1)) return "the prepaid period given back twice";
        if (coin.balanceOf(address(inst)) != _parts()) return "the balance is not the parts";
        return "";
    }

    function _parts() internal view returns (uint256) {
        MiknahStore.Escrow memory e = bn.escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// Every act from here, and from each that lands every act again: how many landed, how many of them broke a sum, and
    /// the shortest sequence that did, as digits in base 32 after a one.
    function visit(uint256 depth, uint256 path) external returns (uint256 n, uint256 broke, uint256 least) {
        for (uint256 k = 0; k < ACTS; k++) {
            uint256 snap = vm.snapshotState();
            if (this.act(k)) {
                n++;
                uint256 here = path * 32 + k;
                if (bytes(this.wrong()).length != 0) (broke, least) = (broke + 1, least == 0 || here < least ? here : least);
                else if (depth > 1) {
                    (uint256 a, uint256 b, uint256 l) = this.visit(depth - 1, here);
                    (n, broke) = (n + a, broke + b);
                    if (l != 0 && (least == 0 || l < least)) least = l;
                }
            }
            vm.revertToStateAndDelete(snap);
        }
    }

    function _all(uint8 s) internal {
        _begin(s);
        assertEq(this.wrong(), "");
        (uint256 n, uint256 broke, uint256 least) = this.visit(vm.envOr("A5_ORDERS", uint256(3)), 1);
        console2.log("sequences whose last act landed", n);
        if (broke != 0) {
            console2.log("of them broke a sum", broke);
            console2.log("the shortest, its last act first:");
            for (; least > 1; least /= 32) console2.log("  act", least % 32);
        }
        assertEq(broke, 0, "a sum did not hold");
    }

    function test_a5_everyOrder_duesInArrears() public {
        _all(0);
    }

    function test_a5_everyOrder_prepaid() public {
        _all(1);
    }

    function test_a5_everyOrder_duesInAdvance() public {
        _all(2);
    }
}
