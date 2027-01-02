// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {MiknahStore} from "../src/MiknahStore.sol";

/// ADV seat, round A3: the dues of a range read from the sums kept with each step are what a walk over the steps
/// answers (the way the bytes before this fix read them), saturation included.
contract DuesBothWays is MiknahStore {
    function push(uint64 from, uint256 d) external {
        if (_steps.length != 0) {
            (uint256 lo, uint256 hi) = _baseBefore(from);
            _sums.push(Sum({lo: lo, hi: uint64(hi)}));
        }
        _steps.push(Step({from: from, dues: d}));
    }

    function ranged(uint256 a, uint256 b) external view returns (uint256) {
        return _duesOf(a, b);
    }

    /// The walk the earlier bytes made.
    function walked(uint256 a, uint256 b) external view returns (uint256 sum) {
        if (b < a) return 0;
        uint256 n = a;
        uint256 i = 0;
        uint256 len = _steps.length;
        while (i + 1 < len && _steps[i + 1].from <= a) i++;
        while (n <= b) {
            uint256 until = b;
            if (i + 1 < len && _steps[i + 1].from - 1 < until) until = _steps[i + 1].from - 1;
            sum = _addSat(sum, _mulSat(_steps[i].dues, until - n + 1));
            n = until + 1;
            i++;
        }
    }
}

contract AdvA3Fix is Test {
    function testFuzz_fix_theSumsAreTheWalk(uint256 seed) public {
        DuesBothWays x = new DuesBothWays();
        uint256 m = 1 + seed % 12;
        uint256 from = 0;
        for (uint256 i = 0; i < m; i++) {
            uint256 h = uint256(keccak256(abi.encode(seed, i)));
            // small dues, dues whose sum passes 2^256, and the largest word there is
            uint256 d = h % 3 == 0 ? h >> 200 : h % 3 == 1 ? h : type(uint256).max - (h >> 250);
            x.push(uint64(from), d);
            from += 1 + (h >> 8) % (h % 5 == 0 ? type(uint32).max : 9);
        }
        for (uint256 k = 0; k < 40; k++) {
            uint256 h = uint256(keccak256(abi.encode(seed, "r", k)));
            uint256 a = h % (k % 2 == 0 ? 40 : from + 40);
            uint256 b = a + (h >> 128) % (k % 3 == 0 ? 3 : from + 40);
            assertEq(x.ranged(a, b), x.walked(a, b));
        }
        assertEq(x.ranged(0, type(uint64).max), x.walked(0, type(uint64).max));
        assertEq(x.ranged(type(uint64).max, type(uint64).max), x.walked(type(uint64).max, type(uint64).max));
    }
}
