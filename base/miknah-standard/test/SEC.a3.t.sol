// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Candidate, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";

/// A settlement token that keeps the call data and the caller of every call it takes but `mint`, and makes one
/// call of its owner's choosing inside the n-th transfer.
contract SpyToken {
    uint8 public constant decimals = 18;
    mapping(address => uint256) internal _bal;
    mapping(address => mapping(address => uint256)) public allowance;

    struct Call {
        address from;
        bytes data;
    }

    Call[] public calls;
    // the hook: at which transfer, whom to call as (an account that forwards), with what
    uint256 public moves;
    uint256 public hookAt;
    address public hookTo;
    bytes public hookData;

    function mint(address to, uint256 v) external {
        _bal[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function hook(uint256 inMoves, address to, bytes calldata data) external {
        (hookAt, hookTo, hookData) = (moves + inMoves, to, data);
    }

    function balanceOf(address who) external view returns (uint256) {
        return _bal[who];
    }

    function transfer(address to, uint256 v) external returns (bool) {
        calls.push(Call(msg.sender, msg.data));
        _move(msg.sender, to, v);
        return true;
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        calls.push(Call(msg.sender, msg.data));
        uint256 a = allowance[from][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[from][msg.sender] = a - v;
        _move(from, to, v);
        return true;
    }

    fallback() external {
        calls.push(Call(msg.sender, msg.data));
    }

    function callCount() external view returns (uint256) {
        return calls.length;
    }

    function _move(address from, address to, uint256 v) internal {
        require(_bal[from] >= v, "balance");
        moves++;
        if (moves == hookAt) {
            (bool ok,) = hookTo.call(hookData);
            require(ok, "hook");
        }
        _bal[from] -= v;
        _bal[to] += v;
    }
}

/// A key that is a contract: it holds a record, forwards what its maker says, and accedes when it is called.
contract Hand {
    function run(address to, bytes calldata data) external returns (bool ok, bytes memory ret) {
        (ok, ret) = to.call(data);
    }

    /// Two calls, the second only where the first held.
    function must(address to, bytes calldata data) external {
        (bool ok, bytes memory ret) = to.call(data);
        if (!ok) {
            assembly {
                revert(add(ret, 32), mload(ret))
            }
        }
    }
}

/// An account that calls the logic from its own constructor, when it has no code yet.
contract InConstruction {
    bool public took;
    bool public pulled;
    bytes32 public hashSeen;

    constructor(Miknah logic, bytes32 salt, bytes32 offerHash, address key, address fund, address token) {
        address me = address(this);
        bytes32 h;
        assembly {
            h := extcodehash(me)
        }
        hashSeen = h;
        (took,) = address(logic).call(abi.encodeCall(Miknah.take, (salt, offerHash)));
        (pulled,) = address(logic).call(abi.encodeCall(Miknah.pull, (key, fund, token, 1)));
    }
}

/// SEC, round A3: where the two additions of these bytes (the record of opened instances, the address proof on
/// the judge's face) meet what stood before them: the succession book, amendments, the guild track, the ends of
/// a contract, two chains; and what the logic and an instance can ever be made to say to another contract.
contract SECa3 is MiknahBase {
    uint256 internal constant S1_PK = 0x5EC1;
    uint256 internal constant P1_PK = 0x5EC2;
    address internal S1;
    address internal P1;
    address internal constant SF = address(0x5f0000000000000000000000000000000000005F);
    address internal constant PF = address(0x7F0000000000000000000000000000000000007f);
    address internal constant STRANGER = address(0x3000000000000000000000000000000000000001);
    address internal constant GUILD = address(0x6000000000000000000000000000000000000001);
    bytes32 internal constant ROSTER = keccak256("roster");
    bytes internal constant NONE = "";

    // the parties' keys as they stand now
    uint256 internal sPk;
    uint256 internal pPk;
    // the two entries' ids, computed once (the hash is a call and would spend a prank)
    bytes32 internal EH;
    bytes32 internal RH;

    function setUp() public {
        setUpBase();
        (EH, RH) = (sha256(ENTRY), sha256(RESIGNATION));
        S1 = vm.addr(S1_PK);
        P1 = vm.addr(P1_PK);
        (sPk, pPk) = (SERVING_PK, PAYING_PK);
        fundBoth();
        address[4] memory more = [S1, P1, SF, PF];
        for (uint256 i = 0; i < 4; i++) {
            tok.mint(more[i], 1_000_000 ether);
            vm.prank(more[i]);
            tok.approve(address(logic), type(uint256).max);
        }
    }

    // ---- helpers ----

    function _status(Miknah inst) internal view returns (MiknahStore.Status memory) {
        return MiknahBench(address(inst)).status();
    }

    function _held(Miknah inst) internal view returns (uint256) {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }

    /// `init` on the named track, from `from`.
    function _init(address from, Miknah inst, ContractTerms memory t, bytes memory quote, bytes memory a, bytes memory b) internal {
        vm.prank(from);
        inst.init(t, quote, a, b, new address[](0), new bytes32[](0));
    }

    function _initRefused(bytes4 why, address from, Miknah inst, ContractTerms memory t, bytes memory quote, bytes memory a, bytes memory b)
        internal
    {
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, a, b, new address[](0), new bytes32[](0)));
        vm.prank(from);
        (bool ok, bytes memory ret) = address(inst).call(data);
        assertFalse(ok, "init refused");
        assertEq(bytes4(ret), why, "under this error");
    }

    function _move(address from, address to) internal {
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
    }

    function _warp(uint256 dt) internal {
        vm.warp(vm.getBlockTimestamp() + dt);
    }

    /// The `Pulled` logs recorded since the last reading.
    function _pulls() internal returns (address[] memory key, address[] memory fund, uint256[] memory amount) {
        Vm.Log[] memory l = vm.getRecordedLogs();
        uint256 n;
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] == MiknahStore.Pulled.selector) n++;
        }
        (key, fund, amount) = (new address[](n), new address[](n), new uint256[](n));
        n = 0;
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].topics[0] != MiknahStore.Pulled.selector) continue;
            assertEq(l[i].emitter, address(logic), "Pulled is the logic's");
            key[n] = address(uint160(uint256(l[i].topics[1])));
            fund[n] = address(uint160(uint256(l[i].topics[2])));
            (,, amount[n]) = abi.decode(l[i].data, (address, address, uint256));
            n++;
        }
    }

    // ------------------------------------------------------------------
    // the succession book at every moment of a contract
    // ------------------------------------------------------------------

    struct Watch {
        address s; // the serving side's key in office
        address p;
        uint256 sLeft; // what the retired keys held when they handed on
        uint256 pLeft;
        bool moved;
    }

    Watch internal w;

    function _moveBoth(bool now_) internal {
        if (!now_) return;
        _move(SERVING, S1);
        _move(PAYING, P1);
        (w.s, w.p, w.moved) = (S1, P1, true);
        (sPk, pPk) = (S1_PK, P1_PK);
        (w.sLeft, w.pLeft) = (tok.balanceOf(SERVING), tok.balanceOf(PAYING));
    }

    /// Every pull since the last look names the recorded keys, and comes from the side's fund as it reads now.
    function _expectPulls(uint256 n, bool ext) internal {
        (address[] memory k, address[] memory f, uint256[] memory a) = _pulls();
        assertEq(k.length, n, "pulls of the step");
        for (uint256 i = 0; i < n; i++) {
            assertTrue(k[i] == SERVING || k[i] == PAYING, "the key as the terms record it");
            address want = k[i] == SERVING ? (ext ? SF : w.s) : (ext ? PF : w.p);
            assertEq(f[i], want, "the fund as it reads now");
            assertTrue(a[i] != 0);
        }
        if (w.moved) {
            assertEq(tok.balanceOf(SERVING), w.sLeft, "the retired serving key pays and is paid nothing");
            assertEq(tok.balanceOf(PAYING), w.pLeft, "the retired paying key pays and is paid nothing");
        }
    }

    /// One contract from `init` to its end, both records moving at moment `m`: 0 before `init`, 1 before the
    /// first dues, 2 between two periods, 3 with a claim open, 4 after the end; 5 never.
    function _life(uint256 m, bool ext) internal {
        (w.s, w.p, w.moved) = (SERVING, PAYING, false);
        (sPk, pPk) = (SERVING_PK, PAYING_PK);
        (Miknah inst, bytes32 id) = _lifeOpen(m, ext);
        _expectPulls(2, ext);
        assertTrue(logic.opened(address(inst)));
        _moveBoth(m == 1);
        vm.prank(w.p);
        term(inst).pay(0);
        _expectPulls(1, ext);
        _moveBoth(m == 2);
        _warp(PERIOD);
        vm.prank(w.p);
        term(inst).pay(1);
        _expectPulls(1, ext);
        // the paying side's claim on the bond, answered by a payment out of the serving side's fund
        _file(inst, w.p, 1, 1);
        _expectPulls(0, ext);
        _moveBoth(m == 3);
        uint256 before = tok.balanceOf(ext ? PF : w.p);
        vm.prank(w.s);
        term(inst).respondPay(0, NONE);
        _expectPulls(1, ext);
        assertEq(tok.balanceOf(ext ? PF : w.p), before + 25 ether, "the claimant's fund as it reads now");
        _warp(40 days);
        term(inst).release(NONE, NONE);
        _moveBoth(m == 4);
        _lifeEnd(inst, id, ext ? PF : w.p);
        _expectPulls(0, ext);
    }

    function _lifeOpen(uint256 m, bool ext) internal returns (Miknah inst, bytes32 id) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.servingPayout = ext ? SERVING_PAYOUT : SERVING;
        if (ext) {
            (t.offer.servingFund, t.payingFund) = (SF, PF);
            vm.prank(SF);
            logic.acceptFunding(SERVING);
            vm.prank(PF);
            logic.acceptFunding(PAYING);
        }
        inst = deployProxy(t);
        bytes32 oh;
        (id, oh) = contractIdOf(t);
        bytes memory oldS = servingSig(t);
        bytes memory oldP = payingSig(t);
        _moveBoth(m == 0);
        vm.recordLogs();
        if (m != 0) {
            _init(STRANGER, inst, t, quote, oldS, oldP);
            return (inst, id);
        }
        // the retired keys' signatures open nothing; the keys in office open by record and by call
        _initRefused(MiknahVerifier.BadServingSig.selector, w.p, inst, t, quote, oldS, NONE);
        bytes32 d = verifier.digest(address(logic), oh);
        vm.prank(w.s);
        logic.consent(SERVING, d);
        _initRefused(MiknahVerifier.BadPayingSig.selector, STRANGER, inst, t, quote, NONE, oldP);
        assertFalse(logic.opened(address(inst)));
        _init(w.p, inst, t, quote, NONE, NONE);
    }

    /// After the end a stray goes to the paying side's fund as it reads now, and nothing is pulled.
    function _lifeEnd(Miknah inst, bytes32 id, address pf) internal {
        tok.mint(address(inst), 7);
        uint256 before = tok.balanceOf(pf);
        inst.sweep(pf, address(tok));
        assertEq(tok.balanceOf(pf), before + 7);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, address(0xFEE));
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit leaves");
        assertEq(uint256(inst.seatOf(id, 0).state), 5);
        assertTrue(logic.opened(address(inst)), "the record of an ended instance stands");
    }

    function test_a3_bothRecordsMove_atEveryMomentOfAContract() public {
        for (uint256 k = 0; k < 12; k++) {
            uint256 snap = vm.snapshotState();
            _life(k % 6, k >= 6);
            assertTrue(vm.revertToState(snap));
        }
    }

    /// After both records moved, each retired key, with its balance, its allowance and its old signatures, tries
    /// every entry that takes a key: nothing answers, nothing is pulled, at the key or at a fund bound to it.
    function test_a3_theRetiredKeys_reachNoMoneyByAnyEntry() public {
        vm.prank(SF);
        logic.acceptFunding(SERVING);
        vm.prank(PF);
        logic.acceptFunding(PAYING);
        Miknah inst = _retiredOpen();
        _retiredSign(inst);
        _move(SERVING, S1);
        _move(PAYING, P1);
        uint256[6] memory left = _balances();
        vm.recordLogs();
        _retiredTries(SERVING, inst, 0);
        _retiredTries(PAYING, inst, 1);
        // a claim filed by the key in office: the retired key answers it with none of its messages
        _file(inst, P1, 1, 1);
        _refused(SERVING, address(inst), abi.encodeCall(MiknahTerm.respondPay, (0, sMsg[2])));
        _refused(P1, address(inst), abi.encodeCall(MiknahTerm.respondPay, (0, sMsg[2])));
        _refused(P1, address(inst), abi.encodeCall(MiknahTerm.contest, (0, sMsg[3])));
        vm.prank(S1);
        term(inst).contest(0, NONE);
        _refused(PAYING, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, pMsg[4])));
        _refused(S1, address(inst), abi.encodeCall(MiknahTerm.followUp, (0, pMsg[4])));
        (address[] memory k,,) = _pulls();
        assertEq(k.length, 0, "nothing was pulled for anyone");
        uint256[6] memory now_ = _balances();
        for (uint256 i = 0; i < 6; i++) {
            assertEq(now_[i], left[i], "no balance of a side moved");
        }
        assertFalse(logic.opened(second));
        assertFalse(logic.taken(offer2));
    }

    // every message each key signed in office: file 0, file 1, respondPay, contest, followUp, terminate, release, the link
    bytes[8] internal sMsg;
    bytes[8] internal pMsg;
    // the second pair of documents, signed in office and never used: the calls that would open it, in every mix
    bytes[4] internal opens;
    address internal second;
    bytes32 internal offer2;
    bytes internal regSigned;
    bytes internal regEmpty;

    function _retiredOpen() internal returns (Miknah inst) {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.servingFund, t.payingFund) = (SF, PF);
        (inst,) = open(t, quote);
        t.offer.nonce = ++nonceCounter;
        second = address(deployProxy(t));
        bytes memory s = servingSig(t);
        bytes memory p = payingSig(t);
        (, offer2) = contractIdOf(t);
        for (uint256 m = 0; m < 4; m++) {
            opens[m] = abi.encodeCall(Miknah.init, (t, quote, m & 1 == 0 ? s : NONE, m & 2 == 0 ? p : NONE, new address[](0), new bytes32[](0)));
        }
    }

    function _retiredSign(Miknah inst) internal {
        bytes32[8] memory h = [
            fileHash(0, 1), fileHash(1, 1), claimHash("RespondPay", 0), claimHash("Contest", 0), claimHash("FollowUp", 0),
            keccak256(abi.encode(keccak256("Terminate()"))), keccak256(abi.encode(keccak256("Release()"))), bytes32(0)
        ];
        (bytes32 prev,,,,) = MiknahBench(address(inst)).head();
        Amendment memory a;
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice, a.amendmentHash) = (prev, 1, 5, 80 ether, 1, keccak256("link"));
        a.items = new Item[](0);
        h[7] = verifier.hashAmendment(a);
        for (uint256 i = 0; i < 8; i++) {
            sMsg[i] = sign(SERVING_PK, actionDigest(address(inst), h[i]));
            pMsg[i] = sign(PAYING_PK, actionDigest(address(inst), h[i]));
        }
        regSigned = abi.encodeCall(MiknahTerm.register, (a, sMsg[7], pMsg[7]));
        regEmpty = abi.encodeCall(MiknahTerm.register, (a, NONE, NONE));
    }

    function _retiredTries(address k, Miknah inst, uint8 side) internal {
        for (uint256 m = 0; m < 4; m++) {
            _refused(k, second, opens[m]);
        }
        bytes32 d = verifier.digest(address(logic), offer2);
        _refused(k, address(logic), abi.encodeCall(Miknah.consent, (SERVING, d)));
        _refused(k, address(logic), abi.encodeCall(Miknah.consent, (PAYING, d)));
        _refused(k, address(logic), abi.encodeCall(Miknah.pull, (SERVING, SF, address(tok), 1)));
        _refused(k, address(inst), abi.encodeCall(MiknahTerm.pay, (0)));
        _refused(k, address(inst), regSigned);
        _refused(k, address(inst), regEmpty);
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], ru[0], sg[0]) = (side, 1, side == 0 ? sMsg[0] : pMsg[1]);
        bytes memory c = abi.encodeCall(MiknahTerm.fileClaim, (ty, ru, sg));
        _refused(k, address(inst), c);
        // the same signature delivered by a key in office
        _refused(S1, address(inst), c);
        _refused(P1, address(inst), c);
        c = abi.encodeCall(MiknahTerm.terminate, (side, side == 0 ? sMsg[5] : pMsg[5]));
        _refused(k, address(inst), c);
        _refused(S1, address(inst), c);
        _refused(P1, address(inst), c);
        _refused(k, address(inst), abi.encodeCall(MiknahTerm.release, (sMsg[6], pMsg[6])));
        _refused(P1, address(inst), abi.encodeCall(MiknahTerm.release, (sMsg[6], NONE)));
        _refused(S1, address(inst), abi.encodeCall(MiknahTerm.release, (NONE, pMsg[6])));
    }

    function _balances() internal view returns (uint256[6] memory b) {
        address[6] memory who = [SERVING, PAYING, S1, P1, SF, PF];
        for (uint256 i = 0; i < 6; i++) {
            b[i] = tok.balanceOf(who[i]);
        }
    }

    function _refused(address from, address to, bytes memory data) internal {
        vm.prank(from, from);
        (bool ok,) = to.call(data);
        assertFalse(ok, "refused");
    }

    // ------------------------------------------------------------------
    // the move inside a call: the token calls back while `init` and `register` pull
    // ------------------------------------------------------------------

    /// The serving side's record is handed to a contract that accedes inside the first pull of `init` and of
    /// `register`. The second pull, the serving side's own, then comes from the key then in office, which took
    /// the record itself in that very call; the ledger holds, and the retired key is left alone.
    function test_a3_theRecordMovesInsideAPull() public {
        SpyToken st = _spyToken();
        Hand hand = new Hand();
        st.mint(address(hand), 1_000_000 ether);
        vm.prank(address(hand));
        st.approve(address(logic), type(uint256).max);
        for (uint256 k = 0; k < 2; k++) {
            uint256 snap = vm.snapshotState();
            _movesInside(st, address(hand), k == 1);
            assertTrue(vm.revertToState(snap));
        }
    }

    function _spyToken() internal returns (SpyToken st) {
        st = new SpyToken();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            st.mint(who[i], 1_000_000 ether);
            vm.prank(who[i]);
            st.approve(address(logic), type(uint256).max);
        }
    }

    /// A contract in the spy token, opened by both sides' signatures; the serving side paid at its own key.
    function _spyOpen(SpyToken st, address payout) internal returns (Miknah inst, bytes32 id) {
        Q memory q = defaultQuote(true);
        q.token = address(st);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(st);
        t.offer.servingPayout = payout;
        return open(t, quote);
    }

    function _movesInside(SpyToken st, address hand, bool inRegister) internal {
        vm.prank(SERVING);
        sbook.declare(hand);
        bytes memory accede = abi.encodeCall(Hand.must, (address(sbook), abi.encodeWithSignature("accede(address)", SERVING)));
        if (!inRegister) st.hook(1, hand, accede);
        vm.recordLogs();
        (Miknah inst,) = _spyOpen(st, SERVING);
        if (inRegister) {
            _pulls();
            Item[] memory items = new Item[](1);
            items[0] = Item(3 ether, 0, 0, 0); // a one-time sum for the serving side
            (bytes32 prev,,,,) = MiknahBench(address(inst)).head();
            st.hook(1, hand, accede);
            _amend(inst, 1, prev, 4, 90 ether, 2, items);
        }
        (address[] memory k, address[] memory f, uint256[] memory amt) = _pulls();
        assertEq(k.length, 2);
        assertEq(k[0], PAYING);
        assertEq(f[0], PAYING);
        assertEq(k[1], SERVING, "the key the terms record");
        assertEq(f[1], hand, "the key in office at that pull");
        assertEq(amt[1], inRegister ? 40 ether : 50 ether);
        assertEq(st.balanceOf(SERVING), 1_000_000 ether - (inRegister ? 50 ether : 0), "the retired key pays nothing more");
        assertEq(st.balanceOf(address(inst)), _held(inst), "the instance holds its ledger and no more");
        // the one-time sum was credited after both pulls, at the key then in office
        if (inRegister) assertEq(st.balanceOf(hand), 1_000_000 ether - 40 ether + 3 ether);
    }

    // ------------------------------------------------------------------
    // what the frozen words are, and that no act moves them
    // ------------------------------------------------------------------

    mapping(uint256 => bool) internal frozen;
    mapping(uint256 => bool) internal allowed;
    uint256[] internal wrote;

    /// The slots `init` alone writes: the logic, the two keys, the ends, the token, the windows, the documents'
    /// hashes, the case, the quote (2 to 14, 16 to 20), the claim types' count, digests and ladders, and on the
    /// guild track the panel (47 to 52) with its pool.
    function _freeze(Miknah inst) internal {
        for (uint256 s = 2; s <= 20; s++) {
            frozen[s] = true;
        }
        for (uint256 s = 47; s <= 52; s++) {
            frozen[s] = true;
        }
        frozen[uint256(keccak256(abi.encode(uint256(52))))] = true;
        uint256 types_ = uint256(vm.load(address(inst), bytes32(uint256(15))));
        assertEq(types_, 2);
        uint256 base = uint256(keccak256(abi.encode(uint256(15))));
        for (uint256 i = 0; i < types_; i++) {
            // word 0 of a type packs `filed` beside its frozen parts and is read apart
            frozen[base + 3 * i + 1] = true;
            frozen[base + 3 * i + 2] = true;
            uint256 n = uint256(vm.load(address(inst), bytes32(base + 3 * i + 2)));
            uint256 rungs = uint256(keccak256(abi.encode(base + 3 * i + 2)));
            for (uint256 j = 0; j < 3 * n; j++) {
                frozen[rungs + j] = true;
            }
        }
    }

    /// Reads the state's changes since the recording began: no frozen word of `inst` changed, nothing of the
    /// logic's changed, and a type's first word changed in its `filed` byte alone. Returns the slots of `inst`
    /// whose value changed at least once.
    function _checkWrites(Miknah inst) internal returns (uint256 changed) {
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        delete wrote;
        uint256 base = uint256(keccak256(abi.encode(uint256(15))));
        for (uint256 i = 0; i < acc.length; i++) {
            Vm.StorageAccess[] memory sa = acc[i].storageAccesses;
            for (uint256 j = 0; j < sa.length; j++) {
                if (!sa[j].isWrite || sa[j].reverted || sa[j].newValue == sa[j].previousValue) continue;
                uint256 slot = uint256(sa[j].slot);
                if (sa[j].account == address(logic)) assertEq(slot, 1, "the logic's guard and nothing else of its own");
                if (sa[j].account != address(inst)) continue;
                assertFalse(frozen[slot], "a frozen word");
                assertTrue(slot != 61 && slot != 62 && slot != 63 && slot != 64);
                if (slot == base || slot == base + 3) {
                    // claimant u8, claimWindow u32, noJudgeRung u8, filed bool: only the last may turn
                    uint256 x = uint256(sa[j].newValue) ^ uint256(sa[j].previousValue);
                    assertEq(x, uint256(1) << 48, "only `filed`");
                }
                wrote.push(slot);
                changed++;
            }
        }
    }

    function _amend(Miknah inst, uint32 seq, bytes32 prev, uint32 dp, uint256 bond_, uint32 notice_, Item[] memory items)
        internal
        returns (bytes32 h)
    {
        Amendment memory a;
        h = keccak256(abi.encode("link", inst, seq));
        (a.prev, a.seq, a.items, a.depositPeriods, a.bond, a.notice, a.amendmentHash) = (prev, seq, items, dp, bond_, notice_, h);
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        term(inst).register(a, sign(sPk, d), sign(pPk, d));
    }

    /// `register`, with every kind of item: the words it may change are the ones the amendment law gives it, and
    /// the next pull is from the funds and in the token the terms name, for the dues the link set.
    function test_a3_register_changesTheLinksWordsAndNoOther() public {
        (Miknah inst,, ContractTerms memory t,) = openLive();
        _freeze(inst);
        uint256[16] memory may = [uint256(1), 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35];
        for (uint256 i = 0; i < 16; i++) allowed[may[i]] = true;
        (allowed[37], allowed[40], allowed[58], allowed[59]) = (true, true, true, true);
        uint256 own = uint256(keccak256(abi.encode(uint256(25))));
        uint256 steps = uint256(keccak256(abi.encode(uint256(26))));
        uint256 once = uint256(keccak256(abi.encode(uint256(27))));
        for (uint256 i = 0; i < 6; i++) (allowed[own + i], allowed[steps + i], allowed[once + i]) = (true, true, true);
        // and the sums kept with the steps (slot 65, the layout's last): a step is pushed with the sum of the base dues
        // before it
        allowed[65] = true;
        uint256 sums = uint256(keccak256(abi.encode(uint256(65))));
        for (uint256 i = 0; i < 6; i++) allowed[sums + i] = true;
        address[3] memory ends = [SERVING, PAYING, SERVING_PAYOUT];
        for (uint256 i = 0; i < 3; i++) {
            allowed[uint256(keccak256(abi.encode(address(tok), keccak256(abi.encode(ends[i], uint256(57))))))] = true;
        }
        Item[] memory items = new Item[](4);
        items[0] = Item(20 ether, 1, 0, 0);
        items[1] = Item(6 ether, 2, 10 days, 0);
        items[2] = Item(5 ether, 0, 0, 0);
        items[3] = Item(-1 ether, 0, 0, uint64(vm.getBlockTimestamp() + 3 days));
        vm.startStateDiffRecording();
        bytes32 h1 = _amend(inst, 1, t.offer.termsHash, 3, 70 ether, 2, items);
        assertGt(_checkWrites(inst), 10);
        for (uint256 i = 0; i < wrote.length; i++) assertTrue(allowed[wrote[i]], "a word outside a link");
        // a link that cuts everything back, both sides paid out of the escrow
        items = new Item[](1);
        items[0] = Item(-60 ether, 1, 0, 0);
        vm.startStateDiffRecording();
        _amend(inst, 2, h1, 1, 10 ether, 1, items);
        _checkWrites(inst);
        for (uint256 i = 0; i < wrote.length; i++) assertTrue(allowed[wrote[i]], "a word outside a link");
        assertEq(tok.balanceOf(address(inst)), _held(inst));
        // the next period costs what the two links came to, out of the paying fund the terms name
        vm.prank(PAYING);
        term(inst).pay(0);
        _warp(PERIOD);
        vm.recordLogs();
        vm.prank(PAYING);
        term(inst).pay(1);
        (address[] memory k, address[] memory f, uint256[] memory amt) = _pulls();
        assertEq(k.length, 1);
        assertEq(f[0], PAYING);
        // 100 + 20 - 60 on the base period and three units of 6 of the ten-day item, with one percent of standby
        assertEq(amt[0], 78 ether + 0.78 ether);
    }

    /// The whole life of a contract on the direct track, through an amendment, dues, a payment on a claim, a
    /// ruling, the judge's leaving and the release: after `init` no act changes a frozen word, and the logic's own
    /// storage turns its guard and nothing else.
    function test_a3_noActMovesAFrozenWord_directTrack() public {
        (Miknah inst, bytes32 id, ContractTerms memory t,) = openLive();
        _freeze(inst);
        vm.startStateDiffRecording();
        vm.prank(PAYING);
        term(inst).pay(0);
        Item[] memory items = new Item[](1);
        items[0] = Item(9 ether, 0, 0, uint64(vm.getBlockTimestamp() + 200 days));
        _amend(inst, 1, t.offer.termsHash, 4, 60 ether, 1, items);
        _warp(PERIOD);
        vm.prank(SERVING);
        term(inst).terminate(0, NONE);
        _file(inst, SERVING, 0, 1);
        _file(inst, PAYING, 1, 2);
        vm.prank(PAYING);
        term(inst).contest(0, NONE);
        vm.prank(SERVING);
        term(inst).followUp(0, NONE);
        judgeCall();
        inst.rule(id, 1, EH, 1, ENTRY, NONE);
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        _warp(8 days);
        term(inst).advanceClaim(1);
        _warp(31 days);
        term(inst).release(NONE, NONE);
        _warp(200 days);
        term(inst).claimOnce(0);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, address(0xFEE));
        assertGt(_checkWrites(inst), 40);
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit leaves");
    }

    function _file(Miknah inst, address by, uint8 ty_, uint8 ru_) internal {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        (ty[0], ru[0]) = (ty_, ru_);
        vm.prank(by);
        term(inst).fileClaim(ty, ru, new bytes[](1));
    }

    // ------------------------------------------------------------------
    // the guild track, step by step, beside a twin of the same code and the same storage elsewhere
    // ------------------------------------------------------------------

    address internal twin;
    uint256[] internal touched;
    mapping(uint256 => bool) internal seen;
    address[] internal members;
    bytes32[] internal words;

    /// Takes the changes since the last look and gives the twin the same storage, word for word.
    function _mirror(Miknah inst) internal {
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        for (uint256 i = 0; i < acc.length; i++) {
            Vm.StorageAccess[] memory sa = acc[i].storageAccesses;
            for (uint256 j = 0; j < sa.length; j++) {
                if (!sa[j].isWrite || sa[j].reverted || sa[j].account != address(inst)) continue;
                uint256 slot = uint256(sa[j].slot);
                if (seen[slot]) continue;
                seen[slot] = true;
                touched.push(slot);
            }
        }
        for (uint256 i = 0; i < touched.length; i++) {
            vm.store(twin, bytes32(touched[i]), vm.load(address(inst), bytes32(touched[i])));
        }
    }

    /// The instance answers for every seat it has opened, the twin for none; `advance` on the twin turns its guard
    /// alone; the twin's pull is refused by the logic; both hold one code hash.
    function _look(Miknah inst, bytes32 id, string memory step) internal {
        _mirror(inst);
        assertEq(twin.codehash, address(inst).codehash);
        assertFalse(logic.opened(twin));
        uint256 n = _status(inst).seats;
        assertEq(_status(Miknah(twin)).seats, n, "one storage");
        for (uint64 k = 0; k < n; k++) {
            address j = inst.seatOf(id, k).judge;
            inst.advanceOf(id, k);
            _twinKnows(id, k, j, step);
            _twinStill(id, k, step);
        }
        if (_status(inst).phase == 2 && _status(inst).settled <= 1) {
            uint64 n_ = _status(inst).settled;
            vm.prank(PAYING);
            (bool ok, bytes memory ret) = twin.call(abi.encodeCall(MiknahTerm.pay, (n_)));
            assertFalse(ok);
            if (bytes4(ret) != MiknahStore.BadPeriod.selector) assertEq(bytes4(ret), MiknahStore.NotInstance.selector);
        }
        vm.startStateDiffRecording();
    }

    /// Each member that names a seat, from the seat's own judge, by its name and by the prefix path.
    function _twinKnows(bytes32 id, uint64 k, address judge, string memory step) internal {
            bytes[6] memory c = [
                abi.encodeCall(IGaleedVenue.seatOf, (id, k)),
                abi.encodeCall(IGaleedVenue.advanceOf, (id, k)),
                abi.encodeCall(IGaleedVenue.outcomeOf, (id, k, 0, NONE)),
                abi.encodeCall(IGaleedVenue.accept, (id, k)),
                abi.encodeCall(IGaleedVenue.rule, (id, k, EH, 0, ENTRY, NONE)),
                abi.encodeCall(IGaleedVenue.resign, (id, k, RH, RESIGNATION))
            ];
            for (uint256 i = 0; i < 6; i++) {
                for (uint256 tag = 0; tag < 2; tag++) {
                    if (tag == 1 && (i == 0 || i == 3)) continue; // `seatOf` and `accept` are the logic's own
                    vm.prank(judge, judge);
                    (bool ok, bytes memory ret) = twin.call(tag == 0 ? c[i] : abi.encodePacked(bytes4(0xffffffff), c[i]));
                    assertFalse(ok, step);
                    assertEq(bytes4(ret), MiknahStore.UnknownSeat.selector, step);
                }
            }
    }

    /// `advance` on the twin turns its guard and nothing else.
    function _twinStill(bytes32 id, uint64 k, string memory step) internal {
        vm.startStateDiffRecording();
        Miknah(twin).advance(id, k);
        Vm.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        for (uint256 i = 0; i < acc.length; i++) {
            for (uint256 j = 0; j < acc[i].storageAccesses.length; j++) {
                Vm.StorageAccess memory x = acc[i].storageAccesses[j];
                if (x.isWrite && x.newValue != x.previousValue) assertEq(uint256(x.slot), 1, step);
            }
        }
    }

    /// The instance's own logs since the last reading, by topic, against `want`.
    function _logs(Miknah inst, bytes32[] memory want, string memory step) internal {
        Vm.Log[] memory l = vm.getRecordedLogs();
        uint256 n;
        for (uint256 i = 0; i < l.length; i++) {
            if (l[i].emitter != address(inst)) continue;
            assertTrue(n < want.length, string.concat(step, ": a log more"));
            assertEq(l[i].topics[0], want[n], step);
            n++;
        }
        assertEq(n, want.length, string.concat(step, ": logs"));
    }

    function _t(bytes32 a) internal pure returns (bytes32[] memory r) {
        r = new bytes32[](1);
        r[0] = a;
    }

    function _t(bytes32 a, bytes32 b) internal pure returns (bytes32[] memory r) {
        r = new bytes32[](2);
        (r[0], r[1]) = (a, b);
    }

    function _t(bytes32 a, bytes32 b, bytes32 c) internal pure returns (bytes32[] memory r) {
        r = new bytes32[](3);
        (r[0], r[1], r[2]) = (a, b, c);
    }

    function _guildContract(uint256 nMembers, bool auto_) internal returns (Miknah inst, bytes32 id, ContractTerms memory t, bytes memory quote) {
        delete members;
        delete words;
        for (uint256 i = 0; i < nMembers; i++) {
            members.push(address(uint160(0x1000 + i)));
            words.push(WORD);
        }
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(T, members, words, ROSTER, uint64(vm.getBlockTimestamp() + 3650 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        quote = encodeQuote(defaultQuote(auto_));
        t = guildTerms(GUILD, WORD, quote);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
    }

    function _nextDraw(Miknah inst) internal {
        vm.roll(vm.getBlockNumber() + 1);
        vm.prank(STRANGER);
        inst.redraw(members, words);
    }

    function _as(Miknah inst, bytes32 id, uint64 seat) internal {
        address j = inst.seatOf(id, seat).judge;
        vm.prank(j, j);
    }

    /// Standard s4, s6, s11: arming, a declined seat, an acceptance, a claim, a ruling window that lapses, the next
    /// judge, the ruling, a pool that runs out, the default rung, the end. At every step the instance answers for
    /// every seat and its twin for none, and the instance's logs are the ones s11's table gives the call.
    function test_a3_theGuildTrackStepByStep_besideItsTwin() public {
        (Miknah inst, bytes32 id, ContractTerms memory t, bytes memory quote) = _guildContract(3, false);
        twin = address(0x7710000000000000000000000000000000007710);
        vm.etch(twin, address(inst).code);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        vm.startStateDiffRecording();
        vm.recordLogs();
        inst.init(t, quote, a, b, members, words);
        _logs(inst, _t(MiknahStore.PanelFrozen.selector, MiknahStore.Opened.selector, MiknahStore.DrawArmed.selector), "init");
        _look(inst, id, "armed");
        _nextDraw(inst);
        _logs(inst, _t(IGaleedVenue.Seated.selector), "redraw");
        _look(inst, id, "offered");
        _as(inst, id, 0);
        inst.resign(id, 0, RH, RESIGNATION);
        _logs(inst, _t(IGaleedVenue.Anchored.selector, MiknahStore.DrawArmed.selector), "decline");
        _look(inst, id, "declined");
        _nextDraw(inst);
        _as(inst, id, 1);
        inst.accept(id, 1);
        _logs(inst, _t(IGaleedVenue.Seated.selector, MiknahStore.Activated.selector), "redraw, accept");
        _look(inst, id, "live");
        vm.prank(PAYING);
        term(inst).pay(0);
        _file(inst, SERVING, 0, 2);
        vm.prank(PAYING);
        term(inst).contest(0, NONE);
        vm.prank(SERVING);
        term(inst).followUp(0, NONE);
        vm.getRecordedLogs();
        _look(inst, id, "disputed");
        // the ruling window lapses: the judge leaves both its seats and the next draw is armed; the fee held for
        // the period paid fell due with the stop and is the judge's who stood
        _warp(14 days + 1);
        inst.advance(id, 2);
        _logs(inst, _t(MiknahStore.JudgeLeft.selector, MiknahStore.DrawArmed.selector), "a lapse");
        assertEq(uint256(inst.seatOf(id, 2).state), 4);
        assertEq(uint256(inst.seatOf(id, 1).state), 5);
        _look(inst, id, "lapsed");
        _nextDraw(inst);
        _as(inst, id, 3);
        inst.accept(id, 3);
        _logs(inst, _t(IGaleedVenue.Seated.selector, IGaleedVenue.Seated.selector), "the next judge");
        assertEq(uint256(inst.seatOf(id, 4).state), 1);
        _look(inst, id, "the next judge");
        _as(inst, id, 3);
        inst.resign(id, 3, RH, RESIGNATION);
        _logs(inst, _t(IGaleedVenue.Anchored.selector, MiknahStore.JudgeLeft.selector, MiknahStore.DrawArmed.selector), "resign");
        _look(inst, id, "resigned");
        // the pool is spent: nobody is drawn, the contract has no judge
        _nextDraw(inst);
        _logs(inst, _t(MiknahStore.NoJudge.selector), "a draw that finds nobody");
        assertTrue(_status(inst).noJudge);
        _look(inst, id, "no judge");
        term(inst).advanceClaim(0);
        _look(inst, id, "the default rung");
        _warp(40 days);
        vm.getRecordedLogs();
        term(inst).release(NONE, NONE);
        _look(inst, id, "ended");
        assertEq(uint256(_status(inst).terminal), 1);
        vm.stopAndReturnStateDiff();
        _drainAll(inst, id);
    }

    /// The direct track, step by step: an offer, its acceptance, two claims, a ruling, the judge's record moving
    /// to a new key that rules and resigns, the default rung, the end. At every step the instance answers for
    /// every seat and its twin, holding the same words, for none, whichever key of the judge's record calls.
    function test_a3_theDirectTrackStepByStep_besideItsTwin() public {
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        (bytes32 id,) = contractIdOf(t);
        twin = address(0x7710000000000000000000000000000000007711);
        vm.etch(twin, address(inst).code);
        bytes memory a = servingSig(t);
        bytes memory b = payingSig(t);
        vm.startStateDiffRecording();
        inst.init(t, quote, a, b, new address[](0), new bytes32[](0));
        _look(inst, id, "offered");
        judgeCall();
        inst.accept(id, 0);
        _look(inst, id, "live");
        vm.prank(PAYING);
        term(inst).pay(0);
        _file(inst, SERVING, 0, 1);
        _file(inst, PAYING, 1, 2);
        vm.prank(PAYING);
        term(inst).contest(0, NONE);
        vm.prank(SERVING);
        term(inst).followUp(0, NONE);
        _look(inst, id, "two claims");
        // the judge's record moves: the new key rules, the old key is nobody, the twin answers neither
        address j2 = vm.addr(0x10D6F);
        _move(JUDGE_A, j2);
        _look(inst, id, "a new key");
        vm.prank(j2, j2);
        (bool ok, bytes memory ret) = twin.call(abi.encodeCall(IGaleedVenue.rule, (id, 1, EH, 1, ENTRY, NONE)));
        assertFalse(ok);
        assertEq(bytes4(ret), MiknahStore.UnknownSeat.selector, "the new key at the twin");
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.NotDirect.selector);
        inst.rule(id, 1, EH, 1, ENTRY, NONE);
        vm.prank(j2, j2);
        inst.rule(id, 1, EH, 1, ENTRY, NONE);
        _look(inst, id, "ruled");
        _warp(8 days);
        inst.advance(id, 2);
        _look(inst, id, "silence executed");
        vm.prank(j2, j2);
        inst.resign(id, 0, RH, RESIGNATION);
        assertTrue(_status(inst).noJudge);
        _look(inst, id, "no judge");
        _warp(31 days);
        term(inst).release(NONE, NONE);
        _look(inst, id, "ended");
        vm.stopAndReturnStateDiff();
        vm.prank(j2);
        inst.withdraw(address(tok), JUDGE_A, j2);
        inst.sweep(SERVING_PAYOUT, address(tok));
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit leaves");
    }

    function _drainAll(Miknah inst, bytes32 id) internal {
        uint256 n = _status(inst).seats;
        for (uint64 k = 0; k < n; k++) {
            address j = inst.seatOf(id, k).judge;
            vm.prank(j);
            inst.withdraw(address(tok), j, j);
        }
        inst.sweep(SERVING_PAYOUT, address(tok));
        inst.sweep(PAYING, address(tok));
        inst.sweep(SERVING, address(tok));
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit leaves");
    }

    /// The same words on the guild track: a drawn contract through a judge's leaving, a second draw, a claim of
    /// each side and the end, with no frozen word moved.
    function test_a3_noActMovesAFrozenWord_guildTrack() public {
        (Miknah inst, bytes32 id, ContractTerms memory t, bytes memory quote) = _guildContract(4, true);
        inst.init(t, quote, servingSig(t), payingSig(t), members, words);
        _freeze(inst);
        vm.startStateDiffRecording();
        _nextDraw(inst);
        vm.prank(PAYING);
        term(inst).pay(0);
        _amend(inst, 1, t.offer.termsHash, 4, 60 ether, 1, new Item[](0));
        _as(inst, id, 0);
        inst.resign(id, 0, RH, RESIGNATION);
        vm.roll(vm.getBlockNumber() + 300);
        inst.redraw(members, words); // the seed is lost: armed again
        _nextDraw(inst);
        _file(inst, SERVING, 0, 1);
        _file(inst, PAYING, 1, 2);
        vm.prank(SERVING);
        term(inst).contest(1, NONE);
        vm.prank(PAYING);
        term(inst).followUp(1, NONE);
        _as(inst, id, 3);
        inst.rule(id, 3, EH, 2, ENTRY, NONE);
        _warp(8 days);
        inst.advance(id, 2);
        _warp(31 days);
        term(inst).release(NONE, NONE);
        assertGt(_checkWrites(inst), 40);
        _drainAll(inst, id);
    }

    // ------------------------------------------------------------------
    // after the end
    // ------------------------------------------------------------------

    /// Three ends (released by both, no judge, void), each reached with a consent to every act and every message
    /// of both sides recorded and standing: from any sender, at any entry, an ended instance pulls nothing, no
    /// fund of a side loses a unit, and the offer opens nothing again, under another pick or another paying side.
    function test_a3_anEndedInstanceIsServedAndAsksForNothing() public {
        for (uint256 how = 0; how < 3; how++) {
            uint256 snap = vm.snapshotState();
            _ended(how);
            assertTrue(vm.revertToState(snap));
        }
    }

    function _ended(uint256 how) internal {
        bytes memory quote = encodeQuote(defaultQuote(how != 2));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.candidates = new Candidate[](2);
        t.offer.candidates[0] = Candidate(JUDGE_A, address(0), WORD, keccak256(quote));
        t.offer.candidates[1] = Candidate(address(0x1D6E), address(0), WORD, keccak256(quote));
        t.offer.expiry = vm.getBlockTimestamp() + 400 days; // the offer outlives the contract, so that its spending shows
        (Miknah inst, bytes32 id) = open(t, quote);
        _retiredSign(inst); // the calls of a link, signed and empty
        _consentToAll(inst);
        _toItsEnd(inst, id, how);
        assertEq(uint256(_status(inst).phase), 3);
        assertEq(uint256(_status(inst).terminal), how);
        assertTrue(logic.opened(address(inst)));
        uint256[6] memory left = _balances();
        vm.recordLogs();
        _knock(inst, abi.encodeCall(Miknah.init, (t, quote, NONE, NONE, new address[](0), new bytes32[](0))));
        _knockAll(inst, id);
        (address[] memory k,,) = _pulls();
        assertEq(k.length, 0, "an ended instance pulls nothing");
        uint256[6] memory now_ = _balances();
        for (uint256 i = 0; i < 6; i++) {
            assertGe(now_[i], left[i], "no fund loses a unit");
        }
        _spent(t, quote);
    }

    /// Every message either side can give, recorded on the logic for good.
    function _consentToAll(Miknah inst) internal {
        (bytes32 prev,,,,) = MiknahBench(address(inst)).head();
        Amendment memory a;
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice, a.amendmentHash) = (prev, 1, 5, 80 ether, 1, keccak256("link"));
        a.items = new Item[](0);
        bytes32[8] memory h = [
            fileHash(0, 1), fileHash(1, 1), claimHash("RespondPay", 0), claimHash("Contest", 0), claimHash("FollowUp", 0),
            keccak256(abi.encode(keccak256("Terminate()"))), keccak256(abi.encode(keccak256("Release()"))), verifier.hashAmendment(a)
        ];
        for (uint256 i = 0; i < 8; i++) {
            bytes32 d = actionDigest(address(inst), h[i]);
            vm.prank(SERVING);
            logic.consent(SERVING, d);
            vm.prank(PAYING);
            logic.consent(PAYING, d);
        }
    }

    function _toItsEnd(Miknah inst, bytes32 id, uint256 how) internal {
        if (how == 0) {
            vm.prank(PAYING);
            term(inst).pay(0);
            vm.prank(SERVING);
            term(inst).release(NONE, NONE);
            return;
        }
        if (how == 1) _file(inst, SERVING, 0, 1);
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        if (how == 2) return;
        _warp(8 days);
        term(inst).advanceClaim(0);
        _warp(31 days);
        term(inst).release(NONE, NONE);
    }

    /// One call from each of the two sides, the judge and a stranger: refused to all.
    function _knock(Miknah inst, bytes memory data) internal {
        _refused(SERVING, address(inst), data);
        _refused(PAYING, address(inst), data);
        _refused(JUDGE_A, address(inst), data);
        _refused(STRANGER, address(inst), data);
    }

    function _knockAll(Miknah inst, bytes32 id) internal {
        uint64 n = _status(inst).settled;
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        (ty[0], ru[0]) = (1, 1);
        _knock(inst, regSigned);
        _knock(inst, regEmpty);
        _knock(inst, abi.encodeCall(MiknahTerm.pay, (n)));
        _knock(inst, abi.encodeCall(MiknahTerm.credit, (n)));
        _knock(inst, abi.encodeCall(MiknahTerm.fileClaim, (ty, ru, new bytes[](1))));
        _knock(inst, abi.encodeCall(MiknahTerm.respondPay, (0, NONE)));
        _knock(inst, abi.encodeCall(MiknahTerm.contest, (0, NONE)));
        _knock(inst, abi.encodeCall(MiknahTerm.followUp, (0, NONE)));
        _knock(inst, abi.encodeCall(MiknahTerm.terminate, (0, NONE)));
        _knock(inst, abi.encodeCall(MiknahTerm.release, (NONE, NONE)));
        _knock(inst, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        _knock(inst, abi.encodeCall(MiknahTerm.claimOnce, (0)));
        _knock(inst, abi.encodeCall(Miknah.redraw, (new address[](0), new bytes32[](0))));
        _knock(inst, abi.encodeCall(Miknah.commit, (id, WORD)));
        _knock(inst, abi.encodeCall(Miknah.accept, (id, 0)));
        address[4] memory who = [SERVING, PAYING, JUDGE_A, STRANGER];
        for (uint256 j = 0; j < 4; j++) {
            vm.prank(who[j], who[j]);
            inst.advance(id, 0);
            inst.sweep(who[j], address(tok));
        }
    }

    /// The offer is spent: neither the other pick nor another paying side opens under it.
    function _spent(ContractTerms memory t, bytes memory quote) internal {
        t.pick = 1;
        Miknah other = deployProxy(t);
        bytes memory s = servingSig(t);
        _initRefused(MiknahStore.OfferTaken.selector, STRANGER, other, t, quote, s, payingSig(t));
        (t.payingKey, t.payingFund) = (P1, P1);
        other = deployProxy(t);
        (bytes32 oid,) = contractIdOf(t);
        _initRefused(MiknahStore.OfferTaken.selector, STRANGER, other, t, quote, s, sign(P1_PK, verifier.digest(address(other), oid)));
        assertFalse(logic.opened(address(other)));
    }

    // ------------------------------------------------------------------
    // the same terms on two chains
    // ------------------------------------------------------------------

    /// One set of terms, chains 1 and 11155111, each state its own: one address, two records; no signature and no
    /// digest of the one opens or moves anything on the other, though the terms, the address and the claim's
    /// number are the same.
    function test_a3_theSameTermsOnTwoChains() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        for (uint256 x = 0; x < 2; x++) {
            uint256 snap = vm.snapshotState();
            _onChain(t, quote, x == 0 ? 1 : 11155111, x == 0 ? 11155111 : 1);
            assertTrue(vm.revertToState(snap));
            assertFalse(logic.opened(instanceOf(t)), "the other chain's logic knows nothing of it");
        }
    }

    // signed for the other chain: the offer, the receipt, a filing, a payment; and the offer's digest there
    bytes[4] internal foreign;
    bytes32 internal foreignDigest;

    function _onChain(ContractTerms memory t, bytes memory quote, uint256 here, uint256 there) internal {
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        address at = instanceOf(t);
        vm.chainId(there);
        (foreign[0], foreign[1], foreignDigest) = (servingSig(t), payingSig(t), verifier.digest(address(logic), oh));
        foreign[2] = sign(PAYING_PK, actionDigest(at, fileHash(1, 1)));
        foreign[3] = sign(SERVING_PK, actionDigest(at, claimHash("RespondPay", 0)));
        vm.chainId(here);
        Miknah inst = deployProxy(t);
        assertEq(address(inst), at, "one address");
        assertFalse(logic.opened(at));
        assertFalse(logic.taken(oh));
        vm.prank(SERVING);
        logic.consent(SERVING, foreignDigest); // a record of the other chain's digest
        _initRefused(MiknahVerifier.BadServingSig.selector, STRANGER, inst, t, quote, foreign[0], payingSig(t));
        _initRefused(MiknahVerifier.BadServingSig.selector, STRANGER, inst, t, quote, NONE, payingSig(t));
        _initRefused(MiknahVerifier.BadPayingSig.selector, STRANGER, inst, t, quote, servingSig(t), foreign[1]);
        assertFalse(logic.opened(at));
        _init(STRANGER, inst, t, quote, servingSig(t), payingSig(t));
        assertTrue(logic.opened(at));
        assertEq(inst.seatOf(id, 0).judge, JUDGE_A, "the address proof holds on either chain");
        uint8[] memory ty = new uint8[](1);
        uint8[] memory ru = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], ru[0], sg[0]) = (1, 1, foreign[2]);
        _refused(SERVING, at, abi.encodeCall(MiknahTerm.fileClaim, (ty, ru, sg)));
        // the same message signed for this chain is taken from the same sender
        sg[0] = sign(PAYING_PK, actionDigest(at, fileHash(1, 1)));
        vm.prank(SERVING);
        term(inst).fileClaim(ty, ru, sg);
        uint256 left = tok.balanceOf(SERVING);
        _refused(PAYING, at, abi.encodeCall(MiknahTerm.respondPay, (0, foreign[3])));
        assertEq(tok.balanceOf(SERVING), left);
    }

    // ------------------------------------------------------------------
    // what the logic and an instance can be made to say to another contract
    // ------------------------------------------------------------------

    /// The settlement token is any address two consenting keys write, so whoever contracts with itself chooses
    /// whom the logic calls. All that contract ever hears from the logic is `transferFrom(a fund of its own two
    /// sides, the instance, amount)`, and from the instance `transfer(an end of its own, amount)`.
    function test_a3_allTheTokenEverHears() public {
        SpyToken st = _spyToken();
        (Miknah inst, bytes32 id) = _spyOpen(st, SERVING_PAYOUT);
        vm.prank(PAYING);
        term(inst).pay(0);
        (bytes32 prev,,,,) = MiknahBench(address(inst)).head();
        _amend(inst, 1, prev, 4, 60 ether, 1, new Item[](0));
        _file(inst, PAYING, 1, 2);
        vm.prank(SERVING);
        term(inst).contest(0, NONE);
        vm.prank(PAYING);
        term(inst).followUp(0, NONE);
        judgeCall();
        inst.rule(id, 1, EH, 1, ENTRY, NONE);
        _warp(40 days);
        term(inst).release(NONE, NONE);
        vm.prank(JUDGE_A);
        inst.withdraw(address(st), JUDGE_A, address(0xFEE));
        // the instance is told to sweep the very contracts of the system
        address[6] memory sys = [address(logic), address(verifier), address(pbook), address(termModule), address(benchModule), address(sbook)];
        for (uint256 i = 0; i < 6; i++) {
            inst.sweep(STRANGER, sys[i]);
        }
        uint256 n = st.callCount();
        assertGt(n, 8);
        uint256 fromLogic;
        for (uint256 i = 0; i < n; i++) {
            if (_heard(st, i, address(inst))) fromLogic++;
        }
        // two at init, one period, the link's two nets
        assertEq(fromLogic, 5);
        assertEq(st.balanceOf(address(inst)), 0, "the last unit leaves");
    }

    /// The i-th call the token took, read whole: true where the logic made it.
    function _heard(SpyToken st, uint256 i, address inst) internal view returns (bool) {
        (address from, bytes memory data) = st.calls(i);
        bytes4 sel = bytes4(data);
        address a;
        address b;
        assembly {
            a := mload(add(data, 36))
            b := mload(add(data, 68))
        }
        if (from == address(logic)) {
            assertEq(sel, MockERC20.transferFrom.selector);
            assertEq(data.length, 100);
            assertTrue(a == SERVING || a == PAYING, "a fund of this contract");
            assertEq(b, inst, "to the instance that asked");
            return true;
        }
        assertEq(from, inst);
        assertEq(sel, MockERC20.transfer.selector);
        assertEq(data.length, 68);
        assertTrue(a == PAYING || a == SERVING || a == SERVING_PAYOUT || a == address(0xFEE), "an end of this contract");
        return false;
    }

    /// An account still under construction has no code of its own: the logic takes it for no instance, under any
    /// salt, and its record stays empty once the constructor has left the proxy's code there or any other.
    function test_a3_aCallerUnderConstruction() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        InConstruction c = new InConstruction(logic, id, oh, PAYING, PAYING, address(tok));
        assertEq(c.hashSeen(), keccak256(""), "a created account reads as empty code");
        assertFalse(c.took());
        assertFalse(c.pulled());
        assertFalse(logic.opened(address(c)));
        assertFalse(logic.taken(oh));
    }
}
