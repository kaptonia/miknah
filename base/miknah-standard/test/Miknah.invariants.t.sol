// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// One live contract on the named track and every act anyone can take on it, each under a bounded random
/// choice: the clock, dues by call and by credit, amendments, the claims machine from both sides, the judge's
/// ruling and leaving, the two advances, notice, release, the sweeps, and a stranger's tokens. Consents are by
/// call or by the logic's registry, so that every act that can land does.
contract MiknahHandler is MiknahBase {
    Miknah public inst;
    bytes32 public id;
    address public constant STRANGER = address(0x3000000000000000000000000000000000000001);
    uint256 public landed;

    constructor() {
        setUpBase();
        (inst, id,,) = openLive();
    }

    function token() external view returns (address) {
        return address(tok);
    }

    function tm() internal view returns (MiknahTerm) {
        return MiknahTerm(address(inst));
    }

    function _ok(bool ok) internal {
        if (ok) landed++;
    }

    function warp(uint32 dt) external {
        vm.warp(vm.getBlockTimestamp() + bound(dt, 1, 40 days));
        vm.roll(vm.getBlockNumber() + 1);
    }

    function pay() external {
        uint64 n = MiknahBench(address(tm())).status().settled;
        vm.prank(PAYING);
        try tm().pay(n) {
            landed++;
        } catch {}
    }

    function credit(uint96 extra) external {
        uint64 n = MiknahBench(address(tm())).status().settled;
        (bool ok, bytes memory ret) = address(inst).staticcall(abi.encodeCall(MiknahBench.dueOf, (n)));
        if (!ok) return;
        (uint256 d, uint256 standby,) = abi.decode(ret, (uint256, uint256, uint256));
        tok.mint(address(inst), d + standby + bound(extra, 0, 5 ether));
        vm.prank(STRANGER);
        try tm().credit(n) {
            landed++;
        } catch {}
    }

    function register(uint256 seed) external {
        (bytes32 h, uint32 seq,,,) = MiknahBench(address(tm())).head();
        Amendment memory a;
        a.prev = h;
        a.seq = seq + 1;
        uint256 k = seed % 4;
        a.items = new Item[](k);
        for (uint256 i = 0; i < k; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, i)));
            uint8 form = uint8(r % 3);
            int256 amount = int256(bound(r >> 8, 1, 60 ether));
            if (form != 2 && (r >> 200) % 3 == 0) amount = -amount;
            a.items[i] = Item(amount, form, form == 2 ? uint32(bound(r >> 100, 1 days, 90 days)) : 0,
                form == 0 ? uint64(vm.getBlockTimestamp() + (r >> 150) % 60 days) : 0);
        }
        a.depositPeriods = uint32(1 + (seed >> 16) % 4);
        a.depositExtra = int256(uint256((seed >> 24) % 3) * 1 ether);
        a.bond = ((seed >> 32) % 4) * 25 ether;
        a.notice = uint32(1 + (seed >> 40) % 3);
        a.amendmentHash = keccak256(abi.encode("amendment", seed));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        vm.prank(PAYING);
        logic.consent(PAYING, d);
        vm.prank(STRANGER);
        try tm().register(a, "", "") {
            landed++;
        } catch {}
    }

    function claimOnce(uint8 i) external {
        try tm().claimOnce(i % 8) {
            landed++;
        } catch {}
    }

    function fileClaim(uint8 ctype, uint8 rung) external {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ctype % 2, 1 + (rung % 2));
        vm.prank(ty[0] == 0 ? SERVING : PAYING);
        try tm().fileClaim(ty, rg, sg) {
            landed++;
        } catch {}
    }

    function _claim(uint8 c) internal view returns (uint64 n, uint8 claimant, bool any) {
        uint256 count = MiknahBench(address(tm())).status().claims;
        if (count == 0) return (0, 0, false);
        n = uint64(c % count);
        (claimant,,,,,) = MiknahBench(address(tm())).typeOf(MiknahBench(address(tm())).claimOf(n).ctype);
        any = true;
    }

    function respondPay(uint8 c) external {
        (uint64 n, uint8 claimant, bool any) = _claim(c);
        if (!any) return;
        vm.prank(claimant == 0 ? PAYING : SERVING);
        try tm().respondPay(n, "") {
            landed++;
        } catch {}
    }

    function contest(uint8 c) external {
        (uint64 n, uint8 claimant, bool any) = _claim(c);
        if (!any) return;
        vm.prank(claimant == 0 ? PAYING : SERVING);
        try tm().contest(n, "") {
            landed++;
        } catch {}
    }

    function followUp(uint8 c) external {
        (uint64 n, uint8 claimant, bool any) = _claim(c);
        if (!any) return;
        vm.prank(claimant == 0 ? SERVING : PAYING);
        try tm().followUp(n, "") {
            landed++;
        } catch {}
    }

    function settle(uint8 c, uint96 amount) external {
        (uint64 n,, bool any) = _claim(c);
        if (!any) return;
        uint256 demand = MiknahBench(address(tm())).claimOf(n).demand;
        uint256 a = demand == 0 ? 0 : bound(amount, 0, demand);
        uint256 expiry = vm.getBlockTimestamp() + 1 days;
        bytes32 d = verifier.digest(address(inst), settleHash(n, a, expiry));
        vm.prank(SERVING);
        logic.consent(SERVING, d);
        vm.prank(PAYING);
        try tm().settle(n, a, expiry, "", "") {
            landed++;
        } catch {}
    }

    function advanceClaim(uint8 c) external {
        (uint64 n,, bool any) = _claim(c);
        if (!any) return;
        try tm().advanceClaim(n) {
            landed++;
        } catch {}
    }

    function rule(uint8 seat, uint8 rung) external {
        uint256 seats = MiknahBench(address(tm())).status().seats;
        uint64 s = uint64(seat % seats);
        bytes32 h = sha256(ENTRY);
        judgeCall();
        try inst.rule(id, s, h, rung % 3, ENTRY, "") {
            landed++;
        } catch {}
    }

    function resign(uint8 seat) external {
        uint256 seats = MiknahBench(address(tm())).status().seats;
        uint64 s = uint64(seat % seats);
        bytes32 h = sha256(RESIGNATION);
        judgeCall();
        try inst.resign(id, s, h, RESIGNATION) {
            landed++;
        } catch {}
    }

    function advance(uint8 seat) external {
        uint256 seats = MiknahBench(address(tm())).status().seats;
        inst.advance(id, uint64(seat % (seats + 1)));
    }

    function terminate(bool bySide) external {
        vm.prank(bySide ? SERVING : PAYING);
        try tm().terminate(bySide ? 0 : 1, "") {
            landed++;
        } catch {}
    }

    function release(bool both) external {
        if (both) {
            bytes32 d = verifier.digest(address(inst), keccak256(abi.encode(keccak256("Release()"))));
            vm.prank(SERVING);
            logic.consent(SERVING, d);
            vm.prank(PAYING);
            try tm().release("", "") {
                landed++;
            } catch {}
        } else {
            vm.prank(STRANGER);
            try tm().release("", "") {
                landed++;
            } catch {}
        }
    }

    function sweep(uint8 who) external {
        address[4] memory a = [SERVING, PAYING, SERVING_PAYOUT, STRANGER];
        vm.prank(STRANGER);
        try inst.sweep(a[who % 4], address(tok)) {} catch {}
    }

    function withdraw() external {
        vm.prank(JUDGE_A);
        try inst.withdraw(address(tok), JUDGE_A, address(0x70A5)) {} catch {}
    }

    function stray(uint64 amount) external {
        tok.mint(address(inst), amount);
    }
}

