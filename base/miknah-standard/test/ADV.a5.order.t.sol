// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {AdvA5Kit} from "./ADV.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A5, script 5: two acts, and three, in one block in every order, on fourteen states under both
/// ways of payment. The rung filed carries the unpaid dues and the notice; the settlements (150 on the serving
/// side's claim, 40 on the paying side's) and the two rival links were signed at the opening and wait in a drawer.
/// Every run is taken to its end by strangers and the clock and held against the papers. `ORDER=1` prints
/// the lines (`ORDER_K` one state, `ORDER_FROM` and `ORDER_TO` a range of the first act).
contract AdvA5Order is AdvA5Kit {
    uint256 internal constant ACTS = 24;
    uint256 internal constant STATES = 14;
    bool internal arrears_;
    bytes internal raise;
    bytes internal lower;
    bytes internal paper0;
    bytes internal paper1;
    uint256 internal mask;
    int256[3] internal base;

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
        c[1] = rung(0, 0, 0, 0, arrears_ ? 0 : 10000, 60 ether, 1);
        cts[2] = ClaimType(1, 8 days, keccak256("prepaid"), 1, c);
    }

    function _links(bool up) internal {
        if (up) {
            _newLink(3, 0, 300 ether, 3);
            _item(300 ether, 1, 0, 0);
            _item(7 ether, 0, 0, 0);
        } else {
            _newLink(3, 0, 20 ether, 1);
            _item(-90 ether, 1, 0, 0);
            _item(12 ether, 2, 25 days, 0);
        }
    }

    function _settlePaper(uint64 c, uint256 v) internal view returns (bytes memory) {
        bytes32 h = settleHash(c, v, type(uint256).max);
        return abi.encodeCall(MiknahTerm.settle, (c, v, type(uint256).max, _word(0, h), _word(1, h)));
    }

    function _open() internal {
        fundBoth();
        Q memory q = defaultQuote(true);
        (q.feeMin, q.feeMax, q.premiumBps) = (10 ether, 10 ether, 1000);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (t.offer.period, t.offer.dueOffset, t.offer.inAdvance) = (10 days, 2 days, !arrears_);
        (t.offer.bond, t.offer.depositPeriods, t.offer.notice) = (200 ether, 5, 2);
        t.offer.claimTypes = _claimTypes();
        _papers(t, q);
        _count0();
        _begin(t, quote);
        _links(true);
        raise = _linkData();
        _links(false);
        lower = _linkData();
        (paper0, paper1) = (_settlePaper(0, 150 ether), _settlePaper(1, 40 ether));
    }

    function _pay() internal {
        _must(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)), "pay");
    }

    function _to(uint256 n, uint256 past) internal {
        vm.warp(uint256(bn.status().t0) + n * P_ + past);
    }

    /// 0 mid period 2, all paid; 1 period 3's first second, periods 2 and (in arrears) nothing after; 2 three days
    /// on; 3 rung 2 filed; 4 contested; 5 followed up; 6 the response window's last second; 7 the next; 8 the ruling
    /// window's last second; 12 the next; 9 the judge gone from the claim followed up; 13 the same past every due
    /// second; 10 notice given, all paid, the last second; 11 as 5 with the paying side's prepaid claim answered too.
    function _state(uint256 k) internal {
        _open();
        _pay();
        _to(1, 0);
        _pay();
        if (k == 0) {
            _to(2, 0);
            _pay();
            _to(2, 4 days);
        } else if (k == 10) {
            _must(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")), "notice");
            _to(2, 0);
            _pay();
            _to(3, 0);
            _pay();
            vm.warp(uint256(bn.status().tStop) - 1);
        } else {
            _to(3, k == 1 ? 0 : 3 days);
            if (k > 2) _claimed(k);
        }
    }

    function _claimed(uint256 k) internal {
        _must(_s(), _fileData(0, 2), "file");
        if (k == 6 || k == 7) vm.warp(bn.claimOf(0).respondBy + (k - 6));
        if (k == 3 || k == 6 || k == 7) return;
        _must(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")), "contest");
        if (k == 4) return;
        _must(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")), "follow up");
        if (k == 8 || k == 12) vm.warp(inst.seatOf(id, 1).windowEnd + (k == 12 ? 1 : 0));
        if (k == 9 || k == 13) {
            (bool ok,) = _resign(JUDGE_A, 0);
            require(ok, "resign");
            if (k == 13) vm.warp(vm.getBlockTimestamp() + 9 days);
        }
        if (k == 11) {
            _must(_p(), _fileData(2, 1), "file");
            _must(_s(), abi.encodeCall(MiknahTerm.contest, (1, "")), "contest");
            _must(_p(), abi.encodeCall(MiknahTerm.followUp, (1, "")), "follow up");
        }
    }

    function _act(uint256 a) internal returns (bool ok) {
        if (a == 0) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        else if (a == 1) ok = _creditBy(STRANGER);
        else if (a == 2 || a == 3) ok = _landLink(a == 2);
        else if (a == 4 || a == 5) (ok,) = _as(_s(), _fileData(0, uint8(a - 3)));
        else if (a == 6) (ok,) = _as(_p(), _fileData(1, 2));
        else if (a == 7) (ok,) = _as(_p(), _fileData(2, 1));
        else if (a == 8) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.terminate, (0, "")));
        else if (a == 9) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.terminate, (1, "")));
        else if (a == 10) (ok,) = _resign(JUDGE_A, 0);
        else if (a == 11) ok = bn.status().claims != 0 && _ruleOn(JUDGE_A, 1, bn.claimOf(0).rung);
        else if (a == 12) ok = _ruleOn(JUDGE_A, 1, 0);
        else if (a == 13) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        else if (a == 14) (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.contest, (0, "")));
        else if (a == 15) (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.followUp, (0, "")));
        else ok = _more(a);
    }

    function _landLink(bool up) internal returns (bool ok) {
        (ok,) = _as(STRANGER, up ? raise : lower);
        if (!ok) return false;
        _links(up);
        _linkLanded();
    }

    function _more(uint256 a) internal returns (bool ok) {
        bytes32 h = keccak256(abi.encode(keccak256("Release()")));
        if (a == 16) {
            (ok,) = _as(_s(), paper0);
            if (ok) settledFor[0] = 150 ether;
        } else if (a == 17) {
            (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        } else if (a == 18) {
            ok = _advance();
        } else if (a == 19) {
            (ok,) = _as(_s(), abi.encodeCall(MiknahTerm.release, ("", _word(1, h))));
        } else if (a == 20) {
            (ok,) = _as(_p(), abi.encodeCall(MiknahTerm.release, (_word(0, h), "")));
        } else if (a == 21) {
            ok = _move(0);
        } else if (a == 22) {
            ok = _move(1);
        } else {
            (ok,) = _as(_p(), paper1);
            if (ok) settledFor[1] = 40 ether;
        }
    }

    /// `advance` never refuses: it counts as done where it changed the seat.
    function _advance() internal returns (bool) {
        if (bn.status().seats < 2) return false;
        uint8 was = inst.seatOf(id, 1).state;
        _must(STRANGER, abi.encodeCall(Miknah.advance, (id, 1)), "advance");
        return inst.seatOf(id, 1).state != was;
    }

    // ---- the runs ----

    function _run(uint256 k, uint256 a, uint256 b, uint256 c, bool say) internal {
        uint256 snap = vm.snapshotState();
        this.runX(a, b, c);
        if (say) this.sayX(k, a, b, c);
        vm.revertToStateAndDelete(snap);
    }

    function runX(uint256 a, uint256 b, uint256 c) external {
        uint256 m = _act(a) ? 1 : 0;
        if (b < ACTS && _act(b)) m |= 2;
        if (c < ACTS && _act(c)) m |= 4;
        mask = m;
        if (bn.status().phase == 2) _finish();
        else _drain();
        _audit();
    }

    function sayX(uint256 k, uint256 a, uint256 b, uint256 c) external view {
        string memory l = string.concat("L,", vm.toString(k), arrears_ ? ",0," : ",1,", vm.toString(a), ",", vm.toString(b));
        l = string.concat(l, ",", vm.toString(c), ",", vm.toString(mask), ",", _d(_wealthS(), s0, 0));
        console2.log(string.concat(l, ",", _d(_wealthP(), p0, 1), ",", _d(_wealthJ(), j0, 2)));
    }

    function _d(uint256 a, uint256 b, uint256 i) internal view returns (string memory) {
        return vm.toString((int256(a) - int256(b) - base[i]) / 1e15);
    }

    function stateX(uint256 k) external {
        _state(k);
    }

    function baseX() external returns (int256[3] memory w) {
        if (bn.status().phase == 2) _finish();
        else _drain();
        _audit();
        w = [int256(_wealthS()) - int256(s0), int256(_wealthP()) - int256(p0), int256(_wealthJ()) - int256(j0)];
    }

    function _table(uint256 k, bool arr, bool three) internal {
        bool say = vm.envOr("ORDER", uint256(0)) != 0;
        uint256 every = say ? 1 : (three ? 211 : 11); // a part of the table unless the whole of it is asked for
        arrears_ = arr;
        this.stateX(k);
        uint256 snap = vm.snapshotState();
        int256[3] memory w = this.baseX();
        vm.revertToState(snap);
        base = w;
        uint256 to = say ? vm.envOr("ORDER_TO", ACTS) : ACTS;
        for (uint256 a = say ? vm.envOr("ORDER_FROM", uint256(0)) : 0; a < to; a++) {
            for (uint256 b = 0; b <= ACTS; b++) {
                if (!three && (a * 25 + b + k) % every == 0) _run(k, a, b, ACTS, say);
                for (uint256 c = 0; three && c < ACTS && b < ACTS; c++) {
                    if (a != b && b != c && a != c && (a * 625 + b * 25 + c + k) % every == 0) _run(k, a, b, c, say);
                }
            }
        }
    }

    function twoX(uint8 k, bool arr) external {
        _table(k, arr, false);
    }

    function threeX(uint8 k, bool arr) external {
        _table(k, arr, true);
    }

    function _tables(bool arr, bool three) internal {
        uint256 only = vm.envOr("ORDER_K", STATES); // the whole table is asked for a state at a time
        for (uint8 k = 0; k < STATES; k++) {
            if (only < STATES && k != only) continue;
            if (three && k != 3 && k != 5 && k != 8 && k != 9 && k != 11 && k != 2) continue;
            uint256 snap = vm.snapshotState();
            if (three) this.threeX(k, arr);
            else this.twoX(k, arr);
            vm.revertToStateAndDelete(snap);
        }
    }

    function test_A5_order_pairs_arrears() public {
        _tables(true, false);
    }

    function test_A5_order_pairs_advance() public {
        _tables(false, false);
    }

    function test_A5_order_triples_arrears() public {
        _tables(true, true);
    }

    function test_A5_order_triples_advance() public {
        _tables(false, true);
    }
}
