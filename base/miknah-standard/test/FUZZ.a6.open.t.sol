// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {A6Coin} from "./FUZZ.a6.coin.t.sol";
import {ProgRouter} from "./Fuzz.Support.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// A feed in every state a feed can be in.
contract A6Feed {
    int256 public answer;
    uint256 public decimals_;
    uint256 public updatedAt;
    uint8 public mood; // 1 reverts, 2 answers four words

    function set(int256 a, uint256 d, uint256 u, uint8 m) external {
        (answer, decimals_, updatedAt, mood) = (a, d, u, m);
    }

    function decimals() external view returns (uint256) {
        return decimals_;
    }

    function latestRoundData() external view {
        if (mood == 1) revert("feed");
        (int256 a, uint256 u, uint256 n) = (answer, updatedAt, mood == 2 ? 128 : 160);
        assembly ("memory-safe") {
            let p := mload(0x40)
            mstore(p, 1)
            mstore(add(p, 32), a)
            mstore(add(p, 64), u)
            mstore(add(p, 96), u)
            mstore(add(p, 128), 1)
            return(p, n)
        }
    }
}

/// One opening drawn at random and, from none to three things wrong with it, what the standard's text (s5, s2a, s4) says
/// `init` answers: the earliest refusal in its order, or an escrow whose every figure is computed here a second time, in
/// 512 bits by long division. Amounts run from one unit to 2^256 - 1, decimals from 0 to 36, prices to 2^128 - 1.
contract FuzzA6Opening is MiknahBase {
    // what can be wrong, in the order s5 decides it
    uint256 internal constant ADDRESS = 1;
    uint256 internal constant EXPIRED = 2;
    uint256 internal constant TERMS = 3;
    uint256 internal constant JUDGE = 4;
    uint256 internal constant QUOTE = 5;
    uint256 internal constant SERVING_WORD = 6;
    uint256 internal constant PAYING_WORD = 7;
    uint256 internal constant BOND = 8;
    uint256 internal constant TAKEN = 9;
    uint256 internal constant STALE = 10;
    uint256 internal constant PANEL = 11;
    uint256 internal constant PULL = 12;

    A6Coin internal coin;
    A6Coin internal unit;
    A6Feed internal feedT;
    A6Feed internal feedU;
    address internal constant GUILD = address(0x6A60);
    address internal constant NOBODY = address(0x5A60);
    address[3] internal bench_;

    uint256[2][2] internal pk; // of each side: the key the terms record, the key in office
    address[2] internal rec;
    address[2] internal fnd;
    address internal pay_;
    bool internal guildTrack;
    bool internal byRef;
    uint256 internal wrong; // one bit for each of the above
    uint8 internal guard;
    uint8 internal panelFault;
    bytes internal terms; // the terms as they are sent
    bytes internal quote;
    address[] internal members;
    bytes32[] internal words;
    address[] internal handed;
    ProgRouter internal router;
    Miknah internal inst;
    uint256 internal now0;

    // the figures, computed here
    uint256[4] internal priced; // fixed, least, most, cap
    bool internal over;
    bool internal overPriced; // one of the quote's four amounts, and not a sum of the escrow
    uint256 internal dep;
    uint256 internal res;
    uint256 internal lf;
    bytes[2] internal slot;
    address internal sender;

    // counts for a run's reader
    mapping(bytes4 => uint256) internal said;
    uint256 internal openedN;
    uint256 internal bigN;

    function setUp() public {
        setUpBase();
        for (uint256 i = 0; i < 3; i++) bench_[i] = address(uint160(0x7A60 + i));
    }

    function _r(uint256 a, uint256 b) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(a, b)));
    }

    function _in(uint256 x, uint256 lo, uint256 hi) internal pure returns (uint256) {
        return hi - lo == type(uint256).max ? x : lo + x % (hi - lo + 1);
    }

    /// A number of any size, as likely of one length in bits as of another.
    function _any(uint256 r, uint256 bits) internal pure returns (uint256) {
        uint256 k = 1 + r % bits;
        uint256 x = _r(r, 1);
        return _r(r, 2) % 12 == 0 ? type(uint256).max >> (256 - k) : (x >> (256 - k)) | 1;
    }

    function _has(uint256 f) internal view returns (bool) {
        return wrong >> f & 1 == 1;
    }

    // ------------------------------------------------------------------ whole numbers, the long way

    /// x * y as two words, by halves.
    function _times(uint256 x, uint256 y) internal pure returns (uint256 hi, uint256 lo) {
        unchecked {
            uint256 m = type(uint128).max;
            uint256 a = (x & m) * (y & m);
            uint256 b = (x >> 128) * (y & m);
            uint256 c = (x & m) * (y >> 128);
            uint256 mid = (a >> 128) + (b & m) + (c & m);
            lo = (mid << 128) | (a & m);
            hi = (x >> 128) * (y >> 128) + (b >> 128) + (c >> 128) + (mid >> 128);
        }
    }

    /// x * y / d bit by bit, and whether anything was left; not `ok` where the quotient passes one word.
    function _ratio(uint256 x, uint256 y, uint256 d) internal pure returns (uint256 q, bool rest, bool ok) {
        unchecked {
            (uint256 hi, uint256 lo) = _times(x, y);
            if (hi >= d) return (0, false, false);
            uint256 r = hi;
            for (uint256 i = 0; i < 256; i++) {
                bool carry = r >> 255 == 1;
                r = (r << 1) | (lo >> 255);
                lo <<= 1;
                q <<= 1;
                if (carry || r >= d) (r, q) = (r - d, q | 1);
            }
            return (q, r != 0, true);
        }
    }

    function _bps(uint256 x, uint256 b) internal pure returns (uint256 q) {
        (q,,) = _ratio(x, b, 10000);
    }

    /// Sums that stop the count where they pass one word.
    function _plus(uint256 a, uint256 b) internal returns (uint256 c) {
        unchecked {
            c = a + b;
            if (c < a) over = true;
        }
    }

    // ------------------------------------------------------------------ the draw

    function _persons(uint256 r) internal {
        for (uint256 s = 0; s < 2; s++) {
            pk[s][0] = uint256(keccak256(abi.encode("a6 opening", r, s))) >> 4;
            pk[s][1] = pk[s][0];
            rec[s] = vm.addr(pk[s][0]);
            fnd[s] = _r(r, 20 + s) % 2 == 0 ? rec[s] : address(uint160(0x5A6100 + s));
        }
        uint256 x = _r(r, 22) % 3;
        pay_ = x == 0 ? rec[0] : x == 1 ? fnd[0] : address(0x5A61F0);
    }

    function _handOn(uint256 s) internal {
        uint256 next = uint256(keccak256(abi.encode("a6 next", pk[s][1]))) >> 4;
        vm.prank(vm.addr(pk[s][1]));
        sbook.declare(vm.addr(next));
        vm.prank(vm.addr(next));
        sbook.accede(vm.addr(pk[s][1]));
        pk[s][1] = next;
    }

    function _fundNow(uint256 s) internal view returns (address) {
        return fnd[s] == rec[s] ? vm.addr(pk[s][1]) : fnd[s];
    }

    function _quoteOf(uint256 r) internal view returns (Q memory q) {
        q.token = address(coin);
        q.premiumBps = uint16(_r(r, 30) % 4 == 0 ? 0 : _r(r, 31) % 10001);
        q.feeBps = uint16(_r(r, 32) % 3 == 0 ? 0 : _r(r, 33) % 10001);
        uint256 bits = _r(r, 29) % 3 == 0 ? 256 : 90;
        q.feeFixed = _r(r, 34) % 2 == 0 ? 0 : _any(_r(r, 35), bits);
        q.feeMin = _r(r, 36) % 2 == 0 ? 0 : _any(_r(r, 37), bits);
        q.feeMax = _r(r, 38) % 2 == 0 ? 0 : _any(_r(r, 39), bits);
        q.amountCap = _r(r, 40) % 3 != 0 ? 0 : _any(_r(r, 41), 256);
        q.rulingWindow = uint32(_in(_r(r, 42), 1, 20 days));
        q.offerWindow = uint32(_in(_r(r, 43), 1, 5 days));
        q.autoAccept = _r(r, 44) % 2 == 0;
        if (!byRef) return q;
        q.feeUnit = address(unit);
        q.feedToken = _r(r, 45) % 4 == 0 ? address(0) : address(feedT);
        q.feedUnit = _r(r, 46) % 4 == 0 ? address(0) : address(feedU);
        q.maxStale = uint32(_r(r, 47) % 3 == 0 ? 0 : _r(r, 48) % 2 days);
    }

    function _termsOf(uint256 r) internal returns (ContractTerms memory t) {
        t = namedTerms(bench_[_r(r, 50) % 3], quote);
        Offer memory o = t.offer;
        (o.servingKey, o.servingFund, o.servingPayout, o.token) = (rec[0], fnd[0], pay_, address(coin));
        (t.payingKey, t.payingFund) = (rec[1], fnd[1]);
        if (_r(r, 51) % 2 == 0) (o.payingKey, o.payingFund) = (rec[1], fnd[1]);
        o.fee = _any(_r(r, 52), _r(r, 53) % 2 == 0 ? 256 : 128);
        o.inAdvance = _r(r, 54) % 2 == 0;
        uint256 most = type(uint256).max / o.fee;
        o.depositPeriods = uint32(_r(r, 55) % ((most > 5 ? 5 : most) + 1));
        uint256 part = o.depositPeriods * o.fee;
        uint256 room = type(uint256).max - part;
        if (part >= o.fee && _r(r, 56) % 2 == 0) {
            uint256 e = _r(r, 57) % (part - o.fee + 1);
            o.depositExtra = e > uint256(type(int256).max) ? type(int256).min : -int256(e);
        } else {
            if (room > uint256(type(int256).max)) room = uint256(type(int256).max);
            uint256 least = part >= o.fee ? 0 : o.fee - part;
            // dues past 2^255 cannot be covered by the extra alone
            if (least > room) (o.fee, least) = (1 + (o.fee >> 2), 1 + (o.fee >> 2));
            uint256 e = _any(_r(r, 58), 255);
            o.depositExtra = int256(e < least ? least : e > room ? room : e);
        }
        o.bond = !o.inAdvance && _r(r, 59) % 4 == 0 ? 0 : _any(_r(r, 60), _r(r, 61) % 2 == 0 ? 256 : 100);
        o.servingRowBy = uint8(_r(r, 62) % 2);
        o.period = uint32(_in(_r(r, 63), 1, 40 days));
        o.claimTypes[0].claimWindow = uint32(_r(r, 64) % 30 days);
        // the pick is one of several, the rest known by their digests alone
        uint256 n = 1 + _r(r, 65) % 3;
        Candidate memory c = o.candidates[0];
        if (guildTrack) (c.judge, c.guild) = (address(0), GUILD);
        o.candidates = new Candidate[](n);
        t.pick = uint8(_r(r, 66) % n);
        for (uint256 i = 0; i < n; i++) o.candidates[i] = i == t.pick ? c : Candidate(address(uint160(0x9000 + i)), address(0), WORD, bytes32(i));
    }

    /// One rule of the terms broken and no earlier one (`BadTerms` names the first).
    function _break(ContractTerms memory t, uint8 g) internal view {
        Offer memory o = t.offer;
        if (g == 1) t.payingKey = o.servingKey;
        else if (g == 2) (o.payingKey, o.payingFund) = (t.payingKey, address(uint160(t.payingFund) ^ 1));
        else if (g == 3) o.servingPayout = address(0);
        else if (g == 4) o.token = address(0);
        else if (g == 5) (o.notice, o.period) = o.fee % 2 == 0 ? (uint32(0), o.period) : (uint32(1), uint32(0));
        else if (g == 6) (o.depositPeriods, o.depositExtra) = (1, -1);
        else if (g == 7) (o.inAdvance, o.bond) = (true, 0);
        else if (g == 8) o.claimTypes = new ClaimType[](0);
        else if (g == 9) o.claimTypes[1].noJudgeRung = 3;
        else if (g == 10) o.claimTypes[0].ladder[2].escrowBps = 10001;
        else if (g == 11) o.claimTypes[1].ladder[1].unpaidBps = 1;
        else if (g == 12) o.claimTypes[1].ladder[0].periods = 1;
        else if (g == 13) o.claimTypes[1].classHash = o.claimTypes[0].classHash;
        else if (g == 14) o.candidates = new Candidate[](0);
        else if (g == 15) o.candidates[t.pick].amanahHash = 0;
        else if (g == 16) o.candidates[t.pick] = Candidate(t.payingKey, address(0), WORD, o.candidates[t.pick].quoteHash);
        else if (g == 17) (o.candidates, t.pick) = (_twice(o.candidates[t.pick]), 1);
        else if (g == 18) t.pick = uint8(o.candidates.length);
        else if (g == 19) o.termsHash = 0;
        else o.nonce = 1 << 53;
    }

    function _twice(Candidate memory c) internal pure returns (Candidate[] memory cs) {
        cs = new Candidate[](2);
        (cs[0], cs[1]) = (c, c);
    }

    /// The feeds and the two decimals, answering; the wrong ones are set at the last moment.
    function _market(uint256 r) internal {
        coin = new A6Coin();
        unit = new A6Coin();
        (feedT, feedU) = (new A6Feed(), new A6Feed());
        coin.count(uint8(_r(r, 70) % 5 == 0 ? 36 : _r(r, 71) % 37));
        unit.count(uint8(_r(r, 72) % 5 == 0 ? 36 : _r(r, 73) % 37));
        this.quoteMarket(r);
        for (uint256 s = 0; s < 2; s++) {
            coin.mint(fnd[s], type(uint256).max);
            vm.prank(fnd[s]);
            coin.approve(address(logic), type(uint256).max);
        }
    }

    /// Prices of this second, or as old as the quote lets them be.
    function quoteMarket(uint256 r) external {
        uint256 old = quote.length != 448 ? 0 : uint256(this.word(5));
        if (old > 2 days) old = 0; // a byte of the quote was changed
        uint256 t = vm.getBlockTimestamp();
        feedT.set(int256(_any(_r(r, 74), 128)), _r(r, 75) % 37, t - (_r(r, 76) % 2 == 0 ? 0 : old), 0);
        feedU.set(int256(_any(_r(r, 77), 128)), _r(r, 78) % 37, t - (_r(r, 79) % 2 == 0 ? 0 : _r(r, 80) % (old + 1)), 0);
    }

    function word(uint256 i) external view returns (bytes32) {
        return bytes32(abi.decode(quote, (uint256[14]))[i]);
    }

    function _panel(uint256 r, uint256 bad) internal {
        uint256 n = _in(_r(r, 90), 1, 5);
        for (uint256 i = 0; i < n; i++) {
            uint256 x = _r(r, 91 + i);
            // now and then a stranger to the pool: a party, zero, a repeat
            address m = x % 6 == 0 ? rec[(x >> 8) % 2] : x % 11 == 0 ? address(0) : bench_[(x >> 16) % 3];
            if (bad == 4) m = i % 2 == 0 ? rec[(x >> 8) % 2] : address(0);
            members.push(i == n - 1 && bad != 4 ? bench_[0] : m);
            words.push(bad == 3 ? keccak256("another word") : WORD);
        }
        if (_r(r, 96) % 3 == 0 && bad != 4) router = new ProgRouter();
        // beside the record that serves, others that do not: an earlier one, a later one that has run out
        if (_r(r, 97) % 2 == 0 && bad != 1) _another(900 days);
        if (bad != 1) {
            bytes32 key = logic.PROXY_CODEHASH();
            vm.prank(GUILD, GUILD);
            pbook.engage(key, members, words, bytes32(0), uint64(vm.getBlockTimestamp() + 800 days), address(router));
        }
        if (_r(r, 98) % 2 == 0) {
            _another(1);
            vm.warp(vm.getBlockTimestamp() + 2);
        }
        vm.roll(vm.getBlockNumber() + 1);
        handed = members;
        if (bad == 2) handed.push(bench_[2]);
    }

    function _another(uint256 life) internal {
        bytes32 key = logic.PROXY_CODEHASH();
        uint64 until = uint64(vm.getBlockTimestamp() + life);
        vm.prank(GUILD, GUILD);
        pbook.engage(key, _one(bench_[1]), _oneWord(WORD), bytes32(0), until, address(0));
    }

    // ------------------------------------------------------------------ what is to come

    /// The four amounts in the settlement token, and whether one passes a word: the price times the power of ten left after
    /// the cancelling is one word too (s5).
    function _price(Q memory q) internal {
        priced = [q.feeFixed, q.feeMin, q.feeMax, q.amountCap];
        if (!byRef || (q.feeFixed | q.feeMin | q.feeMax | q.amountCap) == 0) return;
        (uint256 pT, uint256 dT) = q.feedToken == address(0) ? (1, 0) : (uint256(feedT.answer()), feedT.decimals_());
        (uint256 pU, uint256 dU) = q.feedUnit == address(0) ? (1, 0) : (uint256(feedU.answer()), feedU.decimals_());
        uint256 up = dT + coin.decimals();
        uint256 down = dU + unit.decimals();
        (uint256 num, uint256 den) = (pU, pT);
        for (; up > down; up--) num = _ten(num);
        for (; down > up; down--) den = _ten(den);
        if (over) return;
        for (uint256 i = 0; i < 4; i++) {
            (uint256 z, bool rest, bool ok) = _ratio(priced[i], num, den);
            if (!ok || (rest && z == type(uint256).max)) over = true;
            else priced[i] = rest ? z + 1 : z;
        }
    }

    function _ten(uint256 x) internal returns (uint256) {
        if (over || x > type(uint256).max / 10) {
            over = true;
            return 1;
        }
        return x * 10;
    }

    function _figures(ContractTerms memory t, Q memory q) internal {
        _price(q);
        overPriced = over;
        if (over) return;
        Offer memory o = t.offer;
        uint256 part = o.depositPeriods * o.fee;
        unchecked {
            dep = part + uint256(o.depositExtra); // the terms' own rule keeps it inside a word
        }
        res = _bps(part, q.premiumBps);
        lf = _plus(priced[0], _bps(dep > o.bond ? dep : o.bond, q.feeBps));
        if (priced[1] != 0 && lf < priced[1]) lf = priced[1];
        if (priced[2] != 0 && lf > priced[2] && !over) lf = priced[2];
        uint256 all = _plus(_plus(dep, res), lf);
        if (o.servingRowBy == 0) all = _plus(all, lf);
        else _plus(o.bond, lf);
        _plus(o.fee, _bps(o.fee, q.premiumBps));
    }

    /// The answer the text gives: the earliest of what is wrong; the funds' bindings are not read where a price does not
    /// answer or a priced amount passes a word.
    function _expect(ContractTerms memory t) internal view returns (bytes memory) {
        if (_has(ADDRESS)) return abi.encodeWithSelector(MiknahVerifier.WrongAddress.selector);
        if (_has(EXPIRED)) return abi.encodeWithSelector(MiknahStore.Expired.selector);
        if (_has(TERMS)) return abi.encodeWithSelector(MiknahStore.BadTerms.selector, guard);
        if (_has(JUDGE)) return abi.encodeWithSelector(MiknahStore.PartyJudge.selector);
        if (_has(QUOTE)) return abi.encodeWithSelector(MiknahStore.BadQuote.selector);
        if (_has(SERVING_WORD)) return abi.encodeWithSelector(MiknahVerifier.BadServingSig.selector);
        if (_has(PAYING_WORD)) return abi.encodeWithSelector(MiknahVerifier.BadPayingSig.selector);
        if (_has(BOND) && !_has(STALE) && !overPriced) return abi.encodeWithSelector(MiknahStore.FundUnbound.selector);
        if (_has(TAKEN)) return abi.encodeWithSelector(MiknahStore.OfferTaken.selector);
        if (_has(STALE)) return abi.encodeWithSelector(MiknahStore.RateStale.selector);
        if (over) return abi.encodeWithSelector(MiknahStore.FeeOverflow.selector);
        if (priced[3] != 0 && t.offer.fee > priced[3]) return abi.encodeWithSelector(MiknahStore.OverCap.selector);
        if (_has(PANEL)) {
            if (panelFault == 0) return abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(21));
            bytes4[4] memory w = [
                MiknahVerifier.NoPanel.selector, MiknahVerifier.PanelMismatch.selector, MiknahVerifier.PanelWord.selector, MiknahVerifier.NoMembers.selector
            ];
            return abi.encodeWithSelector(w[panelFault - 1]);
        }
        // one address holds both sides' sums, in one word
        if (_has(PULL) || !_fits(t)) return abi.encodeWithSelector(MiknahStore.TransferFailed.selector);
        return "";
    }

    function _fits(ContractTerms memory t) internal view returns (bool) {
        uint256 a = dep + res + lf + (t.offer.servingRowBy == 0 ? lf : 0);
        uint256 b = t.offer.bond + (t.offer.servingRowBy == 1 ? lf : 0);
        return b <= type(uint256).max - a;
    }

    // ------------------------------------------------------------------ one opening

    /// From none to three things wrong, each of a kind the track and the quote allow.
    function _wrongs(uint256 r) internal {
        uint256 n = r % 8 < 3 ? 0 : 1 + (r >> 8) % 3;
        for (uint256 i = 0; i < n; i++) {
            uint256 f = 1 + _r(r, i) % 12;
            if (f == STALE && !byRef) f = PULL;
            if (f == JUDGE && guildTrack) f = PANEL;
            // an offer is spent by a contract that opened under it, whose terms and quote were right
            if (f == TAKEN && (wrong & ~((1 << EXPIRED) | (1 << STALE) | (1 << PULL) | (1 << SERVING_WORD) | (1 << PAYING_WORD))) != 0) continue;
            if (_has(TAKEN) && f != EXPIRED && f != STALE && f != PULL && f != SERVING_WORD && f != PAYING_WORD) continue;
            wrong |= 1 << f;
        }
        guard = uint8(1 + _r(r, 5) % 20);
        panelFault = guildTrack ? uint8(1 + _r(r, 6) % 4) : 0;
    }

    function open(uint256 r) external returns (bool ok) {
        guildTrack = _r(r, 1) % 2 == 0;
        byRef = _r(r, 2) % 2 == 0;
        _wrongs(_r(r, 3));
        _persons(r);
        _market(r);
        this.paper(r);
        this.stage(r);
        this.sign(r);
        this.early(r);
        return this.send(r);
    }

    /// The quote and the terms.
    function paper(uint256 r) external {
        quote = encodeQuote(_quoteOf(r));
        this.quoteMarket(r);
        if (guildTrack) _panel(r, _has(PANEL) ? panelFault : 0);
        else if (_has(PANEL)) (members, words, handed) = (_one(bench_[0]), _oneWord(WORD), _one(bench_[0]));
        ContractTerms memory t = _termsOf(r);
        if (_has(TERMS)) {
            // a guard of the named track on a guild's, and of a deposit the dues cannot spare
            if (guard == 6 && t.offer.fee == 0) guard = 5;
            _break(t, guard);
        }
        if (_has(QUOTE)) _badQuote(t, _r(r, 7));
        terms = abi.encode(t);
    }

    function _one(address a) internal pure returns (address[] memory x) {
        x = new address[](1);
        x[0] = a;
    }

    function _oneWord(bytes32 a) internal pure returns (bytes32[] memory x) {
        x = new bytes32[](1);
        x[0] = a;
    }

    /// Bytes that are not the quote's, or that are and break a rule of its form (`miknah.terms/1` s3.2).
    function _badQuote(ContractTerms memory t, uint256 r) internal {
        uint256 k = r % 7;
        if (k == 0) {
            quote[40 + r % 300] ^= 0x01; // other bytes than the digest names
            return;
        }
        uint256[14] memory w = abi.decode(quote, (uint256[14]));
        if (k == 1) w[0] = uint256(uint160(address(unit)));
        else if (k == 2) w[1] = 10001;
        else if (k == 3) w[7] = 10001;
        else if (k == 4) w[13] = 2;
        else if (k == 5) w[11] = 1 << 32;
        else (w[2], w[3]) = (0, uint256(uint160(address(feedT))));
        quote = abi.encode(w);
        if (t.offer.candidates.length > t.pick) t.offer.candidates[t.pick].quoteHash = keccak256(quote);
    }

    /// The chain as the opening finds it: the keys moved on, the funds bound, the offer spent, the clock.
    function stage(uint256 r) external {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        inst = Miknah(instanceOf(t));
        for (uint256 s = 0; s < 2; s++) {
            if (fnd[s] != rec[s] && !(_has(BOND) && (s == _r(r, 8) % 2 || fnd[1 - s] == rec[1 - s]))) {
                vm.prank(fnd[s]);
                logic.acceptFunding(rec[s]);
            }
        }
        // where both funds are the sides' own keys there is nothing to be unbound
        if (fnd[0] == rec[0] && fnd[1] == rec[1]) wrong &= ~(uint256(1) << BOND);
        if (_has(TAKEN)) this.spend(r);
        for (uint256 s = 0; s < 2; s++) if (_r(r, 9 + s) % 3 == 0) _handOn(s);
        if (_has(JUDGE)) this.judgeTakesUp(r);
        for (uint256 s = 0; s < 2; s++) this.purse(s, _has(PULL) && (s == 1 || t.offer.bond == 0));
        if (_has(EXPIRED)) vm.warp(t.offer.expiry + 1 + _r(r, 11) % 90 days);
        else if (_r(r, 12) % 3 == 0) vm.warp(t.offer.expiry);
        this.quoteMarket(r);
        if (_has(STALE)) this.spoil(_r(r, 13));
    }

    function purse(uint256 s, bool empty) external {
        address f = _fundNow(s);
        uint256 has = coin.held(f);
        coin.mint(f, type(uint256).max - has);
        vm.prank(f);
        coin.approve(address(logic), empty ? 0 : type(uint256).max);
    }

    /// The judge the pick names takes a party's record up.
    function judgeTakesUp(uint256 r) external {
        uint256 s = _r(r, 14) % 2;
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        if (t.pick >= t.offer.candidates.length || t.offer.candidates[t.pick].judge == address(0)) {
            wrong &= ~(uint256(1) << JUDGE); // the terms broken before it name none
            return;
        }
        address j = t.offer.candidates[t.pick].judge;
        if (sbook.current(j) != j || j == rec[0] || j == rec[1]) return;
        vm.prank(vm.addr(pk[s][1]));
        sbook.declare(j);
        vm.prank(j);
        sbook.accede(vm.addr(pk[s][1]));
    }

    /// Another contract opened under the offer: another fund on the paying side.
    function spend(uint256 r) external {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        if (t.offer.payingKey != address(0)) {
            (t.offer.payingKey, t.offer.payingFund) = (address(0), address(0));
            terms = abi.encode(t);
            inst = Miknah(instanceOf(t));
        }
        this.quoteMarket(r);
        this.figures();
        // what the first contract costs must be there, and the first must open
        if (over || (priced[3] != 0 && t.offer.fee > priced[3]) || !_fits(t)) {
            wrong &= ~(uint256(1) << TAKEN);
            _clear();
            return;
        }
        _clear();
        t.payingFund = address(0x5A61AA);
        coin.mint(t.payingFund, type(uint256).max);
        vm.startPrank(t.payingFund);
        coin.approve(address(logic), type(uint256).max);
        logic.acceptFunding(rec[1]);
        vm.stopPrank();
        Miknah other = deployProxy(t);
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        other.init(
            t, quote, sign(pk[0][0], verifier.digest(address(logic), oh)), sign(pk[1][0], verifier.digest(address(other), id)), handed, _wordsFor(handed.length)
        );
    }

    function _clear() internal {
        delete priced;
        (over, overPriced, dep, res, lf) = (false, false, 0, 0, 0);
    }

    function asQuote() external view returns (Q memory q) {
        uint256[14] memory w = abi.decode(quote, (uint256[14]));
        (q.token, q.premiumBps, q.feeUnit, q.feedToken, q.feedUnit) =
            (address(uint160(w[0])), uint16(w[1]), address(uint160(w[2])), address(uint160(w[3])), address(uint160(w[4])));
        (q.maxStale, q.feeFixed, q.feeBps, q.feeMin, q.feeMax, q.amountCap) = (uint32(w[5]), w[6], uint16(w[7]), w[8], w[9], w[10]);
        (q.rulingWindow, q.offerWindow, q.autoAccept) = (uint32(w[11]), uint32(w[12]), w[13] == 1);
    }

    function figures() external {
        _figures(abi.decode(terms, (ContractTerms)), this.asQuote());
    }

    /// One of the ways a price does not answer.
    function spoil(uint256 r) external {
        Q memory q = this.asQuote();
        uint256 t = vm.getBlockTimestamp();
        A6Feed f = q.feedToken != address(0) && (q.feedUnit == address(0) || r % 2 == 0) ? feedT : feedU;
        uint256 k = (r >> 8) % 8;
        if ((q.feedToken == address(0) && q.feedUnit == address(0)) || k == 7) return unit.count(uint8(37 + (r >> 16) % 200));
        if (k == 0) f.set(f.answer(), 0, t, 1);
        else if (k == 1) f.set(f.answer(), 0, t, 2);
        else if (k == 2) f.set(-int256(r >> 16 & 1), 0, t, 0);
        else if (k == 3) f.set(int256(uint256(1) << 128), 0, t, 0);
        else if (k == 4) f.set(f.answer(), 0, t + 1, 0);
        else if (k == 5) f.set(f.answer(), 0, t - q.maxStale - 1, 0);
        else f.set(f.answer(), 37 + (r >> 16) % 300, t, 0);
    }

    /// Each side's word in one of its three forms, or in a form that is none.
    function sign(uint256 r) external {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        bytes32[2] memory d = [verifier.digest(address(logic), oh), verifier.digest(address(inst), id)];
        uint256 by = _r(r, 100) % 3; // either side's key in office, or nobody
        sender = by == 2 ? NOBODY : vm.addr(pk[by][1]);
        for (uint256 s = 0; s < 2; s++) this.oneWordOf(s, d[s], by == s, _has(s == 0 ? SERVING_WORD : PAYING_WORD), _r(r, 101 + s));
        // the judge that took a side's record up is that side's key in office: whatever that side gave is out of office
    }

    function oneWordOf(uint256 s, bytes32 d, bool sends, bool bad, uint256 r) external {
        bool office = pk[s][0] == pk[s][1];
        uint256 k = r % 4;
        if (bad) {
            if (k == 0) slot[s] = sign(pk[1 - s][1], d); // the other side's
            else if (k == 1) slot[s] = office ? sign(pk[s][0], keccak256(abi.encode(d))) : sign(pk[s][0], d); // of another paper, or of a key handed on
            else if (k == 2 && !office) slot[s] = sign(pk[s][1], d); // of the key in office, where the terms record another
            else if (sends) sender = NOBODY; // nothing said
            return;
        }
        if (sends && k == 0) return;
        if (office && k != 1) {
            slot[s] = sign(pk[s][0], d);
            return;
        }
        vm.prank(sbook.current(rec[s]));
        logic.consent(rec[s], d);
    }

    /// Before the opening: somebody has put the proxy there, sent it money, or tried it with other papers.
    function early(uint256 r) external {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        (bytes32 id,) = contractIdOf(t);
        deployThrough(id, proxyInitcode());
        // a record of the opening's own block is not the latest yet
        if (guildTrack && _r(r, 111) % 2 == 0) _another(900 days);
        if (_r(r, 110) % 3 == 0) {
            Offer memory o = t.offer;
            (uint256 n, uint256 e) = (o.nonce, o.expiry);
            (o.nonce, o.expiry) = (n + 1, type(uint256).max);
            (bool ok, bytes memory why) = address(inst).call(abi.encodeCall(Miknah.init, (t, quote, slot[0], slot[1], handed, _wordsFor(handed.length))));
            assertTrue(!ok && bytes4(why) == MiknahVerifier.WrongAddress.selector, "opened under other terms");
            (o.nonce, o.expiry) = (n, e);
        }
        if (_has(ADDRESS)) {
            // the terms sent are not the ones the address was made of
            t.offer.dueOffset ^= 1;
            terms = abi.encode(t);
        }
    }

    function _wordsFor(uint256 n) internal view returns (bytes32[] memory w) {
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) w[i] = i < words.length ? words[i] : WORD;
    }

    function send(uint256) external returns (bool ok) {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        if (!_has(QUOTE) && !_has(TERMS)) this.figures();
        bytes memory want = _expect(t);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, slot[0], slot[1], handed, _wordsFor(handed.length)));
        bytes memory why;
        vm.recordLogs();
        vm.prank(sender, sender);
        (ok, why) = address(inst).call(data);
        if (!ok) said[bytes4(why)]++;
        assertEq(why, want, "the answer the text gives");
        assertEq(ok, want.length == 0);
        assertEq(logic.opened(address(inst)), ok, "recorded where it opened");
        if (!ok) {
            assertEq(coin.moved(_fundNow(0), address(inst)) + coin.moved(_fundNow(1), address(inst)), 0, "money moved by an opening refused");
            return false;
        }
        openedN++;
        if (dep > type(uint128).max || t.offer.bond > type(uint128).max) bigN++;
        this.stands(vm.getRecordedLogs());
        (ok, why) = address(inst).call(data);
        assertTrue(!ok && bytes4(why) == MiknahStore.AlreadyInitialized.selector, "opened twice");
        (ok, why) = address(logic).call(data);
        assertTrue(!ok && bytes4(why) == MiknahStore.NotInstance.selector, "the logic opened");
        return true;
    }

    /// The escrow, figure by figure, and the prices as they are said.
    function stands(Vm.Log[] calldata logs) external view {
        Offer memory o = abi.decode(terms, (ContractTerms)).offer;
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        assertEq(e.deposit, dep, "the deposit");
        assertEq(e.reserve, res, "the reserve");
        assertEq(e.bond, o.bond, "the bond");
        assertEq(e.lf, lf, "a row's fee");
        assertTrue(e.rowPaying == lf && e.rowServing == lf && e.depositTarget == dep && e.bondTarget == o.bond);
        assertEq(coin.moved(_fundNow(1), address(inst)), dep + res + lf + (o.servingRowBy == 0 ? lf : 0), "from the paying side");
        assertEq(coin.moved(_fundNow(0), address(inst)), o.bond + (o.servingRowBy == 1 ? lf : 0), "from the serving side");
        uint256 n;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].topics[0] != MiknahStore.Priced.selector) continue;
            n++;
            (address u, uint256 a, uint256 b, uint256 c, uint256 d,,, uint64 at) = abi.decode(logs[i].data, (address, uint256, uint256, uint256, uint256, uint256, uint256, uint64));
            assertTrue(u == address(unit) && a == priced[0] && b == priced[1] && c == priced[2] && d == priced[3], "the prices said");
            assertEq(at, this.rateAt(), "the second of the older price");
        }
        assertEq(n, byRef ? 1 : 0);
    }

    function rateAt() external view returns (uint256 at) {
        Q memory q = this.asQuote();
        at = vm.getBlockTimestamp();
        if (q.feedToken != address(0) && feedT.updatedAt() < at) at = feedT.updatedAt();
        if (q.feedUnit != address(0) && feedU.updatedAt() < at) at = feedU.updatedAt();
    }

    // ------------------------------------------------------------------ and to its end, whatever the sums

    /// A contract of any size lives a little and ends, and no sum it holds is ever too large for an act: everything that came
    /// in goes out.
    function live(uint256 r) external {
        ContractTerms memory t = abi.decode(terms, (ContractTerms));
        (bytes32 id,) = contractIdOf(t);
        MiknahBench b = MiknahBench(address(inst));
        for (uint256 i = 0; i < 8 && b.status().phase == 1; i++) this.toAJudge(id, _r(r, 200 + i));
        if (b.status().phase == 2) {
            if (_r(r, 210) % 2 == 0) this.onePeriod(0);
            for (uint256 i = 0; i < _r(r, 213) % 4; i++) this.link(_r(r, 220 + i), t.offer.servingRowBy);
            if (_r(r, 211) % 2 == 0) this.claims(id, _r(r, 212));
            this.over_(t);
        }
        assertEq(b.status().phase, 3, "it ends");
        this.emptied(id);
    }

    function toAJudge(bytes32 id, uint256 r) external {
        MiknahStore.Status memory s = MiknahBench(address(inst)).status();
        if (s.pendingDraw) {
            vm.roll(vm.getBlockNumber() + 1);
            if (address(router) != address(0)) router.set(uint8(r % 9 == 0 ? 1 : 0), (r >> 8) % handed.length);
            inst.redraw(handed, _wordsFor(handed.length));
            return;
        }
        address j = inst.seatOf(id, s.standing - 1).judge;
        bytes32 entry = sha256(RESIGNATION);
        vm.prank(j, j);
        if (r % 3 == 0) inst.resign(id, s.standing - 1, entry, RESIGNATION);
        else inst.accept(id, s.standing - 1);
    }

    /// A panic is no answer: what cannot be done is refused by a word of the standard's.
    function _try(address who, bytes memory data) internal returns (bool ok) {
        bytes memory why;
        vm.prank(who, who);
        (ok, why) = address(inst).call(data);
        assertTrue(ok || (why.length > 3 && bytes4(why) != bytes4(0x4e487b71)), "a panic");
        lastWhy = why;
    }

    function onePeriod(uint64 n) external {
        _try(vm.addr(pk[1][1]), abi.encodeCall(MiknahTerm.pay, (n)));
    }

    bytes internal lastWhy;
    uint256 internal linksN;
    uint256 internal linksOverCap;
    uint256 internal linksRefused;

    function _totals(uint8 rowBy) internal view returns (uint256 p, uint256 s) {
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        unchecked {
            p = e.deposit + e.reserve + e.lf + (rowBy == 0 ? e.lf : 0);
            s = e.bond + (rowBy == 1 ? e.lf : 0);
        }
    }

    /// What each side has brought in, less what it was credited, counted past one word.
    function _given() internal view returns (uint256 p, uint256 s) {
        (uint256 a, uint256 b,) = MiknahBench(address(inst)).paidOut();
        unchecked {
            p = coin.moved(_fundNow(1), address(inst)) - b;
            s = coin.moved(_fundNow(0), address(inst)) - a;
        }
    }

    function _signedAny(uint256 r) internal pure returns (int256 v) {
        uint256 x = _any(r, 255);
        v = _r(r, 3) % 2 == 0 ? int256(x) : -int256(x);
    }

    /// A link of any size: refused by a word of the standard's, or taken with an escrow of exactly the figures its document
    /// spells, each side having brought what its part grew by and the one-time sum it owes.
    function link(uint256 r, uint8 rowBy) external {
        MiknahBench b = MiknahBench(address(inst));
        Amendment memory a;
        uint256 base;
        (a.prev, a.seq, base,,) = b.head();
        a.seq++;
        a.items = new Item[](_r(r, 1) % 4);
        for (uint256 i = 0; i < a.items.length; i++) {
            uint256 x = _r(r, 2 + i);
            a.items[i] = Item(_signedAny(_r(x, 1)), uint8(x % 2), 0, 0);
            if (x % 7 == 0) a.items[i] = Item(int256(_any(_r(x, 2), 250)), 2, uint32(1 + (x >> 8) % 90 days), 0);
        }
        a.depositPeriods = uint32(1 + _r(r, 8) % 4);
        a.depositExtra = _r(r, 9) % 2 == 0 ? int256(0) : _signedAny(_r(r, 10));
        a.bond = _any(_r(r, 11), 256);
        (a.notice, a.amendmentHash) = (1, bytes32(r));
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        (uint256 p0, uint256 s0) = _totals(rowBy);
        (uint256 pg, uint256 sg) = _given();
        bool ok = _try(NOBODY, abi.encodeCall(MiknahTerm.register, (a, sign(pk[0][1], d), sign(pk[1][1], d))));
        if (!ok) {
            linksRefused++;
            if (keccak256(lastWhy) == keccak256(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, uint8(8)))) this.pastTheCap(a, base);
            return;
        }
        linksN++;
        this.linkStands(a, base, [p0, s0, pg, sg], rowBy);
    }

    /// The cap a link is held to is the quote's in the settlement token (s5), and it bounds the base dues alone.
    function pastTheCap(Amendment calldata a, uint256 base) external {
        linksOverCap++;
        unchecked {
            for (uint256 i = 0; i < a.items.length; i++) if (a.items[i].form == 1) base += uint256(a.items[i].amount);
        }
        assertTrue(priced[3] != 0 && base > priced[3], "refused under the cap");
    }

    function linkStands(Amendment calldata a, uint256 base, uint256[4] calldata was, uint8 rowBy) external view {
        int256 once;
        (,, uint256 dues, uint256 counted,) = MiknahBench(address(inst)).head();
        MiknahStore.Escrow memory e = MiknahBench(address(inst)).escrow();
        (uint256 p1, uint256 s1) = _totals(rowBy);
        (uint256 pg, uint256 sg) = _given();
        unchecked {
            for (uint256 i = 0; i < a.items.length; i++) {
                if (a.items[i].form == 0) once += a.items[i].amount;
                if (a.items[i].form == 1) base += uint256(a.items[i].amount);
            }
            assertEq(dues, base, "the dues");
            assertTrue(priced[3] == 0 || dues <= priced[3], "taken past the cap");
            assertEq(e.deposit, a.depositPeriods * counted + uint256(a.depositExtra), "the deposit");
            assertEq(e.bond, a.bond, "the bond");
            // what each side gave since: what its part grew by, and the one-time sum, which one gives and the other is credited
            assertEq(pg - was[2], p1 - was[0] + uint256(once), "from the paying side");
            assertEq(sg - was[3], s1 - was[1] - uint256(once), "from the serving side");
        }
        assertTrue(e.deposit >= counted && counted >= dues, "the deposit rule");
    }

    /// Both types filed, and each brought some way: paid, contested, followed up and ruled, or left to the clock.
    function claims(bytes32 id, uint256 r) external {
        for (uint8 k = 0; k < 2; k++) {
            uint8[] memory a = new uint8[](1);
            uint8[] memory g = new uint8[](1);
            (a[0], g[0]) = (k, uint8(1 + (r >> k) % 2));
            _try(vm.addr(pk[k][1]), abi.encodeCall(MiknahTerm.fileClaim, (a, g, new bytes[](1))));
        }
        for (uint64 k = 0; k < 2; k++) {
            uint256 x = _r(r, k);
            if (MiknahBench(address(inst)).status().claims <= k) return;
            address claimant = vm.addr(pk[MiknahBench(address(inst)).claimOf(k).ctype][1]);
            address other = claimant == vm.addr(pk[0][1]) ? vm.addr(pk[1][1]) : vm.addr(pk[0][1]);
            if (x % 4 == 0) _try(other, abi.encodeCall(MiknahTerm.respondPay, (k, "")));
            if (x % 4 > 1) _try(other, abi.encodeCall(MiknahTerm.contest, (k, "")));
            if (x % 4 == 3) _try(claimant, abi.encodeCall(MiknahTerm.followUp, (k, "")));
        }
        this.ruled(id, _r(r, 9));
    }

    function ruled(bytes32 id, uint256 r) external {
        uint256 n = MiknahBench(address(inst)).status().seats;
        for (uint64 i = 0; i < n; i++) {
            if (inst.seatOf(id, i).state != 1) continue;
            _try(inst.seatOf(id, i).judge, abi.encodeCall(Miknah.rule, (id, i, sha256(ENTRY), uint64(_r(r, i) % (inst.seatOf(id, i).rungMax + 1)), ENTRY, "")));
        }
    }

    function over_(ContractTerms memory t) external {
        MiknahBench b = MiknahBench(address(inst));
        if (!b.status().lastSet) assertTrue(_try(vm.addr(pk[0][1]), abi.encodeCall(MiknahTerm.terminate, (0, ""))), "a notice");
        for (uint256 i = 0; i < 24 && b.status().openClaims != 0; i++) {
            vm.warp(vm.getBlockTimestamp() + 21 days);
            this.clocks(i);
        }
        vm.warp(uint256(b.status().tStop) + 61 days + uint256(t.offer.period) * 2);
        assertTrue(_try(NOBODY, abi.encodeCall(MiknahTerm.release, ("", ""))), "a release that is due");
    }

    function clocks(uint256 i) external {
        MiknahBench b = MiknahBench(address(inst));
        if (b.status().pendingDraw) return this.toAJudge(_idNow(), i);
        for (uint64 k = 0; k < b.status().claims; k++) {
            if (b.claimOf(k).step < 4) _try(NOBODY, abi.encodeCall(MiknahTerm.advanceClaim, (k)));
        }
        bytes32 id = _idNow();
        for (uint64 k = 0; k < b.status().seats; k++) _try(NOBODY, abi.encodeCall(Miknah.advance, (id, k)));
    }

    function _idNow() internal view returns (bytes32 id) {
        (id,) = contractIdOf(abi.decode(terms, (ContractTerms)));
    }

    function emptied(bytes32) external {
        for (uint256 i = 0; i < 3; i++) {
            (, uint256 v) = inst.accountOf(bench_[i], address(coin));
            if (v == 0) continue;
            vm.prank(bench_[i]);
            inst.withdraw(address(coin), bench_[i], address(uint160(0x9A60 + i)));
        }
        // the ends may hold as much as an address can, and are paid once they make room
        address[4] memory to = [_fundNow(0), _fundNow(1), pay_ == rec[0] ? vm.addr(pk[0][1]) : pay_, address(0)];
        for (uint256 i = 0; i < 3; i++) {
            coin.shrink(to[i], type(uint256).max);
            inst.sweep(to[i], address(coin));
            coin.shrink(to[i], type(uint256).max);
        }
        assertEq(MiknahBench(address(inst)).escrow().unpaid, 0, "nothing owed is left");
        assertEq(coin.held(address(inst)), 0, "nothing is left");
    }

    // ------------------------------------------------------------------ the tests

    /// forge-config: default.fuzz.runs = 200
    function testFuzz_a6_theAnswerTheTextGives(uint256 seed) public {
        this.open(seed);
    }

    /// forge-config: default.fuzz.runs = 100
    function testFuzz_a6_anySumLivesAndEnds(uint256 seed) public {
        if (this.open(seed)) this.live(seed);
    }

    function whole(uint256 s) external {
        if (this.open(s)) this.live(s);
    }

    function test_a6_openAgain() public {
        this.whole(vm.envOr("A6_OPEN", uint256(1)));
    }

    /// The same at length, with what was answered.
    function test_a6_openingCampaign() public {
        uint256 n = vm.envOr("A6_OPENINGS", uint256(150));
        uint256 seed = vm.envOr("A6_SEED", uint256(1));
        for (uint256 i = 0; i < n; i++) {
            uint256 s = _r(seed, i);
            uint256 snap = vm.snapshotState();
            try this.whole(s) {}
            catch (bytes memory e) {
                emit log_named_uint("did not hold, played again by", s);
                assembly ("memory-safe") {
                    revert(add(e, 32), mload(e))
                }
            }
            bytes memory k = this.kept();
            vm.revertToStateAndDelete(snap);
            this.keep(k);
        }
        this.report();
    }

    bytes4[] internal answers;

    function kept() external view returns (bytes memory) {
        bytes4[24] memory w = _all();
        uint256[24] memory k;
        for (uint256 i = 0; i < 24; i++) k[i] = said[w[i]];
        return abi.encode(k, openedN, bigN, linksN, linksRefused, linksOverCap);
    }

    function keep(bytes calldata x) external {
        bytes4[24] memory w = _all();
        uint256[24] memory k;
        (k, openedN, bigN, linksN, linksRefused, linksOverCap) = abi.decode(x, (uint256[24], uint256, uint256, uint256, uint256, uint256));
        for (uint256 i = 0; i < 17; i++) said[w[i]] = k[i];
    }

    function _all() internal pure returns (bytes4[24] memory w) {
        w[0] = MiknahVerifier.WrongAddress.selector;
        w[1] = MiknahStore.Expired.selector;
        w[2] = MiknahStore.BadTerms.selector;
        w[3] = MiknahStore.PartyJudge.selector;
        w[4] = MiknahStore.BadQuote.selector;
        w[5] = MiknahVerifier.BadServingSig.selector;
        w[6] = MiknahVerifier.BadPayingSig.selector;
        w[7] = MiknahStore.FundUnbound.selector;
        w[8] = MiknahStore.OfferTaken.selector;
        w[9] = MiknahStore.RateStale.selector;
        w[10] = MiknahStore.FeeOverflow.selector;
        w[11] = MiknahStore.OverCap.selector;
        w[12] = MiknahVerifier.NoPanel.selector;
        w[13] = MiknahVerifier.PanelMismatch.selector;
        w[14] = MiknahVerifier.PanelWord.selector;
        w[15] = MiknahVerifier.NoMembers.selector;
        w[16] = MiknahStore.TransferFailed.selector;
    }

    function report() external {
        string[17] memory n = [
            "WrongAddress", "Expired", "BadTerms", "PartyJudge", "BadQuote", "BadServingSig", "BadPayingSig", "FundUnbound", "OfferTaken", "RateStale",
            "FeeOverflow", "OverCap", "NoPanel", "PanelMismatch", "PanelWord", "NoMembers", "TransferFailed"
        ];
        bytes4[24] memory w = _all();
        emit log_named_uint("opened", openedN);
        emit log_named_uint("of them past 2^128", bigN);
        emit log_named_uint("links taken", linksN);
        emit log_named_uint("links refused", linksRefused);
        emit log_named_uint("of them past the cap", linksOverCap);
        for (uint256 i = 0; i < 17; i++) emit log_named_uint(n[i], said[w[i]]);
    }
}
