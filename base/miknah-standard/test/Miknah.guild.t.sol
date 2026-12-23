// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {FixedRouter, RevertRouter} from "./replay/ReplayRouters.sol";

/// Standard s4 to s6 on the guild track: the chain's panel book, the freezing at `init`, the draw by anyone from
/// the block after the arming, the redraw after a declined or expired offer, the three seats of an activation,
/// the lost seed before and after activation, the judge who leaves a live contract and the judge who follows,
/// and the pool that runs out.
contract MiknahGuild is MiknahBase {
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    address internal constant J1 = address(uint160(0x001000000000000000000000000000000000000A01));
    address internal constant J2 = address(uint160(0x001000000000000000000000000000000000000A02));
    address internal constant J3 = address(uint160(0x001000000000000000000000000000000000000A03));
    address internal constant J4 = address(uint160(0x001000000000000000000000000000000000000A04));
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);
    bytes32 internal constant ROSTER = keccak256("roster");

    Q internal q;
    bytes internal quote;
    address[] internal members;
    bytes32[] internal words;
    bytes32 internal T;
    Miknah internal inst;
    bytes32 internal id;

    function setUp() public {
        setUpBase();
        fundBoth();
        T = logic.PROXY_CODEHASH();
        _quote(false);
        _members(3);
    }

    function _quote(bool auto_) internal {
        q = defaultQuote(auto_);
        quote = encodeQuote(q);
    }

    function _members(uint256 n) internal {
        delete members;
        delete words;
        address[4] memory all = [J1, J2, J3, J4];
        for (uint256 i = 0; i < n; i++) {
            members.push(all[i]);
            words.push(WORD);
        }
    }

    /// The guild records a panel; a contract freezes only a record of an earlier block, so the block moves on.
    function _engage(address router) internal {
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, ROSTER, uint64(vm.getBlockTimestamp() + 3650 days), router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function _open() internal returns (ContractTerms memory t) {
        t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
    }

    function _draw() internal {
        vm.roll(vm.getBlockNumber() + 1);
        vm.prank(STRANGER);
        inst.redraw(members, words);
    }

    function _st() internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(term(inst))).status();
    }

    function _judge(uint64 seat) internal view returns (address) {
        return inst.seatOf(id, seat).judge;
    }

    function _accept(uint64 seat) internal {
        address j = _judge(seat);
        vm.prank(j, j);
        inst.accept(id, seat);
    }

    function _decline(uint64 seat) internal {
        address j = _judge(seat);
        bytes32 h = sha256(RESIGNATION);
        vm.prank(j, j);
        inst.resign(id, seat, h, RESIGNATION);
    }

    function _isMember(address who) internal view returns (bool) {
        for (uint256 i = 0; i < members.length; i++) {
            if (members[i] == who) return true;
        }
        return false;
    }

    function _solvent() internal view {
        MiknahStore.Escrow memory e = MiknahBench(address(term(inst))).escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        assertGe(tok.balanceOf(address(inst)), held, "the instance holds what its ledger accounts for");
    }

    /// The serving side's claim for the unpaid dues and the notice periods, contested and followed up.
    function _fileAndDispute() internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 2);
        vm.prank(SERVING);
        term(inst).fileClaim(ty, rg, sg);
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
    }

    // ------------------------------------------------------------------ the freezing

    function test_init_freezesThePanelAndArmsTheDraw() public {
        _engage(address(0));
        uint256 pb = tok.balanceOf(PAYING);
        _open();
        MiknahStore.Status memory s = _st();
        assertEq(s.phase, 1, "activating");
        assertTrue(s.pendingDraw);
        assertEq(s.drawBlock, vm.getBlockNumber());
        assertEq(s.drawDeadline, vm.getBlockTimestamp() + 3 days, "the offer window");
        assertEq(s.seats, 0, "nobody is seated before the draw");
        assertTrue(tok.balanceOf(PAYING) < pb, "both sides' money is in at init");
        // the draw waits for the block after the arming
        vm.expectRevert(MiknahVerifier.DrawPending.selector);
        inst.redraw(members, words);
        // and takes the frozen panel, whole and in order
        vm.roll(vm.getBlockNumber() + 1);
        address[] memory other = new address[](2);
        bytes32[] memory ow = new bytes32[](2);
        (other[0], other[1], ow[0], ow[1]) = (J1, J2, WORD, WORD);
        vm.expectRevert(MiknahVerifier.PanelMismatch.selector);
        inst.redraw(other, ow);
        vm.prank(STRANGER);
        inst.redraw(members, words);
        assertEq(_st().seats, 1);
        assertTrue(_isMember(_judge(0)));
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 0);
        assertEq(seat.amanahHash, WORD, "the frozen panel's word");
        assertEq(seat.accepted, 0, "an offer under the guild's quote");
        assertEq(seat.windowEnd, vm.getBlockTimestamp() + 3 days);
        assertEq(seat.rungs, 0);
        _accept(0);
        assertEq(_st().phase, 2);
        assertEq(_st().t0, vm.getBlockTimestamp(), "the first period starts at the acceptance");
        _solvent();
    }

    function test_init_refusesWithoutAUsablePanel() public {
        // none recorded
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        Miknah i0 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.NoPanel.selector);
        i0.init(t, quote, ss, ps, members, words);
        // one recorded in the block of the creation is not yet frozen
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, ROSTER, uint64(vm.getBlockTimestamp() + 1 days), address(0));
        vm.expectRevert(MiknahVerifier.NoPanel.selector);
        i0.init(t, quote, ss, ps, members, words);
        // the panel handed in must hash to the record
        vm.roll(vm.getBlockNumber() + 1);
        address[] memory other = new address[](1);
        bytes32[] memory ow = new bytes32[](1);
        (other[0], ow[0]) = (J1, WORD);
        vm.expectRevert(MiknahVerifier.PanelMismatch.selector);
        i0.init(t, quote, ss, ps, other, ow);
        // an expired record is not frozen
        vm.warp(vm.getBlockTimestamp() + 1 days + 1);
        vm.expectRevert(MiknahVerifier.NoPanel.selector);
        i0.init(t, quote, ss, ps, members, words);
    }

    function test_init_thePanelsWordIsTheOneTheTermsCarry() public {
        _engage(address(0));
        ContractTerms memory t = guildTerms(GUILD, keccak256("another covenant"), quote);
        Miknah i0 = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.PanelWord.selector);
        i0.init(t, quote, ss, ps, members, words);
    }

    function test_draw_neverSeatsAParty() public {
        delete members;
        delete words;
        members.push(SERVING);
        members.push(PAYING);
        members.push(J1);
        words.push(WORD);
        words.push(WORD);
        words.push(WORD);
        _engage(address(0));
        _open();
        _draw();
        assertEq(_judge(0), J1, "the one member that is no party's key");
        _decline(0);
        assertEq(_st().phase, 3, "the pool of one is exhausted");
        assertEq(_st().terminal, 2);
    }

    // ------------------------------------------------------------------ activation: redraws and the void

    function test_activation_declinedOffersRedraw_threeSeatsThenVoid() public {
        _members(4);
        _engage(address(0));
        uint256 pb = tok.balanceOf(PAYING);
        uint256 sb = tok.balanceOf(SERVING);
        _open();
        _draw();
        _decline(0);
        assertEq(inst.seatOf(id, 0).state, 3);
        assertTrue(_st().pendingDraw, "a declined offer arms the next draw");
        assertEq(_st().phase, 1);
        _draw();
        assertTrue(_judge(1) != _judge(0), "no member seated or offered on the case is drawn again");
        // the second offer runs out
        vm.warp(vm.getBlockTimestamp() + 3 days + 1);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 5);
        assertTrue(_st().pendingDraw);
        _draw();
        assertTrue(_judge(2) != _judge(0) && _judge(2) != _judge(1));
        _decline(2);
        // three seats opened and none accepted: void, every sum back where it came from
        assertEq(_st().phase, 3);
        assertEq(_st().terminal, 2, "Voided");
        assertEq(tok.balanceOf(PAYING), pb);
        assertEq(tok.balanceOf(SERVING), sb);
        assertEq(tok.balanceOf(address(inst)), 0);
        vm.expectRevert(MiknahStore.NotPendingDraw.selector);
        inst.redraw(members, words);
    }

    function test_activation_poolExhaustedVoids() public {
        _members(2);
        _engage(address(0));
        uint256 pb = tok.balanceOf(PAYING);
        _open();
        _draw();
        _decline(0);
        _draw();
        _decline(1);
        assertEq(_st().terminal, 2);
        assertEq(_st().phase, 3);
        assertEq(tok.balanceOf(PAYING), pb);
    }

    function test_activation_drawNobodyMade_voidsByItsDeadlineOrItsSeed() public {
        _engage(address(0));
        uint256 pb = tok.balanceOf(PAYING);
        _open();
        uint256 snap = vm.snapshotState();
        // past the offer window: only the clock acts
        vm.roll(vm.getBlockNumber() + 5);
        vm.warp(vm.getBlockTimestamp() + 3 days + 1);
        vm.expectRevert(MiknahStore.NotPendingDraw.selector);
        inst.redraw(members, words);
        inst.advance(id, 0);
        assertEq(_st().terminal, 2);
        assertEq(_st().phase, 3);
        assertEq(tok.balanceOf(PAYING), pb);
        vm.revertToState(snap);
        // within the window but past the 256 blocks the chain serves a hash for: the draw finds no seed
        vm.roll(vm.getBlockNumber() + 300);
        inst.redraw(members, words);
        assertEq(_st().phase, 3);
        assertEq(_st().terminal, 2);
        assertEq(tok.balanceOf(PAYING), pb);
    }

    function test_activation_theBlockAfterTheArmingMayAlwaysDraw() public {
        _engage(address(0));
        _open();
        // the offer window is long past, but the very next block still draws
        vm.roll(vm.getBlockNumber() + 1);
        vm.warp(vm.getBlockTimestamp() + 30 days);
        inst.advance(id, 0);
        assertEq(_st().phase, 1, "advance leaves the block after the arming to the draw");
        inst.redraw(members, words);
        assertEq(_st().seats, 1);
    }

    // ------------------------------------------------------------------ after activation

    function test_live_judgeResigns_nextJudgeTakesTheOpenClaim() public {
        _quote(true);
        _engage(address(0));
        _open();
        _draw();
        assertEq(_st().phase, 2, "consent carried: live at the draw");
        address first = _judge(0);
        vm.warp(vm.getBlockTimestamp() + 2 * PERIOD + 1 days);
        _fileAndDispute();
        assertEq(inst.seatOf(id, 1).judge, first);
        assertEq(inst.seatOf(id, 1).state, 1);
        MiknahStore.Claim memory c = MiknahBench(address(term(inst))).claimOf(0);
        uint256 lockedBefore = MiknahBench(address(term(inst))).escrow().locked;
        // the judge resigns on the claim's seat: it leaves the whole contract
        bytes32 h = sha256(RESIGNATION);
        vm.prank(first, first);
        inst.resign(id, 1, h, RESIGNATION);
        assertEq(inst.seatOf(id, 1).state, 3);
        assertEq(inst.seatOf(id, 0).state, 5, "its standing seat closes with it");
        MiknahStore.Status memory s = _st();
        assertFalse(s.noJudge, "a guild's contract draws again");
        assertTrue(s.pendingDraw);
        assertEq(s.drawDeadline, 0, "no deadline once live");
        assertEq(MiknahBench(address(term(inst))).claimOf(0).seat, 0, "the claim waits for the next judge");
        assertEq(MiknahBench(address(term(inst))).escrow().locked, lockedBefore, "the fees stay locked");
        // nobody rules meanwhile, and the clock of the claim does nothing
        vm.expectRevert(MiknahStore.NotYet.selector);
        term(inst).advanceClaim(0);
        _draw();
        address second = _judge(2);
        assertTrue(second != first && _isMember(second));
        assertEq(inst.seatOf(id, 2).rungs, 0, "a standing seat");
        // consent carried: the open claim gets its seat at once, disputed, under a fresh ruling window
        IGaleedVenue.Seat memory seat = inst.seatOf(id, 3);
        assertEq(seat.judge, second);
        assertEq(seat.state, 1);
        assertEq(seat.amount, c.demand, "the demand as filed");
        assertEq(seat.windowStart, vm.getBlockTimestamp());
        assertEq(seat.windowEnd, vm.getBlockTimestamp() + 14 days);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).seat, 4);
        // the first judge's seat takes no ruling any more; the second judge rules
        bytes32 eh = sha256(ENTRY);
        vm.prank(first, first);
        vm.expectRevert(MiknahStore.NotOpen.selector);
        inst.rule(id, 1, eh, 1, ENTRY, "");
        vm.prank(second, second);
        inst.rule(id, 3, eh, 1, ENTRY, "");
        assertEq(MiknahBench(address(term(inst))).claimOf(0).outcome, 3);
        assertEq(inst.seatOf(id, 3).rulingCredited, c.lfRespondent, "the respondent's locked fee");
        assertEq(inst.seatOf(id, 1).rulingCredited, 0, "a judge who resigned earns no ruling fee");
        _solvent();
    }

    function test_live_offerToTheNextJudge_claimsWaitForItsAcceptance() public {
        _engage(address(0));
        _open();
        _draw();
        _accept(0);
        address first = _judge(0);
        vm.warp(vm.getBlockTimestamp() + PERIOD + 1 days);
        _fileAndDispute();
        // the ruling window runs out: the judge has left
        vm.warp(vm.getBlockTimestamp() + 14 days + 1);
        inst.advance(id, 1);
        assertEq(inst.seatOf(id, 1).state, 4);
        assertTrue(_st().pendingDraw);
        _draw();
        // an offer: no claim seat until it is accepted (venue/1 s2.7)
        assertEq(_st().seats, 3);
        assertEq(inst.seatOf(id, 2).accepted, 0);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).seat, 0);
        // declined: drawn again, with no bound on the seats of a live contract
        _decline(2);
        assertTrue(_st().pendingDraw);
        _draw();
        assertEq(_st().seats, 4);
        assertTrue(_judge(3) != first && _judge(3) != _judge(2));
        _accept(3);
        assertEq(_st().seats, 5);
        assertEq(inst.seatOf(id, 4).judge, _judge(3));
        assertEq(inst.seatOf(id, 4).state, 1);
        // the pool is now empty: when this judge leaves too, the contract has no judge
        _decline(4);
        assertTrue(_st().pendingDraw);
        _draw();
        assertTrue(_st().noJudge, "the frozen panel is exhausted");
        assertFalse(_st().pendingDraw);
        // the contested claim ends at its default rung by anyone's call
        term(inst).advanceClaim(0);
        assertEq(MiknahBench(address(term(inst))).claimOf(0).outcome, 6);
        _solvent();
    }

    function test_live_lostSeedArmsAgain_withoutEnd() public {
        _quote(true);
        _engage(address(0));
        _open();
        _draw();
        address first = _judge(0);
        bytes32 h = sha256(RESIGNATION);
        vm.prank(first, first);
        inst.resign(id, 0, h, RESIGNATION);
        assertTrue(_st().pendingDraw);
        // nobody draws for 300 blocks and for a year: nothing is lost but this one draw
        vm.roll(vm.getBlockNumber() + 300);
        vm.warp(vm.getBlockTimestamp() + 365 days);
        inst.advance(id, 0);
        assertTrue(_st().pendingDraw, "no clock ends a live contract's draw");
        uint256 seatsBefore = _st().seats;
        inst.redraw(members, words);
        MiknahStore.Status memory s = _st();
        assertEq(s.seats, seatsBefore, "nobody was drawn");
        assertTrue(s.pendingDraw, "armed again");
        assertEq(s.drawBlock, vm.getBlockNumber());
        assertFalse(s.noJudge);
        _draw();
        assertEq(_st().seats, seatsBefore + 1);
        assertTrue(_judge(1) != first);
    }

    function test_live_termRunsOnWhileNoJudgeStands_noStandbyIsPulled() public {
        _quote(true);
        _engage(address(0));
        _open();
        _draw();
        address first = _judge(0);
        bytes32 h = sha256(RESIGNATION);
        vm.prank(first, first);
        inst.resign(id, 0, h, RESIGNATION);
        assertFalse(_st().lastSet, "a guild's contract runs on while the draw is armed");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        uint256 pb = tok.balanceOf(PAYING);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(pb - tok.balanceOf(PAYING), 100 ether, "the dues alone: nobody stands by");
        _draw();
        vm.prank(PAYING);
        term(inst).pay(1);
        assertEq(inst.seatOf(id, 1).standbyCredited, 0, "held while period 1 runs");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        inst.sweep(inst.seatOf(id, 1).judge, address(tok));
        assertEq(inst.seatOf(id, 1).standbyCredited, 1 ether, "the next judge's standby from its own seat on");
        assertEq(inst.seatOf(id, 0).standbyCredited, 0);
    }

    // ------------------------------------------------------------------ routers

    function test_router_namesTheMember() public {
        _engage(address(new FixedRouter(2)));
        _open();
        _draw();
        assertEq(_judge(0), J3);
    }

    function test_router_failureVoidsAnActivation() public {
        _engage(address(new RevertRouter()));
        uint256 pb = tok.balanceOf(PAYING);
        _open();
        _draw();
        assertEq(_st().phase, 3);
        assertEq(_st().terminal, 2);
        assertEq(tok.balanceOf(PAYING), pb);
    }

    function test_router_namingASeatedMember_leavesALiveContractWithNoJudge() public {
        _quote(true);
        _engage(address(new FixedRouter(1)));
        _open();
        _draw();
        assertEq(_judge(0), J2);
        bytes32 h = sha256(RESIGNATION);
        vm.prank(J2, J2);
        inst.resign(id, 0, h, RESIGNATION);
        // the router names J2 again, a member a seat of the case holds
        _draw();
        assertTrue(_st().noJudge);
        assertEq(_st().seats, 1);
    }

    function test_router_gasIsExact_orTheCallReverts() public {
        _engage(address(new FixedRouter(0)));
        _open();
        vm.roll(vm.getBlockNumber() + 1);
        // too little gas to hand the router routeGas(): the whole call reverts, nothing is decided
        uint256 g = uint256(inst.routeGas());
        (bool ok,) = address(inst).call{gas: g}(abi.encodeCall(Miknah.redraw, (members, words)));
        assertFalse(ok);
        assertTrue(_st().pendingDraw);
        assertEq(_st().seats, 0);
        inst.redraw(members, words);
        assertEq(_judge(0), J1);
    }
}
