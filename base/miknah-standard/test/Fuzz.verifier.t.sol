// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {IGaleedRouter, RouteView} from "../src/IGaleedVenue.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {GaleedSuccessionBook} from "./replay/GaleedSuccessionBook.sol";
import {FuzzFeed, FuzzToken} from "./Fuzz.Support.sol";

/// The verifier's internal arithmetic, exposed for the stateless properties (a harness: it changes no byte of
/// the verifier the standard deploys).
contract VerifierExposed is MiknahVerifier {
    function mulDiv(uint256 x, uint256 y, uint256 d) external pure returns (uint256, bool) {
        return _mulDiv(x, y, d);
    }

    function mulDivUp(uint256 x, uint256 y, uint256 d) external pure returns (uint256, bool) {
        return _mulDivUp(x, y, d);
    }

    function mulPow10(uint256 x, uint256 k) external pure returns (uint256, bool) {
        return _mulPow10(x, k);
    }

    function price(uint256[14] memory q, address token) external view returns (Checked memory c) {
        c.q = q;
        _price(c, token);
    }

    function recover(bytes32 d, bytes calldata sig) external pure returns (address) {
        return _recover(d, sig);
    }

    function decodeQuote(bytes calldata quote) external pure returns (bool bad, uint256[14] memory w) {
        return _decodeQuote(quote);
    }

    function net(uint256 a, uint256 b, uint256 c) external pure returns (uint256, uint256) {
        return _net(a, b, c);
    }
}

/// The store's arithmetic, exposed the same way.
contract StoreExposed is MiknahStore {
    function setFee(uint16 bps, uint256 fixed_, uint256 min_, uint256 max_) external {
        (feeBps, feeFixed, feeMin, feeMax) = (bps, fixed_, min_, max_);
    }

    function fee_(uint256 amount) external view returns (uint256) {
        return _fee(amount);
    }

    function mulDiv_(uint256 x, uint256 bps) external pure returns (uint256) {
        return _mulDiv(x, bps);
    }

    function addSat(uint256 a, uint256 b) external pure returns (uint256) {
        return _addSat(a, b);
    }

    function mulSat(uint256 a, uint256 b) external pure returns (uint256) {
        return _mulSat(a, b);
    }
}

