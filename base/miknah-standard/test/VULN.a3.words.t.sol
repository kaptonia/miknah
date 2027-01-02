// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Item, Amendment, Rung} from "../src/interfaces.sol";
import {A3Base} from "./VULN.a3.t.sol";

// =====================================================================================================
// VULN seat, audit round A3, class 5: what the code concludes from the words a caller hands it, from the keys, the
// bindings and the addresses the terms name, and from what an address answers; and who could make a conclusion false.
// =====================================================================================================

// -----------------------------------------------------------------------------------------------------
// 5a. The words: two contracts read one calldata, and what is hashed is what is stored
// -----------------------------------------------------------------------------------------------------

contract VULNa3Words is A3Base {
    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal offerHash;
    bytes internal data;
    bytes32 internal want;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _slots() internal view returns (bytes32 h) {
        for (uint256 k = 0; k < 65; k++) h = keccak256(abi.encode(h, vm.load(address(inst), bytes32(k))));
        h = keccak256(abi.encode(h, stateOf(inst, id), tok.balanceOf(address(inst)), tok.balanceOf(PAYING), tok.balanceOf(SERVING)));
    }

    /// An `init` both sides signed, on either track, sent by a stranger.
    function _prepare(bool guildTrack) internal returns (uint256 clean) {
        bytes memory quote = encodeQuote(defaultQuote(!guildTrack));
        address[] memory m = new address[](guildTrack ? 3 : 0);
        bytes32[] memory w = new bytes32[](m.length);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        if (guildTrack) {
            (m[0], m[1], m[2]) = (J1, JUDGE_A, J2);
            (w[0], w[1], w[2]) = (WORD, WORD, WORD);
            bytes32 word = logic.PROXY_CODEHASH();
            vm.prank(GUILD);
            pbook.engage(word, m, w, 0, type(uint64).max, address(0));
            vm.roll(vm.getBlockNumber() + 1);
            t = guildTerms(GUILD, WORD, quote);
        }
        inst = deployProxy(t);
        (id, offerHash) = contractIdOf(t);
        data = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), m, w));
        clean = vm.snapshotState();
        (bool ok,) = sendAs(STRANGER, address(inst), data);
        assertTrue(ok, "the call as signed");
        clean = _keep(clean, _slots());
    }

    /// Back to before the call, with what the call as signed leaves on record. The mark of the snapshot lives in
    /// memory: a revert takes the test's own storage back with it.
    function _keep(uint256 clean, bytes32 w) internal returns (uint256) {
        vm.revertToState(clean);
        want = w;
        return vm.snapshotState();
    }

    /// The altered call opens the contract both sides signed, word for word, or nothing at all.
    function _judge(uint256 clean, bytes memory d) internal returns (bool ok) {
        (ok,) = sendAs(STRANGER, address(inst), d);
        if (ok) {
            assertEq(_slots(), want, "another contract than the one signed");
        } else {
            assertFalse(logic.opened(address(inst)));
            assertFalse(logic.taken(offerHash));
            assertEq(tok.balanceOf(address(inst)), 0);
        }
        vm.revertToState(clean);
    }

    function _word(bytes memory d, uint256 k) internal pure returns (uint256 w) {
        assembly ("memory-safe") {
            w := mload(add(add(d, 36), mul(k, 32)))
        }
    }

    function _put(bytes memory d, uint256 k, uint256 w) internal pure {
        assembly ("memory-safe") {
            mstore(add(add(d, 36), mul(k, 32)), w)
        }
    }

    function _everyWord(uint256 clean) internal returns (uint256 opened_, uint256 refused_) {
        uint256 n = (data.length - 4) / 32;
        for (uint256 k = 0; k < n; k++) {
            uint256 w = _word(data, k);
            uint256[7] memory alt = [w + 1, w ^ (1 << 255), 0, w + 32, w > 31 ? w - 32 : 7, _word(data, (k + 1) % n), w | (1 << 8)];
            for (uint256 j = 0; j < 7; j++) {
                bytes memory d = data;
                _put(d, k, alt[j] == w ? w + 2 : alt[j]);
                if (_judge(clean, d)) opened_++;
                else refused_++;
            }
        }
    }

    function test_c5_safe_everyWordOfInitAltered_namedJudge() public {
        (uint256 opened_, uint256 refused_) = _everyWord(_prepare(false));
        emit log_named_uint("altered calls that opened the same contract", opened_);
        emit log_named_uint("altered calls refused whole", refused_);
        assertGt(opened_, 0);
        assertGt(refused_, 500);
    }

    function test_c5_safe_everyWordOfInitAltered_guild() public {
        (uint256 opened_, uint256 refused_) = _everyWord(_prepare(true));
        emit log_named_uint("altered calls that opened the same contract", opened_);
        emit log_named_uint("altered calls refused whole", refused_);
        assertGt(refused_, 500);
    }

    /// One to four edits at random places: a byte, a word for another word of the same call, an offset moved, a
    /// tail cut or lengthened.
    function testFuzz_c5_safe_anAlteredInitOpensTheSameContractOrNothing(uint256 seed, bool guildTrack) public {
        uint256 clean = _prepare(guildTrack);
        for (uint256 round = 0; round < 6; round++) {
            seed = uint256(keccak256(abi.encode(seed)));
            _judge(clean, _edit(data, seed));
        }
    }

    function _edit(bytes memory src, uint256 seed) internal pure returns (bytes memory d) {
        d = bytes.concat(src);
        uint256 n = (d.length - 4) / 32;
        uint256 edits = 1 + seed % 4;
        for (uint256 e = 0; e < edits; e++) {
            seed = uint256(keccak256(abi.encode(seed, e)));
            uint256 k = (seed >> 8) % n;
            uint256 how = seed % 5;
            if (how == 0) d[4 + (seed >> 8) % (d.length - 4)] = bytes1(uint8(seed >> 200));
            if (how == 1) _put(d, k, _word(d, (seed >> 64) % n));
            if (how == 2) _put(d, k, uint256(_word(d, k)) + ((seed >> 64) % 17) * 32);
            if (how == 3) d = bytes.concat(d, abi.encode(seed));
            if (how == 4 && d.length > 100) {
                uint256 cut = d.length - (seed >> 64) % 64;
                assembly ("memory-safe") {
                    mstore(d, cut)
                }
                n = (d.length - 4) / 32;
            }
        }
    }

    /// The same of an amendment both sides signed, and of a frozen panel handed to a draw.
    function test_c5_safe_everyWordOfARegisterAltered() public {
        _prepare(false);
        (bool ok,) = sendAs(STRANGER, address(inst), data);
        assertTrue(ok);
        Item[] memory items = new Item[](3);
        items[0] = Item(50 ether, 1, 0, 0);
        items[1] = Item(7 ether, 2, 7 days, 0);
        items[2] = Item(-20 ether, 0, 0, uint64(vm.getBlockTimestamp() + 5 days));
        Amendment memory a = amendOf(TERMS, 1, items, 60 ether);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        data = abi.encodeCall(MiknahTerm.register, (a, sign(SERVING_PK, d), sign(PAYING_PK, d)));
        uint256 clean = vm.snapshotState();
        (ok,) = sendAs(STRANGER, address(inst), data);
        assertTrue(ok);
        clean = _keep(clean, _slots());
        bytes32 untouched = _slots();
        uint256 opened_;
        uint256 refused_;
        uint256 n = (data.length - 4) / 32;
        for (uint256 k = 0; k < n; k++) {
            uint256 w = _word(data, k);
            uint256[6] memory alt = [w + 1, w ^ (1 << 255), 0, w + 32, _word(data, (k + 1) % n), w | (1 << 8)];
            for (uint256 j = 0; j < 6; j++) {
                bytes memory x = data;
                _put(x, k, alt[j] == w ? w + 2 : alt[j]);
                (ok,) = sendAs(STRANGER, address(inst), x);
                assertEq(_slots(), ok ? want : untouched, "another amendment than the one signed");
                vm.revertToState(clean);
                if (ok) opened_++;
                else refused_++;
            }
        }
        emit log_named_uint("altered calls that registered the same amendment", opened_);
        emit log_named_uint("altered calls refused whole", refused_);
        assertGt(refused_, 150);
    }

    function test_c5_safe_everyWordOfADrawsPanelAltered() public {
        _prepare(true);
        (bool ok,) = sendAs(STRANGER, address(inst), data);
        assertTrue(ok);
        vm.roll(vm.getBlockNumber() + 1);
        address[] memory m = new address[](3);
        bytes32[] memory w3 = new bytes32[](3);
        (m[0], m[1], m[2]) = (J1, JUDGE_A, J2);
        (w3[0], w3[1], w3[2]) = (WORD, WORD, WORD);
        data = abi.encodeCall(Miknah.redraw, (m, w3));
        uint256 clean = vm.snapshotState();
        (ok,) = sendAs(STRANGER, address(inst), data);
        assertTrue(ok);
        clean = _keep(clean, _slots());
        bytes32 untouched = _slots();
        uint256 opened_;
        uint256 refused_;
        uint256 n = (data.length - 4) / 32;
        for (uint256 k = 0; k < n; k++) {
            uint256 w = _word(data, k);
            uint256[6] memory alt = [w + 1, w ^ (1 << 255), 0, w + 32, _word(data, (k + 1) % n), uint256(uint160(PAYING))];
            for (uint256 j = 0; j < 6; j++) {
                bytes memory x = data;
                _put(x, k, alt[j] == w ? w + 2 : alt[j]);
                (ok,) = sendAs(STRANGER, address(inst), x);
                assertEq(_slots(), ok ? want : untouched, "another panel than the frozen one");
                vm.revertToState(clean);
                if (ok) opened_++;
                else refused_++;
            }
        }
        emit log_named_uint("altered calls that drew from the same panel", opened_);
        emit log_named_uint("altered calls refused whole", refused_);
        assertGt(refused_, 40);
    }
}

