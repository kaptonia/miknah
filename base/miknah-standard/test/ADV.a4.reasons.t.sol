// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// A feed that answers what it is told.
contract FeedA4 {
    int256 internal answer;
    uint8 public constant decimals = 8;

    function set(int256 a) external {
        answer = a;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, block.timestamp, block.timestamp, 1);
    }
}

/// ADV seat, round A4, scripts 3, 4, 6 and 7: the roads let pass because "both sides agree to it", walked from where
/// the reason does not stand, against the judge first of all; the last coin after hundreds of links; and a link
/// signed for one chain carried to the other in each of the three forms of consent.
contract AdvA4Reasons is AdvA4Kit {
    uint256 internal rnd;

    function setUp() public {
        setUpBase();
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "reasons")));
        return n == 0 ? 0 : rnd % n;
    }

    function _judges() internal view returns (uint256 c) {
        (, c) = inst.accountOf(JUDGE_A, address(tok));
    }

    function _releaseBoth() internal returns (bool ok) {
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.release, ("", sign(pk[1], actionDigest(address(inst), h)))));
    }

    /// Dues paid through the instance, the judge standing by to the period's last second, and both sides release in
    /// that second: the year's standby fee goes back to the paying side. A second later it is the judge's.
    function test_A4_R_aReleaseInsideThePeriodTakesTheFeeBack() public {
        fundBoth();
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.period = 365 days;
        _begin(t, quote);
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "the year is paid");
        assertEq(bn.escrow().standbyHeld, 1 ether);
        assertEq(bn.status().settled, 1, "and settled, as a judge's desk reads it");
        uint256 end = vm.getBlockTimestamp() + 365 days;
        vm.warp(end - 1);
        uint256 snap = vm.snapshotState();
        assertTrue(_releaseBoth());
        assertEq(_judges(), 0, "a year on the seat, and nothing");
        vm.revertToState(snap);
        vm.warp(end);
        assertTrue(_releaseBoth());
        assertEq(_judges(), 1 ether);
    }

    /// The service paid by one-time items of the links, the dues brought to nothing: no standby fee is asked for.
    function test_A4_R_oneTimeSumsCarryNoStandby() public {
        openAt(100 ether, 0);
        for (uint256 i = 0; i < 6; i++) {
            _newLink(0, 300 ether, 50 ether, 1);
            if (i == 0) _item(-100 ether, 1, 0, 0);
            _item(100 ether, 0, 0, 0);
            (bool ok,) = _register();
            assertTrue(ok);
            vm.warp(vm.getBlockTimestamp() + PERIOD);
        }
        assertEq(tok.balanceOf(SERVING_PAYOUT), 600 ether, "six periods of service paid");
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (0)), "pay 0"); // the one period under dues of 100
        for (uint64 n = 1; n < 6; n++) _must(_p(), abi.encodeCall(MiknahTerm.pay, (n)), "pay");
        assertEq(_judges(), 1 ether, "the fee over the first period alone");
    }

    function openAt(uint256 fee, uint256 cap) internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        q.amountCap = cap;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.fee = fee;
        _begin(t, quote);
    }

    /// The cap of the judge's quote is tested against the base dues alone, as the document law has it: an item on a
    /// period of its own, of the base period's own length, takes the dues of a period to any figure.
    function test_A4_R_ownPeriodItemsPassTheCap() public {
        openAt(100 ether, 100 ether);
        _newLink(3, 0, 50 ether, 1);
        _item(1, 1, 0, 0);
        (bool ok, bytes memory ret) = _register();
        assertFalse(ok, "one unit of base dues past the cap");
        assertEq(ret, abi.encodeWithSignature("BadAmendment(uint8)", 8));
        _newLink(3, 0, 50 ether, 1);
        _item(100_000 ether, 2, PERIOD, 0);
        (ok,) = _register();
        assertTrue(ok);
        (uint256 d,,) = bn.dueOf(1);
        assertEq(d, 100_100 ether, "a thousand times the cap");
    }

    /// A quote by reference, opened in the one second its feed says the token is worth a thousand times more: the
    /// four figures are frozen a thousand times too small, for every ruling of the contract's life.
    function test_A4_R_theFeedsWorstSecondIsTheJudgesForLife() public {
        fundBoth();
        FeedA4 f = new FeedA4();
        f.set(1e8);
        Q memory q = defaultQuote(true);
        (q.feeUnit, q.feedToken, q.maxStale) = (address(tok), address(f), 3600);
        (q.feeBps, q.feeFixed, q.feeMin, q.feeMax) = (0, 30 ether, 30 ether, 60 ether);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        f.set(1000e8);
        _begin(t, quote);
        f.set(1e8);
        assertEq(bn.escrow().lf, 0.03 ether, "a fee of thirty, for life at three hundredths");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _must(_s(), _fileData(0, 1), "file");
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        assertEq(inst.outcomeOf(id, 1, 1, "").rulingFee, 0.03 ether);
    }

    /// An item on a period of its own when the term stops inside one of its periods: in arrears the unit running is
    /// owed by nobody, in advance the unit taken is given back by nobody; the side that gives notice picks the day.
    function test_A4_R_theOwnPeriodRunningAtTheStop() public {
        for (uint256 k = 0; k < 2; k++) {
            uint256 snap = vm.snapshotState();
            fundBoth();
            bytes memory quote = encodeQuote(defaultQuote(true));
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            t.offer.inAdvance = k == 1;
            _begin(t, quote);
            uint256 t0 = vm.getBlockTimestamp();
            _newLink(3, 0, 50 ether, 1);
            _item(1200 ether, 2, 12 * PERIOD, 0); // 1,200 a year of twelve periods, from period 1
            (bool ok,) = _register();
            assertTrue(ok);
            uint256 last = k == 0 ? 11 : 1; // the paying side leaves a period early, the serving side after the first
            uint256 had;
            for (uint64 n = 0; n <= last; n++) {
                vm.warp(t0 + n * uint256(PERIOD));
                if (n + 1 == last) _must(k == 0 ? _p() : _s(), abi.encodeCall(MiknahTerm.terminate, (uint8(1 - k), "")), "notice");
                _must(_p(), abi.encodeCall(MiknahTerm.pay, (n)), "pay");
                (uint256 d,,) = bn.dueOf(n);
                had += d;
            }
            assertEq(bn.status().lastPeriod, last);
            assertEq(tok.balanceOf(SERVING_PAYOUT), had);
            console2.log(k == 0 ? "in arrears, eleven of twelve periods served; of 1,200:" : "in advance, one of twelve periods served; of 1,200:", (had - (last + 1) * 100 ether) / 1 ether);
            assertEq(had - (last + 1) * 100 ether, k == 0 ? 0 : 1200 ether);
            vm.revertToStateAndDelete(snap);
        }
    }

    /// Hundreds of links, dues up and down, periods paid and left, own-period items, sums held to a later day; then
    /// the judge goes, and the clock and strangers bring every coin out.
    function test_A4_R_theLastCoinAfterHundredsOfLinks() public {
        for (uint256 k = 0; k < 6; k++) {
            uint256 snap = vm.snapshotState();
            rnd = uint256(keccak256(abi.encode("coins", k)));
            _long(k);
            vm.revertToStateAndDelete(snap);
        }
    }

    function _long(uint256 k) internal {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance, t.offer.servingRowBy) = (12, 24, k % 2 == 0, uint8(k / 2 % 2));
        _begin(t, quote);
        uint256 all = tok.balanceOf(SERVING) + tok.balanceOf(PAYING) + tok.balanceOf(address(inst));
        uint256 sums;
        for (uint256 i = 0; i < 250; i++) {
            vm.warp(vm.getBlockTimestamp() + _r(3) * 12);
            _newLink(uint32(1 + _r(4)), int256(_r(2) * 1 ether), 1 + _r(100 ether), uint32(1 + _r(3)));
            (,, uint256 d,,) = bn.head();
            if (_r(2) == 0) _item(int256(1 + _r(3 ether)), 1, 0, 0);
            else if (d > 1) _item(-int256(_r(d)) - 1, 1, 0, 0);
            if (i % 50 == 7) _item(int256(1 + _r(1 ether)), 2, uint32(1 + _r(60)), 0);
            if (_r(12) == 0) {
                _item(_r(2) == 0 ? int256(1 ether) : -int256(1 ether), 0, 0, uint64(vm.getBlockTimestamp() + 1 + _r(400 days)));
                sums++;
            }
            (bool ok,) = _register();
            assertTrue(ok, "link");
            if (_r(3) != 0 && bn.status().settled * 12 + bn.status().t0 <= vm.getBlockTimestamp()) {
                _must(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)), "pay");
            }
        }
        _ended(all, sums);
    }

    function _ended(uint256 all, uint256 sums) internal {
        if (_r(2) == 0) _must(_s(), _fileData(0, uint8(1 + _r(2))), "file");
        _must(_p(), _fileData(1, 1), "file");
        (bool ok,) = _resign(JUDGE_A, 0);
        assertTrue(ok);
        vm.warp(vm.getBlockTimestamp() + 7 days + 1);
        for (uint64 i = 0; i < bn.status().claims; i++) _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)), "advance");
        vm.warp(vm.getBlockTimestamp() + 30 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "release");
        vm.warp(vm.getBlockTimestamp() + 400 days);
        for (uint256 i = 0; i < sums; i++) _must(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (i)), "the held sum");
        if (_judges() != 0) _must(JUDGE_A, abi.encodeCall(Miknah.withdraw, (address(tok), JUDGE_A, JUDGE_A)), "withdraw");
        assertEq(tok.balanceOf(address(inst)), 0, "nothing stays");
        assertEq(bn.escrow().unpaid + bn.escrow().onceHeld + bn.escrow().locked, 0);
        assertEq(tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) + tok.balanceOf(PAYING) + tok.balanceOf(JUDGE_A), all, "and nothing is lost");
    }

    /// The same contract on two chains, the same next link: signed on one, recorded on one, and given by call by the
    /// key both chains know. None of it registers the link on the other.
    function test_A4_R_aLinkStaysOnItsChain() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _begin(t, quote); // under the chain the test runs on, the tests' 31337, for both
        _newLink(3, 0, 50 ether, 1);
        _item(900 ether, 1, 0, 0);
        uint256 home = 31337; // not read from the chain: the optimizer would read it again after the switch
        bytes memory signedHere = _linkData();
        bytes32 h = verifier.hashAmendment(lk);
        bytes32 here = verifier.digest(address(inst), h);
        vm.prank(SERVING);
        logic.consent(SERVING, here);
        vm.prank(PAYING);
        logic.consent(PAYING, here);
        vm.chainId(11155111);
        assertTrue(verifier.digest(address(inst), h) != here);
        (bool ok, bytes memory ret) = _as(STRANGER, signedHere);
        assertEq(ret, abi.encodeWithSignature("BadServingSig()"), "both signatures");
        (ok, ret) = _as(STRANGER, abi.encodeCall(MiknahTerm.register, (lk, "", "")));
        assertEq(ret, abi.encodeWithSignature("BadServingSig()"), "both records, on the very same logic");
        (ok, ret) = _as(SERVING, abi.encodeCall(MiknahTerm.register, (lk, "", sign(PAYING_PK, here))));
        assertEq(ret, abi.encodeWithSignature("BadPayingSig()"), "one side's call, the other's signature from the other chain");
        (ok, ret) = _as(PAYING, abi.encodeCall(MiknahTerm.register, (lk, "", "")));
        assertEq(ret, abi.encodeWithSignature("BadServingSig()"), "and the other way about");
        vm.chainId(home);
        (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.register, (lk, "", "")));
        assertTrue(ok, "at home the records are enough");
    }
}
