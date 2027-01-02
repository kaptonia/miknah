// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {A5World} from "./FUZZ.a5.world.t.sol";
import {A5Coin, A5Books, A5Seen} from "./FUZZ.a5.books.t.sol";
import {A3Model} from "./FUZZ.a3.model.t.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Miknah} from "../src/Miknah.sol";
import {ContractTerms, Amendment} from "../src/interfaces.sol";

/// The world of A5 with the books of its papers beside the contract, and, where a run asks for it, the model of
/// `A3Model` as well: after every act the books count what each side, each part and each judge has, and the model is
/// held against the contract's status, escrow, claims, seats and sums.
contract A5Totals is A5World {
    A5Books public books;
    A3Model internal g;
    bool internal beside;
    bool internal playOn; // past the first total that does not hold, to see which others fall with it
    string internal lastAct;
    uint256 internal acts;
    mapping(bytes32 => uint256) internal landed;
    mapping(bytes32 => uint256) internal refusedN;
    string[] internal names;

    constructor(uint8 mode_, bool beside_) {
        (mode, beside) = (mode_, beside_);
        _setUpWorld();
    }

    // ------------------------------------------------------------------ the hooks

    function _opened(ContractTerms memory t, Q memory, bool[] memory) internal override {
        books = new A5Books();
        address[4] memory js = judges;
        books.begin(address(inst), tm, t.offer.claimTypes, js);
        if (beside) g = new A3Model(address(coin), id);
    }

    function _ticked() internal override {
        books.tick();
        _hold("the clock");
    }

    function _agreed(uint64 claim, uint256 v) internal override {
        books.agreed(claim, v);
    }

    function _link(Amendment memory a) internal override {
        books.signedLink(a);
    }

    function _gifted(uint256 v) internal override {
        books.gift(v);
        if (beside) g.gift(v);
        _hold("tokens sent");
    }

    function _stood(address judge) internal override {
        books.stands(judge);
    }

    function _refused(address a, bool b) internal override {
        if (beside) g.block_(a, b);
    }

    function _go(string memory name, address who, bytes memory data, bytes memory model) internal virtual override returns (bool ok) {
        if (_over()) return false;
        (uint256 a, uint256 b) = (_cameIn(0), _cameIn(1));
        bool ended = _status().phase == 3;
        Vm.Log[] memory logs;
        (ok, logs) = _send(name, who, data);
        if (ok) books.read(logs, _cameIn(0) - a, _cameIn(1) - b);
        if (ok && ended && bytes4(data) == Miknah.sweep.selector) books.straysGone();
        if (ok && model.length == 0) books.fail("a paper nobody in office signed for that side was taken");
        if (beside) _model(name, ok, model);
        _tally(name, ok);
        _hold(name);
    }

    /// A total did not hold: nothing more is played.
    function _over() internal view virtual returns (bool) {
        return !playOn && bytes(books.why()).length != 0;
    }

    /// The call itself, and what was said in it.
    function _send(string memory, address who, bytes memory data) internal virtual returns (bool ok, Vm.Log[] memory logs) {
        vm.recordLogs();
        vm.prank(who, who);
        (ok,) = address(inst).call(data);
        logs = vm.getRecordedLogs();
    }

    function _tally(string memory name, bool ok) internal {
        acts++;
        bytes32 h = keccak256(bytes(name));
        if (landed[h] + refusedN[h] == 0) names.push(name);
        if (ok) landed[h]++;
        else refusedN[h]++;
    }

    // ------------------------------------------------------------------ what is seen from outside

    function _cameIn(uint8 side) internal view returns (uint256 v) {
        for (uint256 j = 0; j < purse[side].length; j++) v += coin.moved(purse[side][j], address(inst));
    }

    function _wentOut(uint8 side) internal view returns (uint256 v) {
        for (uint256 j = 0; j < purse[side].length; j++) v += coin.moved(address(inst), purse[side][j]) + inst.owed(purse[side][j], address(coin));
    }

    function _seen() internal view returns (A5Seen memory s) {
        for (uint8 k = 0; k < 2; k++) (s.in_[k], s.out[k]) = (_cameIn(k), _wentOut(k));
        for (uint256 j = 0; j < 4; j++) {
            (, uint256 v) = inst.accountOf(judges[j], address(coin));
            s.judge[j] = v + coin.moved(address(inst), _judgePayout(j));
        }
        s.balance = coin.balanceOf(address(inst));
        MiknahStore.Escrow memory e = bn.escrow();
        s.unpaid = e.unpaid;
        s.parts = [e.deposit, e.reserve, e.bond, e.rowPaying, e.rowServing, e.locked, e.onceHeld, e.standbyHeld];
        s.ended = _status().phase == 3;
    }

    /// The totals, after an act or a move of the clock; and what each judge had only grows, whoever acted.
    function _hold(string memory name) internal virtual {
        if (_over()) return;
        books.check(_seen());
        if (bytes(books.why()).length != 0 && bytes(lastAct).length == 0) lastAct = name;
    }

    // ------------------------------------------------------------------ the model beside it

    function _model(string memory name, bool ok, bytes memory data) internal {
        if (data.length == 0) return;
        g.ends(_payToNow(), _fundNow(0), _fundNow(1));
        (bool there,) = address(g).call(data);
        if (there != ok && bytes(lastAct).length == 0) lastAct = name;
        if (there != ok) return books.fail(ok ? "model: taken by the contract alone" : "model: refused by the contract alone");
        if (keccak256(abi.encode(bn.status())) != keccak256(abi.encode(g.status()))) return books.fail("model: the status");
        if (keccak256(abi.encode(bn.escrow())) != keccak256(abi.encode(g.escrow()))) return books.fail("model: the escrow");
        (uint256 a0, uint256 a1, uint256 a2) = bn.paidOut();
        (uint256 g0, uint256 g1, uint256 g2) = g.paidOut();
        if (a0 != g0 || a1 != g1 || a2 != g2) return books.fail("model: what was credited");
        for (uint64 j = 0; j < _status().claims; j++) {
            if (keccak256(abi.encode(bn.claimOf(j))) != keccak256(abi.encode(g.claim(j)))) return books.fail("model: a claim");
        }
        _modelSeats();
    }

    function _modelSeats() internal {
        for (uint64 j = 0; j < _status().seats; j++) {
            A3Model.Seat memory x = g.seat(j);
            (address judge, uint8 state, uint256 a, uint256 b) = this.seatFace(j);
            if (judge != x.judge || state != x.state || a != x.standby || b != x.ruling) return books.fail("model: a seat");
        }
    }

    function seatFace(uint64 j) external view returns (address, uint8, uint256, uint256) {
        return (inst.seatOf(id, j).judge, inst.seatOf(id, j).state, inst.seatOf(id, j).standbyCredited, inst.seatOf(id, j).rulingCredited);
    }

    // ------------------------------------------------------------------ a play

    /// One contract from its opening to its end: `depth` steps, then everything brought to its end and taken. Empty where
    /// every total held at every step; otherwise the first that did not.
    function play(uint256 seed, uint256 depth) external returns (string memory why, string memory at) {
        _open(seed); // now and then no judge takes the seat, and the contract is void: its totals hold as well
        for (uint256 i = 0; i < depth && !_over() && _status().phase == 2; i++) this.step(_r(seed, 1000 + i), i * 5 < depth * 2);
        if (!_over()) this.windUp(_r(seed, 999));
        if (!_over()) _atTheEnd();
        return (books.why(), lastAct);
    }

    /// Everybody paid: the parts are empty, and what is left is what anyone sent past them since the last sweep.
    function _atTheEnd() internal {
        MiknahStore.Status memory s = _status();
        if (s.phase != 3) return books.fail("a contract that does not end");
        A5Seen memory x = _seen();
        for (uint256 i = 0; i < 8; i++) if (x.parts[i] != 0) books.fail("a part left at the end");
        if (x.unpaid != 0) books.fail("something owed left at the end");
        if (x.balance != books.strays() || x.balance != 0) books.fail("money left at the end");
        if (bytes(lastAct).length == 0) lastAct = "the end";
    }

    // ------------------------------------------------------------------ a run of plays

    uint256 public plays;
    uint256[12] internal counts;
    uint256 public sumsN; // plays in which a sum on the papers alone did not hold
    uint256 public broken;
    uint256 public ends;

    /// `n` plays from the seed. Each stands in a state of its own; what broke is printed with the seed that plays it again.
    function campaign(uint256 seed, uint256 n, uint256 depth, bool all) external {
        playOn = all;
        for (uint256 q = 0; q < n; q++) {
            uint256 s = uint256(keccak256(abi.encode("a5 play", mode, seed, q)));
            uint256 snap = vm.snapshotState();
            (string memory why, string memory at) = this.play(s, depth);
            _carry(snap);
            plays++;
            if (bytes(why).length == 0) continue;
            broken++;
            _no(why);
            if (whyN[keccak256(bytes(why))] < 5) {
                console2.log(string.concat("BROKEN: ", why, " | at: ", at));
                console2.log("  played again by", s, depth);
            }
            if (!all) return;
        }
    }

    string[] internal whys;
    mapping(bytes32 => uint256) internal whyN;

    function _no(string memory why) internal {
        bytes32 h = keccak256(bytes(why));
        if (whyN[h]++ == 0) whys.push(why);
    }

    function _carry(uint256 snap) internal {
        string[] memory n = names;
        uint256[] memory a = new uint256[](n.length);
        uint256[] memory b = new uint256[](n.length);
        for (uint256 j = 0; j < n.length; j++) (a[j], b[j]) = (landed[keccak256(bytes(n[j]))], refusedN[keccak256(bytes(n[j]))]);
        uint256[12] memory c = books.counts();
        uint256 x = bytes(books.sums()).length == 0 ? 0 : 1;
        (uint256 k, uint256 e) = (acts, _status().phase == 3 ? 1 : 0);
        vm.revertToStateAndDelete(snap);
        for (uint256 j = names.length; j < n.length; j++) names.push(n[j]);
        for (uint256 j = 0; j < n.length; j++) (landed[keccak256(bytes(n[j]))], refusedN[keccak256(bytes(n[j]))]) = (a[j], b[j]);
        (acts, sumsN, ends) = (k, sumsN + x, ends + e);
        for (uint256 j = 0; j < 12; j++) counts[j] += c[j];
    }

    function late() external view returns (uint256) {
        return counts[0];
    }

    function report() external view {
        console2.log("plays, ended, acts", plays, ends, acts);
        console2.log("claims paid, executed, ruled", counts[1], counts[2], counts[3]);
        console2.log("claims settled, lapsed, at the default rung", counts[4], counts[5], counts[6]);
        console2.log("settlements at a sum past what the rung still came to", counts[0]);
        console2.log("periods paid by hand, by credit; payments of what was overdue", counts[7], counts[8], counts[9]);
        console2.log("prepaid periods given back, one-time sums taken later", counts[10], counts[11]);
        console2.log("plays in which a total did not hold; a sum on the papers alone", broken, sumsN);
        for (uint256 j = 0; j < whys.length; j++) console2.log(string.concat("  ", whys[j]), whyN[keccak256(bytes(whys[j]))]);
        for (uint256 j = 0; j < names.length; j++) console2.log(string.concat("K ", names[j]), landed[keccak256(bytes(names[j]))], refusedN[keccak256(bytes(names[j]))]);
    }
}

