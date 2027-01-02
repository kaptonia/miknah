// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, Rung} from "../src/interfaces.sol";

/// SEC, round A5: a settlement both sides signed when a claim was filed, landed after the claim's dues were brought
/// down by any mixture of the other ways. The figure executed is what the code's own words say on every such
/// state; how often the two sides' figure is passed is counted.
contract SECa5Word is SECa5Kit {
    uint256 internal rnd;
    uint256 internal agreed;
    uint256 internal demand;
    uint256 internal bps;
    uint256 internal had;
    uint256 internal lands;
    uint256 internal passes; // landings after which the two sides' figure was passed
    uint256 internal ways; // a bit for each way walked

    function setUp() public {
        _kit();
        (cfg.depositPeriods, cfg.depositExtra) = (6, 4000 ether);
    }

    function _r(uint256 n) internal returns (uint256) {
        rnd = uint256(keccak256(abi.encode(rnd, "word")));
        return rnd % n;
    }

    function _begin(uint256 seed) internal {
        rnd = seed;
        bps = _r(3) == 0 ? 5000 : 10000;
        ClaimType[] memory cts = new ClaimType[](2);
        cts[0] = _type(
            0, "the claim", 1,
            _two(rung(uint16(bps), uint16(_r(2) * 10000), uint32(_r(3)), 0, 0, _r(1500 ether), 1))
        );
        cts[1] = _type(0, "the dues alone", 1, _two(rung(10000, 0, 0, 0, 0, 0, 1)));
        _open(cts);
        _wait(_r(5 * uint256(PERIOD)));
        _file(0, 0, 1);
        _file(0, 1, 1);
        demand = bn.claimOf(0).demand;
        agreed = 1 + _r(demand);
        had = _servingHas();
    }

    /// One of the ways the dues come in, or go, other than by claim 0.
    function _way() internal {
        uint256 k = _r(8);
        bool ok = true;
        if (k == 0) {
            (ok,) = _as(PAYING, abi.encodeCall(MiknahTerm.pay, (bn.status().settled)));
        } else if (k == 1) {
            (ok,) = _as(PAYING, abi.encodeCall(MiknahTerm.respondPay, (1, "")));
        } else if (k == 2) {
            (ok,) = _as(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)));
        } else if (k == 3) {
            (ok,) = _as(SERVING, _settleData(0, 1, _r(200 ether), FOREVER));
        } else if (k == 4) {
            (ok,) = _as(JUDGE_A, abi.encodeCall(Miknah.resign, (id, 0, sha256(RESIGNATION), RESIGNATION)));
        } else if (k == 5) {
            (ok,) = _as(PAYING, abi.encodeCall(MiknahTerm.contest, (uint64(_r(2)), "")));
            if (ok) _as(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")));
        } else if (k == 6) {
            _wait(_r(9 days));
        } else {
            (ok,) = _as(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))));
        }
        if (ok) ways |= 1 << k;
    }

    function _min(uint256 a, uint256 b) internal pure returns (uint256) {
        return a < b ? a : b;
    }

    /// The figure `settle` executes on the state found: the agreed one, no more than the rung comes to (s8).
    function _executes(uint256 left) internal view virtual returns (uint256) {
        return _min(agreed, left);
    }

    function _land() internal {
        if (bn.claimOf(0).step > 3) return;
        // the overdue dues first, where no judge is left, by a call that does nothing else
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))), "sweep");
        uint256 left = _measure(0, 1);
        uint256 want = _min(_executes(left), bn.escrow().deposit);
        uint256 b = _servingHas();
        _must(SERVING, _settleData(0, 0, agreed, FOREVER), "settle");
        assertEq(_servingHas() - b, want, "the figure");
        lands++;
        // what the serving side was paid on the claim's own money: its share of the dues that came in since the
        // word (nothing else was paid it), and the figure
        uint256 share = ((b - had) * bps) / 10000;
        if (share != 0 && want != 0 && share + want > agreed) passes++;
        assertLe(share + want, demand, "never past the demand");
        _checked(share, want);
        _solvent();
    }

    /// Left open for the tree that carries the repair.
    function _checked(uint256 share, uint256 want) internal virtual {}

    function _play(uint256 seed) internal {
        _begin(seed);
        uint256 n = _r(7);
        for (uint256 i = 0; i < n; i++) _way();
        _land();
    }

    function testFuzz_a5_theWordOnAnyState(uint256 seed) public {
        _play(seed);
    }

    function test_a5_howOftenTheAgreedFigureIsPassed() public {
        (uint256 l, uint256 p, uint256 w) = (0, 0, 0);
        for (uint256 i = 0; i < 200; i++) {
            uint256 snap = vm.snapshotState();
            _play(uint256(keccak256(abi.encode("word", i))));
            (uint256 a, uint256 b, uint256 c) = (lands, passes, ways);
            vm.revertToStateAndDelete(snap);
            (l, p, w) = (l + a, p + b, w | c);
        }
        emit log_named_uint("landed in two hundred plays", l);
        emit log_named_uint("took more than the agreed figure in all", p);
        assertGt(l, 100);
        assertEq(w, 255, "every way walked");
        _count(l, p);
    }

    function _count(uint256, uint256 p) internal virtual {
        assertGt(p, 0, "the bytes audited");
    }
}
