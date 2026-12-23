// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// Reader S, round 3: the standard document against the new bytes.
contract ReaderSRound3 is MiknahBase {
    function setUp() public {
        setUpBase();
    }

    function _bench(Miknah inst) internal pure returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _one(Miknah inst, address by, uint8 ty, uint8 rg) internal {
        uint8[] memory t = new uint8[](1);
        uint8[] memory r = new uint8[](1);
        bytes[] memory s = new bytes[](1);
        (t[0], r[0]) = (ty, rg);
        vm.prank(by);
        term(inst).fileClaim(t, r, s);
    }

    /// R2-L1 on the new bytes: the resignation on the windowless standing seat is taken; the claim's seat whose
    /// ruling window ran out takes `lapsed`, the standing seat `resigned`.
    function test_resignTaken_otherSeatLapsed() public {
        (Miknah inst, bytes32 id,,) = openLive();
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1);
        _one(inst, SERVING, 0, 1);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.warp(inst.seatOf(id, 1).windowEnd + 1);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION);
        assertEq(inst.seatOf(id, 0).state, 3, "resigned");
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed");
        assertTrue(_bench(inst).status().noJudge);
    }

    /// Standard s12 "`paidThrough`, below which every period was paid in full (s8)": with no judge, step 3 pays
    /// periods 0 to 4 out of a deposit of 300 against dues of 500 and does not move `paidThrough`; a claim the
    /// respondent then pays for the last period moves it past every period, those short-paid ones included.
    function test_paidThroughPassesPeriodsPaidShort() public {
        (Miknah inst, bytes32 id,,) = openLive();
        vm.warp(vm.getBlockTimestamp() + 5 * PERIOD + 6 days); // periods 0..4 have fallen due, period 5 runs
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        inst.resign(id, 0, h, RESIGNATION); // no judge: the term stops at period 5
        _one(inst, SERVING, 0, 1); // step 3 first: 300 of the 500 due, periods 0..4 marked settled
        MiknahStore.Status memory s = _bench(inst).status();
        assertEq(s.settled, 5);
        assertEq(s.paidThrough, 0, "periods 0..4 were paid short");
        assertEq(_bench(inst).claimOf(0).demand, 100 ether, "period 5 alone");
        vm.prank(PAYING);
        term(inst).respondPay(0, "");
        s = _bench(inst).status();
        assertEq(s.paidThrough, 6, "now every period below 6 counts as paid in full");
    }

    /// Standard s5's exception: "a quote whose price does not answer, or an amount past 2^256 - 1, is reported
    /// (RateStale, FeeOverflow) without the funds' bindings having been read". An escrow past 2^256 - 1 under a
    /// direct quote is reported after the funds are read: FundUnbound.
    function test_escrowOverflowStillReadsTheFunds() public {
        fundBoth();
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.fee = type(uint256).max - 10; // dueOf and the paying total pass 2^256 - 1
        t.offer.depositPeriods = 1;
        t.offer.depositExtra = 0;
        t.payingFund = address(0xF00D); // never bound
        Miknah inst = deployProxy(t);
        (bytes memory ss, bytes memory ps) = (servingSig(t), payingSig(t));
        vm.expectRevert(MiknahStore.FundUnbound.selector);
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        // bound, the same terms answer FeeOverflow
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        t2.offer.fee = type(uint256).max - 10;
        t2.offer.depositPeriods = 1;
        t2.offer.depositExtra = 0;
        Miknah inst2 = deployProxy(t2);
        (ss, ps) = (servingSig(t2), payingSig(t2));
        vm.expectRevert(MiknahStore.FeeOverflow.selector);
        inst2.init(t2, quote, ss, ps, new address[](0), new bytes32[](0));
    }
}
