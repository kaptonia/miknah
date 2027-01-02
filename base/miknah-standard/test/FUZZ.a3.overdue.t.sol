// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// What a contract with no judge pays before anything else (s6, step 3): the dues of every period of the term whose due
/// second has passed, out of the deposit as far as it reaches; not a second before, and none past the last. The due second
/// itself, and the seconds beside it, are among the draws.
contract FuzzA3Overdue is MiknahBase {
    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function testFuzz_a3_overdueDuesAreDueTheSecondAfter(uint256 seed) public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        uint256 p = 1 days + _r(seed, 1) % 40 days;
        (t.offer.period, t.offer.dueOffset) = (uint32(p), uint32(_r(seed, 2) % 3 == 0 ? 0 : _r(seed, 3) % 100 days));
        t.offer.inAdvance = _r(seed, 4) % 2 == 0;
        t.offer.depositPeriods = uint32(1 + _r(seed, 5) % 5);
        (Miknah m, bytes32 id) = open(t, quote);
        uint256 t0 = vm.getBlockTimestamp();
        // some way into period `last` the judge leaves: the term's last period is that one, and nothing is settled
        uint256 last = _r(seed, 6) % 7;
        vm.warp(t0 + last * p + _r(seed, 7) % p);
        bytes32 entry = sha256(RESIGNATION);
        judgeCall();
        m.resign(id, 0, entry, RESIGNATION);
        // to the due second of one of the periods, or beside it, where that is ahead
        uint256 first = t0 + (t.offer.inAdvance ? 0 : p) + t.offer.dueOffset; // when period 0 falls due
        uint256 to = first + (_r(seed, 8) % (last + 2)) * p + _r(seed, 9) % 3 - 1;
        if (to > vm.getBlockTimestamp()) vm.warp(to);
        _swept(m, first, p, last, uint256(t.offer.depositPeriods) * 100 ether);
    }

    function _swept(Miknah m, uint256 first, uint256 p, uint256 last, uint256 deposit) internal {
        uint256 due;
        while (due <= last && first + due * p < vm.getBlockTimestamp()) due++;
        uint256 sum = due * 100 ether;
        m.sweep(address(this), address(tok));
        MiknahStore.Status memory s = MiknahBench(address(m)).status();
        assertEq(s.settled, due, "the periods whose due second has passed");
        assertEq(s.paidThrough, sum <= deposit ? due : 0, "paid in full, or not at all said so");
        assertEq(tok.balanceOf(SERVING_PAYOUT), sum < deposit ? sum : deposit, "out of the deposit, as far as it reaches");
        assertEq(MiknahBench(address(m)).escrow().deposit, sum < deposit ? deposit - sum : 0);
    }
}
