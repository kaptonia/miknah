// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {A6Coin, IA6Hook} from "./FUZZ.a6.coin.t.sol";
import {A6Room, IA6House} from "./FUZZ.a6.room.t.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Miknah} from "../src/Miknah.sol";

/// Where the layout keeps the logic's guard and its four books, by the compiler's own word.
contract A6Slots is MiknahStore {
    function books() external pure returns (uint256[5] memory s) {
        assembly ("memory-safe") {
            mstore(s, _entered.slot)
            mstore(add(s, 32), _consented.slot)
            mstore(add(s, 64), _funds.slot)
            mstore(add(s, 96), _taken.slot)
            mstore(add(s, 128), _opened.slot)
        }
    }
}

/// Several contracts under one logic between four persons, each a record of keys on the succession book, who serve in one
/// and pay in another; three funds bound to every person, two payouts, four judges and one guild are shared by them all,
/// and a contract's payout may be another contract's address. Each contract is a room with books of its own papers. After
/// every act on one of them: no other instance was written, the logic's four books gained no entry but the act's own, and
/// every sum the logic pulled went to the instance the act was sent to, under the key and from the fund its own terms name.
contract A6House is MiknahBase, IA6House, IA6Hook {
    uint256 internal constant NP = 4;
    uint256 internal constant NF = 3;
    bytes32 internal constant PULLED = keccak256("Pulled(address,address,address,address,uint256)");

    // what a run leans on
    uint8 public constant TRUE_TO_SUMS = 0; // a plain token, and beside every contract the model
    uint8 public constant SHAPES = 1; // the token's answers and its will to pay change as the contracts live
    uint8 public constant SHRINKS = 2; // it charges its sender beside the sum, and balances move by themselves
    uint8 public constant HOOKS = 3; // it calls out at every transfer, and the call acts on some contract

    A6Coin public coin;
    A6Room[] public rooms;
    uint256[][4] internal line;
    address[3] internal funds;
    address[2] internal pays;
    address[4] internal judges;
    uint256[2][] internal who; // the persons of each room
    uint8 internal style;
    uint8 internal mode;
    uint256 internal scale;
    uint256 internal turns;
    uint256[5] internal book;
    mapping(bytes32 => bool) internal entry; // of the logic's books, known true
    bytes32[] internal entries;
    uint256 internal pulls;
    string public why;
    string public at;

    // the call the token makes on its way
    struct Nest {
        bool armed;
        uint256 room;
        uint256 when;
        address who;
        bytes data;
        bool landed;
        bool busy;
        uint256 fires;
    }

    Nest internal nest;

    // counts
    uint256 public strangeN;
    uint256 public probesN;
    uint256 public nestedN;
    uint256 public reentryN; // tries at a contract inside an act on it
    uint256 public dressN;
    uint256 public sharedN; // pulls from a fund that several contracts share

    function build(uint8 style_, uint8 mode_, uint256 scale_) external {
        (style, mode, scale) = (style_, mode_, scale_);
        setUpBase();
        coin = new A6Coin();
        book = new A6Slots().books();
        for (uint256 i = 0; i < NP; i++) {
            line[i].push(uint256(keccak256(abi.encode("a6 person", i))) >> 4);
            _purse(_now(i));
        }
        for (uint256 i = 0; i < NF; i++) {
            funds[i] = address(uint160(0x5A6000 + i));
            _purse(funds[i]);
            for (uint256 p = 0; p < NP; p++) _bind(funds[i], _now(p));
        }
        (pays[0], pays[1]) = (address(0x5A60F0), address(0x5A60F1));
        for (uint256 i = 0; i < 4; i++) judges[i] = address(uint160(0x7A6000 + i));
        if (style == HOOKS) coin.calls(address(this));
    }

    // ------------------------------------------------------------------ small things

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _now(uint256 p) internal view returns (address) {
        return vm.addr(line[p][line[p].length - 1]);
    }

    function _purse(address a) internal {
        coin.mint(a, 1e24 * scale);
        vm.prank(a);
        coin.approve(address(logic), type(uint256).max);
    }

    function _no(string memory what, string memory where) internal {
        if (bytes(why).length == 0) (why, at) = (what, where);
    }

    function _over() internal view returns (bool) {
        return bytes(why).length != 0;
    }

    // ------------------------------------------------------------------ the logic's four books, slot by slot

    function _slot2(uint256 b, address a, bytes32 k) internal view returns (bytes32) {
        return keccak256(abi.encode(k, keccak256(abi.encode(a, book[b]))));
    }

    function _enter(bytes32 s) internal {
        if (entry[s]) return;
        entry[s] = true;
        entries.push(s);
    }

    /// What was written on the logic since the recorder was set: the guard, down again, and entries known or `a`, `b`.
    function _written(bytes32 a, bytes32 b, string memory name) internal {
        (, bytes32[] memory w) = vm.accesses(address(logic));
        for (uint256 i = 0; i < w.length; i++) {
            uint256 v = uint256(vm.load(address(logic), w[i]));
            if (w[i] == bytes32(book[0])) {
                if (v != 0) _no("the logic's guard left up", name);
            } else if (w[i] == a || w[i] == b) {
                if (v == 1) _enter(w[i]);
                else if (v != 0 || entry[w[i]]) _no("an entry of the logic's books is neither true nor empty", name);
            } else {
                _no("the logic's books were written past the act's own entries", name);
            }
        }
    }

    function recorded(address party, bytes32 digest) external {
        _written(_slot2(1, party, digest), 0, "a consent");
        if (!logic.consented(party, digest)) _no("a consent not recorded", "a consent");
    }

    function _bind(address fund, address key) internal {
        vm.record();
        vm.prank(fund);
        logic.acceptFunding(key);
        _written(_slot2(2, key, bytes32(uint256(uint160(fund)))), 0, "a binding");
    }

    // ------------------------------------------------------------------ the rooms

    function open(uint256 r) external {
        uint256 i = rooms.length;
        A6Room.Refs memory f;
        (f.logic, f.verifier, f.pbook, f.sbook, f.coin) = (address(logic), address(verifier), address(pbook), address(sbook), address(coin));
        (f.judges, f.number, f.scale, f.mode, f.beside) = (judges, i, scale, mode, style == TRUE_TO_SUMS);
        A6Room room = new A6Room(f);
        rooms.push(room);
        who.push(this.settleIn(room, r));
        if (!room.open(_r(r, 9)) && !_opened(room)) {
            rooms.pop();
            who.pop();
        }
    }

    function _opened(A6Room room) internal view returns (bool) {
        return logic.opened(address(room.inst()));
    }

    /// Two persons, the key the terms record for each (the first of its record, or the one in office), a fund for each and a
    /// payout, all of them the house's.
    function settleIn(A6Room room, uint256 r) external returns (uint256[2] memory p) {
        p[0] = _r(r, 1) % NP;
        p[1] = (p[0] + 1 + _r(r, 2) % (NP - 1)) % NP;
        address[2] memory rec;
        address[2] memory f;
        uint256 x = _r(r, 3);
        for (uint256 s = 0; s < 2; s++) {
            rec[s] = (x >> s) % 2 == 0 ? vm.addr(line[p[s]][0]) : _now(p[s]);
            uint256 y = _r(r, 4 + s);
            f[s] = y % 3 == 0 ? rec[s] : funds[(s + (x >> 8)) % NF];
            if (f[s] != rec[s] && !logic.funds(rec[s], f[s])) _bind(f[s], rec[s]);
        }
        uint256 z = _r(r, 6) % 8;
        address to = z < 2 ? rec[0] : z < 3 ? f[0] : z < 7 || rooms.length < 2 ? pays[z % 2] : address(rooms[_r(r, 7) % (rooms.length - 1)].inst());
        room.sides(line[p[0]], line[p[1]], rec, f, to);
    }

    function tickAll() external {
        for (uint256 i = 0; i < rooms.length; i++) rooms[i].tick();
    }

    function refuse(address a, bool b) external {
        coin.refuse(a, b);
        for (uint256 i = 0; i < rooms.length; i++) rooms[i].refusedNow(a, b);
    }

    // ------------------------------------------------------------------ before and after every act

    function before(uint256 i) external {
        if (style == HOOKS) this.arm(i, _r(++turns, 77));
        vm.record();
    }

    /// The one act left out: a contract that pays into the very contract that is in the middle of a payment. What arrives
    /// there is counted as not sent (`FUZZ.a6.push`), which is no word of the papers these books are kept from.
    bool public withCrossing;

    function crossing(bool b) external {
        withCrossing = b;
    }

    function arm(uint256 i, uint256 r) external {
        delete nest;
        // the last room may be one that is opening
        nest.room = r % rooms.length;
        if (!_opened(rooms[nest.room])) return;
        if (!withCrossing && rooms[nest.room].payTo() == address(rooms[i].inst())) return;
        (nest.who, nest.data) = rooms[nest.room].ready(r >> 16);
        (nest.armed, nest.when) = (true, (r >> 8) % 3);
    }

    /// The token calls out in the middle of a transfer.
    function touched(address, address, uint256) external {
        if (msg.sender != address(coin) || !nest.armed || nest.busy || nest.fires++ != nest.when) return;
        nest.busy = true;
        address to = address(rooms[nest.room].inst());
        address by = nest.who;
        bytes memory data = nest.data;
        vm.prank(by, by);
        (bool ok,) = to.call(data);
        if (ok) nest.landed = true;
        nest.busy = false;
    }

    function after_(uint256 i, bool ok, Vm.Log[] calldata logs) external {
        address inst = address(rooms[i].inst());
        _written(keccak256(abi.encode(inst, book[4])), keccak256(abi.encode(rooms[i].offerHash(), book[3])), rooms[i].lastAct());
        bool on = ok && nest.landed;
        if (ok && nest.armed && nest.room == i && nest.fires > nest.when) reentryN++;
        if (on && nest.room == i) {
            // nothing of a contract is open while an act on it runs; its clocks that find nothing due answer without a word
            _no("an act on a contract landed inside another act on it", "a call on the token's way");
        }
        for (uint256 j = 0; j < rooms.length; j++) {
            if (j == i || (nest.armed && j == nest.room)) continue;
            (, bytes32[] memory w) = vm.accesses(address(rooms[j].inst()));
            if (w.length != 0) _no("an act on one contract wrote another", "");
        }
        if (ok) _pulled(i, on, logs);
        if (on && nest.room != i) {
            nestedN++;
            rooms[nest.room].nested(logs);
        } else if (nest.armed && nest.room != i) {
            rooms[nest.room].hold("an act on its way that was refused, or never came");
        }
        nest.armed = false;
        _gather();
    }

    /// Each sum the logic pulled: into the instance the act was sent to (or the one acted on along the way), under the key
    /// its terms record, from the fund they name for that side as it reads now.
    function _pulled(uint256 i, bool on, Vm.Log[] calldata logs) internal {
        uint256 sum;
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].emitter != address(logic) || logs[k].topics[0] != PULLED) continue;
            (address token, address inst, uint256 v) = abi.decode(logs[k].data, (address, address, uint256));
            uint256 j = inst == address(rooms[i].inst()) ? i : nest.room;
            if (token != address(coin) || (j != i && !on) || inst != address(rooms[j].inst())) _no("pulled into another account", "");
            _forOwn(j, address(uint160(uint256(logs[k].topics[1]))), address(uint160(uint256(logs[k].topics[2]))));
            sum += v;
        }
        // a frame undone keeps its words in the recorder and moves nothing
        if (coin.pulls() - pulls != sum && !on) _no("the token was drawn on for other than the logic says", "");
        pulls = coin.pulls();
    }

    function _forOwn(uint256 j, address key, address fund) internal {
        uint8 s = key == rooms[j].recorded(0) ? 0 : 1;
        if (key != rooms[j].recorded(s)) _no("pulled under a key the terms do not name", "");
        address f = rooms[j].fund(s);
        if (f == key) f = _now(who[j][s]);
        else sharedN++;
        if (fund != f) _no("pulled from another fund than the terms name", "");
    }

    /// What a room's books found.
    function _gather() internal {
        for (uint256 j = 0; j < rooms.length && !_over(); j++) if (rooms[j].over()) _no(rooms[j].books().why(), rooms[j].lastAct());
    }

    // ------------------------------------------------------------------ the house's own acts

    /// A person hands its record on, and every contract it stands in follows at once: nothing from the former key, and the
    /// new one in office everywhere.
    function rotate(uint256 r) external {
        uint256 p = r % NP;
        if (line[p].length > 4) return;
        uint256 old = line[p][line[p].length - 1];
        uint256 next = uint256(keccak256(abi.encode("a6 next", p, ++turns))) >> 4;
        address from = vm.addr(old);
        vm.prank(from);
        sbook.declare(vm.addr(next));
        vm.prank(vm.addr(next));
        sbook.accede(from);
        line[p].push(next);
        _purse(vm.addr(next));
        for (uint256 i = 0; i < rooms.length; i++) {
            for (uint8 s = 0; s < 2; s++) if (who[i][s] == p) rooms[i].moved(s, next);
        }
        for (uint256 i = 0; i < rooms.length; i++) {
            for (uint8 s = 0; s < 2; s++) {
                if (who[i][s] != p) continue;
                rooms[i].probeSide(s, old);
                probesN++;
            }
        }
        _gather();
    }

    function rotateJudge(uint256 r) external {
        uint256 j = r % 4;
        address from = sbook.current(judges[j]);
        address to = address(uint160(uint256(keccak256(abi.encode("a6 judge", ++turns)))));
        vm.prank(from);
        sbook.declare(to);
        vm.prank(to);
        sbook.accede(from);
        for (uint256 i = 0; i < rooms.length; i++) {
            rooms[i].probeJudge(j, from, to);
            probesN++;
        }
        _gather();
    }

    /// Papers of one contract sent to another, and the call that opened one sent to another and to itself.
    function strange(uint256 r) external {
        uint256 i = r % rooms.length;
        uint256 j = (i + 1 + (r >> 8) % (rooms.length - 1)) % rooms.length;
        if ((r >> 16) % 8 == 0) {
            rooms[j].reopened(rooms[i].openedBy());
            rooms[i].reopened(rooms[i].openedBy());
        }
        uint256 n = rooms[i].papersN();
        for (uint256 k = 0; k < 4 && k < n; k++) if (rooms[j].strange(rooms[i].paperAt(_r(r, k) % n), _r(r, 9 + k))) strangeN++;
        _gather();
    }

    /// The token changes, as its style lets it.
    function dress(uint256 r) external {
        uint256 k = r % 8;
        address inst = address(rooms[(r >> 8) % rooms.length].inst());
        dressN++;
        if (style == SHAPES) {
            uint8[6] memory s = [uint8(1), 2, 3, 4, 5, 8];
            if (k < 5) coin.dress((r >> 16) % 2 == 0 ? 0 : s[(r >> 24) % 6]);
            else if (k == 5) coin.pause((r >> 16) % 3 == 0);
            else if (k == 6) coin.freeze(inst, (r >> 16) % 2 == 0);
            else coin.refuse(funds[(r >> 16) % NF], (r >> 24) % 2 == 0);
            coin.charge(1 + (r >> 32) % 10000);
        } else if (style == SHRINKS) {
            if (k < 3) coin.dress((r >> 16) % 2 == 0 ? 0 : coin.CHARGES());
            else if (k < 6) coin.shrink(inst, (r >> 16) % (coin.held(inst) / (1 + (r >> 200) % 40) + 1));
            else coin.mint(inst, (r >> 16) % (900 * scale));
            coin.charge(1 + (r >> 232) % 500);
        }
        for (uint256 i = 0; i < rooms.length; i++) rooms[i].hold("the token moved by itself");
        _gather();
    }

    function _healed() internal {
        coin.dress(0);
        coin.pause(false);
        for (uint256 i = 0; i < rooms.length; i++) coin.freeze(address(rooms[i].inst()), false);
        for (uint256 i = 0; i < NF; i++) if (coin.refused(funds[i])) this.refuse(funds[i], false);
        coin.calls(address(0));
    }

    // ------------------------------------------------------------------ a play

    function step(uint256 r, bool early, uint256 most) external {
        uint256 k = r % 100;
        if (k < 3) this.rotate(r >> 8);
        else if (k < 5) this.rotateJudge(r >> 8);
        else if (k < 11) this.strange(r >> 8);
        else if (k < 15 && rooms.length < most) this.open(_r(r, 5));
        else if (k < 20 && (style == SHAPES || style == SHRINKS)) this.dress(r >> 8);
        else rooms[(r >> 8) % rooms.length].step(_r(r, 6), early);
        _gather();
    }

    function play(uint256 seed, uint256 depth) external returns (string memory, string memory) {
        for (uint256 i = 0; rooms.length < 3; i++) this.open(_r(seed, i));
        uint256 most = 3 + seed % 4;
        for (uint256 i = 0; i < depth && !_over(); i++) this.step(_r(seed, 1000 + i), i * 5 < depth * 2, most);
        if (!_over()) this.end(_r(seed, 999));
        return (why, at);
    }

    /// To the end of every contract, the last opened first, since it may pay into an earlier one; then everybody is paid, and
    /// the logic's books hold what they held.
    function end(uint256 r) external {
        _healed();
        for (uint256 i = rooms.length; i > 0 && !_over(); i--) {
            rooms[i - 1].windUp(_r(r, i));
            _gather();
        }
        for (uint256 i = rooms.length; i > 0 && !_over(); i--) {
            rooms[i - 1].closing();
            _gather();
        }
        if (_over()) return;
        uint256 all;
        for (uint256 i = 0; i < rooms.length; i++) {
            all += rooms[i].cameIn();
            if (!logic.opened(address(rooms[i].inst())) || !logic.taken(rooms[i].offerHash())) _no("an opening gone from the logic's books", "the end");
        }
        for (uint256 i = 0; i < entries.length; i++) if (vm.load(address(logic), entries[i]) != bytes32(uint256(1))) _no("an entry of the logic's books gone", "the end");
        if (all != coin.pulls()) _no("the contracts brought in other than the logic pulled", "the end");
        if (coin.held(address(logic)) != 0) _no("the logic holds money", "the end");
    }

    function roomsN() external view returns (uint256) {
        return rooms.length;
    }
}

