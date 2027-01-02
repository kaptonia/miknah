// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// A slate anybody writes on.
contract AdvSlate {
    bool public full;

    function write(bool v) external {
        full = v;
    }
}

/// Draws the first member not yet seated; answers nothing while the slate says that the bench is full.
contract AdvSlateRouter is IGaleedRouter {
    AdvSlate internal immutable slate;

    constructor(AdvSlate s) {
        slate = s;
    }

    function route(RouteView calldata v) external view returns (uint256) {
        require(!slate.full(), "nobody is free");
        for (uint256 i = 0; i < v.members.length; i++) {
            bool sat;
            for (uint256 k = 0; k < v.seated.length; k++) if (v.seated[k] == v.members[i]) sat = true;
            if (!sat) return i;
        }
        revert("the bench is empty");
    }
}

/// ADV seat, round A6, script 3: what the caller of a draw can arrange with a router.
contract AdvA6Router is AdvA6Kit {
    AdvSlate internal slate;

    function setUp() public {
        slate = new AdvSlate();
        _setUpKit(address(new AdvSlateRouter(slate)));
    }

    function _live() internal returns (uint256 i) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, 0, 120 ether, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("a type whose default pays"), 1, l);
        t.offer.claimTypes = cts;
        i = _openCase(t, quote, SERVING_PK, PAYING_PK);
        assertTrue(_draw(i));
        _must(i, PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "paid");
        // a false claim, answered and followed up; then the judge falls ill and leaves
        _must(i, SERVING, _file(0, 1), "file");
        _must(i, PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        _must(i, SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        assertTrue(_resign(i, 0));
        assertTrue(_st(i).pendingDraw);
        vm.roll(vm.getBlockNumber() + 1);
    }

    /// The next member would have ruled the claim false. The claimant writes on the slate and draws in one breath:
    /// the router answers nothing, the contract has no judge for good, and the default rung pays.
    function test_A6_note_aCallerArrangesThatTheRouterAnswersNothing() public {
        uint256 i = _live();
        uint256 snap = vm.snapshotState();
        assertTrue(_draw(i));
        assertEq(_seatJudge(i, 2), members[1], "the draw anybody makes");
        assertTrue(_rule(i, 3, 0), "and the claim is ruled");
        assertEq(_bn(i).claimOf(0).executed, 0);
        vm.revertToState(snap);

        slate.write(true);
        assertTrue(_draw(i));
        slate.write(false);
        assertTrue(_st(i).noJudge, "nobody, and nobody ever after");
        (bool ok,) = _as(i, STRANGER, abi.encodeCall(Miknah.redraw, (members, words)));
        assertFalse(ok);
        _must(i, SERVING, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "the default rung");
        assertEq(_bn(i).claimOf(0).executed, 120 ether, "the false claim pays");
    }

    /// With the same router while the contract opens, the same arrangement voids it and every unit goes home.
    function test_A6_router_theSameWhileActivatingIsAVoid() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 i = _openCase(guildTerms(GUILD, WORD, quote), quote, SERVING_PK, PAYING_PK);
        slate.write(true);
        assertTrue(_draw(i));
        assertEq(_st(i).terminal, 2);
        assertTrue(tok.balanceOf(SERVING) == s0 && tok.balanceOf(PAYING) == p0);
    }

    /// How many seats one side can open by its own acts: a seat for each type it holds and no more. The budget of
    /// 2,048 is spent by judges who leave.
    function test_A6_router_aSideAloneOpensASeatForEachTypeAndNoMore() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        ClaimType[] memory cts = new ClaimType[](16);
        for (uint256 k = 0; k < 16; k++) {
            Rung[] memory l = new Rung[](2);
            l[1] = rung(0, 0, 0, 0, 0, 1 ether, 1);
            cts[k] = ClaimType(0, 30 days, keccak256(abi.encode("type", k)), 0, l);
        }
        t.offer.claimTypes = cts;
        uint256 i = _openCase(t, quote, SERVING_PK, PAYING_PK);
        assertTrue(_draw(i));
        for (uint8 round = 0; round < 3; round++) {
            for (uint8 k = 0; k < 16; k++) {
                (bool ok,) = _as(i, SERVING, _file(k, 1));
                assertEq(ok, round == 0, "once each");
            }
            vm.warp(vm.getBlockTimestamp() + 8 days);
            for (uint64 k = 0; k < 16; k++) _as(i, SERVING, abi.encodeCall(MiknahTerm.advanceClaim, (k)));
        }
        assertEq(_st(i).seats, 17, "the standing seat and sixteen");
        // each judge who leaves brings the next with a seat for every claim still open, and no act of a side makes one leave
        assertEq(_standing(i), members[0]);
    }
}
