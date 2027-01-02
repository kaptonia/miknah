// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {A2Pools, A2Writer, A2Slots, A2Forged, A2InConstructor, A2Forwarder, A2EvilToken, A2Call, A2Calls} from "./FUZZ.a2.support.t.sol";

/// The FUZZ seat, instances by their `init` (standard s1, s2, s5): the logic pulls for the accounts whose `init` it
/// let through and for no other, and records an account, with the offer it opens under, only where it runs the
/// proxy's code at the address of its contract's salt. The tests of `Instance.forged.t.sol` made general: any
/// storage, any way of creation, any entry, any caller, any salt.
contract FuzzA2 is MiknahBase {
    address internal constant VICTIM = address(0xF00D);
    address internal constant VICTIM2 = address(0xF00D2);
    address internal constant ATT = address(0xA77);
    address internal constant LOOT = address(0x1007);
    MockERC20 internal tok2;
    A2Writer internal writer;
    A2Forwarder internal fwd;

    Miknah internal inst1;
    bytes32 internal id1;
    bytes32 internal offer1;
    bytes32 internal id2; // signed by both sides and not opened
    bytes32 internal offer2;
    address internal inst2;
    bytes internal init2;

    address[] internal who;
    address[] internal attackers;
    address[] internal tokens;
    bytes32[] internal ids;

    // the record every check compares with
    address[] internal watched;
    mapping(address => mapping(address => uint256)) internal bal0;
    mapping(address => mapping(address => uint256)) internal allow0;
    bytes32 internal digest1;
    mapping(address => uint256) internal gifts; // what forged accounts sent the logic out of their own balance
    uint256 internal seeded; // tokens the test handed to forged accounts themselves

    // the campaign's tallies
    mapping(bytes32 => uint256) internal nTried;
    mapping(bytes32 => uint256) internal nLanded;
    mapping(bytes32 => uint256) internal nRefused; // refused by the logic for an account that is no instance
    mapping(bytes4 => uint256) internal nWhy; // why `pay` was refused
    string[] internal names;

    A2Slots internal slots;
    address[] internal made; // the forged accounts
    uint256 internal lawful; // contracts the test itself opened since `_begin`

    function setUp() public {
        setUpBase();
        tok2 = new MockERC20();
        writer = new A2Writer();
        fwd = new A2Forwarder(address(logic));
        slots = new A2Slots();
        ContractTerms memory t;
        (inst1, id1, t,) = openLive();
        (, offer1) = contractIdOf(t);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory u = namedTerms(JUDGE_A, quote);
        (id2, offer2) = contractIdOf(u);
        inst2 = instanceOf(u);
        init2 = abi.encodeCall(Miknah.init, (u, quote, servingSig(u), payingSig(u), new address[](0), new bytes32[](0)));
        tokens = [address(tok), address(tok2)];
        for (uint256 i = 0; i < 2; i++) {
            MockERC20 k = MockERC20(tokens[i]);
            k.mint(VICTIM, 1_000_000 ether);
            k.mint(VICTIM2, 5_000 ether);
            vm.prank(VICTIM);
            k.approve(address(logic), type(uint256).max);
            vm.prank(VICTIM2);
            k.approve(address(logic), 4_000 ether);
        }
        tok2.mint(PAYING, 1_000 ether);
        vm.prank(PAYING);
        tok2.approve(address(logic), type(uint256).max);
        // a fund a party bound on the logic, with a standing allowance
        vm.prank(VICTIM2);
        logic.acceptFunding(PAYING);
        attackers = [ATT, LOOT, address(fwd)];
        who = [ATT, VICTIM, PAYING, SERVING, VICTIM2, SERVING_PAYOUT, address(inst1), inst2, address(logic), JUDGE_A, LOOT, address(0), address(tok)];
        ids = [id2, id1, offer2, offer1, bytes32(0), keccak256("no contract")];
        watched = [VICTIM, VICTIM2, PAYING, SERVING, SERVING_PAYOUT, address(inst1), inst2, address(logic), JUDGE_A, address(termModule), address(benchModule), address(verifier)];
        _snapAll();
    }

    // ------------------------------------------------------------------ the record

    function _snapAll() internal {
        for (uint256 k = 0; k < tokens.length; k++) {
            for (uint256 i = 0; i < watched.length; i++) {
                bal0[tokens[k]][watched[i]] = MockERC20(tokens[k]).balanceOf(watched[i]);
                allow0[tokens[k]][watched[i]] = MockERC20(tokens[k]).allowance(watched[i], address(logic));
            }
        }
        digest1 = _digestOf(inst1);
    }

    /// The contract's state in a word, from the views' raw answers (decoding the two structs and encoding them again
    /// is at the compiler's stack limit in a test contract of this size).
    function _digestOf(Miknah m) internal view returns (bytes32) {
        return keccak256(
            abi.encode(
                _answer(address(m), abi.encodeCall(MiknahBench.status, ())),
                _answer(address(m), abi.encodeCall(MiknahBench.escrow, ())),
                _answer(address(m), abi.encodeCall(MiknahBench.paidOut, ()))
            )
        );
    }

    function _answer(address a, bytes memory view_) internal view returns (bytes32) {
        (bool ok, bytes memory ret) = a.staticcall(view_);
        require(ok, "a view of the contract failed");
        return keccak256(ret);
    }

    /// Nobody's tokens moved, no allowance was drawn on, no offer was marked, no real contract changed.
    function _untouched() internal view {
        for (uint256 k = 0; k < tokens.length; k++) {
            MockERC20 t = MockERC20(tokens[k]);
            for (uint256 i = 0; i < watched.length; i++) {
                if (watched[i] != address(logic)) assertGe(t.balanceOf(watched[i]), bal0[tokens[k]][watched[i]], "a balance that is not the caller's own went down");
                assertEq(t.allowance(watched[i], address(logic)), allow0[tokens[k]][watched[i]], "an allowance to the logic was drawn on");
            }
            // anyone may send the logic tokens of its own, as to any address; nothing else ever reaches it
            assertEq(t.balanceOf(address(logic)), gifts[tokens[k]], "the logic holds tokens nobody gave it");
        }
        assertFalse(logic.taken(offer2), "an offer was marked");
        assertTrue(logic.taken(offer1));
        for (uint256 i = 0; i < ids.length; i++) if (ids[i] != offer1) assertFalse(logic.taken(ids[i]), "a word was marked taken");
        assertEq(_digestOf(inst1), digest1, "a real contract changed");
        // the record of instances: the one whose `init` landed, whatever the logic wrote since `_begin`
        assertTrue(logic.opened(address(inst1)));
        for (uint256 i = 0; i < who.length; i++) if (who[i] != address(inst1)) assertFalse(logic.opened(who[i]), "an account that ran no init is recorded");
        for (uint256 i = 0; i < made.length; i++) assertFalse(logic.opened(made[i]), "a forged account is recorded");
        assertEq(_set(slots.opened()), lawful, "the logic recorded an account");
        assertEq(_set(slots.taken()), lawful, "the logic marked an offer");
        // what the attackers hold is what the test itself handed their accounts
        uint256 got;
        for (uint256 k = 0; k < tokens.length; k++) for (uint256 i = 0; i < attackers.length; i++) got += MockERC20(tokens[k]).balanceOf(attackers[i]);
        assertLe(got, seeded, "the attackers came by tokens");
    }

    /// From here on the logic's writes to its own maps are kept, so that a record is found whatever its key.
    function _begin() internal {
        vm.stopMappingRecording();
        vm.startMappingRecording();
    }

    /// The entries of one of the logic's maps written since `_begin` and set now.
    function _set(uint256 slot) internal view returns (uint256 n) {
        uint256 len = vm.getMappingLength(address(logic), bytes32(slot));
        for (uint256 i = 0; i < len; i++) if (vm.load(address(logic), vm.getMappingSlotAt(address(logic), bytes32(slot), i)) != bytes32(0)) n++;
    }

    // ------------------------------------------------------------------ forging

    function _pools() internal view returns (A2Pools memory p) {
        p.who = who;
        p.logics = new address[](5);
        (p.logics[0], p.logics[1], p.logics[2], p.logics[3], p.logics[4]) =
            (address(logic), address(fwd), address(inst1), address(tok), address(termModule));
        p.tokens = tokens;
        p.ids = ids;
        p.big = 1000 ether;
    }

    /// An account with the proxy's runtime over the real logic and storage of the fuzzer's writing, created by
    /// CREATE, or through the public deployer under the salt of the pending contract, of a live one, or any.
    function _forge(uint256 seed) internal returns (address f) {
        address target = who[1 + A2Calls.r(seed, 3) % 4]; // VICTIM, PAYING, SERVING, VICTIM2
        bytes memory data = abi.encodeCall(A2Writer.write, (seed, _pools(), ATT, target));
        uint256 way = A2Calls.r(seed, 1) % 4;
        if (way == 0) {
            f = address(new A2Forged(address(logic), address(writer), data));
        } else {
            bytes32 salt = way == 1 ? id2 : (way == 2 ? id1 : bytes32(A2Calls.r(seed, 2)));
            bytes memory code = abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(address(logic), address(writer), data));
            f = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(code))))));
            if (f.code.length == 0) assertEq(deployThrough(salt, code), f, "the deployer's address");
        }
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "the forged account carries proxyCodeHash");
        assertTrue(f != inst2 && f != address(inst1));
        made.push(f);
        // now and then it holds tokens of its own, which its entries may push out
        if (A2Calls.r(seed, 4) % 4 == 0) {
            tok.mint(f, 500 ether);
            seeded += 500 ether;
        }
    }

    function _poke(address f, uint256 seed) internal {
        A2Call memory c = A2Calls.make(f, seed, who, tokens, ids, init2);
        address caller = who[A2Calls.r(seed, 50) % 5 == 0 ? A2Calls.r(seed, 51) % who.length : 0];
        if (caller == address(0)) caller = ATT;
        if (A2Calls.r(seed, 52) % 12 == 0) caller = f;
        uint256[4] memory b = [tok.balanceOf(f), tok2.balanceOf(f), tok.balanceOf(address(logic)), tok2.balanceOf(address(logic))];
        vm.prank(caller, caller);
        (bool ok, bytes memory ret) = f.call{gas: 20_000_000}(c.data);
        for (uint256 i = 0; i < 2; i++) {
            uint256 g = MockERC20(tokens[i]).balanceOf(address(logic)) - b[2 + i];
            if (g == 0) continue;
            assertEq(b[i] - MockERC20(tokens[i]).balanceOf(f), g, "the logic's tokens are the forged account's own");
            gifts[tokens[i]] += g;
        }
        bytes32 h = keccak256(bytes(c.name));
        if (nTried[h] == 0) names.push(c.name);
        nTried[h]++;
        if (ok) nLanded[h]++;
        else if (ret.length == 4 && bytes4(ret) == MiknahStore.NotInstance.selector) nRefused[h]++;
        if (!ok && h == keccak256("pay")) nWhy[ret.length >= 4 ? bytes4(ret) : bytes4(0)]++;
    }

    /// Any storage, any creation, any entry, any caller: the tokens of nobody else move and no offer is marked.
    function testFuzz_a2_forgedAnyStorageAnyEntry(uint256 seed) public {
        _begin();
        uint256 accounts = 1 + A2Calls.r(seed, 0) % 3;
        for (uint256 i = 0; i < accounts; i++) {
            uint256 s = A2Calls.r(seed, 10 + i);
            address f = _forge(s);
            uint256 n = 2 + A2Calls.r(s, 5) % 5;
            for (uint256 j = 0; j < n; j++) _poke(f, A2Calls.r(s, 20 + j));
        }
        _untouched();
    }

    /// The same as one long campaign with its tallies, so that the reach is on the record: how many calls came as
    /// far as the logic's `pull` and were refused there for the caller's address.
    function test_a2_forgedCampaign() public {
        uint256 seed = vm.envOr("A2_SEED", uint256(1));
        uint256 runs = vm.envOr("A2_RUNS", uint256(300));
        _begin();
        for (uint256 i = 0; i < runs; i++) {
            uint256 s = uint256(keccak256(abi.encode("campaign", seed, i)));
            address f = _forge(s);
            for (uint256 j = 0; j < 6; j++) _poke(f, A2Calls.r(s, 20 + j));
            if (i % 16 == 15) _untouched();
        }
        _untouched();
        uint256 all;
        uint256 refused;
        for (uint256 i = 0; i < names.length; i++) {
            bytes32 h = keccak256(bytes(names[i]));
            console2.log(names[i], nTried[h], nLanded[h], nRefused[h]);
            all += nTried[h];
            refused += nRefused[h];
        }
        console2.log("calls, refused at the logic:", all, refused);
        console2.log("pay: NotCurrent, BadPeriod, WrongPhase", nWhy[MiknahStore.NotCurrent.selector], nWhy[MiknahStore.BadPeriod.selector], nWhy[MiknahStore.WrongPhase.selector]);
        console2.log("pay: Reentered, NotRegistry, panics", nWhy[MiknahStore.Reentered.selector], nWhy[MiknahStore.NotRegistry.selector], nWhy[bytes4(0x4e487b71)]);
        console2.log("pay: PullShort, FeeOverflow, none", nWhy[MiknahStore.PullShort.selector], nWhy[MiknahStore.FeeOverflow.selector], nWhy[bytes4(0)]);
        assertGt(refused, runs / 8, "the campaign reaches the logic's pull");
    }

    /// Aimed: a forged account made to pull `amount` from `fund` by each entry that pulls, under any salt.
    function testFuzz_a2_forgedPay(bytes32 salt, bytes32 caseId_, uint256 amount, uint8 fundPick, bool through) public {
        _begin();
        amount = bound(amount, 1, 1_000_000 ether);
        address fund = who[1 + uint256(fundPick) % 4];
        bytes32 cid = uint8(uint256(caseId_)) % 3 == 0 ? id2 : (uint8(uint256(caseId_)) % 3 == 1 ? salt : id1);
        bytes memory data = abi.encodeCall(A2Aimed.live, (cid, address(logic), address(tok), ATT, fund, LOOT, amount));
        address f = through
            ? deployThrough(salt, abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(address(logic), address(new A2Aimed()), data)))
            : address(new A2Forged(address(logic), address(new A2Aimed()), data));
        made.push(f);
        vm.prank(ATT);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        _untouched();
    }

    // ------------------------------------------------------------------ the logic's two entries, straight

    /// Any address at all: `pull` is refused to all but the contract that is open, `take` under any salt to all but an
    /// account of the proxy's code at that salt's address. The address of a contract whose proxy nobody deployed yet
    /// is refused as any other.
    function testFuzz_a2_anyCallerRefused(address caller, bytes32 salt, address key, address fund, uint256 amount, uint8 pick) public {
        _begin();
        address[8] memory cs = [caller, address(inst1), inst2, address(termModule), address(verifier), DEPLOYER, address(logic), PAYING];
        caller = cs[pick % 8];
        bytes32[4] memory ss = [salt, id1, id2, offer2];
        salt = ss[(pick >> 3) % 4];
        vm.assume(!(caller == address(inst1) && salt == id1));
        if (pick % 3 == 0) (fund, key) = (VICTIM, VICTIM);
        else if (pick % 3 == 1) (fund, key) = (VICTIM2, PAYING); // a fund bound to the key it is named with
        vm.startPrank(caller);
        if (caller != address(inst1)) {
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.pull(key, fund, address(tok), amount);
        }
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, offer2);
        vm.stopPrank();
        _untouched();
    }

    /// `take` reads both the code and the whole address, and the salt as a salt: the proxy's code one bit off the
    /// address (any of the 160), or at an address that is itself the salt or its hash, is refused; so is any other
    /// code, and no code, at the address itself. `pull` serves none of them.
    function testFuzz_a2_nearMissesRefused(bytes32 salt, uint8 bit, address caller, bytes memory code) public {
        vm.assume(caller.code.length == 0 && salt != id1);
        assumeNotPrecompile(caller);
        assumeNotForgeAddress(caller);
        vm.assume(caller != _formula(address(logic), salt));
        _begin();
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3");
        address a = _formula(address(logic), salt);
        address near = address(uint160(a) ^ uint160(1 << (bit % 160)));
        vm.etch(near, rt);
        vm.etch(caller, rt);
        address[5] memory cs = [near, caller, caller, caller, a];
        bytes32[5] memory ss = [salt, bytes32(uint256(uint160(caller))), bytes32(bytes20(caller)), keccak256(abi.encodePacked(caller)), salt];
        for (uint256 i = 0; i < 6; i++) {
            if (i == 5) {
                // the address itself under code that is not the proxy's, whatever it is
                if (keccak256(code) == keccak256(rt)) code = hex"00";
                // code may begin with 0xef only as an account's delegation: to the logic, it runs the same code
                if (code.length != 0 && code[0] == 0xef) code = abi.encodePacked(hex"ef0100", address(logic));
                vm.etch(a, code);
            }
            uint256 j = i == 5 ? 4 : i;
            vm.startPrank(cs[j]);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.pull(VICTIM, VICTIM, address(tok), 1);
            vm.expectRevert(MiknahStore.NotInstance.selector);
            logic.take(ss[j], offer2);
            vm.stopPrank();
        }
        _untouched();
    }

    /// From inside a constructor, before the account has any code; also at the very address of a pending contract,
    /// were creation code ever found that lands there.
    function testFuzz_a2_fromAConstructor(bytes32 salt, uint256 amount, uint8 pick) public {
        _begin();
        bytes32[4] memory ss = [salt, id1, id2, offer2];
        salt = ss[pick % 4];
        bytes[] memory calls = new bytes[](2);
        calls[0] = abi.encodeCall(Miknah.pull, (VICTIM, VICTIM, address(tok), amount));
        calls[1] = abi.encodeCall(Miknah.take, (salt, offer2));
        bytes memory code = abi.encodePacked(type(A2InConstructor).creationCode, abi.encode(address(logic), calls));
        if (pick % 2 == 0) new A2InConstructor(address(logic), calls);
        else deployThrough(salt, code);
        _untouched();
    }

    /// The same two entries on anything but the logic, whoever calls: the registry is the logic's.
    function testFuzz_a2_notOnAnInstance(bytes32 salt, address caller, bool onEmpty) public {
        _begin();
        address at = onEmpty ? deployThrough(id2, proxyInitcode()) : address(inst1);
        assertFalse(Miknah(at).opened(at), "an instance's own record is empty");
        assertFalse(Miknah(at).taken(offer1));
        vm.startPrank(caller);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        Miknah(at).pull(VICTIM, VICTIM, address(tok), 1);
        vm.expectRevert(MiknahStore.NotRegistry.selector);
        Miknah(at).take(salt, offer2);
        vm.stopPrank();
        _untouched();
    }

    // ------------------------------------------------------------------ the address formula in three places

    /// miknah.terms/1 s4.3 and standard s1, written out here a fourth time and from nothing of the sources.
    function _formula(address logic_, bytes32 salt) internal pure returns (address) {
        bytes memory code = abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assert(code.length == 55);
        return address(uint160(uint256(keccak256(abi.encodePacked(bytes1(0xff), DEPLOYER, salt, keccak256(code))))));
    }

    /// Any salt: the address the deployer yields is the formula's, and `take` under that salt accepts the account
    /// there and it alone, and records it and it alone; before that the logic pulls nothing for it.
    function testFuzz_a2_formulaOfTheLogic(bytes32 salt, bytes32 other, bytes32 word) public {
        // the fuzzer draws words from the state, the open contract's own salt and offer among them
        vm.assume(salt != other && salt != id1 && word != offer1 && word != salt);
        address a = deployThrough(salt, proxyInitcode());
        assertEq(a, _formula(address(logic), salt), "the deployer's address");
        assertEq(a.code, abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"));
        vm.startPrank(a);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 7); // the right code at the right address, and no `init`
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(other, word);
        assertFalse(logic.opened(a));
        assertFalse(logic.taken(word));
        logic.take(salt, word); // the account at the address is the instance of the salt
        assertTrue(logic.taken(word));
        assertTrue(logic.opened(a));
        assertFalse(logic.taken(salt));
        vm.expectRevert(MiknahStore.OfferTaken.selector);
        logic.take(salt, word);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(other, keccak256(abi.encode(word)));
        vm.stopPrank();
        address b = _formula(address(logic), other);
        vm.prank(b);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, keccak256(abi.encode(word)));
        assertFalse(b != address(inst1) && logic.opened(b));
        // recorded, `pull` serves it: it goes on to the token, and the receiver is the caller
        uint256 before = tok.balanceOf(VICTIM);
        vm.prank(a);
        logic.pull(VICTIM, VICTIM, address(tok), 7);
        assertEq(tok.balanceOf(a), 7, "the receiver is the caller");
        assertEq(tok.balanceOf(VICTIM), before - 7);
    }

    /// The verifier's formula, read by `check` on real terms: the instance's address passes, any other is refused, and
    /// it is the logic's and the deployer's.
    function testFuzz_a2_formulaOfTheVerifier(uint256 nonce, uint256 fee_, address stranger) public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        // the contract setUp opened took nonce 1: the nonces drawn here start past it, so no draw lands on its address
        (t.offer.nonce, t.offer.fee) = (bound(nonce, 1000, type(uint256).max), fee_);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        address a = _formula(address(logic), id);
        assertEq(address(deployProxy(t)), a);
        assertEq(instanceOf(t), a);
        vm.prank(a);
        MiknahVerifier.Checked memory c = verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
        assertEq(c.id, id);
        assertEq(c.offerHash, oh);
        vm.prank(a);
        logic.take(id, oh);
        assertTrue(logic.opened(a));
        vm.assume(stranger != a);
        vm.prank(stranger);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
        // an account of the proxy's code elsewhere is refused by the verifier as by the logic
        address f = address(new A2Forged(address(logic), address(0), ""));
        vm.prank(f);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        verifier.check(t, quote, "", "", new address[](0), new bytes32[](0));
    }

    /// Any other creation code lands elsewhere, whatever the salt: the proxy's code with a byte changed, with bytes
    /// after it, with bytes before it, or code of any kind. Where it leaves an account, the logic refuses it.
    function testFuzz_a2_otherCreationCode(bytes32 salt, bytes memory tail, uint8 at, bytes1 x, uint8 kind) public {
        _begin();
        bytes memory code = proxyInitcode();
        if (kind % 4 == 0) {
            vm.assume(x != 0);
            code[at % 55] = bytes1(uint8(code[at % 55]) ^ uint8(x));
        } else if (kind % 4 == 1) {
            vm.assume(tail.length != 0);
            code = abi.encodePacked(code, tail); // the same runtime, clean storage, another address
        } else if (kind % 4 == 2) {
            // the same runtime behind a longer prefix: PUSH1 0x2d DUP1 PUSH1 off CODECOPY..., here through a contract
            code = abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(address(logic), address(0), tail));
        } else {
            code = tail;
        }
        address want = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(code))))));
        assertTrue(want != _formula(address(logic), salt), "other creation code, the same address");
        (bool ok, bytes memory ret) = DEPLOYER.call{gas: 30_000_000}(abi.encodePacked(salt, code));
        if (ok && ret.length == 20) assertEq(address(bytes20(ret)), want);
        if (kind % 4 == 1 || kind % 4 == 2) assertEq(want.codehash, logic.PROXY_CODEHASH(), "the same runtime");
        vm.startPrank(want);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(VICTIM, VICTIM, address(tok), 1);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, offer2);
        vm.stopPrank();
        _untouched();
    }

    /// Another deployment of the same logic is another standard: its hash is of its own address, and neither logic
    /// knows the other's instances.
    function testFuzz_a2_anotherLogic(bytes32 logicSalt, bytes32 salt) public {
        vm.assume(logicSalt != keccak256("miknah/1") && salt != id1);
        Miknah other = Miknah(deployThrough(logicSalt, vm.getCode("Miknah.sol:Miknah")));
        assertTrue(address(other) != address(logic));
        address mine = deployThrough(salt, proxyInitcode());
        address theirs = deployThrough(
            salt, abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", address(other), hex"5af43d82803e903d91602b57fd5bf3")
        );
        assertEq(theirs, _formula(address(other), salt));
        assertEq(theirs.codehash, other.PROXY_CODEHASH());
        vm.prank(theirs);
        other.take(salt, "w");
        vm.prank(mine);
        logic.take(salt, "w");
        assertTrue(other.opened(theirs) && logic.opened(mine));
        assertFalse(other.opened(mine) || logic.opened(theirs));
        vm.prank(theirs);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(salt, "v");
        vm.prank(mine);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        other.take(salt, "v");
    }

    // ------------------------------------------------------------------ the empty proxy at an instance's address

    /// Anyone may put the proxy at a signed contract's address before its `init`, and call it as they like: no money
    /// moves, and the `init` that follows opens the same contract it would have opened.
    function testFuzz_a2_emptyProxyBeforeInit(uint256 seed) public {
        _begin();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        address a = address(deployProxy(t));
        bytes memory init_ = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        uint256 snap = vm.snapshotState();
        (bool ok,) = a.call(init_);
        assertTrue(ok, "the clean init");
        bytes32 clean = keccak256(abi.encode(_digestOf(Miknah(a)), tok.balanceOf(a), tok.balanceOf(PAYING), tok.balanceOf(SERVING)));
        assertTrue(logic.opened(a));
        vm.revertToState(snap);
        address[] memory w = who;
        w[7] = a;
        bytes32[] memory words = ids;
        words[0] = id;
        for (uint256 i = 0; i < 8; i++) {
            uint256 s = A2Calls.r(seed, i);
            // the pending contract's own `init` is left out: anyone may send it, and it opens the contract
            A2Call memory c = A2Calls.make(a, s, w, tokens, words, init2);
            address caller = w[A2Calls.r(s, 51) % w.length];
            if (caller == address(0)) caller = ATT;
            vm.prank(caller, caller);
            (bool done,) = a.call{gas: 20_000_000}(c.data);
            if (done) {
                // what lands before `init`: a judge's payout by its own key, the clocks that find nothing, no more
                bytes32 h = keccak256(bytes(c.name));
                assertTrue(
                    h == keccak256("setPayout") || h == keccak256("withdraw") || h == keccak256("advance"), string.concat("landed before init: ", c.name)
                );
            }
        }
        assertFalse(logic.taken(oh));
        assertFalse(logic.opened(a), "recorded before its init");
        _untouched();
        (ok,) = a.call(init_);
        assertTrue(ok, "init after the strangers' calls");
        assertEq(keccak256(abi.encode(_digestOf(Miknah(a)), tok.balanceOf(a), tok.balanceOf(PAYING), tok.balanceOf(SERVING))), clean, "the same contract");
        assertTrue(logic.taken(oh));
        assertTrue(logic.opened(a));
    }

    // ------------------------------------------------------------------ `taken` and `opened` are `init`'s alone

    /// An `init` that fails marks nothing, records nothing and moves nothing, wherever it fails; the one that lands
    /// marks its own offer and no other word, and records its own instance and no other account.
    function testFuzz_a2_takenOnlyByALandedInit(uint8 how, uint256 x) public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        address a = address(deployProxy(t));
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        uint256 h = how % 7;
        uint256 bP = tok.balanceOf(PAYING);
        uint256 bS = tok.balanceOf(SERVING);
        uint256 t0 = vm.getBlockTimestamp();
        // both sides' parts, from the terms: three periods and their standby fee, two fees of the larger escrow, and the bond
        uint256 payingPart = 300 ether + 3 ether + 2 * 30 ether;
        if (h == 0) vm.warp(t0 + 31 days);
        else if (h == 1) ss[x % 64] = bytes1(uint8(ss[x % 64]) ^ 1);
        else if (h == 2) ps[x % 64] = bytes1(uint8(ps[x % 64]) ^ 1);
        else if (h == 3) {
            vm.prank(PAYING);
            tok.approve(address(logic), bound(x, 0, payingPart - 1));
        } else if (h == 4) {
            vm.prank(SERVING);
            tok.approve(address(logic), bound(x, 0, 50 ether - 1));
        } else if (h == 5) quote[32 * (x % 14) + 31] = bytes1(uint8(quote[32 * (x % 14) + 31]) ^ 1);
        else vm.etch(address(verifier), hex"00");
        (bool ok,) = a.call(abi.encodeCall(Miknah.init, (t, quote, ss, ps, new address[](0), new bytes32[](0))));
        assertFalse(ok, "the broken init landed");
        assertFalse(logic.taken(oh), "a failed init marked its offer");
        assertFalse(logic.opened(a), "a failed init is recorded");
        assertEq(tok.balanceOf(PAYING), bP);
        assertEq(tok.balanceOf(SERVING), bS);
        assertEq(tok.balanceOf(a), 0);
        if (h == 6) return;
        // set right, it opens: the exact parts are pulled, each from its own side, and the one offer is marked
        vm.warp(t0);
        vm.prank(PAYING);
        tok.approve(address(logic), payingPart);
        vm.prank(SERVING);
        tok.approve(address(logic), 50 ether);
        quote = encodeQuote(defaultQuote(true));
        Miknah(a).init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertEq(tok.balanceOf(PAYING), bP - payingPart, "the paying part");
        assertEq(tok.balanceOf(SERVING), bS - 50 ether, "the bond");
        assertEq(tok.balanceOf(a), payingPart + 50 ether);
        assertTrue(logic.taken(oh));
        assertTrue(logic.opened(a));
        assertFalse(logic.opened(address(this)));
        assertFalse(logic.taken(id));
        assertFalse(logic.taken(offer2));
    }

    // ------------------------------------------------------------------ a real contract of the attackers' own

    /// Attackers who open a real contract on a token of their own making get the logic to call that token with the
    /// logic's guard up; from in there they reach no `pull`, no `take`, and no other contract's money.
    function testFuzz_a2_evilTokenInsideThePull(uint256 seed) public {
        _begin();
        A2EvilToken e = new A2EvilToken();
        e.mint(SERVING, 1e30);
        e.mint(PAYING, 1e30);
        Q memory q = defaultQuote(true);
        q.token = address(e);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(e);
        (bytes32 id,) = contractIdOf(t);
        bytes32[5] memory salts = [id, id1, id2, offer2, bytes32(seed)];
        bytes[] memory calls = new bytes[](4);
        for (uint256 i = 0; i < 4; i++) {
            uint256 s = A2Calls.r(seed, i);
            calls[i] = i < 2
                ? abi.encodeCall(Miknah.pull, (VICTIM, who[1 + (s >> 8) % 4], tokens[(s >> 16) % 2], 1 + (s >> 24) % 1e18))
                : abi.encodeCall(Miknah.take, (salts[s % 5], (s >> 8) % 2 == 0 ? offer2 : bytes32(s)));
        }
        address f = _forge(A2Calls.r(seed, 9));
        address at = seed % 3 == 0 ? address(fwd) : address(logic);
        if (seed % 7 == 0) {
            // through a forged account's own entry instead
            at = f;
            for (uint256 i = 0; i < 4; i++) calls[i] = A2Calls.make(f, A2Calls.r(seed, 60 + i), who, tokens, ids, init2).data;
        }
        e.arm(at, calls);
        uint256[2] memory held = [tok.balanceOf(f), tok2.balanceOf(f)];
        (Miknah m,) = open(t, quote);
        vm.prank(PAYING);
        term(m).pay(0);
        vm.warp(vm.getBlockTimestamp() + 40 days);
        vm.prank(PAYING);
        term(m).pay(1);
        assertGt(e.tried(), 0);
        if (at == address(logic)) assertEq(e.landed(), 0, "a call from inside the pull landed on the logic");
        assertTrue(logic.opened(address(m)));
        lawful = 1; // the attackers' own contract, on their own offer
        for (uint256 i = 0; i < 2; i++) {
            // the forged account may have sent the logic tokens of its own, and no more than it lost
            uint256 g = MockERC20(tokens[i]).balanceOf(address(logic));
            if (g != 0) assertLe(g, held[i] - MockERC20(tokens[i]).balanceOf(f), "the logic's tokens are the forged account's own");
            gifts[tokens[i]] = g;
        }
        _untouched();
        assertEq(tok.balanceOf(address(m)) + tok2.balanceOf(address(m)), 0, "the attackers' contract holds another's token");
    }
}

/// The aimed plan of `Instance.forged.t.sol`: a live contract nobody opened, its payer `payer`, its first period's
/// dues `sum`, under any `caseId`.
contract A2Aimed is MiknahStore {
    function live(bytes32 id, address logic_, address token_, address payer, address fund, address payout, uint256 sum) external {
        _phase = 2;
        caseId = id;
        _logic = logic_;
        (servingKey, payingKey) = (address(0x5E), payer);
        (servingPayout, servingFund, payingFund) = (payout, address(0x5E), fund);
        _token = token_;
        period = 30 days;
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: sum}));
    }
}
