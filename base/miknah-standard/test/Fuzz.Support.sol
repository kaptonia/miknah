// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {MiknahBench} from "../src/MiknahBench.sol";

/// The views of an instance, which the bench module answers (standard s12).
function vw(address inst) pure returns (MiknahBench) {
    return MiknahBench(inst);
}

/// A settlement token whose shape the fuzzer can change at any moment: a fee taken from what the receiver gets,
/// no return value, a `false` that still moves, a receiver that reverts, a receiver that burns every unit of gas
/// it is handed, a balance that changes by itself, a `balanceOf` that fails (always, or now and then), other
/// decimals, and a hook that calls out from inside every transfer (to the instance being served, or another).
/// `moved[from][to]` counts every unit that left `from` for `to`, so that a test reconciles an instance's
/// credits address by address; `realBalance` is the balance whatever `balanceOf` answers.
contract FuzzToken {
    uint8 public decimals = 18;
    uint256 public totalSupply;
    mapping(address => uint256) internal bal;
    uint8 public balMode; // 0 answers, 1 reverts, 2 answers nothing, 3 fails now and then
    address public hookTarget;
    bytes public hookData;
    bool public hookOnlyServed; // the hook fires only inside a transfer that serves its target
    bool internal inHook;
    address public logic; // transferFrom by the logic serves its `to`; transfer serves its sender
    uint256 public hookTried;
    uint256 public hookLanded;
    uint256 public hookReentered; // a hook into the very instance being served that landed
    bytes4 public hookReenteredSel;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => mapping(address => uint256)) public moved;
    uint16 public feeBps;
    uint8 public retMode; // 0 true, 1 nothing, 2 false (and still moves)
    mapping(address => bool) public blocked;
    mapping(address => bool) public hog;
    uint256 internal sink;

    function mint(address to, uint256 v) external {
        totalSupply += v;
        bal[to] += v;
    }

    function realBalance(address who) external view returns (uint256) {
        return bal[who];
    }

    /// Read by `staticcall`: the failing every other call is by the parity of the gas left, with no state.
    function balanceOf(address who) external view returns (uint256) {
        uint8 m = balMode;
        if (m == 3) m = gasleft() % 2 == 0 ? 1 : 0;
        if (m == 1) revert("balanceOf");
        if (m == 2) {
            assembly ("memory-safe") {
                return(0, 0)
            }
        }
        return bal[who];
    }

    function setBalMode(uint8 m) external {
        balMode = m;
    }

    function setDecimals(uint8 d) external {
        decimals = d;
    }

    function setLogic(address l) external {
        logic = l;
    }

    function setHook(address target, bytes calldata data, bool onlyServed) external {
        (hookTarget, hookData, hookOnlyServed) = (target, data, onlyServed);
    }

    /// The balance of `who` changes by itself (a rebase, a seizure).
    function shrink(address who, uint256 v) external {
        if (v > bal[who]) v = bal[who];
        bal[who] -= v;
        totalSupply -= v;
    }

    function setFee(uint16 f) external {
        feeBps = f;
    }

    function setRet(uint8 m) external {
        retMode = m;
    }

    function setBlocked(address a, bool b) external {
        blocked[a] = b;
    }

    function setHog(address a, bool b) external {
        hog[a] = b;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        _move(msg.sender, to, v);
        _hook(msg.sender);
        _ret();
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        uint256 a = allowance[from][msg.sender];
        require(a >= v, "allowance");
        if (a != type(uint256).max) allowance[from][msg.sender] = a - v;
        _move(from, to, v);
        _hook(msg.sender == logic ? to : msg.sender);
        _ret();
    }

    /// From inside the transfer: the hook's call, with half the gas left, its success counted; a success on the
    /// instance the transfer serves is a reentry.
    function _hook(address served) internal {
        address t = hookTarget;
        if (t == address(0) || inHook || (hookOnlyServed && t != served)) return;
        inHook = true;
        hookTried++;
        (bool ok,) = t.call{gas: gasleft() / 2}(hookData);
        if (ok) {
            hookLanded++;
            if (t == served) {
                hookReentered++;
                hookReenteredSel = bytes4(hookData);
            }
        }
        inHook = false;
    }

    function _move(address from, address to, uint256 v) internal {
        require(!blocked[to], "blocked");
        if (hog[to]) {
            // handed more than a block holds, the call would run out of the block's gas: it fails at once
            if (gasleft() > 40_000_000) revert("hog");
            while (gasleft() > 0) sink++;
        }
        require(bal[from] >= v, "balance");
        bal[from] -= v;
        uint256 f = (v * feeBps) / 10000;
        bal[to] += v - f;
        totalSupply -= f;
        moved[from][to] += v;
    }

    function _ret() internal view {
        uint8 m = retMode;
        assembly ("memory-safe") {
            if eq(m, 1) { return(0, 0) }
            if eq(m, 2) {
                mstore(0, 0)
                return(0, 32)
            }
            mstore(0, 1)
            return(0, 32)
        }
    }
}

/// A router whose answer the fuzzer sets: an index, a revert, two words, a gas burn, an index from the seed that
/// may fall one past the members, an index outside them, or the index set after burning its gas. Its code is one, so its code hash is the one frozen.
contract ProgRouter is IGaleedRouter {
    uint8 public mode;
    uint256 public idx;

    function set(uint8 m, uint256 i) external {
        (mode, idx) = (m, i);
    }

    function route(RouteView calldata v) external view returns (uint256) {
        uint8 m = mode;
        if (m == 0) return idx;
        if (m == 1) revert("router");
        if (m == 2) {
            assembly ("memory-safe") {
                mstore(0, 1)
                mstore(32, 2)
                return(0, 64)
            }
        }
        if (m == 3) {
            uint256 x;
            while (gasleft() > 2000) x++;
            return x % (v.members.length + 1);
        }
        if (m == 4) return uint256(keccak256(abi.encode(v.seed, v.seat))) % (v.members.length + 1);
        if (m == 7) {
            // every unit of its gas burned, then the index set
            uint256 i = idx;
            uint256 y;
            while (gasleft() > 2000) y++;
            return i;
        }
        if (m == 5) {
            // the first member no seat holds, parties not excluded (a plain guild router)
            for (uint256 i = 0; i < v.members.length; i++) {
                bool taken;
                for (uint256 k = 0; k < v.seated.length; k++) if (v.seated[k] == v.members[i]) taken = true;
                if (!taken) return i;
            }
            revert("none");
        }
        return type(uint256).max;
    }
}

/// A Chainlink-shaped feed.
contract FuzzFeed {
    int256 public answer;
    uint8 public decimals;
    uint256 public updatedAt;

    function set(int256 a, uint8 d, uint256 u) external {
        (answer, decimals, updatedAt) = (a, d, u);
    }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (1, answer, updatedAt, updatedAt, 1);
    }
}