// -----------------------------------------------------------------------------------------------------
// 5b. The keys, the bindings, and the addresses the terms name
// -----------------------------------------------------------------------------------------------------

/// Writes an instance's storage under the layout's own names; run by `delegatecall`, or etched and called.
contract V3Writer is MiknahStore {
    function seated(bytes32 id, address token_, address judge) external {
        _phase = 2;
        caseId = id;
        _token = token_;
        period = 30 days;
        t0 = uint64(block.timestamp);
        (_termsHash, _amanahHash, _quoteHash) = (keccak256("terms"), keccak256("word"), keccak256("quote"));
        _steps.push(Step({from: 0, dues: 1}));
        SeatRec storage s0 = _seats.push();
        (s0.judge, s0.accepted) = (judge, uint64(block.timestamp));
        standing = 1;
    }
}

/// A wallet's code an account may delegate to: it sends what it is told.
contract V3Wallet {
    function send(address to, bytes calldata data) external returns (bool ok, bytes memory r) {
        (ok, r) = to.call(data);
    }
}

/// A router that answers one place, for as long as its account keeps this code.
contract V3Router {
    function route(bytes calldata) external pure returns (uint256) {
        return 1;
    }

    fallback() external {
        assembly {
            mstore(0, 1)
            return(0, 32)
        }
    }
}

