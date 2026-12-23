// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";

/// The FUZZ seat's round-2 tests on the code that round changed: the held standby fee and who settles it, respondPay's amount bounded by the demand, and where a serving row's money goes at the release.
contract FuzzRound2 is MiknahBase {
    bytes32 internal HR;
    bytes32 internal HE;
    Miknah internal inst;
    bytes32 internal id;
    address internal constant GUILD = address(0x6000000000000000000000000000000000000066);

    function setUp() public {
        setUpBase();
        fundBoth();
        (HR, HE) = (sha256(RESIGNATION), sha256(ENTRY));
    }

    function _ms(uint256 n) internal pure returns (address[] memory m) {
        m = new address[](n);
        for (uint256 i = 0; i < n; i++) m[i] = address(uint160(0xA6A000 + i));
    }

    function _ws(uint256 n) internal pure returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = WORD;
    }

    function _file(uint8 t, uint8 r) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (t, r);
        (uint8 claimant,,,,,) = vw(address(inst)).typeOf(t);
        vm.prank(claimant == 0 ? SERVING : PAYING);
        term(inst).fileClaim(ty, rg, sg);
    }

    /// The standby fee paid inside period 0 is held; its judge leaves inside the period; the next judge is offered
    /// the seat and has not answered when the period runs out. The standing seat has no clock of its own:
    /// `advanceOf` on it reports nothing due and `advance` changes nothing, the held fee included; anyone's
    /// `sweep` settles the fee, back to the paying side's fund since nobody stood by at the period's end.
    function test_r2_heldFeeSettledBySweepNotByAdvance() public {
        bytes32 T = logic.PROXY_CODEHASH();
        uint64 exp = uint64(vm.getBlockTimestamp() + 3650 days);
        vm.prank(GUILD, GUILD);
        pbook.engage(T, _ms(3), _ws(3), keccak256("roster"), exp, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        Q memory q = defaultQuote(false);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), _ms(3), _ws(3));
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(3), _ws(3));
        address a = inst.seatOf(id, 0).judge;
        vm.prank(a, a);
        inst.accept(id, 0);
        // period 0 is paid inside itself, a day before its end: its standby fee is held
        vm.warp(vm.getBlockTimestamp() + PERIOD - 1 days);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether);
        assertEq(vw(address(inst)).status().heldPeriod, 0);
        // the judge leaves inside the period; the next is offered the seat
        vm.prank(a, a);
        inst.resign(id, 0, HR, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 1);
        inst.redraw(_ms(3), _ws(3));
        assertEq(inst.seatOf(id, 1).accepted, 0);
        // the period runs out; the offer is still open
        vm.warp(vm.getBlockTimestamp() + 1 days + 1 hours);
        IGaleedVenue.Outcome memory o = inst.advanceOf(id, 1);
        assertEq(o.state, 0);
        assertEq(o.standbyFee + o.shares[0] + o.shares[1], 0, "advanceOf: nothing due");
        bytes32 before = keccak256(abi.encode(vw(address(inst)).status(), vw(address(inst)).escrow()));
        (uint256 p0, uint256 p1, uint256 p2) = vw(address(inst)).paidOut();
        inst.advance(id, 1);
        assertEq(keccak256(abi.encode(vw(address(inst)).status(), vw(address(inst)).escrow())), before, "advance changed nothing");
        assertEq(vw(address(inst)).escrow().standbyHeld, 1 ether, "still held");
        vm.prank(address(0xD00D));
        inst.sweep(address(0xD00D), address(tok));
        (uint256 q0, uint256 q1, uint256 q2) = vw(address(inst)).paidOut();
        assertEq(vw(address(inst)).escrow().standbyHeld, 0, "sweep settled the held fee");
        assertEq(q1 - p1, 1 ether, "to the paying side");
        assertEq(q0, p0);
        assertEq(q2, p2);
        assertEq(inst.seatOf(id, 1).state, 0, "the seat itself did not move");
        assertEq(inst.seatOf(id, 1).standbyCredited, 0);
    }

    /// Under payment in advance the paying side files for what it paid ahead before paying the last period, then
    /// pays it: the rung's amount on the state found grows past the demand, and respondPay pulls the demand.
    function test_r2_respondPayBoundedByTheDemand() public {
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.inAdvance = true;
        ClaimType[] memory cts = new ClaimType[](1);
        Rung[] memory l = new Rung[](2);
        l[1] = Rung(0, 0, 0, 0, 10000, 1 ether, 1);
        cts[0] = ClaimType(1, 30 days, keccak256("prepaid"), 1, l);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        vm.prank(PAYING);
        term(inst).pay(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        _file(0, 1);
        assertEq(vw(address(inst)).claimOf(0).demand, 1 ether, "period 1 not yet paid: nothing paid ahead");
        vm.prank(PAYING);
        term(inst).pay(1);
        uint256 sb = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        term(inst).respondPay(0, "");
        assertEq(sb - tok.balanceOf(SERVING), 1 ether, "the demand, and not the 101 the rung now reads");
    }

    /// servingRowBy 0: the paying side funds both rows. The serving side's first claim spends its row on the
    /// ruling fee; its second claim locks a fee its own fund brings in, which comes back to the row. At the
    /// release the row equals the funding (30), so `own` reads 0 and the 30 the serving fund brought goes to the
    /// serving payout, not to the serving fund (report I-2).
    function test_r2_servingRowAtReleaseGoesToThePayout() public {
        address payout = SERVING_PAYOUT;
        Q memory q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        ClaimType[] memory cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](2);
        a[1] = Rung(0, 0, 0, 0, 0, 300 ether, 0); // the claimant bears the fee
        cts[0] = ClaimType(0, 30 days, keccak256("one"), 1, a);
        Rung[] memory b = new Rung[](2);
        b[1] = Rung(0, 0, 0, 0, 0, 300 ether, 1); // the respondent bears it
        cts[1] = ClaimType(0, 30 days, keccak256("two"), 1, b);
        t.offer.claimTypes = cts;
        (inst, id) = open(t, quote);
        vm.warp(vm.getBlockTimestamp() + 1);
        _file(0, 1);
        _file(1, 1);
        uint256 lf = vw(address(inst)).escrow().lf;
        // claim 0: contested, followed up, ruled: the serving row pays the ruling fee
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, 1, HE, 1, ENTRY, "");
        assertEq(vw(address(inst)).escrow().rowServing, 0);
        // claim 1: the serving side's fund brings the fee in, and gets it back when the respondent bears it
        vm.prank(PAYING);
        term(inst).contest(1, "");
        uint256 sf = tok.balanceOf(SERVING);
        vm.prank(SERVING);
        term(inst).followUp(1, "");
        uint256 fee = vw(address(inst)).claimOf(1).lfClaimant;
        assertEq(sf - tok.balanceOf(SERVING), fee, "from the serving side's own fund");
        vm.prank(JUDGE_A, JUDGE_A);
        inst.rule(id, 2, HE, 1, ENTRY, "");
        assertEq(vw(address(inst)).escrow().rowServing, fee);
        assertEq(fee, lf);
        // released by both: the row goes to the payout
        bytes32 d = actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
        uint256 pb = tok.balanceOf(payout);
        sf = tok.balanceOf(SERVING);
        bytes memory ss = sign(SERVING_PK, d);
        bytes memory ps = sign(PAYING_PK, d);
        vm.prank(SERVING);
        term(inst).release(ss, ps);
        assertEq(tok.balanceOf(payout) - pb, fee, "the row the serving fund refilled goes to the payout");
        assertEq(tok.balanceOf(SERVING) - sf, 50 ether, "the bond alone back to the serving fund");
    }
}