/// The plays, one house each, and what they came to.
contract FuzzA6House is Test {
    uint256 internal plays;
    uint256 internal broken;
    uint256[8] internal c;
    uint256 internal acts;
    string[] internal names;
    mapping(bytes32 => uint256) internal landed;
    mapping(bytes32 => uint256) internal refusedN;

    uint256 internal constant ONE = 1;
    uint256 internal constant NEAR128 = 1 << 118; // dues to some 2^128
    uint256 internal constant NEAR175 = 1 << 165; // dues to some 2^175, balances to some 2^250

    function _one(uint8 style, uint8 mode, uint256 scale, uint256 seed, uint256 depth) internal returns (A6House h) {
        h = new A6House();
        h.build(style, mode, scale);
        (string memory why, string memory at) = h.play(seed, depth);
        assertEq(why, "", string.concat("at: ", at));
    }

    /// forge-config: default.fuzz.runs = 12
    function testFuzz_a6_severalContractsBesideTheirModels(uint256 seed) public {
        _one(0, uint8(seed % 3), seed >> 8 & 1 == 0 ? ONE : NEAR128, seed, 60);
    }

    /// forge-config: default.fuzz.runs = 10
    function testFuzz_a6_aTokenThatChangesItsAnswers(uint256 seed) public {
        _one(1, uint8(seed % 3), seed >> 8 & 1 == 0 ? ONE : NEAR128, seed, 60);
    }

    /// forge-config: default.fuzz.runs = 10
    function testFuzz_a6_aTokenThatTakesByItself(uint256 seed) public {
        _one(2, uint8(seed % 3), seed >> 8 & 1 == 0 ? ONE : NEAR128, seed, 60);
    }

    /// forge-config: default.fuzz.runs = 10
    function testFuzz_a6_aTokenThatCallsOut(uint256 seed) public {
        _one(3, uint8(seed % 3), seed >> 8 & 1 == 0 ? ONE : NEAR128, seed, 60);
    }

    function _campaign(uint8 style, uint256 runs, uint256 depth) internal {
        uint256 seed = vm.envOr("A6_SEED", uint256(1));
        runs = vm.envOr("A6_RUNS", runs);
        depth = vm.envOr("A6_DEPTH", depth);
        bool all = vm.envOr("A6_ALL", uint256(0)) == 1;
        for (uint256 q = 0; q < runs; q++) {
            uint256 s = uint256(keccak256(abi.encode("a6 play", style, seed, q)));
            uint256 snap = vm.snapshotState();
            A6House h = new A6House();
            h.build(style, uint8(s % 3), [ONE, NEAR128, NEAR175][(s >> 8) % 3]);
            h.crossing(vm.envOr("A6_CROSS", uint256(0)) == 1);
            (string memory why, string memory at) = h.play(s, depth);
            bytes memory k = this.kept(h);
            vm.revertToStateAndDelete(snap);
            this.keep(k);
            plays++;
            if (bytes(why).length == 0) continue;
            broken++;
            console2.log(string.concat("BROKEN: ", why, " | at: ", at));
            console2.log("  played again by", s, depth);
            if (!all) break;
        }
        _report();
        assertEq(broken, 0, "a play did not hold");
    }

    /// What a play came to, before the state it stood in is undone.
    function kept(A6House h) external view returns (bytes memory) {
        uint256 n = h.roomsN();
        uint256[8] memory k = [h.strangeN(), h.probesN(), h.nestedN(), h.reentryN(), h.dressN(), h.sharedN(), n, 0];
        bytes[] memory t = new bytes[](n);
        for (uint256 i = 0; i < n; i++) {
            (string[] memory a, uint256[] memory b, uint256[] memory d, uint256 all) = h.rooms(i).tallies();
            t[i] = abi.encode(a, b, d);
            k[7] += all;
        }
        return abi.encode(k, t);
    }

    function keep(bytes calldata x) external {
        (uint256[8] memory k, bytes[] memory t) = abi.decode(x, (uint256[8], bytes[]));
        for (uint256 i = 0; i < 8; i++) c[i] += k[i];
        for (uint256 i = 0; i < t.length; i++) _add(t[i]);
    }

    function _add(bytes memory t) internal {
        (string[] memory a, uint256[] memory b, uint256[] memory d) = abi.decode(t, (string[], uint256[], uint256[]));
        for (uint256 j = 0; j < a.length; j++) {
            bytes32 x = keccak256(bytes(a[j]));
            if (landed[x] + refusedN[x] == 0) names.push(a[j]);
            landed[x] += b[j];
            refusedN[x] += d[j];
        }
    }

    function _report() internal view {
        console2.log("plays, broken, contracts", plays, broken, c[6]);
        console2.log("acts, pulls from a shared fund", c[7], c[5]);
        console2.log("papers tried on another contract, keys probed", c[0], c[1]);
        console2.log("acts landed on another's way, tried inside an act on the same contract", c[2], c[3]);
        console2.log("turns of the token", c[4]);
        for (uint256 j = 0; j < names.length; j++) console2.log(string.concat("K ", names[j]), landed[keccak256(bytes(names[j]))], refusedN[keccak256(bytes(names[j]))]);
    }

    function test_a6_modelsCampaign() public {
        _campaign(0, 12, 70);
    }

    function test_a6_shapesCampaign() public {
        _campaign(1, 12, 70);
    }

    function test_a6_shrinksCampaign() public {
        _campaign(2, 12, 70);
    }

    function test_a6_hooksCampaign() public {
        _campaign(3, 12, 70);
    }

    /// One play again, by the words a campaign printed.
    function test_a6_playAgain() public {
        uint256 s = vm.envOr("A6_PLAY", uint256(1));
        A6House h = new A6House();
        h.build(uint8(vm.envOr("A6_STYLE", uint256(0))), uint8(s % 3), [ONE, NEAR128, NEAR175][(s >> 8) % 3]);
        h.crossing(vm.envOr("A6_CROSS", uint256(0)) == 1);
        (string memory why, string memory at) = h.play(s, vm.envOr("A6_DEPTH", uint256(40)));
        assertEq(why, "", string.concat("at: ", at));
    }
}