/// Whatever the two sides, the judges and anyone do, and whenever each paper is sent: nobody collects a period's dues
/// twice or a prepayment twice, nobody has more from the other than the papers allow, every part gives out what came
/// into it, no judge loses what it earned, and at the end nothing is left.
contract FuzzA5Totals is Test {
    function _one(uint8 mode, bool beside, uint256 seed, uint256 depth) internal {
        A5Totals w = new A5Totals(mode, beside);
        (string memory why, string memory at) = w.play(seed, depth);
        assertEq(why, "", string.concat("at: ", at));
    }

    /// forge-config: default.fuzz.runs = 48
    function testFuzz_a5_whatThePapersAllow(uint256 seed) public {
        _one(uint8(seed % 2), false, seed, 60);
    }

    /// The same beside the model: a settlement signed for every claim, sent whenever its holder likes.
    /// forge-config: default.fuzz.runs = 32
    function testFuzz_a5_papersBesideTheModel(uint256 seed) public {
        _one(1, true, seed, 60);
    }

    function _campaign(uint8 mode, bool beside) internal returns (A5Totals w) {
        w = new A5Totals(mode, beside);
        bool all = vm.envOr("A5_ALL", uint256(0)) == 1;
        w.campaign(vm.envOr("A5_SEED", uint256(1)), vm.envOr("A5_RUNS", uint256(50)), vm.envOr("A5_DEPTH", uint256(70)), all);
        w.report();
        if (!all) assertEq(w.broken(), 0, "a total did not hold");
    }

    function test_a5_mixedCampaign() public {
        _campaign(0, false);
    }

    /// Settlements land after the money they were for was collected another way, and collect none of it again.
    function test_a5_settleCampaign() public {
        A5Totals w = _campaign(1, false);
        assertGt(w.late(), 0);
    }

    function test_a5_modelCampaign() public {
        _campaign(1, true);
    }
}
