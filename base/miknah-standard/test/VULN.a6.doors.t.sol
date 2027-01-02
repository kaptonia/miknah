// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V6Kit} from "./VULN.a6.kit.sol";
import {IGaleedVenue, IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahPanelBook} from "../src/MiknahPanelBook.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// The paying side, a contract whose every call anybody may ask for.
contract V6Hand {
    function go(address to, bytes calldata d) external returns (bool, bytes memory) {
        return to.call(d);
    }
}

/// One account at every place a contract lets another's code run: the token, both feeds, the quote's unit, the router,
/// the serving side's key, its fund and its payout. At every call it takes it knocks at every door on its list, as the
/// serving side and as the paying side, so that no door stays shut for want of the right caller.
contract V6Omni {
    bytes4 internal constant REENTERED = bytes4(keccak256("Reentered()"));
    V6Hand public immutable hand = new V6Hand();
    mapping(address => uint256) public bal;
    mapping(address => mapping(address => uint256)) public allowance;
    address internal list; // the doors, kept as an account's code
    uint256 public guarded; // the first so many doors must answer Reentered, no other thing
    bool internal inside;
    uint256 public points;
    uint256 public opened_;
    uint256 public odd;
    uint256 public pick;

    function set(address list_, uint256 guarded_) external {
        (list, guarded) = (list_, guarded_);
    }

    function setPick(uint256 p) external {
        pick = p;
    }

    function mint(address to, uint256 v) external {
        bal[to] += v;
    }

    function approve(address who, uint256 v) external returns (bool) {
        allowance[msg.sender][who] = v;
        return true;
    }

    function exec(address to, bytes calldata d) external returns (bool, bytes memory) {
        return to.call(d);
    }

    function doors() public view returns (address[] memory to, bytes[] memory data, bool[] memory byHand) {
        bytes memory c = list.code;
        return abi.decode(c, (address[], bytes[], bool[]));
    }

    function _knock() internal {
        if (list == address(0) || inside) return;
        inside = true;
        (address[] memory to, bytes[] memory data, bool[] memory byHand) = doors();
        uint256 a;
        uint256 b;
        for (uint256 i = 0; i < to.length; i++) {
            (bool ok, bytes memory r) = byHand[i] ? hand.go(to[i], data[i]) : to[i].call(data[i]);
            if (ok) a |= 1 << i;
            else if (bytes4(r) != REENTERED) b |= 1 << i;
        }
        points++;
        if (a & ~opened_ != 0) opened_ |= a;
        if (b & ~odd != 0) odd |= b;
        inside = false;
    }

    /// The same inside a static frame, where nothing can be written down: a guarded door that answers anything but
    /// Reentered makes this very call fail, which the run compared with this one does not do.
    function _look(uint256 leave_) internal view {
        if (list == address(0) || inside) return;
        (address[] memory to, bytes[] memory data, bool[] memory byHand) = doors();
        for (uint256 i = 0; i < guarded && gasleft() > leave_; i++) {
            bytes memory d = byHand[i] ? abi.encodeCall(V6Hand.go, (to[i], data[i])) : data[i];
            (bool ok, bytes memory r) = (byHand[i] ? address(hand) : to[i]).staticcall(d);
            if (byHand[i] && ok) (ok, r) = abi.decode(r, (bool, bytes));
            require(!ok && bytes4(r) == REENTERED, "a door opened");
        }
    }

    function _move(address from, address to, uint256 v) internal {
        bal[from] -= v;
        bal[to] += v;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        _knock();
        _move(msg.sender, to, v);
        _knock();
        return true;
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        allowance[from][msg.sender] -= v;
        _knock();
        _move(from, to, v);
        _knock();
        return true;
    }

    function balanceOf(address a) external view returns (uint256) {
        _look(30_000);
        return bal[a];
    }

    function decimals() external view returns (uint8) {
        _look(60_000);
        return 18;
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        _look(60_000);
        return (1, 1e8, 0, block.timestamp, 1);
    }

    function route(RouteView calldata) external view returns (uint256) {
        _look(60_000);
        return pick;
    }
}

