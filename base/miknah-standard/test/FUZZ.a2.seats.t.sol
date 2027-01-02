// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {A2Pools, A2Writer, A2Slots, A2Forged, A2Forwarder, A2Calls, A2Face} from "./FUZZ.a2.support.t.sol";

/// A logic of the test's own that answers the store's proof and nothing else: a proxy of it runs the proof as the
/// standard's instances do, by `delegatecall` over the proxy's own code.
contract A2Proof is MiknahStore {
    function proves(bytes32 id) external view returns (bool) {
        return _isInstance(id);
    }
}

/// Standard s1 and s3, venue/1 s2.3: an instance answers for a seat at its own address alone. One storage image is
/// written at two accounts of the proxy's code: at the address the deployer gives the image's own `caseId`, where the
/// seats it holds are answered, and at an account of other making, where none is.
contract FuzzA2Seats is MiknahBase {
    A2Writer internal writer;
    A2Slots internal slots;
    address internal constant ATT = address(0xA77);
    address internal constant VICTIM = address(0xF00D);
    address internal yes;
    address[] internal who;
    bytes32[] internal ids;
    uint256 internal sEntered;
    uint256 internal sCase;
    uint256 internal sSeats;

    // the reach
    uint256 internal nKnown; // members asked at the address on a seat the storage has
    uint256 internal nForged; // the same members asked of a forged account whose storage has the seat
    uint256 internal nOk; // of the first, those that landed
    uint256[4] internal nPhase; // real contracts asked, by phase

    function setUp() public {
        setUpBase();
        fundBoth();
        writer = new A2Writer();
        yes = address(new A2Forwarder(address(logic)));
        slots = new A2Slots();
        (sEntered, sCase, sSeats) = (slots.entered(), slots.caseWord(), slots.seats());
        who = [JUDGE_A, SERVING, PAYING, ATT, VICTIM, SERVING_PAYOUT];
        ids = [keccak256("a case"), keccak256("another"), bytes32(0), bytes32(uint256(1))];
    }

    function _formula(address logic_, bytes32 salt) internal pure returns (address) {
        bytes memory code = abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        return address(uint160(uint256(keccak256(abi.encodePacked(bytes1(0xff), DEPLOYER, salt, keccak256(code))))));
    }

    function _runtime(address logic_) internal pure returns (bytes memory) {
        return abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
    }

    function _image(uint256 seed) internal view returns (bytes memory) {
        A2Pools memory p;
        p.who = who;
        p.logics = new address[](2);
        (p.logics[0], p.logics[1]) = (address(logic), yes); // the storage's own logic may answer `true` to anything
        p.tokens = new address[](1);
        p.tokens[0] = address(tok);
        p.ids = ids;
        p.big = 1000 ether;
        return abi.encodeCall(A2Writer.write, (seed, p, JUDGE_A, VICTIM));
    }

    struct Answer {
        bool ok;
        bool unknown;
        bool reentered;
        bool wrote; // a slot of the account other than the guard
    }

    /// One member asked on a snapshot, which is taken back.
    function _ask(address at, uint256 m, bytes32 id, uint64 seat, address caller, uint256 s) internal returns (Answer memory a) {
        uint256 snap = vm.snapshotState();
        bytes memory data = A2Face.make(m, id, seat, s); // it hashes, which would take the prank
        vm.record();
        vm.prank(caller, caller);
        bytes memory ret;
        (a.ok, ret) = at.call(data);
        (, bytes32[] memory w) = vm.accesses(at);
        for (uint256 i = 0; i < w.length; i++) if (w[i] != bytes32(sEntered)) a.wrote = true;
        vm.revertToStateAndDelete(snap);
        a.unknown = !a.ok && ret.length == 4 && bytes4(ret) == MiknahStore.UnknownSeat.selector;
        a.reentered = !a.ok && ret.length == 4 && bytes4(ret) == MiknahStore.Reentered.selector;
    }

    function _pair(uint256 seed) internal {
        // the image, written at an account of its own creation code
        bytes memory data = _image(seed);
        address f;
        uint256 way = A2Calls.r(seed, 1) % 3;
        if (way == 0) {
            f = address(new A2Forged(address(logic), address(writer), data));
        } else {
            // through the public deployer, under the image's own case or any salt: still another creation code
            bytes32 salt = way == 1 ? ids[A2Calls.r(seed, 2) % ids.length] : bytes32(A2Calls.r(seed, 2));
            f = deployThrough(salt, abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(address(logic), address(writer), data)));
        }
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "the same code hash");
        // and the same image under the proxy at the address of the image's case, as `init` and the acts would leave one
        bytes32 own = vm.load(f, bytes32(sCase));
        address at = deployThrough(own, proxyInitcode());
        assertEq(at, _formula(address(logic), own));
        vm.copyStorage(f, at);
        uint256 seats = uint256(vm.load(f, bytes32(sSeats)));
        MiknahStore.Status memory st = MiknahBench(at).status();
        bool entered = vm.load(f, bytes32(sEntered)) != bytes32(0);
        for (uint256 m = 0; m < A2Face.KINDS; m++) {
            uint256 r = A2Calls.r(seed, 100 + m);
            bytes32 id = r % 5 == 0 ? (r % 2 == 0 ? bytes32(r) : ids[(r >> 8) % ids.length]) : own;
            uint64 seat = seats == 0 || (r >> 16) % 5 == 0 ? uint64(r >> 24) : uint64((r >> 24) % seats);
            bool known = st.phase != 0 && id == own && seat < seats;
            address caller = who[(r >> 90) % 3 == 0 ? (r >> 98) % who.length : 0];
            string memory name = A2Face.name(m);
            bool shut = entered && A2Face.guarded(m);
            Answer memory a = _ask(f, m, id, seat, caller, r);
            assertFalse(a.wrote, string.concat("a forged account wrote its storage: ", name));
            if (shut) assertTrue(a.reentered, name);
            else if (A2Face.isAdvance(m)) assertTrue(a.ok, string.concat("advance is quiet at a forged account: ", name));
            else assertTrue(a.unknown, string.concat("a forged account answered for a seat: ", name));
            a = _ask(at, m, id, seat, caller, r);
            if (shut) assertTrue(a.reentered, name);
            else if (!A2Face.isAdvance(m)) assertEq(a.unknown, !known, string.concat("the seats of the account at the address: ", name));
            else assertTrue(known || !a.unknown, name);
            if (known && !shut) {
                (nKnown, nForged) = (nKnown + 1, nForged + 1);
                if (a.ok) nOk++;
            }
        }
        // a reader finds no seat by any name the storage gives, whatever number it asks
        for (uint64 q = 0; q < 4; q++) {
            vm.expectRevert(MiknahStore.UnknownSeat.selector);
            Miknah(f).seatOf(own, q);
        }
    }

    function testFuzz_a2_seatsAtTheAddressAlone(uint256 seed) public {
        _pair(seed);
    }

    /// The same as one campaign with its tallies, so that the forged accounts asked are ones whose storage has the
    /// seat, and the same question at the address is answered.
    function test_a2_seatsCampaign() public {
        uint256 seed = vm.envOr("A2_SEED", uint256(1));
        uint256 runs = vm.envOr("A2_RUNS", uint256(150));
        uint256[3] memory n;
        for (uint256 i = 0; i < runs; i++) {
            uint256 snap = vm.snapshotState();
            _pair(uint256(keccak256(abi.encode("seats", seed, i))));
            (n[0], n[1], n[2]) = (n[0] + nKnown, n[1] + nForged, n[2] + nOk);
            vm.revertToStateAndDelete(snap);
        }
        console2.log("pairs", runs, "members asked on a seat the storage has", n[1]);
        console2.log("  answered at the address, of them landed", n[0], n[2]);
        assertGt(n[1], runs, "the forged accounts have the seats they are asked for");
        assertGt(n[2], runs / 4);
    }

    // ------------------------------------------------------------------ the proof itself

    /// `_isInstance` answers the salt the account was created under by the deployer from the proxy's creation code, and
    /// that salt alone; and no salt at an account of any other making, the same runtime code or not.
    function testFuzz_a2_theProof(bytes32 salt, bytes32 other, bytes memory tail, uint8 at_, uint8 bit) public {
        vm.assume(salt != other);
        address own = address(new A2Proof());
        bytes memory code = abi.encodePacked(hex"3d602d80600a3d3981f3", _runtime(own));
        address p = deployThrough(salt, code);
        assertEq(p, _formula(own, salt));
        assertTrue(A2Proof(p).proves(salt));
        assertFalse(A2Proof(p).proves(other));
        assertFalse(A2Proof(p).proves(salt ^ bytes32(uint256(1) << bit)), "a salt one bit off");
        // the same runtime code by other creation code: by CREATE, through the deployer, with bytes after it
        address[4] memory fs;
        fs[0] = address(new A2Forged(own, address(0), ""));
        fs[1] = deployThrough(salt, abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(own, address(0), bytes(""))));
        fs[2] = tail.length == 0 ? fs[0] : deployThrough(salt, abi.encodePacked(code, tail));
        // and the proxy's own creation code by another creator
        assembly {
            let a := create2(0, add(code, 32), mload(code), salt)
            mstore(add(fs, 96), a)
        }
        for (uint256 i = 0; i < 4; i++) {
            assertEq(fs[i].codehash, p.codehash, "the same runtime");
            assertTrue(fs[i] != p);
            assertFalse(A2Proof(fs[i]).proves(salt), "another making");
            assertFalse(A2Proof(fs[i]).proves(other));
            assertFalse(A2Proof(fs[i]).proves(bytes32(uint256(uint160(fs[i])))));
        }
        // the logic called for itself is no instance, and neither is a proxy whose code is one byte off
        assertFalse(A2Proof(own).proves(salt));
        bytes memory rt = _runtime(own);
        rt[at_ % 45] ^= bytes1(uint8(1) << (bit % 8));
        assertTrue(_formula(own, salt) != address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(abi.encodePacked(hex"3d602d80600a3d3981f3", rt))))))));
    }

    /// The standard's own code at the deployer's address of any salt: with a seat in its storage under that salt it is
    /// answered, and under any other case word it is not, wherever the image came from; nor one bit off the address.
    function testFuzz_a2_theSaltIsTheCase(bytes32 salt, bytes32 other, uint256 seed) public {
        vm.assume(salt != other);
        ids = [salt, salt, salt, salt];
        address f = address(new A2Forged(address(logic), address(writer), _image(seed)));
        vm.store(f, bytes32(sCase), salt);
        vm.store(f, bytes32(sEntered), 0);
        address at = deployThrough(salt, proxyInitcode());
        vm.copyStorage(f, at);
        uint256 seats = uint256(vm.load(at, bytes32(sSeats)));
        bool lives = MiknahBench(at).status().phase != 0;
        if (seats != 0 && lives) {
            // the storage is anybody's writing, so the answer's own sum may pass 2^256 - 1: it is no `UnknownSeat`
            (bool ok, bytes memory why) = at.staticcall(abi.encodeCall(Miknah.seatOf, (salt, 0)));
            assertTrue(ok || keccak256(why) == keccak256(abi.encodeWithSignature("Panic(uint256)", 0x11)));
        } else {
            _none(at, salt);
        }
        _none(f, salt);
        // the same code and storage at an address one bit off, any of the 160
        address near = address(uint160(at) ^ uint160(1 << (seed >> 32) % 160));
        vm.etch(near, at.code);
        vm.copyStorage(f, near);
        _none(near, salt);
        // the same account, its storage naming another case: neither word finds a seat
        vm.store(at, bytes32(sCase), other);
        _none(at, other);
        _none(at, salt);
    }

    function _none(address at, bytes32 id) internal {
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(at).seatOf(id, 0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(at).advanceOf(id, 0);
    }

    // ------------------------------------------------------------------ a real contract through its phases

    /// A real contract from before its `init` to its end: at every step each member answers `UnknownSeat` exactly where
    /// the seat was never opened or the case is not its own, and lands where the seat's state lets it.
    function testFuzz_a2_aRealContractsSeats(uint256 seed, bool auto_) public {
        bytes memory quote = encodeQuote(defaultQuote(auto_));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id,) = contractIdOf(t);
        Miknah m = deployProxy(t);
        _all(m, id, seed, 0, 0);
        m.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        if (!auto_) {
            _all(m, id, seed, 1, 1);
            assertTrue(_ask(address(m), 3, id, 0, JUDGE_A, seed).ok, "the offer is accepted");
            assertTrue(_ask(address(m), 5, id, 0, JUDGE_A, seed).ok, "or declined");
            judgeCall();
            m.accept(id, 0);
        }
        _all(m, id, seed, 2, 1);
        vm.warp(vm.getBlockTimestamp() + 40 days);
        uint8[] memory ty = new uint8[](2);
        uint8[] memory rg = new uint8[](2);
        bytes[] memory sg = new bytes[](2);
        (ty[1], rg[0], rg[1]) = (1, 1, 1);
        sg[1] = sign(PAYING_PK, actionDigest(address(m), fileHash(1, 1)));
        vm.prank(SERVING);
        term(m).fileClaim(ty, rg, sg);
        _all(m, id, seed, 2, 3);
        vm.prank(PAYING);
        term(m).contest(0, "");
        vm.prank(SERVING);
        term(m).followUp(0, "");
        uint256 x = seed;
        while (A2Calls.r(x, 1) % 3 == 2) x = A2Calls.r(x, 2); // a rung up to the one filed
        assertTrue(_ask(address(m), 4, id, 1, JUDGE_A, x).ok, "the ruling is taken");
        assertTrue(_ask(address(m), 9, id, 1, JUDGE_A, x).ok, "and under the tag");
        if (seed % 2 == 0) {
            bytes32 h = sha256(ENTRY);
            judgeCall();
            m.rule(id, 1, h, 1, ENTRY, "");
        } else {
            vm.warp(vm.getBlockTimestamp() + 15 days);
            Answer memory a = _ask(address(m), 6, id, 1, ATT, seed);
            assertTrue(a.ok && a.wrote, "the lapse is written");
            m.advance(id, 1);
            assertEq(m.seatOf(id, 1).state, 4);
        }
        _all(m, id, seed, 2, 3);
        vm.warp(vm.getBlockTimestamp() + 60 days);
        if (seed % 2 == 0) {
            m.advance(id, 2);
        } else {
            // no judge: the claim followed up ends at its default rung, the other by its own clock
            term(m).advanceClaim(0);
            term(m).advanceClaim(1);
        }
        term(m).release("", "");
        _all(m, id, seed, 3, 3);
    }

    function _all(Miknah m, bytes32 id, uint256 seed, uint8 phase, uint256 seats) internal {
        MiknahStore.Status memory s = MiknahBench(address(m)).status();
        assertEq(s.phase, phase);
        assertEq(s.seats, seats);
        for (uint256 k = 0; k < A2Face.KINDS; k++) {
            for (uint64 q = 0; q <= seats; q++) {
                uint256 r = A2Calls.r(seed, 16 * k + q);
                Answer memory a = _ask(address(m), k, id, q, JUDGE_A, r);
                if (A2Face.isAdvance(k)) assertTrue(a.ok);
                else assertEq(a.unknown, q == seats, A2Face.name(k));
                if (k < 3 && k != 1 && q < seats) assertTrue(a.ok, "a view of a seat answers");
                a = _ask(address(m), k, r % 2 == 0 ? bytes32(r) : bytes32(uint256(id) ^ (1 << (r >> 8) % 256)), q, JUDGE_A, r);
                if (A2Face.isAdvance(k)) assertTrue(a.ok && !a.wrote);
                else assertTrue(a.unknown, "another case");
            }
        }
        nPhase[phase]++;
    }

    /// The logic and the modules called for themselves hold no case and no seat.
    function testFuzz_a2_theLogicAndTheModulesHoldNoSeat(bytes32 id, uint64 seat, uint256 seed) public {
        address[3] memory at = [address(logic), address(benchModule), address(termModule)];
        for (uint256 i = 0; i < 2; i++) {
            for (uint256 k = 0; k < A2Face.KINDS; k++) {
                if (i == 1 && (k == 0 || k == 3 || k > 6)) continue; // members of the logic, and the logic's own tag
                Answer memory a = _ask(at[i], k, id, seat, JUDGE_A, seed);
                assertFalse(a.wrote);
                if (A2Face.isAdvance(k)) assertTrue(a.ok);
                else assertTrue(a.unknown, A2Face.name(k));
            }
        }
    }
}
