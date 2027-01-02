// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA4Kit} from "./ADV.a4.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A4, script 5: any two acts in one block, in either order, on eleven states of a contract under
/// both ways of payment. Each pair is run on a copy of the state and the contract then taken to its end by
/// strangers and the clock alone; what each side and the judge came out with is set against the same end with
/// nothing done. `PAIRS=1` prints every line; the assertions say what no order may do.
contract AdvA4Pairs is AdvA4Kit {
    uint32 internal constant P = 10 days;
    uint256 internal constant ACTS = 23;
    uint256 internal constant STATES = 11;
    uint256 internal constant NEW_S = 0xC0DE0001;
    uint256 internal constant NEW_P = 0xC0DE0002;

    bool internal advance_;
    bytes internal raise;
    bytes internal lower;
    uint256[3] internal base; // the two sides and the judge, the state taken to its end with nothing done
    bool internal okA;
    bool internal okB;

    function setUp() public {
        setUpBase();
    }

    function _claimTypes() internal view returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        Rung[] memory a = new Rung[](3);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 8 days, keccak256("unpaid"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 1);
        b[2] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[1] = ClaimType(1, 8 days, keccak256("failure"), 1, b);
        Rung[] memory c = new Rung[](2);
        c[1] = rung(0, 0, 0, 0, advance_ ? 10000 : 0, 1 ether, 1);
        cts[2] = ClaimType(1, 8 days, keccak256("prepaid"), 1, c);
    }

    function _open() internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.feeMin, q.feeMax, q.premiumBps) = (10 ether, 10 ether, 1000);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (P, 2 days, advance_);
        t.offer.bond = 200 ether;
        t.offer.claimTypes = _claimTypes();
        _begin(t, quote);
        // two rivals for the next link, both signed by both sides and unregistered: dues to 400, dues to 10
        _newLink(3, 0, 300 ether, 2);
        _item(300 ether, 1, 0, 0);
        _item(7 ether, 0, 0, 0);
        raise = _linkData();
        _newLink(3, 0, 20 ether, 1);
        _item(-90 ether, 1, 0, 0);
        lower = _linkData();
        for (uint256 i = 0; i < 2; i++) {
            uint256 k = i == 0 ? NEW_S : NEW_P;
            vm.prank(vm.addr(k));
            tok.approve(address(logic), type(uint256).max);
        }
    }

    function _pay() internal {
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)), "pay");
    }

    function _to(uint256 n, uint256 past) internal {
        vm.warp(uint256(bn.status().t0) + n * P + past);
    }

    /// The states: 0 mid period 2, all paid, the standby fee held; 1 period 3's first second, period 2 unpaid; 2 the
    /// same three days on; 3 a claim for the unpaid dues filed; 4 contested; 5 followed up; 6 its response window's
    /// last second; 7 the second after; 8 the ruling window's last second; 9 the judge gone from the claim followed
    /// up; 10 notice given and all paid, the last second of the last period, the standby fee held.
    function _state(uint256 k) internal {
        _open();
        _pay();
        _to(1, 0);
        _pay();
        _to(2, 0);
        if (k == 0) {
            _pay();
            _to(2, 4 days);
        } else if (k == 10) {
            _pay();
            _must(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
            _to(3, 0);
            _pay();
            _to(4, 0);
            vm.warp(vm.getBlockTimestamp() - 1);
        } else {
            _to(3, k == 1 ? 0 : 3 days);
            if (k > 2) _claimed(k);
        }
    }

    function _claimed(uint256 k) internal {
        _must(_s(), _fileData(0, 1), "file");
        if (k == 6 || k == 7) vm.warp(bn.claimOf(0).respondBy + (k - 6));
        if (k == 3 || k == 6 || k == 7) return;
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        if (k == 4) return;
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        if (k == 8) vm.warp(inst.seatOf(id, 1).windowEnd);
        if (k == 9) {
            (bool ok,) = _resign(JUDGE_A, 0);
            require(ok, "resign");
        }
    }

    function _other(uint8 side, bytes32 h) internal view returns (bytes memory) {
        return sign(pk[side], actionDigest(address(inst), h));
    }

    function _rule(uint64 r) internal returns (bool ok) {
        (ok,) = _as(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1, sha256(ENTRY), r, ENTRY, "")));
    }

    function _move(uint8 side) internal returns (bool) {
        uint256 to = side == 0 ? NEW_S : NEW_P;
        address from = vm.addr(pk[side]);
        if (pk[side] == to) return false;
        vm.prank(from);
        sbook.declare(vm.addr(to));
        uint256 b = tok.balanceOf(from);
        vm.prank(from);
        tok.transfer(vm.addr(to), b);
        vm.prank(vm.addr(to));
        sbook.accede(from);
        pk[side] = to;
        return true;
    }

    function _credit() internal returns (bool ok) {
        uint64 n = bn.status().settled;
        (uint256 d, uint256 st,) = bn.dueOf(n);
        uint256 snap = vm.snapshotState();
        tok.mint(address(inst), d + st);
        (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.credit, (n)));
        if (!ok) vm.revertToState(snap);
    }

    function _act(uint256 a) internal returns (bool ok) {
        if (a == 0) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        else if (a == 1) ok = _credit();
        else if (a == 2) (ok,) = _as(STRANGER, raise);
        else if (a == 3) (ok,) = _as(STRANGER, lower);
        else if (a == 4) (ok,) = _as(_s(), _fileData(0, 1));
        else if (a == 5) (ok,) = _as(_s(), _fileData(0, 2));
        else if (a == 6) (ok,) = _as(_p(), _fileData(1, 2));
        else if (a == 7) (ok,) = _as(_p(), _fileData(2, 1));
        else if (a == 8) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.terminate, (0, "")));
        else if (a == 9) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")));
        else if (a == 10) (ok,) = _resign(JUDGE_A, 0);
        else if (a == 11) ok = _rule(1);
        else if (a == 12) ok = _rule(0);
        else if (a == 13) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        else if (a == 14) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")));
        else if (a == 15) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")));
        else if (a == 16) ok = _settle();
        else if (a == 17) (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        else if (a == 18) ok = _advance();
        else ok = _more(a);
    }

    function _more(uint256 a) internal returns (bool ok) {
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        if (a == 19) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.release, ("", _other(1, h))));
        else if (a == 20) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.release, (_other(0, h), "")));
        else if (a == 21) ok = _move(0);
        else ok = _move(1);
    }

    function _settle() internal returns (bool ok) {
        uint256 exp = vm.getBlockTimestamp();
        bytes memory sg = _other(1, settleHash(0, 30 ether, exp));
        (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.settle, (0, 30 ether, exp, "", sg)));
    }

    /// `advance` never refuses: it counts as done where it changed the seat.
    function _advance() internal returns (bool) {
        if (bn.status().seats < 2) return false;
        uint8 was = inst.seatOf(id, 1).state;
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, 1)), "advance");
        return inst.seatOf(id, 1).state != was;
    }

    /// To the end by the clock and strangers; the paying side gives notice where the term still runs.
    function _finish() internal {
        for (uint256 i = 0; i < 8 && bn.status().phase == 2; i++) {
            if (!bn.status().lastSet) _must(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice at the end");
            vm.warp(vm.getBlockTimestamp() + 45 days);
            MiknahStore.Status memory s = bn.status();
            for (uint64 j = 0; j < s.claims; j++) _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (j)));
            for (uint64 j = 0; j < s.seats; j++) _as(STRANGER, abi.encodeCall(Miknah.advance, (id, j)));
            _as(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        }
        assertEq(bn.status().phase, 3, "the contract ends by the clock");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "a stray is credited");
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (_p(), address(tok))), "and pushed");
        (, uint256 c) = inst.accountOf(JUDGE_A, address(tok));
        if (c != 0) _must(JUDGE_A, abi.encodeCall(Miknah.withdraw, (address(tok), JUDGE_A, JUDGE_A)), "the judge draws");
        assertEq(tok.balanceOf(address(inst)), 0, "nothing stays");
    }

    function _wealth() internal view returns (uint256[3] memory w) {
        w[0] = tok.balanceOf(SERVING) + tok.balanceOf(SERVING_PAYOUT) + tok.balanceOf(vm.addr(NEW_S));
        w[1] = tok.balanceOf(PAYING) + tok.balanceOf(vm.addr(NEW_P));
        w[2] = tok.balanceOf(JUDGE_A);
    }

    function _d(uint256 a, uint256 b) internal pure returns (string memory) {
        return vm.toString((int256(a) - int256(b)) / 1e15);
    }

    function _pair(uint256 k, uint256 a, uint256 b, bool say) internal {
        uint256 snap = vm.snapshotState();
        this.actX(a, b);
        this.finishX();
        if (say) this.sayX(k, a, b);
        vm.revertToStateAndDelete(snap);
    }

    function actX(uint256 a, uint256 b) external {
        okA = _act(a);
        okB = b != ACTS && _act(b);
    }

    function finishX() external {
        _finish();
    }

    function sayX(uint256 k, uint256 a, uint256 b) external view {
        string memory l = string.concat("L,", vm.toString(k), advance_ ? ",1," : ",0,", vm.toString(a), ",", vm.toString(b));
        console2.log(string.concat(l, okA ? ",1" : ",0", okB ? ",1" : ",0", _tail()));
    }

    function _tail() internal view returns (string memory) {
        uint256[3] memory w = _wealth();
        return string.concat(",", _d(w[0], base[0]), ",", _d(w[1], base[1]), ",", _d(w[2], base[2]));
    }

    function stateX(uint256 k) external {
        _state(k);
    }

    function baseX() external {
        uint256 s2 = vm.snapshotState();
        _finish();
        uint256[3] memory w = _wealth();
        vm.revertToState(s2);
        base = w;
    }

    function _matrix(bool adv) internal {
        bool say = vm.envOr("PAIRS", uint256(0)) != 0;
        uint256 every = say ? 1 : 7; // a seventh of the pairs unless the whole table is asked for
        for (uint256 k = 0; k < STATES; k++) {
            uint256 snap = vm.snapshotState();
            advance_ = adv;
            this.stateX(k);
            this.baseX();
            for (uint256 a = 0; a < ACTS; a++) {
                for (uint256 b = 0; b <= ACTS; b++) {
                    if ((a * 24 + b + k) % every == 0) _pair(k, a, b, say);
                }
            }
            vm.revertToStateAndDelete(snap);
        }
    }

    function test_A4_pairs_arrears() public {
        _matrix(false);
    }

    function test_A4_pairs_advance() public {
        _matrix(true);
    }
}
