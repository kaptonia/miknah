// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {A5Books} from "./FUZZ.a5.books.t.sol";

/// The books of `A5Books`, with one word more: after the end a sweep credits what lies beyond the parts, which on a token
/// that shrinks by itself is less than what was sent past them.
contract A6Books is A5Books {
    function gone(uint256 v) external {
        got[1] += v;
        strays -= v;
    }
}
