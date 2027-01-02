// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// How long a claim followed up can wait on the guild track (standard s4; the client notice, rule 8): every member of
/// the pool may take the seat at the last second of its offer and then let its whole ruling window run out.
contract SECa6Wait is SECa6Kit {
    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _dispute() internal {
        _must(SERVING, _fileData(0, 2), "file");
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
    }

    /// The seconds from the follow-up to the default rung, every stranger's act made at its first second.
    function _longest(uint256 n, bool auto_) internal returns (uint256) {
        _pool(n);
        _begin(true, auto_);
        _next();
        _must(STRANGER, _drawData(), "draw");
        if (!auto_) _must(_judge(0), abi.encodeCall(Miknah.accept, (id, 0)), "accept");
        _dispute();
        uint256 from = vm.getBlockTimestamp();
        uint64 seat = 1;
        for (uint256 k = 0; k < n; k++) {
            vm.warp(inst.seatOf(id, seat).windowEnd + 1);
            _must(STRANGER, abi.encodeCall(Miknah.advance, (id, seat)), "lapse");
            assertEq(inst.seatOf(id, seat).state, 4);
            if (k + 1 == n) break;
            _next();
            _must(STRANGER, _drawData(), "draw");
            uint64 standing = uint64(_st().standing - 1);
            if (!auto_) {
                vm.warp(inst.seatOf(id, standing).windowEnd);
                _must(_judge(standing), abi.encodeCall(Miknah.accept, (id, standing)), "the offer's last second");
            }
            seat = standing + 1;
        }
        _next();
        _must(STRANGER, _drawData(), "nobody is left");
        assertTrue(_st().noJudge);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the default rung");
        return vm.getBlockTimestamp() - from;
    }

    function test_a6_wait_consentCarried_oneRulingWindowForEachMember() public {
        assertEq(_longest(4, true), 4 * (uint256(RULING) + 1));
    }

    function test_a6_wait_offers_anOfferWindowMoreForEachMemberAfterTheFirst() public {
        assertEq(_longest(4, false), 4 * (uint256(RULING) + 1) + 3 * uint256(OFFER));
    }
}