contract VULNa3Names is A3Base {
    uint256 internal constant A_PK = 0xA77ACC;
    uint256 internal constant B_PK = 0xA77ACD;
    address internal constant VICTIM = address(0x71C71);
    address internal A;
    address internal B;

    function setUp() public {
        setUpBase();
        fundBoth();
        (A, B) = (vm.addr(A_PK), vm.addr(B_PK));
        address[3] memory rich = [VICTIM, A, B];
        for (uint256 i = 0; i < 3; i++) {
            tok.mint(rich[i], 10_000 ether);
            vm.prank(rich[i]);
            tok.approve(address(logic), type(uint256).max);
        }
    }

    /// Terms of the attacker's two keys, signed by both, with the two funds given.
    function _attack(address servingFund, address payingFund) internal returns (bool ok, bytes4 why) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingKey, t.offer.servingFund, t.payingKey, t.payingFund) = (A, servingFund, B, payingFund);
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        address inst = address(deployProxy(t));
        bytes memory r;
        (ok, r) = sendAs(
            STRANGER,
            inst,
            abi.encodeCall(
                Miknah.init,
                (
                    t,
                    quote,
                    sign(A_PK, verifier.digest(address(logic), oh)),
                    sign(B_PK, verifier.digest(inst, cid)),
                    new address[](0),
                    new bytes32[](0)
                )
            )
        );
        if (!ok) why = bytes4(r);
        assertEq(logic.opened(inst), ok);
    }

    /// A fund that stands with an allowance is reached by the key it bound itself to, on the side that key is on,
    /// and by no other writing of it.
    function test_c5_safe_aFundIsReachedUnderItsOwnBindingAlone() public {
        bytes4 unbound = MiknahStore.FundUnbound.selector;
        bool ok;
        bytes4 why;
        (ok, why) = _attack(A, VICTIM);
        assertTrue(!ok && why == unbound, "never bound");
        (ok, why) = _attack(VICTIM, B);
        assertTrue(!ok && why == unbound, "never bound, the serving side");
        // bound by others, to others, and by the attacker on its own behalf
        vm.prank(A);
        logic.acceptFunding(B);
        vm.prank(B);
        logic.acceptFunding(B);
        vm.prank(VICTIM);
        logic.acceptFunding(PAYING);
        (ok, why) = _attack(A, VICTIM);
        assertTrue(!ok && why == unbound, "bound to another key");
        // bound to the attacker's one key and written under its other
        uint256 snap = vm.snapshotState();
        vm.prank(VICTIM);
        logic.acceptFunding(A);
        (ok, why) = _attack(A, VICTIM);
        assertTrue(!ok && why == unbound, "bound to the serving key, written under the paying key");
        assertEq(tok.balanceOf(VICTIM), 10_000 ether);
        (ok,) = _attack(VICTIM, B);
        assertTrue(ok, "the control: under the key it bound itself to");
        assertEq(tok.balanceOf(VICTIM), 10_000 ether - 50 ether);
        vm.revertToState(snap);
        // bound to a key that B's record moved to, and written under the key the terms record
        address next = address(0xB2);
        vm.prank(VICTIM);
        logic.acceptFunding(next);
        vm.prank(B);
        sbook.declare(next);
        vm.prank(next);
        sbook.accede(B);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingKey, t.offer.servingFund, t.payingKey, t.payingFund) = (A, A, B, VICTIM);
        (, bytes32 oh) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        bytes memory ss = sign(A_PK, verifier.digest(address(logic), oh));
        vm.prank(next);
        vm.expectRevert(unbound);
        inst.init(t, quote, ss, "", new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(VICTIM), 10_000 ether);
    }

    /// Any order of declarations and accessions among other keys leaves the one key that sends nothing its own
    /// record's only key: nobody makes another's address the key in office of a record of theirs.
    function testFuzz_c5_safe_noRecordReachesAKeyThatSentNothing(uint256 seed) public {
        address[6] memory k = [A, B, STRANGER, J1, J2, VICTIM];
        for (uint256 i = 0; i < 40; i++) {
            seed = uint256(keccak256(abi.encode(seed, i)));
            address from = k[seed % 5]; // the victim never sends
            address to = k[(seed >> 8) % 6];
            vm.prank(from);
            (bool ok,) = address(sbook).call(
                (seed >> 16) % 2 == 0 ? abi.encodeCall(sbook.declare, (to)) : abi.encodeCall(sbook.accede, (to))
            );
            ok;
        }
        assertEq(sbook.current(VICTIM), VICTIM);
        assertEq(sbook.root(VICTIM), VICTIM);
        for (uint256 i = 0; i < 5; i++) {
            assertTrue(sbook.current(k[i]) != VICTIM, "a stranger's record ends at the victim");
        }
    }

    // ---- an address that is none of what the terms call it ----

    function _systems() internal returns (address[] memory s) {
        s = new address[](20);
        (Miknah other,,,) = openLive();
        s[0] = address(logic);
        s[1] = address(verifier);
        s[2] = address(termModule);
        s[3] = address(benchModule);
        s[4] = address(pbook);
        s[5] = address(sbook);
        s[6] = DEPLOYER;
        s[7] = address(other);
        s[8] = STRANGER;
        for (uint160 p = 1; p <= 10; p++) s[8 + p] = address(p);
        s[19] = address(new V3Wallet());
    }

    /// The logic calls `transferFrom` on whatever token two consenting keys write. Pointed at the standard's own
    /// contracts, the deployer, the book, the precompiles or an account with no code, the call opens nothing, moves
    /// nothing, and leaves the logic's records as they were.
    function test_c5_safe_aTokenThatIsNoToken() public {
        address[] memory s = _systems();
        uint256 whole = tok.balanceOf(s[7]);
        for (uint256 i = 0; i < s.length; i++) {
            Q memory q = defaultQuote(true);
            q.token = s[i];
            bytes memory quote = encodeQuote(q);
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            t.offer.token = s[i];
            (, bytes32 oh) = contractIdOf(t);
            Miknah inst = deployProxy(t);
            bytes memory data =
                abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
            vm.prank(STRANGER);
            (bool ok, bytes memory r) = address(inst).call{gas: 40_000_000}(data);
            assertFalse(ok, vm.toString(i));
            // a precompile that refuses its input burns what it was given, and the call then ends for want of gas
            assertTrue(
                bytes4(r) == MiknahStore.TransferFailed.selector || bytes4(r) == MiknahStore.PullShort.selector || (i > 12 && r.length == 0),
                "at the pull's own tests"
            );
            assertFalse(logic.taken(oh));
            // and as a stray an instance is asked to sweep: nothing is sent and nothing breaks
            vm.prank(STRANGER);
            MiknahBench(s[7]).sweep{gas: 40_000_000}(STRANGER, s[i]);
        }
        assertEq(tok.balanceOf(s[7]), whole);
    }

    function test_c5_safe_aFeedThatIsNoFeed() public {
        address[] memory s = _systems();
        for (uint256 i = 0; i < 2 * s.length; i++) {
            Q memory q = defaultQuote(true);
            (q.feeUnit, q.maxStale) = (address(tok), type(uint32).max);
            if (i % 2 == 0) q.feedToken = s[i / 2];
            else q.feedUnit = s[i / 2];
            bytes memory quote = encodeQuote(q);
            ContractTerms memory t = namedTerms(JUDGE_A, quote);
            Miknah inst = deployProxy(t);
            (bytes memory ss, bytes memory ps) = (servingSig(t), payingSig(t));
            vm.expectRevert(MiknahStore.RateStale.selector);
            inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        }
    }

    function _panel(address router) internal returns (address[] memory m, bytes32[] memory w) {
        m = new address[](2);
        w = new bytes32[](2);
        (m[0], m[1], w[0], w[1]) = (J1, J2, WORD, WORD);
        bytes32 word = logic.PROXY_CODEHASH();
        vm.prank(GUILD);
        pbook.engage(word, m, w, 0, type(uint64).max, router);
        vm.roll(vm.getBlockNumber() + 1);
    }

    function test_c5_safe_aRouterThatIsNoRouter() public {
        address[] memory s = _systems();
        bytes memory quote = encodeQuote(defaultQuote(false));
        for (uint256 i = 0; i < s.length; i++) {
            if (s[i].code.length == 0) {
                vm.expectRevert();
                this.panelFor(s[i]);
                continue;
            }
            (address[] memory m, bytes32[] memory w) = _panel(s[i]);
            ContractTerms memory t = guildTerms(GUILD, WORD, quote);
            (uint256 pb, uint256 sb) = (tok.balanceOf(PAYING), tok.balanceOf(SERVING));
            Miknah inst = deployProxy(t);
            inst.init(t, quote, servingSig(t), payingSig(t), m, w);
            vm.roll(vm.getBlockNumber() + 1);
            inst.redraw(m, w);
            assertEq(bench(inst).status().terminal, 2, "nobody was drawn");
            assertEq(bench(inst).status().seats, 0);
            assertEq(tok.balanceOf(PAYING), pb, "and both sides are whole");
            assertEq(tok.balanceOf(SERVING), sb);
        }
    }

    function panelFor(address router) external {
        _panel(router);
    }

    // ---- EIP-7702, executed: a delegated account runs code and reads as the mark of its delegation ----

    function _delegate(address who, address to) internal {
        vm.etch(who, abi.encodePacked(hex"ef0100", to));
    }

    function test_c5_safe_aDelegatedAccountIsNoInstance() public {
        vm.setEvmVersion("prague");
        (Miknah inst, bytes32 id, ContractTerms memory t,) = openLive();
        address ghost = vm.addr(0x6057);
        address[2] memory to = [address(logic), address(inst)];
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t2 = namedTerms(JUDGE_A, quote);
        for (uint256 i = 0; i < 2; i++) {
            // the ghost's storage says a live case of the judge under the real contract's id
            vm.etch(ghost, vm.getDeployedCode("VULN.a3.words.t.sol:V3Writer"));
            V3Writer(ghost).seated(id, address(tok), JUDGE_A);
            _delegate(ghost, to[i]);
            assertEq(Miknah(ghost).partyRoles(), "serving,paying", "the ghost runs the standard's code");
            assertEq(bench(Miknah(ghost)).status().phase, 2, "over its own storage");
            assertEq(ghost.code.length, 23, "and reads as a mark");
            assertTrue(ghost.codehash != logic.PROXY_CODEHASH());
            vm.expectRevert(MiknahStore.UnknownSeat.selector);
            Miknah(ghost).seatOf(id, 0);
            (bool ok, bytes memory r) =
                sendAs(JUDGE_A, ghost, abi.encodeCall(IGaleedVenue.resign, (id, 0, sha256(ENTRY), ENTRY)));
            assertTrue(!ok && bytes4(r) == MiknahStore.UnknownSeat.selector);
            vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
            Miknah(ghost).init(t2, quote, "", "", new address[](0), new bytes32[](0));
            (, bytes32 oh2) = contractIdOf(t2);
            vm.startPrank(ghost);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.pull(PAYING, PAYING, address(tok), 1);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(id, oh2);
            vm.stopPrank();
            // an empty one stops at the verifier's own proof
            address blank = vm.addr(0x6058 + i);
            _delegate(blank, to[i]);
            (bytes memory ss, bytes memory ps) = (servingSig(t2), payingSig(t2));
            vm.expectRevert(MiknahVerifier.WrongAddress.selector);
            Miknah(blank).init(t2, quote, ss, ps, new address[](0), new bytes32[](0));
        }
        t;
    }

    function test_c5_safe_aJudgesDelegatedKeyActsNowhereAndAPartysEverywhere() public {
        vm.setEvmVersion("prague");
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(false));
        (Miknah inst, bytes32 id) = open(namedTerms(JUDGE_A, quote), quote);
        address wallet = address(new V3Wallet());
        _delegate(JUDGE_A, wallet);
        judgeCall();
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.accept(id, 0);
        // a stranger sets the judge's delegated code going: the judge is the sender, and not the origin
        vm.prank(STRANGER, STRANGER);
        (bool ok, bytes memory r) = V3Wallet(JUDGE_A).send(address(inst), abi.encodeCall(IGaleedVenue.accept, (id, 0)));
        assertFalse(ok);
        assertEq(bytes4(r), MiknahStore.NotDirect.selector);
        // and the judge itself through its own code
        judgeCall();
        (ok,) = V3Wallet(JUDGE_A).send(address(inst), abi.encodeCall(IGaleedVenue.accept, (id, 0)));
        assertFalse(ok);
        vm.etch(JUDGE_A, "");
        judgeCall();
        inst.accept(id, 0);
        // a party's key consents by its call, delegated or not
        _delegate(PAYING, wallet);
        vm.prank(PAYING, PAYING);
        MiknahTerm(address(inst)).pay(0);
        assertEq(bench(inst).status().settled, 1);
    }

    function test_c5_safe_aRouterThatDelegatesIsKnownByItsMark() public {
        vm.setEvmVersion("prague");
        address router = vm.addr(0x4007);
        _delegate(router, address(new V3Router()));
        (address[] memory m, bytes32[] memory w) = _panel(router);
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        Miknah inst = deployProxy(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        (bytes32 id,) = contractIdOf(t);
        vm.roll(vm.getBlockNumber() + 1);
        uint256 snap = vm.snapshotState();
        inst.redraw(m, w);
        assertEq(inst.seatOf(id, 0).judge, J2, "the router's own answer");
        vm.revertToState(snap);
        _delegate(router, address(new V3Router()));
        inst.redraw(m, w);
        assertEq(bench(inst).status().terminal, 2, "another delegation is another router");
    }
}
