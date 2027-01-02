// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

/// What a token calls at a transfer, where it calls anyone.
interface IA6Hook {
    function touched(address from, address to, uint256 v) external;
}

/// One token in every shape a run asks for. The books it keeps are its own: what it took from whom at whose word, what
/// it gave to whom, what an account lost or gained with no transfer. `moved` is what left the sender for the receiver,
/// before any charge.
contract A6Coin {
    uint8 public constant PLAIN = 0;
    uint8 public constant SILENT = 1; // moves, and answers nothing
    uint8 public constant DENIES = 2; // moves, and answers false
    uint8 public constant REFUSES = 3; // moves nothing, and answers false
    uint8 public constant PRETENDS = 4; // moves nothing, and answers true
    uint8 public constant TAKES = 5; // the receiver has less than was sent
    uint8 public constant CHARGES = 6; // the sender pays a charge beside the sum
    uint8 public constant BLIND = 7; // moves, and answers no balance
    uint8 public constant WORDY = 8; // moves, and answers two words

    uint8 public decimals = 18;
    uint8 public shape;
    uint256 public chargeBps = 137;
    bool public paused;
    IA6Hook public hook;
    mapping(address => uint256) internal has;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public refused; // it pays this address nothing
    mapping(address => bool) public frozen; // it moves nothing out of this address

    mapping(address => mapping(address => uint256)) public moved;
    mapping(address => uint256) public direct; // came in with no pull: a transfer, a mint, a growth
    mapping(address => uint256) public lost; // went with no transfer: a charge, a shrinking
    mapping(address => mapping(address => uint256)) public pulledBy; // from an address, by a spender
    uint256 public pulls;

    function mint(address to, uint256 v) external {
        has[to] += v;
        _tell(direct, to, v);
    }

    /// A balance that moves by itself.
    function shrink(address who, uint256 v) external {
        if (v > has[who]) v = has[who];
        has[who] -= v;
        _tell(lost, who, v);
    }

    /// The token's own tallies count on past one word: a run asks for differences alone.
    function _tell(mapping(address => uint256) storage m, address who, uint256 v) internal {
        unchecked {
            m[who] += v;
        }
    }

    function dress(uint8 shape_) external {
        shape = shape_;
    }

    function charge(uint256 bps) external {
        chargeBps = bps;
    }

    function pause(bool b) external {
        paused = b;
    }

    function refuse(address who, bool b) external {
        refused[who] = b;
    }

    function freeze(address who, bool b) external {
        frozen[who] = b;
    }

    function calls(address h) external {
        hook = IA6Hook(h);
    }

    function count(uint8 d) external {
        decimals = d;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    /// The balance as the token holds it, whatever it answers.
    function held(address who) external view returns (uint256) {
        return has[who];
    }

    function balanceOf(address who) external view returns (uint256) {
        require(shape != BLIND, "no balance");
        return has[who];
    }

    function transfer(address to, uint256 v) external returns (bool) {
        if (_move(msg.sender, to, v)) _tell(direct, to, _arrives(v));
        _answer();
    }

    function transferFrom(address from, address to, uint256 v) external returns (bool) {
        require(allowance[from][msg.sender] >= v, "allowance");
        if (_move(from, to, v)) {
            _tell(pulledBy[from], msg.sender, v);
            unchecked {
                pulls += v;
            }
        }
        _answer();
    }

    function _arrives(uint256 v) internal view returns (uint256) {
        return shape == TAKES ? v - _part(v) : v;
    }

    function _part(uint256 v) internal view returns (uint256) {
        return v / 10000 * chargeBps + 1 > v ? v : v / 10000 * chargeBps + 1;
    }

    function _move(address from, address to, uint256 v) internal returns (bool) {
        require(!paused && !refused[to] && !frozen[from], "refused");
        if (shape == REFUSES || shape == PRETENDS) return false;
        has[from] -= v;
        if (shape == CHARGES) {
            uint256 c = _part(v);
            has[from] -= c;
            _tell(lost, from, c);
        }
        has[to] += _arrives(v);
        _tell(moved[from], to, v);
        if (address(hook) != address(0)) {
            (bool ok,) = address(hook).call(abi.encodeCall(IA6Hook.touched, (from, to, v)));
            ok;
        }
        return true;
    }

    function _answer() internal view {
        uint8 s = shape;
        assembly ("memory-safe") {
            if eq(s, 1) { return(0, 0) }
            mstore(0, iszero(or(eq(s, 2), eq(s, 3))))
            mstore(32, 7)
            if eq(s, 8) { return(0, 64) }
            return(0, 32)
        }
    }
}
