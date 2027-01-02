// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, Rung} from "../src/interfaces.sol";

/// SEC, round A5: sentences of the standard's document against the code.
contract SECa5Doc is SECa5Kit {
    function setUp() public {
        _kit();
        cfg.depositExtra = 2000 ether;
    }

    function _duesAnd(uint256 fixed_) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        cts[0] = _type(0, "the dues", 1, _two(rung(10000, 0, 0, 0, 0, fixed_, 1)));
        cts[1] = _type(0, "another matter", 1, _two(rung(0, 0, 0, 0, 0, 900 ether, 1)));
        cts[2] = _type(1, "against the bond", 0, _two(rung(0, 0, 0, 10000, 0, 0, 1)));
    }

    /// s7: "The unit of an own period still running when the term stops stays unowed under payment in arrears".
    /// The last period counts whole (s8), so that a unit still running at the stop is owed where it ends inside
    /// that period, and so are the units that had not begun; what stays unowed is the unit still running when the
    /// last period ends.
    function test_a5_note_theUnitRunningAtTheStop() public {
        _open(_duesAnd(0));
        _link(10 ether, 2, 7 days, 0, 1); // ten every seven days, from the first second of period 1
        _wait(uint256(PERIOD) + 3 days);
        (uint256 d,,) = bn.dueOf(1);
        assertEq(d, 140 ether, "four units end inside period 1: on its days 7, 14, 21 and 28");
        _file(0, 0, 1);
        assertEq(bn.status().tStop, vm.getBlockTimestamp(), "the term stops on day 3, in the first unit");
        assertEq(bn.claimOf(0).demand, 240 ether, "period 0, period 1 and all four units");
        _wait(7 days + 1);
        uint256 b = _servingHas();
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        assertEq(_servingHas() - b, 240 ether, "and collected");
    }

    /// The same item where the term stops by a notice that runs out: the unit that crosses the end is not owed.
    function test_a5_note_theUnitRunningAtTheEndOfTheLastPeriod() public {
        _open(_duesAnd(0));
        _link(10 ether, 2, 7 days, 0, 1);
        _must(SERVING, abi.encodeCall(MiknahTerm.terminate, (0, "")), "notice in period 0, the last is period 1");
        _wait(2 * uint256(PERIOD) + 1);
        _file(0, 0, 1);
        assertEq(bn.claimOf(0).demand, 240 ether, "the unit running on days 28 to 35 is not owed");
    }

    /// s7: "and under payment in advance the unit paid at its start stays with the serving side". Where the paying
    /// side holds a claim with a prepaid part, that part counts the last period's dues with the units that fall
    /// due in it, and a unit paid at its start comes back; and the units that begin after the stop, inside the
    /// last period, are owed.
    function test_a5_note_theUnitPaidAhead() public {
        (cfg.adv, cfg.bond) = (true, 3000 ether);
        ClaimType[] memory cts = _duesAnd(0);
        cts[2] = _type(1, "the service stopped", 0, _two(rung(0, 0, 0, 0, 10000, 0, 1)));
        _open(cts);
        _link(1200 ether, 2, 360 days, 0, 1); // twelve hundred a year, the first at the start of period 1
        _link(10 ether, 2, 7 days, 0, 1);
        _pay(0);
        _wait(uint256(PERIOD) + 3 days);
        _file(0, 1, 1); // the serving side stops the term on day 3 of period 1
        (uint256 d,,) = bn.dueOf(1);
        assertEq(d, 1350 ether, "the base dues, the year's unit, and five sevenths begun on days 0, 7, 14, 21 and 28");
        _pay(1);
        _file(1, 2, 1);
        assertEq(bn.claimOf(1).demand, 1350 ether, "the unit paid at its start is claimed back with the period");
        _wait(7 days + 1);
        uint256 b = _payingHas();
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "silence");
        assertEq(_payingHas() - b, 1350 ether);
    }

    /// s2a says of `RespondPay`, `Contest` and `FollowUp` that a word given before the claim exists holds for
    /// whatever claim takes the number. So does a `Settle`, until its expiry: here the two sides signed 100 for
    /// "claim 0" having the dues in mind, the serving side files another matter first, and the claim on the dues
    /// is still to come.
    function test_a5_note_aSettlementNamesItsClaimByNumberAlone() public {
        _open(_duesAnd(0));
        _wait(uint256(PERIOD) + 1 days);
        bytes memory data = _settleData(0, 0, 100 ether, FOREVER);
        _refused(SERVING, data, MiknahStore.BadClaim.selector, "no claim has the number yet");
        uint256 b = _servingHas();
        _file(0, 1, 1);
        _must(SERVING, data, "settle");
        assertEq(_servingHas() - b, 100 ether, "the other matter, at the figure meant for the dues");
        _file(0, 0, 1);
        assertEq(bn.claimOf(1).demand, 200 ether, "the dues, claimed whole");
    }
}
