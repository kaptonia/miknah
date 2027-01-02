// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

/// The ERC-20 surface the standard reads and calls.
interface IERC20 {
    function balanceOf(address who) external view returns (uint256);
    function transfer(address to, uint256 value) external returns (bool);
    function transferFrom(address from, address to, uint256 value) external returns (bool);
    function decimals() external view returns (uint8);
}

/// The Chainlink-shaped feed a quote may name (standard s5).
interface IPriceFeed {
    function decimals() external view returns (uint8);
    function latestRoundData()
        external
        view
        returns (uint80 roundId, int256 answer, uint256 startedAt, uint256 updatedAt, uint80 answeredInRound);
}

/// The panel book's read side as the verifier uses it (MiknahPanelBook.sol).
interface IMiknahPanelBook {
    function count(address root, bytes32 termsHash) external view returns (uint256);
    function panelAt(address root, bytes32 termsHash, uint256 index)
        external
        view
        returns (bytes32 panelHash, bytes32 rosterHash, uint64 expires, uint64 recorded, address router, bytes32 routerHash);
}

/// The logic's registries as an instance, the term module and the verifier read them (standard s1, s2a).
interface IMiknahLogic {
    function take(bytes32 salt, bytes32 offerHash) external;

    function consented(address who, bytes32 digest) external view returns (bool);
    function funds(address key, address fund) external view returns (bool);
    function pull(address key, address fund, address token, uint256 amount) external;
}

// ---------------------------------------------------------------------------
// The typed values of miknah.terms/1 s4.1 and miknah.amendment/1 s3.1
// ---------------------------------------------------------------------------

struct Rung {
    uint16 unpaidBps;
    uint16 noticeBps;
    uint32 periods;
    uint16 escrowBps;
    uint16 prepaidBps;
    uint256 fixed_;
    uint8 feeBearer; // 0 the claimant, 1 the respondent
}

struct ClaimType {
    uint8 claimant; // 0 the serving side, 1 the paying side
    uint32 claimWindow;
    bytes32 classHash;
    uint8 noJudgeRung;
    Rung[] ladder;
}

struct Candidate {
    address judge;
    address guild;
    bytes32 amanahHash;
    bytes32 quoteHash;
}

struct Offer {
    address servingKey;
    address servingPayout;
    address servingFund;
    address payingKey;
    address payingFund;
    address token;
    uint256 fee;
    uint32 period;
    bool inAdvance;
    uint32 dueOffset;
    uint32 depositPeriods;
    int256 depositExtra;
    uint256 bond;
    uint32 notice;
    uint8 servingRowBy;
    uint32 responseWindow;
    uint32 followUpWindow;
    ClaimType[] claimTypes;
    Candidate[] candidates;
    uint256 nonce;
    uint256 expiry;
    bytes32 termsHash;
}

struct ContractTerms {
    Offer offer;
    address payingKey;
    address payingFund;
    uint8 pick;
}

struct Item {
    int256 amount;
    uint8 form; // 0 one-time, 1 on the base period, 2 on a period of its own
    uint32 period;
    uint64 at;
}

struct Amendment {
    bytes32 prev;
    uint32 seq;
    Item[] items;
    uint32 depositPeriods;
    int256 depositExtra;
    uint256 bond;
    uint32 notice;
    bytes32 amendmentHash;
}
