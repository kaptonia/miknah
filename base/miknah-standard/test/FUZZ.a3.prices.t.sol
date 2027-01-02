// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {FuzzToken, FuzzFeed} from "./Fuzz.Support.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// A quote by reference, priced once at `init` (s5): the four amounts brought into the settlement token by the text's own
/// formula, each rounded up, and `RateStale` exactly where a feed is late by a second more than the quote allows, ahead of
/// the clock, not positive, 2^128 or more, or a `decimals()` is past 36. The last second a feed is fresh is among the draws.
contract FuzzA3Prices is MiknahBase {
    bytes32 internal constant PRICED = keccak256("Priced(address,uint256,uint256,uint256,uint256,uint256,uint256,uint64)");

    FuzzToken internal unit;
    FuzzToken internal coin;

    function setUp() public {
        setUpBase();
        (unit, coin) = (new FuzzToken(), new FuzzToken());
        coin.mint(SERVING, 1e40);
        coin.mint(PAYING, 1e40);
        vm.prank(SERVING);
        coin.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        coin.approve(address(logic), type(uint256).max);
    }

    struct Feed {
        FuzzFeed at;
        uint256 price;
        uint256 dec;
        uint256 when;
        bool ok;
    }

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    /// One feed: mostly good, and now and then at one of the edges.
    function _feed(uint256 r, uint256 stale) internal returns (Feed memory f) {
        uint256 now_ = vm.getBlockTimestamp();
        f.at = new FuzzFeed();
        f.price = 1 + _r(r, 1) % 1e12;
        f.dec = _r(r, 2) % 13;
        f.when = now_ - _r(r, 3) % (stale + 1);
        f.ok = true;
        int256 answer = int256(f.price);
        uint256 odd = _r(r, 4) % 16;
        if (odd < 3) f.when = now_ - stale; // the last second still fresh
        else if (odd == 3) (f.when, f.ok) = (now_ - stale - 1, false);
        else if (odd == 4) (f.when, f.ok) = (now_ + 1, false);
        else if (odd == 5) f.when = now_;
        else if (odd == 6) (answer, f.ok) = (0, false);
        else if (odd == 7) (answer, f.ok) = (-answer, false);
        else if (odd == 8) (answer, f.ok) = (int256(uint256(1) << 128), false);
        else if (odd == 9) (f.dec, f.ok) = (37, false);
        f.at.set(answer, uint8(f.dec), f.when);
    }

    /// ceil(x * pU * 10^(dT + decT) / (pT * 10^(dU + decU))), zero staying zero; the draws keep both products far from the
    /// word's end.
    function _brought(uint256 x, Feed memory ft, Feed memory fu, uint256 decT, uint256 decU) internal pure returns (uint256) {
        uint256 num = x * fu.price * 10 ** (ft.dec + decT);
        uint256 den = ft.price * 10 ** (fu.dec + decU);
        return num / den + (num % den == 0 ? 0 : 1);
    }

    function testFuzz_a3_pricedOnceAndOnTime(uint256 seed) public {
        uint256 stale = _r(seed, 1) % 1 days;
        Feed memory ft = _feed(_r(seed, 2), stale);
        Feed memory fu = _feed(_r(seed, 3), stale);
        bool one = _r(seed, 4) % 4 == 0; // no feed for the settlement token: a price of 1, no decimals, no clock
        if (one) (ft.price, ft.dec, ft.ok) = (1, 0, true);
        (uint256 decT, uint256 decU) = (_r(seed, 5) % 13, _r(seed, 6) % 19);
        coin.setDecimals(uint8(decT));
        unit.setDecimals(uint8(decU));
        Q memory q = defaultQuote(true);
        (q.token, q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) =
            (address(coin), address(unit), one ? address(0) : address(ft.at), address(fu.at), uint32(stale));
        (q.feeFixed, q.feeMin) = (_r(seed, 7) % 1e12, _r(seed, 8) % 1e12);
        (q.feeMax, q.amountCap) = (_r(seed, 9) % 3 == 0 ? 0 : _r(seed, 10) % 1e12, 0);
        ContractTerms memory t = namedTerms(JUDGE_A, encodeQuote(q));
        t.offer.token = address(coin);
        Miknah m = deployProxy(t);
        bytes memory quote = encodeQuote(q);
        (bytes memory ss, bytes memory ps) = (servingSig(t), payingSig(t));
        bool good = ft.ok && fu.ok;
        uint256[3] memory want;
        if (good) {
            want[0] = _brought(q.feeFixed, ft, fu, decT, decU);
            want[1] = _brought(q.feeMin, ft, fu, decT, decU);
            want[2] = _brought(q.feeMax, ft, fu, decT, decU);
        } else {
            vm.expectRevert(MiknahStore.RateStale.selector);
        }
        vm.recordLogs();
        m.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        if (good) _held(m, q, want, one ? fu.when : fu.when < ft.when ? fu.when : ft.when);
    }

    /// The contract keeps the three amounts, says them, and prices its rows by them.
    function _held(Miknah m, Q memory q, uint256[3] memory want, uint256 at) internal view {
        Vm.Log[] memory logs = vm.getRecordedLogs();
        bool said;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].topics[0] != PRICED) continue;
            said = true;
            (address u, uint256 a, uint256 b, uint256 c, uint256 cap,,, uint64 when) =
                abi.decode(logs[i].data, (address, uint256, uint256, uint256, uint256, uint256, uint256, uint64));
            assertEq(u, q.feeUnit);
            assertEq(a, want[0], "feeFixed");
            assertEq(b, want[1], "feeMin");
            assertEq(c, want[2], "feeMax");
            assertEq(cap, 0);
            assertEq(when, at, "the older of the two prices' seconds");
        }
        assertTrue(said);
        // the deposit of three periods is the larger of the two parts the fee is read on
        uint256 lf = want[0] + 300 ether * uint256(q.feeBps) / 10000;
        if (want[1] != 0 && lf < want[1]) lf = want[1];
        if (want[2] != 0 && lf > want[2]) lf = want[2];
        assertEq(MiknahBench(address(m)).escrow().lf, lf, "a row's fee");
    }
}