contract MiknahInvariants is Test {
    MiknahHandler internal h;
    Miknah internal inst;
    MiknahTerm internal tm;

    function setUp() public {
        h = new MiknahHandler();
        inst = h.inst();
        tm = MiknahTerm(address(inst));
        targetContract(address(h));
    }

    /// galeed.venue/1 s3 and standard s2: the instance holds what its ledger accounts for.
    function invariant_solvent() public view {
        MiknahStore.Escrow memory e = MiknahBench(address(tm)).escrow();
        uint256 held = e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
        (bool ok, bytes memory ret) = h.token().staticcall(abi.encodeWithSignature("balanceOf(address)", address(inst)));
        assertTrue(ok);
        assertGe(abi.decode(ret, (uint256)), held, "the instance holds what its ledger accounts for");
    }

    /// An ended contract holds no escrow: only credits not yet taken and one-time sums not yet due.
    function invariant_endedHoldsNoEscrow() public view {
        MiknahStore.Status memory s = MiknahBench(address(tm)).status();
        if (s.phase != 3) return;
        MiknahStore.Escrow memory e = MiknahBench(address(tm)).escrow();
        assertEq(e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked, 0, "an ended contract holds no escrow");
        assertEq(s.openClaims, 0, "an ended contract has no open claim");
    }

    /// The claims the status counts as open are the claims that have not ended, and fees are locked on them alone.
    function invariant_openClaimsAndLockedFees() public view {
        MiknahStore.Status memory s = MiknahBench(address(tm)).status();
        uint256 open;
        uint256 lockedSum;
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = MiknahBench(address(tm)).claimOf(i);
            if (c.step < 4) open++;
            lockedSum += c.lfRespondent + c.lfClaimant;
            if (c.step == 4) assertEq(c.lfRespondent + c.lfClaimant, 0, "an ended claim holds no locked fee");
            assertLe(c.executed, c.demand, "no claim executes more than its demand");
        }
        assertEq(open, s.openClaims, "open claims");
        assertEq(lockedSum, MiknahBench(address(tm)).escrow().locked, "the locked fees are the open claims' fees");
    }

    /// Every seat's credited fields sum to what the contract credited to judges; a seat that gave no ruling
    /// carries no ruling fee.
    function invariant_seatsAccountForJudgeCredits() public view {
        MiknahStore.Status memory s = MiknahBench(address(tm)).status();
        bytes32 id = h.id();
        uint256 sum;
        for (uint64 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory seat = inst.seatOf(id, i);
            sum += seat.standbyCredited + seat.rulingCredited;
            if (seat.state != 2) assertEq(seat.rulingCredited, 0, "a seat that gave no ruling carries no ruling fee");
            if (seat.rungs != 0) assertEq(seat.standbyCredited, 0, "standby fees are credited on standing seats");
        }
        (,, uint256 judgePaid) = _paid();
        assertEq(sum, judgePaid, "the seats account for every credit to a judge");
    }

    function _paid() internal view returns (uint256 a, uint256 b, uint256 c) {
        (bool ok, bytes memory ret) = address(inst).staticcall(abi.encodeWithSignature("paidOut()"));
        assertTrue(ok);
        uint256[3] memory p = abi.decode(ret, (uint256[3]));
        return (p[0], p[1], p[2]);
    }

    /// The seats in flight are the standing seat and the seat of each open claim, and no other: what a judge's
    /// leaving walks (it walks the claims, never the seats). No period counts as paid that is not settled.
    function invariant_seatsInFlightAreTheStandingSeatAndTheOpenClaims() public view {
        MiknahStore.Status memory s = MiknahBench(address(tm)).status();
        bytes32 id = h.id();
        uint256 inFlight;
        for (uint64 i = 0; i < s.seats; i++) {
            if (inst.seatOf(id, i).state <= 1) inFlight++;
        }
        uint256 named = s.standing != 0 && inst.seatOf(id, s.standing - 1).state <= 1 ? 1 : 0;
        for (uint64 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = MiknahBench(address(tm)).claimOf(i);
            if (c.seat != 0) {
                assertTrue(c.step < 4, "an ended claim names no seat");
                assertLe(inst.seatOf(id, c.seat - 1).state, 1, "the seat an open claim names is in flight");
                named++;
            }
        }
        assertEq(inFlight, named, "every seat in flight is the standing seat or an open claim's");
        assertLe(s.paidThrough, s.settled, "a period paid is a period settled");
    }

    /// The periods settled never pass the term's last by more than one, and a stopped term stays stopped.
    function invariant_periods() public view {
        MiknahStore.Status memory s = MiknahBench(address(tm)).status();
        if (s.lastSet) assertLe(s.settled, uint256(s.lastPeriod) + 1, "no period past the last is settled");
    }
}
