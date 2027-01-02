// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, ContractTerms, Rung} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// The stop of a term and the release that follows it (standard s6, s7, s10), by the calendar: who gives notice and
/// what overtakes it, and the first second at which a stranger may release, for every way the term stops and every
/// set of claim types filed.
contract SECa6Term is SECa6Kit {
    uint32 internal constant WA = 3 days;
    uint32 internal constant WB = 8 days;
    uint32 internal constant WC = 20 days;
    uint256 internal seen;
    uint256 internal released;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _fixed(uint8 claimant, uint32 window, string memory name) internal pure returns (ClaimType memory) {
        Rung[] memory l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, 0, 1 ether, 1);
        return ClaimType(claimant, window, keccak256(bytes(name)), 1, l);
    }

    function _openThree() internal {
        bytes memory quote = encodeQuote(_q6(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        t.offer.notice = 2;
        t.offer.claimTypes = new ClaimType[](3);
        t.offer.claimTypes[0] = _fixed(0, WA, "a");
        t.offer.claimTypes[1] = _fixed(1, WB, "b");
        t.offer.claimTypes[2] = _fixed(1, WC, "c");
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
    }

    // ------------------------------------------------------------------ the release that is due

    /// `how`: 0 a notice that ran out, 1 the first filing, 2 the judge's leaving. `set`: the types filed, one bit each,
    /// at the second of the stop.
    function _stop(uint256 how, uint256 set) internal returns (uint256 stop) {
        uint256 t0 = _st().t0;
        if (how == 0) {
            _must(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
            stop = t0 + 3 * uint256(P_);
            vm.warp(stop);
        } else {
            stop = t0 + 4 days;
            vm.warp(stop);
            if (how == 2) _must(JUDGE_A, _resignData(0), "resign");
        }
        for (uint8 i = 0; i < 3; i++) {
            if ((set >> i) & 1 == 1) _must(_side(i == 0 ? 0 : 1), _fileData(i, 1), "file");
        }
    }

    function _dueByTheText(uint256 stop, uint256 set, uint256 at) internal pure returns (bool) {
        if (set & 1 == 0 && at <= stop + WA) return false;
        if (set & 2 == 0 && at <= stop + WB) return false;
        if (set & 4 == 0 && at <= stop + WC) return false;
        return set == 0 || at > stop + ANSWER; // each filed claim ends by the silence that follows it
    }

    function oneX(uint256 how, uint256 set, uint256 k) external {
        _openThree();
        uint256 stop = _stop(how, set);
        assertEq(_st().tStop, stop, "the stop");
        uint256[9] memory after_ = [uint256(0), WA, WA + 1, ANSWER, ANSWER + 1, WB, WB + 1, WC, WC + 1];
        uint256 at = stop + after_[k];
        vm.warp(at);
        for (uint64 i = 0; i < _st().claims; i++) {
            _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (i)));
        }
        bool due = _dueByTheText(stop, set, at);
        (bool ok, bytes memory ret) = _as(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        assertEq(ok, due, "due by the text, taken by the code");
        if (!ok) assertEq(bytes4(ret), MiknahStore.NotParty.selector, "before it is due a release is the sides' own");
        else {
            released++;
            assertEq(_st().terminal, how == 2 ? 1 : 0);
        }
        seen++;
    }

    function test_a6_release_dueToTheSecond() public {
        for (uint256 how = 0; how < 3; how++) {
            for (uint256 set = how == 1 ? 1 : 0; set < 8; set++) {
                for (uint256 k = 0; k < 9; k++) {
                    uint256 snap = vm.snapshotState();
                    this.oneX(how, set, k);
                    (uint256 s, uint256 r) = (seen, released);
                    vm.revertToStateAndDelete(snap);
                    (seen, released) = (s, r);
                }
            }
        }
        assertEq(seen, 23 * 9);
        assertGt(released, 40);
        assertLt(released, seen);
    }

    // ------------------------------------------------------------------ a notice

    /// Notice by side `by`, landed by side `lander`, at second `at` of period 1; two more periods follow it.
    function noticeX(uint8 by, uint8 lander, uint256 at, uint256 then_, bool judge) external {
        _openThree();
        uint256 t0 = _st().t0;
        vm.warp(t0 + P_ + at);
        bytes memory w = by == lander ? bytes("") : _word(by, keccak256(abi.encode(keccak256("Terminate()"))));
        _must(_side(lander), abi.encodeCall(MiknahTerm.terminate, (by, w)), "notice");
        uint256 stop = t0 + 4 * uint256(P_);
        assertEq(_st().lastPeriod, 3, "the period running and two more");
        assertEq(_st().tStop, stop);
        assertEq(_st().openClaims, 0);
        // whoever would give it again, on either side's word
        _refused(SERVING, abi.encodeCall(MiknahTerm.terminate, (0, "")), MiknahStore.WrongPhase.selector, "once");
        _refused(PAYING, abi.encodeCall(MiknahTerm.terminate, (1, "")), MiknahStore.WrongPhase.selector, "once");
        // a filing or the judge's leaving at a second of its own
        uint256 when = then_ == 0 ? t0 + P_ + at : then_ == 1 ? t0 + 2 * uint256(P_) : stop + then_ - 3;
        vm.warp(when);
        if (judge) _must(JUDGE_A, _resignData(0), "resign");
        else _must(PAYING, _fileData(2, 1), "file");
        bool overtaken = when < stop;
        assertEq(_st().tStop, overtaken ? when : stop, "the stop");
        assertEq(_st().lastPeriod, overtaken ? (when - t0) / P_ : 3, "the last period");
        // the windows run from that second
        vm.warp(uint256(_st().tStop) + WB);
        _must(PAYING, _fileData(1, 1), "the window's last second");
        seen++;
    }

    function test_a6_notice_andWhatOvertakesIt() public {
        uint256[3] memory ats = [uint256(0), 5 days, uint256(P_) - 1];
        for (uint256 x = 0; x < 3 * 4 * 5 * 2; x++) {
            uint256 snap = vm.snapshotState();
            this.noticeX(uint8((x / 3) % 2), uint8((x / 6) % 2), ats[x % 3], (x / 12) % 5, x / 60 == 1);
            uint256 s = seen;
            vm.revertToStateAndDelete(snap);
            seen = s;
        }
        assertEq(seen, 120);
    }
}