/// Stateless properties of the verifier's pure halves and the store's arithmetic: each against an independent
/// reference (512-bit products, forge's own EIP-712 hashing, a pool built here, exact integers where they fit).
contract FuzzVerifier is Test {
    VerifierExposed internal v;
    StoreExposed internal st;
    uint256 internal constant MAX = type(uint256).max;
    uint256 internal constant N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141;

    function setUp() public {
        v = new VerifierExposed();
        st = new StoreExposed();
        vm.etch(0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c, vm.getDeployedCode("GaleedSuccessionBook.sol:GaleedSuccessionBook"));
    }

    // ---- 512-bit reference

    function _mul512(uint256 a, uint256 b) internal pure returns (uint256 hi, uint256 lo) {
        unchecked {
            uint256 mm = mulmod(a, b, MAX);
            lo = a * b;
            hi = mm - lo - (mm < lo ? 1 : 0);
        }
    }

    function _le512(uint256 ahi, uint256 alo, uint256 bhi, uint256 blo) internal pure returns (bool) {
        return ahi < bhi || (ahi == bhi && alo <= blo);
    }

    function _add512(uint256 hi, uint256 lo, uint256 x) internal pure returns (uint256, uint256) {
        unchecked {
            uint256 l = lo + x;
            return (hi + (l < lo ? 1 : 0), l);
        }
    }

    /// floor(x * y / d): z * d <= x * y < (z + 1) * d, or the quotient passes 2^256 - 1.
    function testFuzz_mulDiv(uint256 x, uint256 y, uint256 d) public view {
        d = bound(d, 1, MAX);
        (uint256 z, bool ok) = v.mulDiv(x, y, d);
        (uint256 phi, uint256 plo) = _mul512(x, y);
        // the quotient fits iff x * y < (MAX + 1) * d, i.e. phi < d
        assertEq(ok, phi < d, "overflow reported iff the quotient passes 2^256 - 1");
        if (!ok) return;
        (uint256 zhi, uint256 zlo) = _mul512(z, d);
        assertTrue(_le512(zhi, zlo, phi, plo), "z * d <= x * y");
        (uint256 nhi, uint256 nlo) = _add512(zhi, zlo, d);
        assertFalse(_le512(nhi, nlo, phi, plo), "x * y < (z + 1) * d");
    }

    function testFuzz_mulDivUp(uint256 x, uint256 y, uint256 d) public view {
        d = bound(d, 1, MAX);
        (uint256 z, bool ok) = v.mulDivUp(x, y, d);
        (uint256 f, bool okf) = v.mulDiv(x, y, d);
        bool exact = mulmod(x, y, d) == 0;
        if (!okf) {
            assertFalse(ok);
            return;
        }
        if (exact) {
            assertTrue(ok);
            assertEq(z, f);
        } else if (f == MAX) {
            assertFalse(ok, "ceil past 2^256 - 1");
        } else {
            assertTrue(ok);
            assertEq(z, f + 1);
        }
    }

    function testFuzz_mulPow10(uint256 x, uint8 k) public view {
        uint256 kk = bound(k, 0, 80);
        (uint256 z, bool ok) = v.mulPow10(x, kk);
        // reference: repeated multiplication with an overflow test at every step
        uint256 r = x;
        bool rok = true;
        for (uint256 i = 0; i < kk; i++) {
            if (r > MAX / 10) {
                rok = false;
                break;
            }
            r *= 10;
        }
        assertEq(ok, rok);
        if (ok) assertEq(z, r);
    }

    /// terms/1 s6.1: raw = fixed + floor(amount * bps / 10000), overflow refused, then min, then max.
    function testFuzz_fee(uint256 fixed_, uint16 bps, uint256 min_, uint256 max_, uint256 amount) public {
        uint256 b = bound(bps, 0, 10000);
        (uint256 lf, bool ok) = v.fee(fixed_, b, min_, max_, amount);
        (uint256 phi, uint256 plo) = _mul512(amount, b);
        // floor(amount * b / 10000) fits for b <= 10000
        uint256 part;
        {
            (uint256 q,) = v.mulDiv(amount, b, 10000);
            part = q;
            (uint256 chi, uint256 clo) = _mul512(part, 10000);
            assertTrue(_le512(chi, clo, phi, plo));
        }
        bool rok = fixed_ <= MAX - part;
        assertEq(ok, rok);
        uint256 raw = rok ? fixed_ + part : MAX;
        uint256 r = raw;
        if (min_ != 0 && r < min_) r = min_;
        if (max_ != 0 && r > max_) r = max_;
        if (ok) assertEq(lf, r);
        // the store's fee: the same where it fits; saturated at 2^256 - 1 before the clamp where it does not
        st.setFee(uint16(b), fixed_, min_, max_);
        assertEq(st.fee_(amount), r, "the store's fee is the verifier's, saturated");
        // and the store's floor(x * bps / 10000) is the exact one
        assertEq(st.mulDiv_(amount, b), part);
    }

    function testFuzz_satArith(uint256 a, uint256 b) public view {
        (uint256 hi, uint256 lo) = _mul512(a, b);
        assertEq(st.mulSat(a, b), hi != 0 ? MAX : lo);
        unchecked {
            assertEq(st.addSat(a, b), a + b < a ? MAX : a + b);
        }
    }

    /// The two nets of a link: in - out = new - old + extra, exactly one of them nonzero or both zero.
    function testFuzz_net(uint256 n, uint256 o, uint256 e) public {
        try v.net(n, o, e) returns (uint256 in_, uint256 out_) {
            assertTrue(in_ == 0 || out_ == 0);
            // new + extra = old + in - out, all as integers
            (uint256 lhsHi, uint256 lhsLo) = _add512(0, n, e);
            (uint256 rhsHi, uint256 rhsLo) = _add512(0, o, in_);
            if (out_ == 0) {
                assertEq(lhsHi, rhsHi);
                assertEq(lhsLo, rhsLo);
            } else {
                (uint256 h2, uint256 l2) = _add512(lhsHi, lhsLo, out_);
                assertEq(h2, rhsHi);
                assertEq(l2, rhsLo);
            }
        } catch {
            // refused only where what comes in passes 2^256 - 1
            assertTrue(n >= o && e > MAX - (n - o));
        }
    }

    // ---- pricing (standard s3)

    struct PriceIn {
        uint256 x;
        uint256 pT;
        uint256 pU;
        uint256 dT;
        uint256 dU;
        uint256 decT;
        uint256 decU;
        bool zeroFeedT;
    }

    function testFuzz_price(uint256 seed) public {
        PriceIn memory p;
        p.x = bound(seed, 1, type(uint64).max);
        p.pT = bound(uint256(keccak256(abi.encode(seed, 1))), 1, type(uint64).max);
        p.pU = bound(uint256(keccak256(abi.encode(seed, 2))), 1, type(uint64).max);
        p.dT = uint256(keccak256(abi.encode(seed, 3))) % 19;
        p.dU = uint256(keccak256(abi.encode(seed, 4))) % 19;
        p.decT = uint256(keccak256(abi.encode(seed, 5))) % 19;
        p.decU = uint256(keccak256(abi.encode(seed, 6))) % 19;
        p.zeroFeedT = seed % 3 == 0;
        _price(p);
    }

    function _price(PriceIn memory p) internal {
        vm.warp(1_800_000_000);
        FuzzFeed ft = new FuzzFeed();
        FuzzFeed fu = new FuzzFeed();
        ft.set(int256(p.pT), uint8(p.dT), block.timestamp);
        fu.set(int256(p.pU), uint8(p.dU), block.timestamp);
        FuzzToken token = new FuzzToken();
        FuzzToken unit = new FuzzToken();
        vm.store(address(token), bytes32(0), bytes32(p.decT)); // decimals lives in slot 0
        vm.store(address(unit), bytes32(0), bytes32(p.decU));
        assertEq(token.decimals(), p.decT);
        uint256[14] memory q;
        q[0] = uint256(uint160(address(token)));
        q[2] = uint256(uint160(address(unit)));
        q[3] = p.zeroFeedT ? 0 : uint256(uint160(address(ft)));
        q[4] = uint256(uint160(address(fu)));
        q[5] = 100;
        q[6] = p.x;
        q[8] = p.x / 3;
        q[9] = p.x * 2;
        q[10] = p.x + 1;
        MiknahVerifier.Checked memory c = v.price(q, address(token));
        assertFalse(c.stale);
        assertFalse(c.overflow);
        // ceil(v * pU * 10^(DT + decT) / (PT * 10^(dU + decU))), exact: every factor fits
        uint256 num = p.pU * 10 ** ((p.zeroFeedT ? 0 : p.dT) + p.decT);
        uint256 den = (p.zeroFeedT ? 1 : p.pT) * 10 ** (p.dU + p.decU);
        uint256[4] memory vs = [q[6], q[8], q[9], q[10]];
        uint256[4] memory got = [c.feeFixed, c.feeMin, c.feeMax, c.cap];
        for (uint256 i = 0; i < 4; i++) {
            if (vs[i] == 0) {
                assertEq(got[i], 0);
                continue;
            }
            (uint256 hi, uint256 lo) = _mul512(vs[i], num);
            (uint256 f, bool ok) = v.mulDiv(vs[i], num, den);
            assertTrue(ok || hi >= den);
            if (!ok) continue;
            uint256 want = f + (mulmod(vs[i], num, den) != 0 ? 1 : 0);
            lo;
            assertEq(got[i], want, "the priced amount, rounded up");
        }
    }

    function testFuzz_priceStale(uint32 maxStale, uint32 age, int256 answer) public {
        vm.warp(1_800_000_000);
        FuzzFeed ft = new FuzzFeed();
        age = uint32(bound(age, 0, 1e9));
        ft.set(answer, 8, block.timestamp - uint256(age));
        FuzzToken token = new FuzzToken();
        uint256[14] memory q;
        q[0] = uint256(uint160(address(token)));
        q[2] = uint256(uint160(address(new FuzzToken())));
        q[3] = uint256(uint160(address(ft)));
        q[5] = maxStale;
        q[6] = 1e18;
        MiknahVerifier.Checked memory c = v.price(q, address(token));
        bool bad = answer <= 0 || uint256(answer) >= (1 << 128) || uint256(age) > maxStale;
        assertEq(c.stale, bad);
    }

    /// V09: a feed answer exactly maxStale old is fresh.
    function test_priceStaleBoundary() public {
        vm.warp(1_800_000_000);
        FuzzFeed ft = new FuzzFeed();
        ft.set(1e8, 8, block.timestamp - 3600);
        FuzzToken token = new FuzzToken();
        uint256[14] memory q;
        q[0] = uint256(uint160(address(token)));
        q[2] = uint256(uint160(address(new FuzzToken())));
        q[3] = uint256(uint160(address(ft)));
        q[5] = 3600;
        q[6] = 1e18;
        assertFalse(v.price(q, address(token)).stale, "maxStale old: fresh");
        q[5] = 3599;
        assertTrue(v.price(q, address(token)).stale);
        // V20: an answer from the future is no answer
        ft.set(1e8, 8, block.timestamp + 1);
        q[5] = 3600;
        assertTrue(v.price(q, address(token)).stale, "updated after now");
    }

    // ---- signatures (terms/1 s5.1)

    function testFuzz_recover(uint256 pk, bytes32 d, uint8 vv, bool flipS) public view {
        pk = bound(pk, 1, N - 1);
        (uint8 v_, bytes32 r, bytes32 s) = vm.sign(pk, d);
        address who = vm.addr(pk);
        assertEq(v.recover(d, abi.encodePacked(r, s, v_)), who, "a low-s signature recovers its key");
        // the high-s twin is refused
        bytes32 s2 = bytes32(N - uint256(s));
        uint8 v2 = v_ == 27 ? 28 : 27;
        assertEq(v.recover(d, abi.encodePacked(r, s2, v2)), address(0), "the high-s twin is refused");
        // any other v is refused; a wrong length is refused
        if (vv != 27 && vv != 28) assertEq(v.recover(d, abi.encodePacked(r, s, vv)), address(0));
        assertEq(v.recover(d, abi.encodePacked(r, s, v_, uint8(0))), address(0));
        assertEq(v.recover(d, abi.encodePacked(r, s)), address(0));
        if (flipS) assertEq(v.recover(d, abi.encodePacked(bytes32(0), s, v_)), address(0));
    }

    /// V10: s = n/2 + 1 is the least high s; it is refused before any recovery is tried.
    function test_recoverRefusesTheLeastHighS() public view {
        (uint8 v_, bytes32 r,) = vm.sign(0xA11CE, keccak256("x"));
        uint256 h = N >> 1;
        assertEq(v.recover(keccak256("x"), abi.encodePacked(r, bytes32(h + 1), v_)), address(0));
        assertTrue(ecrecover(keccak256("x"), v_, r, bytes32(h + 1)) != address(0), "ecrecover itself would answer");
        assertTrue(v.recover(keccak256("x"), abi.encodePacked(r, bytes32(h), v_)) != address(0), "n/2 itself is low");
    }

    function testFuzz_consentsByForm(uint256 pk, bytes32 d, address sender) public {
        pk = bound(pk, 1, N - 1);
        address key = vm.addr(pk);
        LogicStub lg = new LogicStub();
        (uint8 v_, bytes32 r, bytes32 s) = vm.sign(pk, d);
        assertTrue(v.consents(address(lg), sender, key, d, abi.encodePacked(r, s, v_)));
        assertEq(v.consents(address(lg), sender, key, d, ""), sender == key);
        lg.set(key, d);
        assertTrue(v.consents(address(lg), sender, key, d, ""));
        assertFalse(v.consents(address(lg), sender, address(0), d, ""), "no consent for the zero key");
        // the key hands its record on: its signature no longer counts, the new key's call does
        address next = address(uint160(uint256(keccak256(abi.encode(pk)))));
        GaleedSuccessionBook book = GaleedSuccessionBook(0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c);
        if (book.current(key) != key || next == key || next == address(0)) return;
        vm.prank(key);
        book.declare(next);
        vm.prank(next);
        book.accede(key);
        assertFalse(v.consents(address(lg), sender, key, d, abi.encodePacked(r, s, v_)), "a handed-on key's signature");
        assertTrue(v.consents(address(lg), next, key, keccak256("other"), ""), "the current key's call");
        assertTrue(v.consents(address(lg), sender, key, d, ""), "a digest recorded while in office holds");
    }

    // ---- typed data against forge's own EIP-712

    function testFuzz_hashAmendment(uint256 seed, int256 a0, uint8 nItems) public view {
        Amendment memory a;
        a.prev = keccak256(abi.encode(seed, 1));
        a.seq = uint32(seed);
        uint256 n = bound(nItems, 0, 4);
        a.items = new Item[](n);
        for (uint256 i = 0; i < n; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, i)));
            a.items[i] = Item(i % 2 == 0 ? a0 : -int256(r >> 200), uint8(r), uint32(r >> 8), uint64(r >> 40));
        }
        a.depositPeriods = uint32(seed >> 32);
        a.depositExtra = -int256(seed >> 100);
        a.bond = seed >> 7;
        a.notice = uint32(seed >> 64);
        a.amendmentHash = keccak256(abi.encode(seed, 2));
        string memory T =
            "Amendment(bytes32 prev,uint32 seq,Item[] items,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,bytes32 amendmentHash)Item(int256 amount,uint8 form,uint32 period,uint64 at)";
        assertEq(v.hashAmendment(a), vm.eip712HashStruct(T, abi.encode(a)), "hashAmendment is EIP-712 hashStruct");
    }

    function _offer(uint256 seed) internal pure returns (ContractTerms memory t) {
        Offer memory o = t.offer;
        o.servingKey = address(uint160(seed));
        o.servingPayout = address(uint160(seed >> 8));
        o.servingFund = address(uint160(seed >> 16));
        o.payingKey = address(uint160(seed >> 24));
        o.payingFund = address(uint160(seed >> 32));
        o.token = address(uint160(seed >> 40));
        o.fee = seed >> 3;
        o.period = uint32(seed >> 50);
        o.inAdvance = seed % 2 == 0;
        o.dueOffset = uint32(seed >> 60);
        o.depositPeriods = uint32(seed >> 70);
        o.depositExtra = -int256(seed >> 80);
        o.bond = seed >> 90;
        o.notice = uint32(seed >> 100);
        o.servingRowBy = uint8(seed >> 110);
        o.responseWindow = uint32(seed >> 120);
        o.followUpWindow = uint32(seed >> 130);
        uint256 nt = 1 + (seed >> 140) % 3;
        o.claimTypes = new ClaimType[](nt);
        for (uint256 i = 0; i < nt; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, i)));
            Rung[] memory l = new Rung[](1 + r % 3);
            for (uint256 j = 0; j < l.length; j++) {
                uint256 q = uint256(keccak256(abi.encode(r, j)));
                l[j] = Rung(uint16(q), uint16(q >> 16), uint32(q >> 32), uint16(q >> 64), uint16(q >> 80), q >> 96, uint8(q >> 250));
            }
            o.claimTypes[i] = ClaimType(uint8(r), uint32(r >> 8), bytes32(r), uint8(r >> 40), l);
        }
        o.candidates = new Candidate[](1 + (seed >> 150) % 3);
        for (uint256 i = 0; i < o.candidates.length; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, "c", i)));
            o.candidates[i] = Candidate(address(uint160(r)), address(uint160(r >> 100)), bytes32(r << 3), keccak256(abi.encode(r)));
        }
        o.nonce = seed >> 7;
        o.expiry = seed >> 9;
        o.termsHash = keccak256(abi.encode(seed));
        t.payingKey = address(uint160(seed >> 11));
        t.payingFund = address(uint160(seed >> 13));
        t.pick = uint8(seed >> 200);
    }

    string internal constant T_RUNG =
        "Rung(uint16 unpaidBps,uint16 noticeBps,uint32 periods,uint16 escrowBps,uint16 prepaidBps,uint256 fixed,uint8 feeBearer)";
    string internal constant T_CLAIM = "ClaimType(uint8 claimant,uint32 claimWindow,bytes32 classHash,uint8 noJudgeRung,Rung[] ladder)";
    string internal constant T_CAND = "Candidate(address judge,address guild,bytes32 amanahHash,bytes32 quoteHash)";
    string internal constant T_OFFER =
        "Offer(address servingKey,address servingPayout,address servingFund,address payingKey,address payingFund,address token,uint256 fee,uint32 period,bool inAdvance,uint32 dueOffset,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,uint8 servingRowBy,uint32 responseWindow,uint32 followUpWindow,ClaimType[] claimTypes,Candidate[] candidates,uint256 nonce,uint256 expiry,bytes32 termsHash)";

    function testFuzz_hashOfferAndContractId(uint256 seed) public view {
        ContractTerms memory t = _offer(seed);
        string memory TO = string.concat(T_OFFER, T_CAND, T_CLAIM, T_RUNG);
        bytes32 oh = vm.eip712HashStruct(TO, abi.encode(t.offer));
        assertEq(v.hashOffer(t.offer), oh, "hashOffer is EIP-712 hashStruct(Offer)");
        string memory TC = string.concat("ContractTerms(Offer offer,address payingKey,address payingFund,uint8 pick)", T_CAND, T_CLAIM, T_OFFER, T_RUNG);
        (bytes32 id, bytes32 oh2) = v.contractId(t);
        assertEq(oh2, oh);
        assertEq(id, vm.eip712HashStruct(TC, abi.encode(t)), "contractId is EIP-712 hashStruct(ContractTerms)");
    }

    function testFuzz_digest(address verifying, bytes32 h, uint64 chain) public {
        vm.chainId(bound(chain, 1, type(uint64).max));
        bytes32 dom = keccak256(
            abi.encode(
                keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"),
                keccak256("MIKNAH"),
                keccak256("1"),
                block.chainid,
                verifying
            )
        );
        assertEq(v.digest(verifying, h), keccak256(abi.encodePacked(hex"1901", dom, h)));
    }

    // ---- the quote's decoding (terms/1 s3.2)

    function testFuzz_decodeQuote(uint256[14] memory w, uint8 junk) public view {
        bytes memory q;
        for (uint256 i = 0; i < 14; i++) q = abi.encodePacked(q, w[i]);
        (bool bad, uint256[14] memory got) = v.decodeQuote(q);
        bool rbad = w[0] == 0 || w[0] >> 160 != 0 || w[2] >> 160 != 0 || w[3] >> 160 != 0 || w[4] >> 160 != 0 || w[1] > 10000
            || w[7] > 10000 || w[5] > type(uint32).max || w[11] > type(uint32).max || w[12] > type(uint32).max || w[13] > 1
            || (w[2] == 0 && (w[3] != 0 || w[4] != 0));
        assertEq(bad, rbad);
        for (uint256 i = 0; i < 14; i++) assertEq(got[i], w[i]);
        (bool bad2,) = v.decodeQuote(abi.encodePacked(q, junk));
        assertTrue(bad2, "449 bytes are no quote");
    }

    // ---- the draw (standard s4)

    /// The draw over the pool's bits (standard s4): the member at the place of index keccak(caseId, seed, seat) mod n
    /// among the pool's places not yet drawn, in the order of the panel; nobody where none is left.
    function testFuzz_draw(uint256 seed, uint16 nm) public view {
        uint256 n = bound(nm, 1, 600);
        address[] memory members = new address[](n);
        bytes32[] memory words = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) {
            members[i] = address(uint160(0x100 + uint256(keccak256(abi.encode(seed, i))) % 64));
            words[i] = keccak256("w");
        }
        uint256 nw = (n + 255) / 256;
        uint256[] memory eligible = new uint256[](nw);
        uint256[] memory drawn = new uint256[](nw);
        for (uint256 i = 0; i < n; i++) {
            uint256 r = uint256(keccak256(abi.encode(seed, "bits", i)));
            if (r % 3 != 0) eligible[i >> 8] |= 1 << (i & 255);
            if ((r >> 8) % 4 == 0) drawn[i >> 8] |= 1 << (i & 255);
        }
        address[5] memory parties = [address(0xA1), address(0xB1), address(0xA2), address(0xA3), address(0xB2)];
        uint256[9] memory w;
        w[0] = uint256(keccak256(abi.encode(seed, "case")));
        w[1] = seed % 50;
        w[5] = uint256(keccak256(abi.encode(seed, "seed")));
        w[6] = uint256(keccak256(abi.encode(members, words)));
        w[7] = 1;
        (address m, uint256 place, bytes memory data) = v.draw(w, parties, members, words, new address[](0), eligible, drawn);
        assertEq(data.length, 0);
        // the places left, built here one by one
        uint256[] memory left = new uint256[](n);
        uint256 k;
        for (uint256 i = 0; i < n; i++) {
            bool e = (eligible[i >> 8] >> (i & 255)) & 1 == 1;
            bool d = (drawn[i >> 8] >> (i & 255)) & 1 == 1;
            if (e && !d) left[k++] = i;
        }
        if (k == 0) {
            assertEq(m, address(0));
            return;
        }
        uint256 pick = uint256(keccak256(abi.encodePacked(bytes32(w[0]), bytes32(w[5]), uint64(w[1])))) % k;
        assertEq(place, left[pick], "the place drawn");
        assertEq(m, members[left[pick]], "the member at it");
    }

    /// A router's index stands for the member's first place in the panel.
    function testFuzz_placeOf(uint256 seed, uint8 nm, uint8 idx) public view {
        uint256 n = bound(nm, 1, 64);
        address[] memory members = new address[](n);
        for (uint256 i = 0; i < n; i++) members[i] = address(uint160(1 + uint256(keccak256(abi.encode(seed, i))) % 9));
        uint256 index = bound(idx, 0, n - 1);
        uint256 first;
        while (members[first] != members[index]) first++;
        assertEq(v.placeOf(members, index), first);
    }

    function testFuzz_drawRouterView(uint256 seed) public view {
        address[] memory members = new address[](3);
        bytes32[] memory words = new bytes32[](3);
        for (uint256 i = 0; i < 3; i++) {
            members[i] = address(uint160(seed >> (i * 20)));
            words[i] = bytes32(seed);
        }
        address[5] memory parties = [address(1), address(2), address(3), address(4), address(5)];
        address[] memory seated = new address[](1);
        seated[0] = members[1];
        uint256[9] memory w = [seed, 1, seed >> 1, uint256(uint160(seed >> 2)), seed >> 3, seed | 1, 0, 1, 7];
        w[6] = uint256(keccak256(abi.encode(members, words)));
        (address m,, bytes memory data) = v.draw(w, parties, members, words, seated, new uint256[](1), new uint256[](1));
        assertEq(m, address(0));
        assertEq(keccak256(data), keccak256(_want(w, parties, members, seated)), "the router's view");
    }

    function _want(uint256[9] memory w, address[5] memory parties, address[] memory members, address[] memory seated)
        internal
        view
        returns (bytes memory)
    {
        address[] memory ps = new address[](5);
        for (uint256 i = 0; i < 5; i++) ps[i] = parties[i];
        RouteView memory rv;
        rv.caseId = bytes32(w[0]);
        rv.seat = 1;
        rv.termsHash = bytes32(w[2]);
        rv.token = address(uint160(w[3]));
        rv.amount = w[4];
        rv.parties = ps;
        rv.members = members;
        rv.seated = seated;
        rv.seed = bytes32(w[5]);
        rv.blockTime = uint64(block.timestamp);
        rv.chainId = block.chainid;
        rv.venue = address(this);
        return abi.encodeCall(IGaleedRouter.route, (rv));
    }
}

contract LogicStub {
    mapping(address => mapping(bytes32 => bool)) internal c;

    function set(address k, bytes32 d) external {
        c[k][d] = true;
    }

    function consented(address k, bytes32 d) external view returns (bool) {
        return c[k][d];
    }
}