/// Class 1 by another road than the rounds before took: not a chosen reentry at a chosen point, but every door of the
/// standard, with words that would open it, at every point where the standard runs somebody else's code.
contract VulnA6Doors is V6Kit {
    V6Omni internal omni;
    address internal hand;
    address internal constant LIST = address(0xD0025);
    uint256 internal constant GUARDED = 36;
    uint256 internal constant NEVER_FOR_A_CONTRACT = 7 << 33; // accept, resign and rule are a key's direct calls
    bool internal probing;
    uint256 internal seen; // the doors that opened outside, at some moment of some life
    ContractTerms internal T;
    bytes internal Qb;
    bytes32 internal offerHash;
    Amendment internal am;

    address[] internal to_;
    bytes[] internal data_;
    bool[] internal by_;

    function setUp() public {
        setUpBase();
        omni = new V6Omni();
        hand = address(omni.hand());
        omni.mint(address(omni), 1_000_000 ether);
        omni.mint(hand, 1_000_000 ether);
        omni.mint(STRANGER, 1_000_000 ether);
        omni.exec(address(omni), abi.encodeCall(V6Omni.approve, (address(logic), MAX)));
        omni.hand().go(address(omni), abi.encodeCall(V6Omni.approve, (address(logic), MAX)));
    }

    // ---- the contract at hand

    function _terms(bool guild, bool auto_, bool byFeeds) internal {
        Q memory q = defaultQuote(auto_);
        q.token = address(omni);
        if (byFeeds) (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) = (address(omni), address(omni), address(omni), 60);
        Qb = encodeQuote(q);
        ContractTerms memory t = guild ? guildTerms(_guild(), WORD, Qb) : namedTerms(JUDGE_A, Qb);
        t.offer.servingKey = t.offer.servingPayout = t.offer.servingFund = t.offer.token = address(omni);
        t.payingKey = t.payingFund = hand;
        T = t;
        inst = deployProxy(t);
        (id, offerHash) = contractIdOf(t);
        delete am;
        am.prev = t.offer.termsHash;
        am.seq = 1;
        am.items.push(Item(10 ether, 1, 0, 0));
        am.items.push(Item(7 ether, 0, 0, uint64(vm.getBlockTimestamp() + 40 days)));
        am.depositPeriods = 2;
        am.bond = 40 ether;
        am.notice = 1;
        am.amendmentHash = keccak256("a6 link");
        _yes(address(omni), verifier.digest(address(logic), offerHash));
        _yes(hand, verifier.digest(address(inst), id));
        _both(verifier.hashAmendment(am));
        _both(settleHash(0, 3 ether, MAX));
        _both(settleHash(1, 3 ether, MAX));
        _both(keccak256(abi.encode(keccak256("Release()"))));
        omni.exec(address(inst), abi.encodeCall(IGaleedVenue.setPayout, (address(omni), address(omni))));
    }

    function _yes(address who, bytes32 d) internal {
        bytes memory c = abi.encodeCall(Miknah.consent, (who, d));
        (bool ok,) = who == hand ? omni.hand().go(address(logic), c) : omni.exec(address(logic), c);
        assertTrue(ok, "recorded");
    }

    function _both(bytes32 h) internal {
        bytes32 d = verifier.digest(address(inst), h);
        _yes(address(omni), d);
        _yes(hand, d);
    }

    // ---- the doors

    function _d(address to, bytes memory data, bool byHand) internal {
        to_.push(to);
        data_.push(data);
        by_.push(byHand);
    }

    function _c1(string memory f, uint256 a, bool byHand) internal {
        _d(address(inst), abi.encodeWithSelector(bytes4(keccak256(bytes(f))), a), byHand);
    }

    function _c2(string memory f, uint64 claim, bool byHand) internal {
        _d(address(inst), abi.encodeWithSelector(bytes4(keccak256(bytes(f))), claim, ""), byHand);
    }

    function _initData() internal view returns (bytes memory) {
        ContractTerms memory t = T;
        bool g = t.offer.candidates[0].guild != address(0);
        return abi.encodeCall(Miknah.init, (t, Qb, "", "", g ? mem : new address[](0), g ? words : new bytes32[](0)));
    }

    /// Thirty-six guarded doors of the instance, then those that stand open by the standard's own word.
    function _list() internal {
        delete to_;
        delete data_;
        delete by_;
        _d(address(inst), _initData(), true); // 0
        for (uint256 n = 0; n < 3; n++) _c1("pay(uint64)", n, true); // 1-3
        for (uint256 n = 0; n < 3; n++) _c1("credit(uint64)", n, false); // 4-6
        _d(address(inst), abi.encodeCall(MiknahTerm.register, (am, "", "")), false); // 7
        _c1("claimOnce(uint256)", 0, false); // 8
        _d(address(inst), _file(0, 1), false); // 9
        _d(address(inst), _file(1, 1), true); // 10
        _c2("respondPay(uint64,bytes)", 0, true); // 11
        _c2("respondPay(uint64,bytes)", 1, false); // 12
        _c2("contest(uint64,bytes)", 0, true); // 13
        _c2("contest(uint64,bytes)", 1, false); // 14
        _c2("followUp(uint64,bytes)", 0, false); // 15
        _c2("followUp(uint64,bytes)", 1, true); // 16
        for (uint64 c = 0; c < 2; c++) _d(address(inst), abi.encodeCall(MiknahTerm.settle, (c, 3 ether, MAX, "", "")), false); // 17-18
        for (uint256 c = 0; c < 2; c++) _c1("advanceClaim(uint64)", c, false); // 19-20
        _d(address(inst), abi.encodeCall(MiknahTerm.terminate, (0, "")), false); // 21
        _d(address(inst), abi.encodeCall(MiknahTerm.terminate, (1, "")), true); // 22
        _d(address(inst), abi.encodeCall(MiknahTerm.release, ("", "")), false); // 23
        _d(address(inst), abi.encodeCall(MiknahTerm.release, ("", "")), true); // 24
        _d(address(inst), _redraw(), false); // 25
        _d(address(inst), abi.encodeWithSignature("sweep(address,address)", hand, address(omni)), false); // 26
        _d(address(inst), abi.encodeWithSignature("sweep(address,address)", hand, address(tok)), false); // 27
        _d(address(inst), abi.encodeCall(IGaleedVenue.withdraw, (address(omni), address(omni), address(0))), false); // 28
        _d(address(inst), _advance(0), false); // 29
        _d(address(inst), abi.encodePacked(hex"ffffffff", _advance(0)), false); // 30
        _d(address(inst), abi.encodePacked(hex"ffffffff", abi.encodeWithSignature("sweep(address,address)", hand, address(omni))), true); // 31
        _d(address(inst), abi.encodeCall(Miknah.pull, (hand, hand, address(omni), 1)), false); // 32: Reentered before NotRegistry
        _d(address(inst), _accept(0), false); // 33
        _d(address(inst), _resign(0), false); // 34
        _d(address(inst), abi.encodePacked(hex"ffffffff", _rule(1, 0)), false); // 35
        _d(address(inst), abi.encodeCall(IGaleedVenue.commit, (id, bytes32(uint256(6)))), false); // 36: an event and no word
        _d(address(inst), abi.encodeCall(IGaleedVenue.setPayout, (address(omni), address(1))), false); // 37: PayoutSet
        _d(address(logic), abi.encodeCall(Miknah.pull, (hand, hand, address(omni), 1)), false); // 38: Reentered or NotInstance
        _d(address(logic), abi.encodeCall(Miknah.take, (id, offerHash)), false); // 39: NotInstance
        _d(address(pbook), abi.encodeCall(MiknahPanelBook.engage, (id, new address[](0), new bytes32[](0), id, 0, address(0))), false); // 40: EmptyMembers
        vm.etch(LIST, abi.encode(to_, data_, by_));
    }

    // ---- a life, one act at a time

    /// Outside every call, each door not yet seen open is tried on a copy of the state: now and forty-one days on, with some
    /// tokens lying loose in the instance.
    function _probe() internal {
        if (!probing) return;
        for (uint256 i = 0; i < GUARDED; i++) {
            if (seen & (1 << i) == 0 && (this.tryExt(i, 0) || this.tryExt(i, 41 days))) seen |= 1 << i;
        }
    }

    function tryExt(uint256 i, uint256 later) external returns (bool ok) {
        uint256 snap = vm.snapshotState();
        _next(1, later);
        omni.mint(address(inst), 200 ether);
        (ok,) = by_[i] ? omni.hand().go(to_[i], data_[i]) : omni.exec(to_[i], data_[i]);
        vm.revertToStateAndDelete(snap);
    }

    function _by(bool byHand, bytes memory data, string memory why) internal {
        _probe();
        (bool ok, bytes memory r) = byHand ? omni.hand().go(address(inst), data) : omni.exec(address(inst), data);
        if (!ok) emit log_named_bytes(why, r);
        assertTrue(ok, why);
    }

    function _key(address who, bytes memory data, string memory why) internal {
        _probe();
        _must(who, data, why);
    }

    function _gift(uint256 v) internal {
        omni.mint(address(inst), v);
    }

    /// Dues by the paying side and out of what was sent, a link that pays both sides back and holds a sum, a claim ruled, a
    /// claim paid, a judge paid, the release that falls due.
    function lifeA() external {
        _by(false, data_[0], "opened by the serving side's own call");
        _by(true, data_[1], "period 0");
        _by(false, data_[7], "the link");
        _next(1, PERIOD);
        _gift(111.1 ether);
        _by(false, data_[5], "period 1 out of what was sent");
        _next(1, 11 days);
        _by(false, data_[8], "the held sum");
        _by(false, data_[9], "the serving side files");
        _by(true, data_[10], "the paying side files");
        _by(true, data_[13], "contested");
        _by(false, data_[12], "paid");
        _by(false, data_[15], "followed up");
        _key(JUDGE_A, _rule(1, 1), "ruled");
        _key(JUDGE_A, abi.encodeCall(IGaleedVenue.withdraw, (address(omni), JUDGE_A, JUDGE_A)), "the judge is paid");
        _by(true, data_[26], "a sweep");
        _next(1, 31 days);
        _by(true, data_[24], "released when due");
    }

    /// A guild whose router is the token: a draw that seats, a member that leaves, a draw that seats the next, both kinds of
    /// settlement, the notice, the release by both.
    function lifeB() external {
        _by(true, data_[0], "opened by the paying side's own call");
        _next(1, 12);
        omni.setPick(1);
        _by(false, data_[25], "drawn");
        _by(true, data_[1], "period 0");
        _next(1, PERIOD);
        _by(false, data_[9], "the serving side files");
        _by(true, data_[10], "the paying side files");
        _key(_member(1), _resign(0), "the member leaves");
        _next(1, 12);
        omni.setPick(0);
        _by(false, data_[25], "drawn again");
        _by(true, data_[13], "contested");
        _by(false, data_[14], "contested");
        _by(true, data_[16], "followed up");
        _by(false, data_[17], "settled");
        _by(false, data_[18], "settled");
        _by(true, data_[24], "released by both");
    }

    /// An offer the judge lets run out: everything goes back.
    function lifeC() external {
        _by(false, data_[0], "opened");
        _next(1, 3 days + 1);
        _by(true, data_[29], "void");
    }

    /// The judge leaves while dues stand unpaid: every call first pays them; a claim ends at its default rung.
    function lifeD() external {
        _by(false, data_[0], "opened");
        _next(1, 70 days);
        _by(false, data_[9], "the serving side files");
        _by(true, data_[13], "contested");
        _key(JUDGE_A, _resign(0), "the judge leaves");
        _by(true, data_[26], "a sweep pays what fell due");
        _by(false, data_[19], "the default rung");
        _by(false, data_[21 + 2], "released by both");
    }

    function _mode(uint256 life) internal returns (bytes32 h) {
        if (life == 0) this.lifeA();
        else if (life == 1) this.lifeB();
        else if (life == 2) this.lifeC();
        else this.lifeD();
        h = keccak256(abi.encode(_digestOf(inst, id), omni.bal(address(omni)), omni.bal(hand), omni.bal(address(inst)), omni.bal(JUDGE_A)));
        assertEq(omni.bal(address(inst)), _bn().escrow().unpaid + _bn().escrow().onceHeld, "nothing over, nothing short");
    }

    /// The same life with nobody knocking and with every door tried at every call: no guarded door opens, each answers
    /// Reentered, and both lives end in the same words and the same balances. Outside a call every door of them opens at
    /// some moment, so that it was the guard that shut it.
    function test_c1_safe_everyDoorAtEveryCall() public {
        for (uint256 life = 0; life < 4; life++) {
            if (life == 1) {
                _fill(3);
                _engage(address(omni));
            }
            _terms(life == 1, life != 2, life == 0 || life == 1);
            _list();
            uint256 snap = vm.snapshotState();
            bytes32 quiet = _mode(life);
            vm.revertToState(snap);
            omni.set(LIST, GUARDED);
            assertEq(_mode(life), quiet, "the knocking changed something");
            assertGt(omni.points(), 3, "somebody else's code ran");
            emit log_named_uint("calls into somebody else's code that knocked", omni.points());
            assertEq(omni.opened_() & ((1 << GUARDED) - 1), 0, "a guarded door opened from inside");
            assertEq(omni.odd() & ((1 << GUARDED) - 1), 0, "a guarded door answered something else than its guard");
            assertEq(omni.opened_(), life == 2 ? omni.opened_() : omni.opened_() | (1 << 36), "a commitment is open to anyone at any time");
            omni.set(address(0), 0);
            vm.revertToState(snap);
            probing = true;
            uint256 kept = seen;
            _mode(life);
            kept |= seen;
            probing = false;
            vm.revertToState(snap);
            seen = kept;
        }
        assertEq(seen & NEVER_FOR_A_CONTRACT, 0, "a contract judges nothing");
        assertEq(seen | NEVER_FOR_A_CONTRACT | (1 << 32), (1 << GUARDED) - 1, "every other guarded door opens outside");
    }

    // ---- the contract next door

    Miknah internal next;
    bytes32 internal nextId;

    function _nextDoor() internal {
        to_.push(address(next));
        data_.push(abi.encodeWithSignature("pay(uint64)", 0));
        by_.push(true);
        to_.push(address(next));
        data_.push(abi.encodeWithSignature("credit(uint64)", 1));
        by_.push(false);
        to_.push(address(next));
        data_.push(abi.encodeWithSignature("sweep(address,address)", hand, address(omni)));
        by_.push(false);
        vm.etch(LIST, abi.encode(to_, data_, by_));
    }

    /// Another contract of the same two sides, on the same token, acts from inside this one's calls: dues are paid there while
    /// this one is mid-payment. This one ends as it ends alone; the other stands as if it had been paid with nobody else about.
    function test_c1_safe_theContractNextDoorActsFromInside() public {
        _terms(false, true, false);
        (bool ok,) = omni.exec(address(inst), _initData());
        assertTrue(ok, "the first is open");
        (next, nextId) = (inst, id);
        _terms(false, true, false);
        _list();
        _nextDoor();
        uint256 snap = vm.snapshotState();
        (ok,) = omni.hand().go(address(next), data_[41]);
        assertTrue(ok, "paid by itself");
        bytes32 alone = _digestOf(next, nextId);
        vm.revertToState(snap);
        this.lifeA();
        bytes32 quiet = keccak256(abi.encode(_digestOf(inst, id), omni.bal(address(inst))));
        vm.revertToState(snap);
        omni.set(LIST, GUARDED);
        this.lifeA();
        assertEq(keccak256(abi.encode(_digestOf(inst, id), omni.bal(address(inst)))), quiet, "this one, whatever the other does");
        assertEq(omni.opened_() >> 41 & 5, 5, "the other was paid, and swept, from inside");
        // the sweep a period later sends the judge next door its fee, which had been held; nothing else has changed there
        assertEq(omni.bal(address(next)), _bn2(), "its own balance and its own ledger");
        vm.revertToState(snap);
        omni.set(LIST, GUARDED);
        _by(false, data_[0], "opened");
        _by(true, data_[1], "period 0, and next door too");
        omni.set(address(0), 0);
        assertEq(_digestOf(next, nextId), alone, "the other, as if alone");
    }

    function _bn2() internal view returns (uint256) {
        MiknahStoreView.Escrow memory e = MiknahStoreView(address(next)).escrow();
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld + e.unpaid;
    }
}

interface MiknahStoreView {
    struct Escrow {
        uint256 deposit;
        uint256 reserve;
        uint256 bond;
        uint256 rowPaying;
        uint256 rowServing;
        uint256 lf;
        uint256 depositTarget;
        uint256 bondTarget;
        uint256 locked;
        uint256 onceHeld;
        uint256 standbyHeld;
        uint256 unpaid;
    }

    function escrow() external view returns (Escrow memory);
}
