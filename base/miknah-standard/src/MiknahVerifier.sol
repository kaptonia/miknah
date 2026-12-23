// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

import {IGaleedSuccessionBook, IGaleedRouter, RouteView} from "./IGaleedVenue.sol";
import {
    IERC20, IPriceFeed, IMiknahPanelBook, IMiknahLogic, Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment
} from "./interfaces.sol";

/// The standard's verifier (docs/miknah-standard-v1.md, s1): the pure and
/// view halves of `init`, of `register`, of the guild track's read of the
/// panel book and of the draw, and of every consent, kept out of the logic so
/// the logic stays under EIP-170. Stateless, no owner, no balance; deployed
/// once per chain through the public CREATE2 deployer under the salt
/// keccak256("miknah/1/verify") and designated by code: the logic and the
/// term module derive this address and check `extcodehash` before every call.
/// What it computes is miknah.terms/1 (the guards of s2, the quote of s3, the
/// typed data of s4, the slot of s5, the escrow of s6) and miknah.amendment/1
/// (s3, s5) restated over calldata, the pricing of standard s5, and the panel
/// and the draw of standard s4.
contract MiknahVerifier {
    /// The family's succession book (standard s9).
    address internal constant SUCCESSION_BOOK = 0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c;
    /// The gas each read the pricing makes is handed: a read that runs out is a read that did not answer.
    uint256 internal constant READ_GAS = 200_000;
    uint256 internal constant SECP_N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141;
    uint256 internal constant SECP_HALF_N = SECP_N >> 1;
    address internal constant DEPLOYER = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    bytes10 internal constant INIT_PREFIX = 0x3d602d80600a3d3981f3;
    uint256 internal constant MAX = type(uint256).max;
    uint256 internal constant INT53 = 9007199254740991;

    // terms/1 s4.1, amendment/1 s3.1
    bytes internal constant S_RUNG =
        "Rung(uint16 unpaidBps,uint16 noticeBps,uint32 periods,uint16 escrowBps,uint16 prepaidBps,uint256 fixed,uint8 feeBearer)";
    bytes internal constant S_CLAIM =
        "ClaimType(uint8 claimant,uint32 claimWindow,bytes32 classHash,uint8 noJudgeRung,Rung[] ladder)";
    bytes internal constant S_CANDIDATE = "Candidate(address judge,address guild,bytes32 amanahHash,bytes32 quoteHash)";
    bytes internal constant S_OFFER =
        "Offer(address servingKey,address servingPayout,address servingFund,address payingKey,address payingFund,address token,uint256 fee,uint32 period,bool inAdvance,uint32 dueOffset,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,uint8 servingRowBy,uint32 responseWindow,uint32 followUpWindow,ClaimType[] claimTypes,Candidate[] candidates,uint256 nonce,uint256 expiry,bytes32 termsHash)";
    bytes internal constant S_CONTRACT = "ContractTerms(Offer offer,address payingKey,address payingFund,uint8 pick)";
    bytes internal constant S_ITEM = "Item(int256 amount,uint8 form,uint32 period,uint64 at)";
    bytes internal constant S_AMENDMENT =
        "Amendment(bytes32 prev,uint32 seq,Item[] items,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,bytes32 amendmentHash)";
    bytes32 internal constant TH_DOMAIN =
        keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)");

    error WrongAddress();
    error BadServingSig();
    error BadPayingSig();
    error PanelBookMissing();
    error NoPanel();
    error PanelMismatch();
    error PanelWord();
    error NoMembers();
    error DrawPending();
    error BadAmendment(uint8 guard);

    // ------------------------------------------------------------------
    // typed data
    // ------------------------------------------------------------------

    function _hashRung(Rung calldata r) internal pure returns (bytes32) {
        return keccak256(
            abi.encode(
                keccak256(S_RUNG),
                uint256(r.unpaidBps),
                uint256(r.noticeBps),
                uint256(r.periods),
                uint256(r.escrowBps),
                uint256(r.prepaidBps),
                r.fixed_,
                uint256(r.feeBearer)
            )
        );
    }

    function _hashClaimType(ClaimType calldata c) internal pure returns (bytes32) {
        bytes32[] memory rungs = new bytes32[](c.ladder.length);
        for (uint256 i = 0; i < rungs.length; i++) {
            rungs[i] = _hashRung(c.ladder[i]);
        }
        return keccak256(
            abi.encode(
                keccak256(abi.encodePacked(S_CLAIM, S_RUNG)),
                uint256(c.claimant),
                uint256(c.claimWindow),
                c.classHash,
                uint256(c.noJudgeRung),
                keccak256(abi.encodePacked(rungs))
            )
        );
    }

    /// terms/1 s4.1: hashStruct(Offer).
    function hashOffer(Offer calldata o) public pure returns (bytes32) {
        bytes32[] memory cts = new bytes32[](o.claimTypes.length);
        for (uint256 i = 0; i < cts.length; i++) {
            cts[i] = _hashClaimType(o.claimTypes[i]);
        }
        bytes32[] memory cds = new bytes32[](o.candidates.length);
        for (uint256 i = 0; i < cds.length; i++) {
            Candidate calldata c = o.candidates[i];
            cds[i] = keccak256(abi.encode(keccak256(S_CANDIDATE), c.judge, c.guild, c.amanahHash, c.quoteHash));
        }
        bytes memory head = abi.encode(
            keccak256(abi.encodePacked(S_OFFER, S_CANDIDATE, S_CLAIM, S_RUNG)),
            o.servingKey,
            o.servingPayout,
            o.servingFund,
            o.payingKey,
            o.payingFund,
            o.token,
            o.fee,
            uint256(o.period),
            o.inAdvance ? uint256(1) : uint256(0),
            uint256(o.dueOffset)
        );
        bytes memory mid = abi.encode(
            uint256(o.depositPeriods),
            o.depositExtra,
            o.bond,
            uint256(o.notice),
            uint256(o.servingRowBy),
            uint256(o.responseWindow),
            uint256(o.followUpWindow)
        );
        bytes memory tail =
            abi.encode(keccak256(abi.encodePacked(cts)), keccak256(abi.encodePacked(cds)), o.nonce, o.expiry, o.termsHash);
        return keccak256(abi.encodePacked(head, mid, tail));
    }

    /// terms/1 s4.3: contractId = hashStruct(ContractTerms), and the offer's struct hash.
    function contractId(ContractTerms calldata t) public pure returns (bytes32 id, bytes32 offerHash) {
        offerHash = hashOffer(t.offer);
        id = keccak256(
            abi.encode(
                keccak256(abi.encodePacked(S_CONTRACT, S_CANDIDATE, S_CLAIM, S_OFFER, S_RUNG)),
                offerHash,
                t.payingKey,
                t.payingFund,
                uint256(t.pick)
            )
        );
    }

    /// amendment/1 s3.1: hashStruct(Amendment).
    function hashAmendment(Amendment calldata a) public pure returns (bytes32) {
        bytes32[] memory items = new bytes32[](a.items.length);
        for (uint256 i = 0; i < items.length; i++) {
            Item calldata it = a.items[i];
            items[i] = keccak256(abi.encode(keccak256(S_ITEM), it.amount, uint256(it.form), uint256(it.period), uint256(it.at)));
        }
        return keccak256(
            abi.encode(
                keccak256(abi.encodePacked(S_AMENDMENT, S_ITEM)),
                a.prev,
                uint256(a.seq),
                keccak256(abi.encodePacked(items)),
                uint256(a.depositPeriods),
                a.depositExtra,
                a.bond,
                uint256(a.notice),
                a.amendmentHash
            )
        );
    }

    /// terms/1 s4.1: the digest under the domain {MIKNAH, 1, chainid, verifying}.
    function digest(address verifying, bytes32 structHash) public view returns (bytes32) {
        bytes32 domain = keccak256(abi.encode(TH_DOMAIN, keccak256("MIKNAH"), keccak256("1"), block.chainid, verifying));
        return keccak256(abi.encodePacked(hex"1901", domain, structHash));
    }

    /// Standard s1: the address the public deployer gives the proxy initcode (INIT_PREFIX and the account's own
    /// runtime) under `salt`.
    function _instanceOf(bytes32 salt, address account) internal view returns (address) {
        return address(
            uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(abi.encodePacked(INIT_PREFIX, account.code))))))
        );
    }

    // ------------------------------------------------------------------
    // init (standard s5)
    // ------------------------------------------------------------------

    /// What `check` hands back to `init`. Nothing here reverts on the contract's account but the address proof:
    /// the logic reads every fault in `init`'s own order.
    struct Checked {
        bytes32 id; // contractId, the salt and the caseId
        bytes32 offerHash;
        uint8 fault; // the first terms guard that fails, 0 for none
        bool quoteBad;
        uint256[14] q; // the picked quote's words (terms/1 s3.1)
        // the fee's four amounts in the settlement token (standard s5), and the two prices used
        uint256 feeFixed;
        uint256 feeMin;
        uint256 feeMax;
        uint256 cap;
        uint256 priceToken;
        uint256 priceUnit;
        uint64 rateAt;
        bool stale;
        bool overflow;
        // the head's escrow (terms/1 s6.2, priced)
        uint256 deposit;
        uint256 reserve;
        uint256 lf;
        bool servingUnbound;
        bool payingUnbound;
        bool judgeParty; // the picked named judge and a party stand under one record of the succession book
    }

    /// `init`'s calldata after the selector, forwarded as is; the caller is the instance.
    function check(
        ContractTerms calldata t,
        bytes calldata quote,
        bytes calldata,
        bytes calldata,
        address[] calldata,
        bytes32[] calldata
    ) external view returns (Checked memory c) {
        (c.id, c.offerHash) = contractId(t);
        if (msg.sender != _instanceOf(c.id, msg.sender)) revert WrongAddress();
        c.fault = _termsFault(t);
        if (c.fault != 0) return c;
        Offer calldata o = t.offer;
        Candidate calldata pk = o.candidates[t.pick];
        // s4: no party judges its own contract, by the record and not by the address written
        if (pk.judge != address(0)) {
            address j = _cur(pk.judge);
            c.judgeParty = j == _cur(o.servingKey) || j == _cur(t.payingKey);
        }
        (c.quoteBad, c.q) = _decodeQuote(quote);
        if (c.quoteBad || keccak256(quote) != pk.quoteHash || address(uint160(c.q[0])) != o.token) {
            c.quoteBad = true;
            return c;
        }
        _price(c, o.token);
        if (c.stale || c.overflow) return c;
        // terms/1 s6.2 with the fee priced
        uint256 part = uint256(o.depositPeriods) * o.fee; // bounded by the deposit rule (guard 6)
        c.deposit = o.depositExtra >= 0 ? part + uint256(o.depositExtra) : part - _abs(o.depositExtra);
        bool ok;
        (c.reserve, ok) = _mulDiv(part, c.q[1], 10000);
        (c.lf, ok) = fee(c.feeFixed, c.q[7], c.feeMin, c.feeMax, c.deposit > o.bond ? c.deposit : o.bond);
        if (!ok) c.overflow = true;
        // dueOf and the two totals inside 2^256 - 1
        (uint256 prem,) = _mulDiv(o.fee, c.q[1], 10000);
        if (o.fee > MAX - prem) c.overflow = true;
        uint256 rows = o.servingRowBy == 0 ? 2 : 1;
        if (!c.overflow) {
            if (c.lf > (MAX - c.deposit) / rows || c.reserve > MAX - c.deposit - rows * c.lf) c.overflow = true;
            if (o.servingRowBy == 1 && c.lf > MAX - o.bond) c.overflow = true;
        }
        IMiknahLogic logic = IMiknahLogic(_logicOf(msg.sender));
        c.servingUnbound = o.servingFund != o.servingKey && !logic.funds(o.servingKey, o.servingFund);
        c.payingUnbound = t.payingFund != t.payingKey && !logic.funds(t.payingKey, t.payingFund);
    }

    /// The logic an instance's proxy code names (standard s1): bytes 10 to 30 of the runtime.
    function _logicOf(address instance) internal view returns (address logic) {
        bytes memory code = instance.code;
        assembly ("memory-safe") {
            logic := shr(96, mload(add(code, 42)))
        }
    }

    function _abs(int256 x) internal pure returns (uint256) {
        unchecked {
            return x >= 0 ? uint256(x) : uint256(-(x + 1)) + 1;
        }
    }

    /// The guards of standard s5 over the contract's terms: every rule of terms/1 s2.3 to s2.5 and s4.3 a struct
    /// can break. The first that fails names itself, 0 for none.
    function _termsFault(ContractTerms calldata t) internal pure returns (uint8) {
        Offer calldata o = t.offer;
        if (o.servingKey == address(0) || t.payingKey == address(0) || o.servingKey == t.payingKey) return 1;
        // an offer names its paying side whole or not at all, and a named offer is taken by that side (terms/1 s2.3, s4.3)
        if ((o.payingKey == address(0)) != (o.payingFund == address(0))) return 2;
        if (o.payingKey != address(0) && (o.payingKey != t.payingKey || o.payingFund != t.payingFund)) return 2;
        if (o.servingPayout == address(0) || o.servingFund == address(0) || t.payingFund == address(0)) return 3;
        if (o.token == address(0)) return 4;
        if (o.fee == 0 || o.period == 0 || o.notice == 0 || o.servingRowBy > 1) return 5;
        // the deposit rule
        if (o.depositPeriods != 0 && o.fee > MAX / o.depositPeriods) return 6;
        {
            uint256 part = uint256(o.depositPeriods) * o.fee;
            if (o.depositExtra >= 0) {
                if (uint256(o.depositExtra) > MAX - part || part + uint256(o.depositExtra) < o.fee) return 6;
            } else {
                uint256 e = _abs(o.depositExtra);
                if (e > part || part - e < o.fee) return 6;
            }
        }
        if (o.inAdvance && o.bond == 0) return 7;
        uint256 n = o.claimTypes.length;
        if (n == 0 || n > 16) return 8;
        for (uint256 i = 0; i < n; i++) {
            ClaimType calldata c = o.claimTypes[i];
            uint256 m = c.ladder.length;
            if (c.claimant > 1 || c.classHash == bytes32(0) || m < 2 || m > 16 || c.noJudgeRung >= m) return 9;
            for (uint256 j = 0; j < m; j++) {
                Rung calldata r = c.ladder[j];
                if (r.unpaidBps > 10000 || r.noticeBps > 10000 || r.escrowBps > 10000 || r.prepaidBps > 10000 || r.feeBearer > 1) {
                    return 10;
                }
                // the side rule
                if (c.claimant != 0 && (r.unpaidBps != 0 || r.noticeBps != 0)) return 11;
                if (r.prepaidBps != 0 && !(c.claimant == 1 && o.inAdvance)) return 11;
                bool empty = r.unpaidBps == 0 && r.noticeBps == 0 && r.periods == 0 && r.escrowBps == 0 && r.prepaidBps == 0
                    && r.fixed_ == 0;
                if (empty != (j == 0)) return 12;
            }
            for (uint256 k = 0; k < i; k++) {
                if (o.claimTypes[k].classHash == c.classHash) return 13;
            }
        }
        n = o.candidates.length;
        if (n == 0 || n > 32) return 14;
        for (uint256 i = 0; i < n; i++) {
            Candidate calldata c = o.candidates[i];
            if ((c.judge == address(0)) == (c.guild == address(0)) || c.amanahHash == bytes32(0)) return 15;
            if (c.judge != address(0) && (c.judge == o.servingKey || c.judge == t.payingKey)) return 16;
            for (uint256 k = 0; k < i; k++) {
                Candidate calldata d = o.candidates[k];
                if ((c.judge != address(0) && d.judge == c.judge) || (c.guild != address(0) && d.guild == c.guild)) return 17;
            }
        }
        if (t.pick >= n) return 18;
        if (o.termsHash == bytes32(0)) return 19;
        // the two ints the document spells (terms/1 s2.3): at most 2^53 - 1
        if (o.nonce > INT53 || o.expiry > INT53) return 20;
        return 0;
    }

    /// terms/1 s3.2: the quote's decoding, the same tests the law names, each word read as a big-endian integer.
    function _decodeQuote(bytes calldata quote) internal pure returns (bool bad, uint256[14] memory w) {
        if (quote.length != 448) return (true, w);
        for (uint256 i = 0; i < 14; i++) {
            w[i] = uint256(bytes32(quote[i * 32:i * 32 + 32]));
        }
        if (w[0] == 0 || w[0] >> 160 != 0 || w[2] >> 160 != 0 || w[3] >> 160 != 0 || w[4] >> 160 != 0) return (true, w);
        if (w[1] > 10000 || w[7] > 10000) return (true, w);
        if (w[5] > type(uint32).max || w[11] > type(uint32).max || w[12] > type(uint32).max) return (true, w);
        if (w[13] > 1) return (true, w);
        if (w[2] == 0 && (w[3] != 0 || w[4] != 0)) return (true, w);
    }

    /// Standard s3: the fee's four amounts brought into the settlement token once, from the two feeds the quote
    /// names where it is by reference; `stale` where a feed or a `decimals()` did not answer, `overflow` where a
    /// converted amount passes 2^256 - 1.
    function _price(Checked memory c, address token) internal view {
        uint256[14] memory q = c.q;
        address unit = address(uint160(q[2]));
        (c.feeFixed, c.feeMin, c.feeMax, c.cap) = (q[6], q[8], q[9], q[10]);
        if (unit == address(0)) return;
        uint32 maxStale = uint32(q[5]);
        (uint256 pT, uint8 dT, uint64 tT, bool okT) = _readFeed(address(uint160(q[3])), maxStale);
        (uint256 pU, uint8 dU, uint64 tU, bool okU) = _readFeed(address(uint160(q[4])), maxStale);
        (uint8 decT, bool okDT) = _decimals(token);
        (uint8 decU, bool okDU) = _decimals(unit);
        if (!okT || !okU || !okDT || !okDU) {
            c.stale = true;
            return;
        }
        // x' = ceil(x * pU * 10^(dT + decT) / (pT * 10^(dU + decU))), the common power of ten cancelled first
        if (c.feeFixed != 0 || c.feeMin != 0 || c.feeMax != 0 || c.cap != 0) {
            uint256 a_ = uint256(dT) + decT;
            uint256 b_ = uint256(dU) + decU;
            uint256 num = pU;
            uint256 den = pT;
            bool ok_ = true;
            if (a_ >= b_) (num, ok_) = _mulPow10(pU, a_ - b_);
            else (den, ok_) = _mulPow10(pT, b_ - a_);
            if (ok_) (c.feeFixed, ok_) = _convert(c.feeFixed, num, den);
            if (ok_) (c.feeMin, ok_) = _convert(c.feeMin, num, den);
            if (ok_) (c.feeMax, ok_) = _convert(c.feeMax, num, den);
            if (ok_) (c.cap, ok_) = _convert(c.cap, num, den);
            if (!ok_) {
                c.overflow = true;
                return;
            }
        }
        c.priceToken = pT;
        c.priceUnit = pU;
        uint64 at = tT;
        if (tU != 0 && (at == 0 || tU < at)) at = tU;
        if (at == 0) at = uint64(block.timestamp);
        c.rateAt = at;
    }

    /// terms/1 s6.1 over amounts already in the settlement token: raw = fixed + floor(amount * bps / 10000), an
    /// overflow reported, then raised to a nonzero min and lowered to a nonzero max, in that order.
    function fee(uint256 fixed_, uint256 bps, uint256 min_, uint256 max_, uint256 amount) public pure returns (uint256 lf, bool ok) {
        (uint256 part,) = _mulDiv(amount, bps, 10000);
        if (fixed_ > MAX - part) return (0, false);
        lf = fixed_ + part;
        if (min_ != 0 && lf < min_) lf = min_;
        if (max_ != 0 && lf > max_) lf = max_;
        return (lf, true);
    }

    /// A zero feed counts as 1 with no decimals and no clock; a feed that does not answer, answers late, or
    /// answers a non-positive price is not ok. Every anomaly of a feed is one answer, never a revert (standard s5).
    function _readFeed(address feed, uint32 maxStale) internal view returns (uint256 price, uint8 dec, uint64 at, bool ok) {
        if (feed == address(0)) return (1, 0, 0, true);
        bytes memory data = abi.encodeWithSelector(IPriceFeed.latestRoundData.selector);
        uint256[5] memory w;
        bool c1;
        uint256 size;
        uint256 g = READ_GAS;
        assembly ("memory-safe") {
            c1 := staticcall(g, feed, add(data, 32), mload(data), w, 160)
            size := returndatasize()
        }
        if (!c1 || size < 160) return (0, 0, 0, false);
        int256 answer = int256(w[1]);
        uint256 updatedAt = w[3];
        if (answer <= 0 || uint256(answer) >= (1 << 128)) return (0, 0, 0, false);
        if (updatedAt > type(uint64).max || updatedAt > block.timestamp || updatedAt + maxStale < block.timestamp) return (0, 0, 0, false);
        (uint8 d, bool okD) = _decimals(feed);
        if (!okD) return (0, 0, 0, false);
        return (uint256(answer), d, uint64(updatedAt), true);
    }

    /// `decimals()` read the same way; a value past 36 reads as absent.
    function _decimals(address token) internal view returns (uint8 d, bool ok) {
        bytes memory data = abi.encodeWithSelector(IERC20.decimals.selector);
        uint256[1] memory w;
        bool c;
        uint256 size;
        uint256 g = READ_GAS;
        assembly ("memory-safe") {
            c := staticcall(g, token, add(data, 32), mload(data), w, 32)
            size := returndatasize()
        }
        if (!c || size < 32) return (0, false);
        uint256 x = w[0];
        if (x > 36) return (0, false);
        return (uint8(x), true);
    }

    /// Reference-unit amount to settlement-token amount, rounded up; zero stays zero (no bound).
    function _convert(uint256 v, uint256 num, uint256 den) internal pure returns (uint256, bool) {
        if (v == 0) return (0, true);
        return _mulDivUp(v, num, den);
    }

    function _mulPow10(uint256 x, uint256 k) internal pure returns (uint256, bool) {
        for (uint256 i = 0; i < k; i++) {
            if (x > MAX / 10) return (0, false);
            x *= 10;
        }
        return (x, true);
    }

    /// floor(x * y / d) with the product in 512 bits; (0, false) where the result passes 2^256 - 1. d is nonzero.
    function _mulDiv(uint256 x, uint256 y, uint256 d) internal pure returns (uint256 z, bool ok) {
        uint256 p0;
        uint256 p1;
        assembly {
            let mm := mulmod(x, y, not(0))
            p0 := mul(x, y)
            p1 := sub(sub(mm, p0), lt(mm, p0))
        }
        if (p1 == 0) return (p0 / d, true);
        if (p1 >= d) return (0, false);
        uint256 r = mulmod(x, y, d);
        assembly {
            p1 := sub(p1, gt(r, p0))
            p0 := sub(p0, r)
            let twos := and(d, sub(0, d))
            d := div(d, twos)
            p0 := div(p0, twos)
            twos := add(div(sub(0, twos), twos), 1)
            p0 := or(p0, mul(p1, twos))
            let inv := xor(mul(3, d), 2)
            inv := mul(inv, sub(2, mul(d, inv)))
            inv := mul(inv, sub(2, mul(d, inv)))
            inv := mul(inv, sub(2, mul(d, inv)))
            inv := mul(inv, sub(2, mul(d, inv)))
            inv := mul(inv, sub(2, mul(d, inv)))
            inv := mul(inv, sub(2, mul(d, inv)))
            z := mul(p0, inv)
        }
        return (z, true);
    }

    /// ceil(x * y / d); (0, false) where the result passes 2^256 - 1. d is nonzero.
    function _mulDivUp(uint256 x, uint256 y, uint256 d) internal pure returns (uint256 z, bool ok) {
        (z, ok) = _mulDiv(x, y, d);
        if (!ok) return (0, false);
        if (mulmod(x, y, d) != 0) {
            if (z == MAX) return (0, false);
            z++;
        }
    }

    // ------------------------------------------------------------------
    // consents (standard s9, terms/1 s5)
    // ------------------------------------------------------------------

    function _cur(address a) internal view returns (address) {
        return IGaleedSuccessionBook(SUCCESSION_BOOK).current(a);
    }

    /// terms/1 s5.1: a 65-byte recoverable secp256k1 signature, low s, v 27 or 28; zero where it is none.
    function _recover(bytes32 d, bytes calldata sig) internal pure returns (address) {
        if (sig.length != 65) return address(0);
        bytes32 r = bytes32(sig[0:32]);
        bytes32 s = bytes32(sig[32:64]);
        uint8 v = uint8(sig[64]);
        if (v != 27 && v != 28) return address(0);
        if (uint256(r) == 0 || uint256(r) >= SECP_N || uint256(s) == 0 || uint256(s) > SECP_HALF_N) return address(0);
        return ecrecover(d, v, r, s);
    }

    /// One party's consent to one digest (standard s2a): a signature over it by the party's current key, or, on
    /// an empty slot, `sender` being that current key or the logic's registry holding the digest under the party.
    function consents(address logic, address sender, address key, bytes32 d, bytes calldata sig) public view returns (bool) {
        if (key == address(0)) return false;
        address cur = _cur(key);
        if (sig.length == 0) return sender == cur || IMiknahLogic(logic).consented(key, d);
        address who = _recover(d, sig);
        return who != address(0) && who == cur;
    }

    /// The two parties' consents at `init` (standard s2a, s5), the serving side's fault first. A signature is
    /// admitted from the key the terms record alone, and only while that key is in office: the document laws
    /// verify the offer's and the receipt's slots against the recorded keys (terms/1 s5.2, link/1 s2.1, s3.2). A
    /// side whose key has moved opens by its current key's call or by the registry, its slot empty.
    function opens2(
        address logic,
        address sender,
        address servingKey,
        bytes32 servingDigest,
        bytes calldata sigServing,
        address payingKey,
        bytes32 payingDigest,
        bytes calldata sigPaying
    ) external view {
        if ((sigServing.length != 0 && _cur(servingKey) != servingKey) || !consents(logic, sender, servingKey, servingDigest, sigServing)) {
            revert BadServingSig();
        }
        if ((sigPaying.length != 0 && _cur(payingKey) != payingKey) || !consents(logic, sender, payingKey, payingDigest, sigPaying)) {
            revert BadPayingSig();
        }
    }

    /// The two parties' consents at `register`, at `settle` and at `release`, each to its own digest; the serving
    /// side's fault first.
    function consents2(
        address logic,
        address sender,
        address servingKey,
        bytes32 servingDigest,
        bytes calldata sigServing,
        address payingKey,
        bytes32 payingDigest,
        bytes calldata sigPaying
    ) external view {
        if (!consents(logic, sender, servingKey, servingDigest, sigServing)) revert BadServingSig();
        if (!consents(logic, sender, payingKey, payingDigest, sigPaying)) revert BadPayingSig();
    }

    // ------------------------------------------------------------------
    // the guild track (standard s4)
    // ------------------------------------------------------------------

    /// The read of the panel book at `init`: the guild's root on the succession book; the chain's panel book,
    /// designated by code at keccak256("miknah/1/panel") under the book's initcode hash; the latest record under
    /// (root, proxyCodeHash) recorded in a block before this one and unexpired now, walked back from the newest;
    /// the panel handed in hashing to it, every word the candidate's amanahHash; and, where the record names no
    /// router, a pool of distinct nonzero members that stand under neither party's record.
    function panel(
        address guild,
        bytes32[3] calldata hashes, // proxyCodeHash, panelInitcodeHash, panelCodeHash
        address[] calldata members,
        bytes32[] calldata words,
        bytes32 word,
        address servingKey,
        address payingKey
    ) external view returns (address root, uint256 index, bytes32 ph, address router, bytes32 routerHash, uint256 pool, uint256[] memory eligible) {
        root = IGaleedSuccessionBook(SUCCESSION_BOOK).root(guild);
        address book =
            address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, keccak256("miknah/1/panel"), hashes[1])))));
        if (book.codehash != hashes[2]) revert PanelBookMissing();
        uint256 n = IMiknahPanelBook(book).count(root, hashes[0]);
        bool found;
        while (n != 0) {
            n--;
            (bytes32 h,, uint64 expires, uint64 recorded, address r, bytes32 rh) = IMiknahPanelBook(book).panelAt(root, hashes[0], n);
            if (recorded < block.number && expires >= block.timestamp) {
                (found, index, ph, router, routerHash) = (true, n, h, r, rh);
                break;
            }
        }
        if (!found) revert NoPanel();
        if (keccak256(abi.encode(members, words)) != ph) revert PanelMismatch();
        for (uint256 i = 0; i < words.length; i++) {
            if (words[i] != word) revert PanelWord();
        }
        // the pool, one bit for each place in the panel: the one pass over the panel that costs its square, made
        // here at the freezing and never again
        eligible = new uint256[]((members.length + 255) / 256);
        (servingKey, payingKey) = (_cur(servingKey), _cur(payingKey));
        for (uint256 i = 0; i < members.length; i++) {
            if (_inPool(members, i, servingKey, payingKey)) {
                pool++;
                eligible[i >> 8] |= 1 << (i & 255);
            }
        }
        if (router == address(0) && pool == 0) revert NoMembers();
    }

    /// Member `i` counts in the pool: nonzero, its first place in the panel, and under no party's record: its
    /// current key is neither party's current key (`serving`, `paying`), so that an older address of a party's
    /// record on the panel is no way to the party's own seat.
    function _inPool(address[] calldata members, uint256 i, address serving, address paying) internal view returns (bool) {
        address m = members[i];
        if (m == address(0)) return false;
        for (uint256 j = 0; j < i; j++) {
            if (members[j] == m) return false;
        }
        address cur = _cur(m);
        return cur != serving && cur != paying;
    }

    /// A draw (standard s4): the panel handed in hashes to the frozen one (PanelMismatch) and the block follows the
    /// arming (DrawPending). With the seed `w[5]` zero (the chain serves the armed block's hash no more) it answers
    /// no member and no calldata. Where the frozen record names no router (`w[8]` zero), the member is the one at
    /// keccak256(caseId ‖ seed ‖ be64(seat)) mod n over the pool's members not yet drawn, in the order of their
    /// places in the panel, zero where none is left; `eligible` is the pool as `panel` answered it and `drawn` the
    /// places drawn so far, so that a draw costs one pass over the panel whatever the seats opened. Where the
    /// record names a router, the answer is the calldata of `route(RouteView)` (venue/1 s4).
    /// `w`: caseId, seat, termsHash, token, amount, seed, panelHash, the block follows the arming, router.
    function draw(
        uint256[9] calldata w,
        address[5] calldata parties,
        address[] calldata members,
        bytes32[] calldata words,
        address[] calldata seated,
        uint256[] calldata eligible,
        uint256[] calldata drawn
    ) external view returns (address m, uint256 place, bytes memory data) {
        if (keccak256(abi.encode(members, words)) != bytes32(w[6])) revert PanelMismatch();
        if (w[7] == 0) revert DrawPending();
        if (w[5] == 0) return (address(0), 0, data);
        if (w[8] != 0) {
            address[] memory ps = new address[](5);
            for (uint256 i = 0; i < 5; i++) {
                ps[i] = parties[i];
            }
            data = abi.encodeCall(
                IGaleedRouter.route,
                (
                    RouteView({
                        caseId: bytes32(w[0]),
                        seat: uint64(w[1]),
                        termsHash: bytes32(w[2]),
                        token: address(uint160(w[3])),
                        amount: w[4],
                        rungs: 0,
                        parties: ps,
                        members: members,
                        seated: seated,
                        seed: bytes32(w[5]),
                        blockTime: uint64(block.timestamp),
                        chainId: block.chainid,
                        venue: msg.sender
                    })
                )
            );
            return (address(0), 0, data);
        }
        uint256 n = 0;
        for (uint256 i = 0; i < eligible.length; i++) {
            uint256 x = eligible[i] & ~drawn[i];
            while (x != 0) {
                x &= x - 1;
                n++;
            }
        }
        if (n == 0) return (address(0), 0, data);
        uint256 pick = uint256(keccak256(abi.encodePacked(bytes32(w[0]), bytes32(w[5]), uint64(w[1])))) % n;
        for (uint256 i = 0; i < eligible.length; i++) {
            uint256 x = eligible[i] & ~drawn[i];
            while (x != 0) {
                if (pick == 0) {
                    // the lowest place left in this word
                    uint256 low = x & (~x + 1);
                    uint256 b = 0;
                    while (low >> b != 1) b++;
                    place = (i << 8) | b;
                    return (members[place], place, data);
                }
                x &= x - 1;
                pick--;
            }
        }
    }

    /// The place a router's answer stands for (standard s4): the first place in the panel of the member at
    /// `index`, whose bit says whether that member is of the pool and whether it has been drawn.
    function placeOf(address[] calldata members, uint256 index) external pure returns (uint256 place) {
        address m = members[index];
        while (members[place] != m) place++;
    }

    // ------------------------------------------------------------------
    // register (standard s7, amendment/1 s5)
    // ------------------------------------------------------------------

    /// What the instance holds at the chain's end, handed to `amend`.
    struct Head {
        bytes32 hash;
        uint32 seq;
        uint256 dues;
        uint256 ownSum; // the sum of periodic(amount, own, period) over every own-period item so far
        uint256 ownCount;
        uint256 payingTotal;
        uint256 servingTotal;
        uint32 period;
        bool inAdvance;
        uint8 servingRowBy;
        uint256 premiumBps;
        uint256 feeBps;
        uint256 feeFixed;
        uint256 feeMin;
        uint256 feeMax;
        uint256 cap;
    }

    /// What a link asks of the instance.
    struct Link {
        bytes32 structHash;
        uint256 dues;
        uint256 ownSum;
        uint256 counted;
        uint256 deposit;
        uint256 reserve;
        uint256 lf;
        uint256 payingTotal;
        uint256 servingTotal;
        // the two nets as what each side brings and what goes back to it
        uint256 payingIn;
        uint256 payingOut;
        uint256 servingIn;
        uint256 servingOut;
        // the link's one-time sum: its size, who receives it (true: the serving side), and when
        uint256 once;
        bool onceToServing;
        uint64 onceAt;
    }

    /// amendment/1 s5.2 steps 4, 5 and 7 to 12 over the next link, with the fee priced (standard s5); the references
    /// (step 6) are the document's and reach no contract. Reverts BadAmendment with the guard that fails:
    /// 1 seq, 2 prev, 3 an item's form (amendment/1 s2.5), 4 more than sixteen own-period items, 5 dues below
    /// zero, 6 the deposit rule, 7 the bond under payment in advance, 8 the cap, 9 an overflow.
    function amend(Head calldata h, Amendment calldata a) external pure returns (Link memory k) {
        if (a.seq != h.seq + 1) revert BadAmendment(1);
        if (a.prev != h.hash) revert BadAmendment(2);
        if (a.notice == 0 || a.amendmentHash == bytes32(0)) revert BadAmendment(3);
        // sums as 512-bit pairs, so that every figure is the exact integer the law computes
        uint256[2] memory up; // the base-period items' positive sum (lo, hi)
        uint256[2] memory down;
        uint256[2] memory oncePos;
        uint256[2] memory onceNeg;
        uint256 added;
        k.ownSum = h.ownSum;
        bool ownOver;
        for (uint256 i = 0; i < a.items.length; i++) {
            Item calldata it = a.items[i];
            if (it.amount == 0 || it.form > 2) revert BadAmendment(3);
            if ((it.form == 2) != (it.period != 0)) revert BadAmendment(3);
            if (it.form != 0 && it.at != 0) revert BadAmendment(3);
            if (it.at > INT53) revert BadAmendment(3);
            uint256 m = _abs(it.amount);
            if (it.form == 2) {
                if (it.amount < 0) revert BadAmendment(3);
                added++;
                (uint256 per, bool ok) = _mulDivUp(m, h.period, it.period);
                if (!ok || per > MAX - k.ownSum) ownOver = true;
                else k.ownSum += per;
            } else if (it.form == 1) {
                _add(it.amount > 0 ? up : down, m);
            } else {
                _add(it.amount > 0 ? oncePos : onceNeg, m);
                if (it.at > k.onceAt) k.onceAt = it.at;
            }
        }
        if (h.ownCount + added > 16) revert BadAmendment(4);
        // dues_k = dues + up - down, exact
        _add(up, h.dues);
        if (_lt(up, down)) revert BadAmendment(5);
        _sub(up, down);
        if (up[1] != 0 || ownOver || up[0] > MAX - k.ownSum) revert BadAmendment(6);
        k.dues = up[0];
        k.counted = k.dues + k.ownSum;
        if (a.depositPeriods != 0 && k.counted > MAX / a.depositPeriods) revert BadAmendment(6);
        uint256 part = uint256(a.depositPeriods) * k.counted;
        if (a.depositExtra >= 0) {
            if (uint256(a.depositExtra) > MAX - part) revert BadAmendment(6);
            k.deposit = part + uint256(a.depositExtra);
        } else {
            uint256 e = _abs(a.depositExtra);
            if (e > part) revert BadAmendment(6);
            k.deposit = part - e;
        }
        if (k.deposit < k.counted) revert BadAmendment(6);
        if (h.inAdvance && a.bond == 0) revert BadAmendment(7);
        if (h.cap != 0 && k.dues > h.cap) revert BadAmendment(8);
        // the overflow set
        (uint256 prem,) = _mulDiv(k.dues, h.premiumBps, 10000);
        if (k.dues > MAX - prem) revert BadAmendment(9);
        // once_k inside the signed range
        if (_lt(onceNeg, oncePos)) {
            _sub(oncePos, onceNeg);
            if (oncePos[1] != 0 || oncePos[0] > uint256(type(int256).max)) revert BadAmendment(9);
            (k.once, k.onceToServing) = (oncePos[0], true);
        } else {
            _sub(onceNeg, oncePos);
            if (onceNeg[1] != 0 || onceNeg[0] > uint256(1) << 255) revert BadAmendment(9);
            k.once = onceNeg[0];
        }
        (k.reserve,) = _mulDiv(part, h.premiumBps, 10000);
        bool okf;
        (k.lf, okf) = fee(h.feeFixed, h.feeBps, h.feeMin, h.feeMax, k.deposit > a.bond ? k.deposit : a.bond);
        if (!okf) revert BadAmendment(9);
        uint256 rows = h.servingRowBy == 0 ? 2 : 1;
        if (k.lf > (MAX - k.deposit) / rows || k.reserve > MAX - k.deposit - rows * k.lf) revert BadAmendment(9);
        k.payingTotal = k.deposit + k.reserve + rows * k.lf;
        if (h.servingRowBy == 1) {
            if (k.lf > MAX - a.bond) revert BadAmendment(9);
            k.servingTotal = a.bond + k.lf;
        } else {
            k.servingTotal = a.bond;
        }
        // the two nets, each at most 2^256 - 1
        (k.payingIn, k.payingOut) = _net(k.payingTotal, h.payingTotal, k.onceToServing ? k.once : 0);
        (k.servingIn, k.servingOut) = _net(k.servingTotal, h.servingTotal, k.onceToServing ? 0 : k.once);
        k.structHash = hashAmendment(a);
    }

    /// new - old + extra as what comes in or what goes out; BadAmendment(9) where what comes in passes 2^256 - 1.
    function _net(uint256 new_, uint256 old, uint256 extra) internal pure returns (uint256 in_, uint256 out_) {
        if (new_ >= old) {
            in_ = new_ - old;
            if (extra > MAX - in_) revert BadAmendment(9);
            in_ += extra;
        } else if (extra >= old - new_) {
            in_ = extra - (old - new_);
        } else {
            out_ = old - new_ - extra;
        }
    }

    function _add(uint256[2] memory a, uint256 x) internal pure {
        unchecked {
            uint256 lo = a[0] + x;
            if (lo < x) a[1]++;
            a[0] = lo;
        }
    }

    function _lt(uint256[2] memory a, uint256[2] memory b) internal pure returns (bool) {
        return a[1] < b[1] || (a[1] == b[1] && a[0] < b[0]);
    }

    /// a -= b for a >= b.
    function _sub(uint256[2] memory a, uint256[2] memory b) internal pure {
        unchecked {
            uint256 lo = a[0] - b[0];
            a[1] = a[1] - b[1] - (a[0] < b[0] ? 1 : 0);
            a[0] = lo;
        }
    }
}
