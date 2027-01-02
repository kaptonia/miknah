// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, ClaimType, Rung} from "../src/interfaces.sol";

/// SEC, round A5: the roots of the findings that changed the code in earlier rounds, looked for wherever else they
/// could stand. One test for each root, over every place the source has for it.
contract SECa5Roots is SECa5Kit {
    uint256 internal snap;

    function setUp() public {
        _kit();
        cfg.depositExtra = 1000 ether;
    }

    function _types3() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        cts[0] = _type(0, "the dues", 1, _three(rung(5000, 0, 0, 0, 0, 0, 1), rung(10000, 0, 0, 0, 0, 0, 1)));
        cts[1] = _type(0, "the dues once more", 1, _three(rung(5000, 0, 0, 0, 0, 0, 1), rung(10000, 10000, 0, 0, 0, 0, 1)));
        cts[2] = _type(1, "against the bond", 0, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
    }

    function _outcome(uint64 c) internal view returns (uint8 o, uint8 r, uint256 v) {
        MiknahStore.Claim memory k = bn.claimOf(c);
        return (k.outcome, k.ruledRung, k.executed);
    }

    // ------------------------------------------------------------------
    // root: a later event rewrites what a clock has decided
    // ------------------------------------------------------------------

    function test_a5_root_whatAClockDecidedStands() public {
        _open(_types3());
        _pay(0);
        assertEq(_judgeHas(), 0, "held while the period runs");
        _wait(uint256(PERIOD) + 1 days);
        _file(0, 0, 2);
        _file(0, 1, 2);
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (1, "")), "contest");
        uint256 due = _judgeHas();
        assertEq(due, 1 ether, "the first period ran out with this judge standing by");
        _wait(7 days + 1); // both windows have run out: the first's to respond, the second's to follow up
        snap = vm.snapshotState();
        _resign(0);
        // too late for either side, judge or no judge
        _refused(PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")), MiknahStore.WindowClosed.selector, "respond");
        _refused(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), MiknahStore.WindowClosed.selector, "contest");
        _refused(SERVING, abi.encodeCall(MiknahTerm.followUp, (1, "")), MiknahStore.WindowClosed.selector, "follow up");
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "the second");
        (uint8 o, uint8 r, uint256 v) = _outcome(1);
        assertEq(o, 5, "lapsed, and not at its default rung");
        assertEq(r + v, 0);
        // the lapse wrote the dues off, so that the first, executed on silence, moves nothing
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first");
        (o, r, v) = _outcome(0);
        assertEq(o, 2, "executed as filed, and not at its default rung");
        assertEq(r, 2);
        assertEq(v, 0);
        vm.revertToState(snap);
        _resign(0);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first, first");
        (o, r, v) = _outcome(0);
        assertEq(o, 2);
        assertEq(v, 100 ether, "the period running at the stop, whole");
    }

    /// With no judge a claim ends at the earlier of its type's default rung and the rung filed (s6).
    function test_a5_root_theDefaultRungIsNoLaterThanTheOneFiled() public {
        ClaimType[] memory cts = _types3();
        cts[0].noJudgeRung = 2;
        _open(cts);
        _wait(uint256(PERIOD) - 1 days);
        _file(0, 0, 1);
        _resign(0);
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        (uint8 o, uint8 r, uint256 v) = _outcome(0);
        assertEq(o, 6);
        assertEq(r, 1, "the rung filed");
        assertEq(v, 50 ether);
    }

    /// A ruling window that ran out stands on the record though the judge leaves by its other seat.
    function test_a5_root_theRulingWindowRanOut() public {
        _open(_types3());
        _wait(uint256(PERIOD));
        _file(0, 0, 2);
        _joined(0, 0);
        _wait(14 days + 1);
        _refused(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), 0, ENTRY, "")), MiknahStore.WindowClosed.selector, "rule");
        _refused(JUDGE_A, abi.encodeCall(Miknah.resign, (id, 1, sha256(ENTRY), ENTRY)), MiknahStore.WindowClosed.selector, "resign on it");
        _resign(0);
        assertEq(inst.seatOf(id, 0).state, 3);
        assertEq(inst.seatOf(id, 1).state, 4, "lapsed, not closed");
    }

    /// A notice that ran out fixes the stop and the last period; neither a claim nor the judge's leaving moves them,
    /// and a link that raises the notice moves neither while it runs.
    function test_a5_root_theNoticeRanOut() public {
        _open(_types3());
        _must(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
        uint256 stop = uint256(bn.status().t0) + 2 * uint256(PERIOD);
        _link(0, 0, 0, 0, 9);
        assertEq(bn.status().lastPeriod, 1, "a later link's notice does not reach a notice given");
        _wait(2 * uint256(PERIOD));
        _refused(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), MiknahStore.WrongPhase.selector, "notice twice");
        _refused(STRANGER, _linkData(1 ether, 1, 0, 0, 1), MiknahStore.WrongPhase.selector, "a stopped term takes no link");
        _wait(3 days);
        _file(0, 1, 2);
        assertEq(bn.claimOf(0).demand, 200 ether + 9 * 100 ether, "two periods, and the notice the chain's end states");
        assertEq(bn.status().tStop, stop);
        _resign(0);
        assertEq(bn.status().tStop, stop, "the stop is the notice's");
        assertEq(bn.status().lastPeriod, 1);
    }

    /// An offer that ran out is taken by nobody, whoever comes first.
    function test_a5_root_theOfferRanOut() public {
        cfg.auto_ = false;
        _open(_types3());
        _wait(3 days + 1);
        _refused(JUDGE_A, abi.encodeCall(Miknah.accept, (id, 0)), MiknahStore.WindowClosed.selector, "accept");
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, 0)), "advance");
        assertEq(bn.status().phase, 3);
        assertEq(bn.status().terminal, 2);
        assertEq(tok.balanceOf(address(inst)), 0);
    }

    // ------------------------------------------------------------------
    // root: one consent serves twice
    // ------------------------------------------------------------------

    function _act(string memory kind, uint64 c, uint256 pk) internal view returns (bytes memory) {
        return sign(pk, actionDigest(address(inst), claimHash(kind, c)));
    }

    function test_a5_root_aWordIsSpentOnce() public {
        _open(_types3());
        bytes memory link = _linkData(1 ether, 1, 0, 0, 1);
        _must(STRANGER, link, "register");
        _refusedWith(STRANGER, link, abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, 1), "the link again");
        _wait(uint256(PERIOD));
        // each word given by one side and delivered by the other
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        bytes[] memory s = new bytes[](1);
        for (uint8 i = 0; i < 2; i++) {
            (a[0], b[0], s[0]) = (i, 2, sign(SERVING_PK, actionDigest(address(inst), fileHash(i, 2))));
            bytes memory f = abi.encodeCall(MiknahTerm.fileClaim, (a, b, s));
            _must(PAYING, f, "file");
            _refused(PAYING, f, MiknahStore.TypeFiled.selector, "file again");
        }
        bytes memory d = abi.encodeCall(MiknahTerm.contest, (0, _act("Contest", 0, PAYING_PK)));
        _must(SERVING, d, "contest");
        _refused(SERVING, d, MiknahStore.NotOpen.selector, "contest again");
        d = abi.encodeCall(MiknahTerm.followUp, (0, _act("FollowUp", 0, SERVING_PK)));
        _must(PAYING, d, "follow up");
        _refused(PAYING, d, MiknahStore.NotOpen.selector, "follow up again");
        d = _settleData(0, 0, 10 ether, FOREVER);
        _must(SERVING, d, "settle");
        _refused(SERVING, d, MiknahStore.NotOpen.selector, "settle again");
        d = abi.encodeCall(MiknahTerm.respondPay, (1, _act("RespondPay", 1, PAYING_PK)));
        _must(SERVING, d, "respond");
        _refused(SERVING, d, MiknahStore.NotOpen.selector, "respond again");
        _refused(PAYING, abi.encodeCall(MiknahTerm.terminate, (0, sign(SERVING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Terminate()"))))))), MiknahStore.WrongPhase.selector, "notice after the stop");
        bytes memory w = sign(PAYING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
        d = abi.encodeCall(MiknahTerm.release, ("", w));
        _must(SERVING, d, "release");
        _refused(SERVING, d, MiknahStore.WrongPhase.selector, "release again");
        assertEq(tok.balanceOf(address(inst)), _judgeHas());
    }

    function _refusedWith(address who, bytes memory data, bytes memory err, string memory what) internal {
        (bool ok, bytes memory ret) = _as(who, data);
        assertFalse(ok, what);
        assertEq(ret, err, what);
    }

    // ------------------------------------------------------------------
    // root: what is settled is taken for what was paid
    // ------------------------------------------------------------------

    /// Payment in advance, one period begun. By every way that period can be done with: what a paying side's claim
    /// filed afterwards counts as paid ahead is the whole of its dues where the whole of them came in, and nothing
    /// otherwise.
    function _aheadAfter(uint256 way) internal returns (uint256) {
        uint256 s0 = vm.snapshotState();
        if (way == 0) _pay(0);
        if (way == 1) {
            tok.mint(address(inst), 101 ether);
            _must(STRANGER, abi.encodeCall(MiknahTerm.credit, (0)), "credit");
        }
        _wait(1 days);
        if (way >= 2 && way <= 9) _file(0, 0, way == 3 ? 1 : 2);
        if (way == 2 || way == 3) {
            _wait(7 days + 1);
            _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        }
        if (way == 4) _must(PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")), "respond");
        if (way == 5) _must(SERVING, _settleData(0, 0, 100 ether - 1, FOREVER), "one unit short");
        if (way == 6) _must(SERVING, _settleData(0, 0, 100 ether, FOREVER), "the whole");
        if (way >= 7 && way <= 9) _joined(0, 0);
        if (way == 7) _rule(1, 0);
        if (way == 8) _rule(1, 1);
        if (way == 9) {
            _resign(0);
            _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the default rung, half the dues");
        }
        if (way == 10 || way == 11) {
            if (way == 11) {
                _file(0, 3, 1); // the deposit, but for fifty of it
                _must(SERVING, _settleData(0, 0, bn.claimOf(0).demand - 50 ether, FOREVER), "settle");
                assertEq(bn.escrow().deposit, 50 ether);
            }
            _resign(0);
            _wait(6 days); // the period's due second has passed
            _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "the overdue dues");
        }
        if (way == 12) {
            _file(0, 1, 1); // half the dues and a period's notice: more than the dues come to, and not the dues
            assertEq(bn.claimOf(0).demand, 150 ether);
            _wait(7 days + 1);
            _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        }
        _file(1, 2, 1);
        MiknahStore.Status memory s = bn.status();
        uint256 d = bn.claimOf(uint64(s.claims) - 1).demand;
        assertEq(d == 0, s.paidThrough <= s.lastPeriod, "the view says the same");
        vm.revertToState(s0);
        return d;
    }

    function test_a5_root_paidIsReadFromTheMoney() public {
        (cfg.adv, cfg.bond) = (true, 500 ether);
        ClaimType[] memory cts = new ClaimType[](4);
        cts[0] = _types3()[0];
        cts[1] = _type(0, "half the dues, and the notice", 1, _two(rung(5000, 10000, 0, 0, 0, 0, 1)));
        cts[2] = _type(1, "the service stopped", 0, _two(rung(0, 0, 0, 0, 10000, 0, 1)));
        cts[3] = _type(0, "the deposit", 1, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
        _open(cts);
        uint8[13] memory whole = [1, 1, 1, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0];
        for (uint256 w = 0; w < 13; w++) {
            assertEq(_aheadAfter(w), uint256(whole[w]) * 100 ether, string.concat("way ", vm.toString(w)));
        }
    }

    // ------------------------------------------------------------------
    // root: a figure fixed at one moment is used at another
    // ------------------------------------------------------------------

    /// The fee of a claim is the fee of its demand, whatever was paid since (s8): it is what is said, and it is
    /// returned to the row it came from by every end but a ruling.
    function test_a5_stale_theFeeFollowsTheDemand() public {
        _open(_types3());
        _wait(uint256(PERIOD));
        _file(0, 0, 2);
        _pay(0);
        _pay(1);
        assertEq(inst.outcomeOf(id, 1, 2, "").shares[0], 0, "nothing left to rule");
        assertEq(inst.outcomeOf(id, 1, 2, "").rulingFee, 20 ether, "a tenth of the 200 claimed");
        uint256 r = bn.escrow().rowPaying;
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        assertEq(bn.claimOf(0).lfRespondent, 20 ether);
        assertEq(r - bn.escrow().rowPaying, 20 ether);
        _wait(7 days + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "lapse");
        assertEq(bn.escrow().rowPaying, r, "back in its row");
        _solvent();
    }

    /// A paying side who says nothing to a claim whose dues it has paid since loses nothing by it.
    function test_a5_stale_silenceAfterThePaymentCostsNothing() public {
        _open(_types3());
        _wait(uint256(PERIOD));
        _file(0, 0, 2);
        _pay(0);
        _pay(1);
        uint256 d = bn.escrow().deposit;
        _wait(7 days + 1);
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, 1)), "silence");
        assertEq(bn.escrow().deposit, d);
    }

    /// The part of the escrow a rung's `escrowBps` reads is its target; the money is what is left of it.
    function test_a5_stale_theTargetAndWhatIsLeft() public {
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _type(0, "half the deposit", 1, _two(rung(0, 0, 0, 5000, 0, 0, 1)));
        cts[1] = _type(0, "four fifths of it", 1, _two(rung(0, 0, 0, 8000, 0, 0, 1)));
        _open(cts);
        _file(0, 0, 1);
        _file(0, 1, 1);
        assertEq(bn.claimOf(0).demand, 750 ether);
        assertEq(bn.claimOf(1).demand, 1200 ether);
        uint256 b = _servingHas();
        _wait(7 days + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "the second");
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the first");
        assertEq(_servingHas() - b, 1500 ether, "the deposit once, and no more");
        _solvent();
    }

    /// A standby fee held for a running period is the period's own, whatever a link does to the dues after it was
    /// paid, and goes to the judge once.
    function test_a5_stale_theFeeHeldForAPeriod() public {
        _open(_types3());
        _pay(0);
        _link(400 ether, 1, 0, 0, 1);
        assertEq(bn.escrow().standbyHeld, 1 ether);
        _wait(uint256(PERIOD));
        _pay(1);
        assertEq(_judgeHas(), 1 ether, "the first period's");
        assertEq(bn.escrow().standbyHeld, 5 ether, "the second's, on dues of 500");
        _file(0, 0, 2);
        assertEq(bn.claimOf(0).demand, 0, "nothing unpaid");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "sweep");
        assertEq(_judgeHas(), 6 ether, "due at the stop");
        assertEq(bn.escrow().standbyHeld, 0);
        _solvent();
    }

    /// Every number a stranger can choose the moment of: the same `register`, sent on either side of a period's
    /// first second, moves the first period it counts from and nothing a period already begun costs.
    function test_a5_stale_aLinkSentLater() public {
        _open(_types3());
        bytes memory data = _linkData(50 ether, 1, 0, 0, 1);
        uint256 s0 = vm.snapshotState();
        for (uint256 late = 0; late < 3; late++) {
            _wait(late * uint256(PERIOD));
            _must(STRANGER, data, "register");
            for (uint64 n = 0; n < 5; n++) {
                (uint256 d,,) = bn.dueOf(n);
                assertEq(d, n <= late ? 100 ether : 150 ether);
            }
            vm.revertToState(s0);
        }
    }
}
