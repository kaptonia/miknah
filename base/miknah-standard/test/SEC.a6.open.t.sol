// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Candidate, ClaimType, ContractTerms, Rung} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// `init` on the instance the altered terms fix: every condition of every guard of standard s5 by its number, every
/// way a quote is refused, every sum that would pass 2^256 - 1 beside the largest one that does not, and the dues at
/// the quote's cap. Nothing refused leaves a record on the logic.
contract SECa6Open is SECa6Kit {
    uint256 internal tried;
    bytes internal quote;
    uint32 internal periods = 1;

    function setUp() public {
        setUpBase();
        fundBoth();
        quote = encodeQuote(_q6(true));
    }

    function _good() internal returns (ContractTerms memory t) {
        t = namedTerms(JUDGE_A, quote);
        _shape(t);
    }

    // ------------------------------------------------------------------ the guards

    /// The terms no guard refuses, altered in the one way case `k` names, and the guard it breaks; 0 past the last.
    function altered(uint256 k) external returns (ContractTerms memory t, uint8 g) {
        t = _good();
        if (k < 14) g = _keysAndFunds(t, k);
        else if (k < 26) g = _money(t, k);
        else if (k < 45) g = _types(t, k);
        else if (k < 58) g = _candidates(t, k);
    }

    function _keysAndFunds(ContractTerms memory t, uint256 k) internal pure returns (uint8) {
        address other = address(0x07E4);
        if (k == 0) t.offer.servingKey = address(0);
        if (k == 1) t.payingKey = address(0);
        if (k == 2) t.payingKey = t.offer.servingKey;
        if (k < 3) return 1;
        if (k == 3) t.offer.payingKey = t.payingKey;
        if (k == 4) t.offer.payingFund = t.payingFund;
        if (k == 5) (t.offer.payingKey, t.offer.payingFund) = (other, t.payingFund);
        if (k == 6) (t.offer.payingKey, t.offer.payingFund) = (t.payingKey, other);
        if (k < 7) return 2;
        if (k == 7) t.offer.servingPayout = address(0);
        if (k == 8) t.offer.servingFund = address(0);
        if (k == 9) t.payingFund = address(0);
        if (k < 10) return 3;
        if (k == 10) {
            t.offer.token = address(0);
            return 4;
        }
        if (k == 11) t.offer.fee = 0;
        if (k == 12) t.offer.period = 0;
        if (k == 13) t.offer.notice = 0;
        return 5;
    }

    function _money(ContractTerms memory t, uint256 k) internal pure returns (uint8) {
        if (k == 14) {
            t.offer.servingRowBy = 2;
            return 5;
        }
        if (k == 15) (t.offer.fee, t.offer.depositPeriods) = (type(uint256).max / 2 + 1, 2);
        if (k == 16) (t.offer.fee, t.offer.depositPeriods, t.offer.depositExtra) = (type(uint256).max - 9, 1, 10);
        if (k == 17) (t.offer.depositPeriods, t.offer.depositExtra) = (0, 100 ether - 1);
        if (k == 18) (t.offer.depositPeriods, t.offer.depositExtra) = (0, -1);
        if (k == 19) (t.offer.depositPeriods, t.offer.depositExtra) = (2, -100 ether - 1);
        if (k == 20) t.offer.depositExtra = type(int256).min;
        if (k < 21) return 6;
        if (k == 21) {
            (t.offer.inAdvance, t.offer.bond) = (true, 0);
            return 7;
        }
        if (k == 22) t.offer.claimTypes = new ClaimType[](0);
        if (k == 23) t.offer.claimTypes = _many(17);
        if (k < 24) return 8;
        if (k == 24) t.offer.claimTypes[1].claimant = 2;
        if (k == 25) t.offer.claimTypes[1].classHash = 0;
        return 9;
    }

    function _types(ContractTerms memory t, uint256 k) internal pure returns (uint8) {
        ClaimType memory a = t.offer.claimTypes[0]; // the serving side's
        ClaimType memory b = t.offer.claimTypes[1]; // the paying side's
        if (k == 26) (b.ladder, b.noJudgeRung) = (new Rung[](1), 0);
        if (k == 27) b.ladder = _ladder(17);
        if (k == 28) b.noJudgeRung = 3;
        if (k < 29) return 9;
        if (k == 29) a.ladder[1].unpaidBps = 10001;
        if (k == 30) a.ladder[1].noticeBps = 10001;
        if (k == 31) a.ladder[1].escrowBps = 10001;
        if (k == 32) (t.offer.inAdvance, b.ladder[1].prepaidBps) = (true, 10001);
        if (k == 33) a.ladder[2].feeBearer = 2;
        if (k < 34) return 10;
        if (k == 34) b.ladder[2].unpaidBps = 1;
        if (k == 35) b.ladder[2].noticeBps = 1;
        if (k == 36) (t.offer.inAdvance, a.ladder[1].prepaidBps) = (true, 1);
        if (k == 37) b.ladder[1].prepaidBps = 1;
        if (k < 38) return 11;
        if (k == 38) a.ladder[0].unpaidBps = 1;
        if (k == 39) a.ladder[0].periods = 1;
        if (k == 40) a.ladder[0].fixed_ = 1;
        if (k == 41) b.ladder[0].escrowBps = 1;
        if (k == 42) b.ladder[2] = Rung(0, 0, 0, 0, 0, 0, 1);
        if (k == 43) a.ladder[0].noticeBps = 1;
        if (k < 44) return 12;
        b.classHash = a.classHash;
        return 13;
    }

    function _candidates(ContractTerms memory t, uint256 k) internal pure returns (uint8) {
        Candidate memory c = t.offer.candidates[0];
        if (k == 45) t.offer.candidates = new Candidate[](0);
        if (k == 46) t.offer.candidates = _bench(33, c);
        if (k < 47) return 14;
        if (k == 47) c.guild = GUILD;
        if (k == 48) c.judge = address(0);
        if (k == 49) c.amanahHash = 0;
        if (k < 50) return 15;
        if (k == 50) c.judge = t.offer.servingKey;
        if (k == 51) c.judge = t.payingKey;
        if (k < 52) return 16;
        if (k == 52 || k == 53) {
            t.offer.candidates = _bench(3, c);
            t.offer.candidates[2] = t.offer.candidates[1];
            if (k == 53) (t.offer.candidates[1].judge, t.offer.candidates[1].guild) = (address(0), GUILD);
            return 17;
        }
        if (k == 54) {
            t.pick = 1;
            return 18;
        }
        if (k == 55) {
            t.offer.termsHash = 0;
            return 19;
        }
        if (k == 56) t.offer.nonce = 2 ** 53;
        if (k == 57) t.offer.expiry = 2 ** 53;
        return 20;
    }

    function _ladder(uint256 m) internal pure returns (Rung[] memory l) {
        l = new Rung[](m);
        for (uint256 j = 1; j < m; j++) {
            l[j].fixed_ = j;
        }
    }

    function _many(uint256 n) internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            cts[i] = ClaimType(uint8(i % 2), 1 days, keccak256(abi.encode("a6", i)), 15, _ladder(16));
        }
    }

    function _bench(uint256 n, Candidate memory c) internal pure returns (Candidate[] memory cs) {
        cs = new Candidate[](n);
        cs[0] = c;
        for (uint256 i = 1; i < n; i++) {
            cs[i] = Candidate(address(uint160(0xCA00 + i)), address(0), WORD, c.quoteHash);
        }
    }

    function tryX(ContractTerms memory t, bytes memory q, bytes memory want, string memory what) external {
        Miknah i = deployProxy(t);
        (, bytes32 oh) = contractIdOf(t);
        bytes[2] memory sg = _sigs(t);
        vm.expectRevert(want);
        i.init(t, q, sg[0], sg[1], new address[](0), new bytes32[](0));
        require(!logic.opened(address(i)) && !logic.taken(oh), what);
        tried++;
    }

    function _sigs(ContractTerms memory t) internal view returns (bytes[2] memory sg) {
        (sg[0], sg[1]) = (servingSig(t), payingSig(t));
    }

    function test_a6_open_everyGuardByItsNumber() public {
        for (uint256 k = 0; k < 58; k++) {
            (ContractTerms memory t, uint8 g) = this.altered(k);
            this.tryX(t, quote, abi.encodeWithSelector(MiknahStore.BadTerms.selector, g), vm.toString(k));
        }
        assertEq(tried, 58);
        // an offer that names a paying key and no fund, taken with no fund either: the half-named offer comes first
        ContractTerms memory t2 = _good();
        (t2.offer.payingKey, t2.payingFund) = (t2.payingKey, address(0));
        this.tryX(t2, quote, abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(2)), "half named");
        // the panel handed in beside a named judge, either half of it alone (21), after everything else has passed
        ContractTerms memory t1 = _good();
        Miknah i1 = deployProxy(t1);
        bytes[2] memory sg = _sigs(t1);
        address[] memory m = new address[](1);
        vm.expectRevert(abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(21)));
        i1.init(t1, quote, sg[0], sg[1], m, new bytes32[](0));
        vm.expectRevert(abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(21)));
        i1.init(t1, quote, sg[0], sg[1], new address[](0), new bytes32[](1));
        i1.init(t1, quote, sg[0], sg[1], new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(i1)), "and opened with neither");
    }

    /// The other side of every bound at once: sixteen types of sixteen rungs whose default is the last, thirty-two
    /// candidates and the last picked, every share whole, both integers 2^53 - 1, the deposit just the dues.
    function test_a6_open_everyBoundIsTaken() public {
        ContractTerms memory t = _good();
        t.offer.claimTypes = _many(16);
        t.offer.claimTypes[0].ladder[1] = Rung(10000, 10000, type(uint32).max, 10000, 0, type(uint256).max, 1);
        t.offer.claimTypes[1].ladder[1] = Rung(0, 0, type(uint32).max, 10000, 10000, type(uint256).max, 0);
        t.offer.candidates = _bench(32, t.offer.candidates[0]);
        (t.offer.nonce, t.offer.expiry, t.pick) = (2 ** 53 - 1, 2 ** 53 - 1, 31);
        (t.offer.inAdvance, t.offer.bond, t.offer.servingRowBy) = (true, 1, 1);
        (t.offer.depositPeriods, t.offer.depositExtra) = (2, -int256(t.offer.fee));
        (t.offer.payingKey, t.offer.payingFund) = (t.payingKey, t.payingFund);
        Miknah i = deployProxy(t);
        bytes[2] memory sg = _sigs(t);
        i.init(t, quote, sg[0], sg[1], new address[](0), new bytes32[](0));
        assertEq(i.seatOf(_idOf(t), 0).judge, address(uint160(0xCA00 + 31)));
        assertEq(_bond(i), 1);
    }

    function _idOf(ContractTerms memory t) internal view returns (bytes32 i) {
        (i,) = contractIdOf(t);
    }

    function _bond(Miknah i) internal view returns (uint256) {
        return _escrowOf(i).bond;
    }

    function _escrowOf(Miknah i) internal view returns (MiknahStore.Escrow memory) {
        (bool ok, bytes memory r) = address(i).staticcall(abi.encodeWithSignature("escrow()"));
        require(ok);
        return abi.decode(r, (MiknahStore.Escrow));
    }

    // ------------------------------------------------------------------ the quote

    function _wordAt(uint256 i, uint256 v) internal view returns (bytes memory q) {
        q = quote;
        assembly ("memory-safe") {
            mstore(add(add(q, 32), mul(i, 32)), v)
        }
    }

    function _badQuote(bytes memory q, string memory what) internal {
        ContractTerms memory t = _good();
        t.offer.candidates[0].quoteHash = keccak256(q);
        this.tryX(t, q, abi.encodeWithSelector(MiknahStore.BadQuote.selector), what);
    }

    function test_a6_open_everyWayAQuoteIsRefused() public {
        uint8[4] memory addresses = [0, 2, 3, 4];
        for (uint256 i = 0; i < 4; i++) {
            _badQuote(_wordAt(addresses[i], (1 << 160) | uint160(address(tok))), "a word over an address");
        }
        _badQuote(_wordAt(0, 0), "no token");
        _badQuote(_wordAt(0, uint160(address(0xBAD))), "another token");
        _badQuote(_wordAt(1, 10001), "premium");
        _badQuote(_wordAt(7, 10001), "share");
        _badQuote(_wordAt(5, 1 << 32), "staleness");
        _badQuote(_wordAt(11, 1 << 32), "ruling window");
        _badQuote(_wordAt(12, 1 << 32), "offer window");
        _badQuote(_wordAt(13, 2), "consent");
        _badQuote(_wordAt(3, 1), "a feed with no unit");
        _badQuote(_wordAt(4, 1), "a feed with no unit");
        _badQuote(abi.encodePacked(quote, uint8(0)), "one byte more");
        _badQuote(abi.encodePacked(quote, bytes32(0)), "one word more");
        _badQuote("", "nothing");
        bytes memory less = quote;
        assembly ("memory-safe") {
            mstore(less, 447)
        }
        _badQuote(less, "one byte less");
        // a quote that decodes and is not the one the candidate carries
        ContractTerms memory t = _good();
        this.tryX(t, _wordAt(11, 1), abi.encodeWithSelector(MiknahStore.BadQuote.selector), "another quote");
        assertEq(tried, 19);
        // the largest value of each narrow word is read as it stands
        Q memory q = _q6(true);
        (q.premiumBps, q.feeBps, q.rulingWindow, q.offerWindow) = (10000, 10000, type(uint32).max, type(uint32).max);
        q.maxStale = type(uint32).max;
        quote = encodeQuote(q);
        ContractTerms memory t2 = _good();
        Miknah i2 = deployProxy(t2);
        bytes[2] memory sg = _sigs(t2);
        i2.init(t2, quote, sg[0], sg[1], new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(i2)));
    }

    // ------------------------------------------------------------------ the sums

    /// Terms and a direct quote with the fee's four numbers as given, under a premium of the whole dues or none.
    function _sum(uint256 fee_, uint256 bond, uint8 rowBy, uint256[4] memory f, uint16 premium, bytes4 want, string memory what)
        internal
    {
        Q memory q = _q6(true);
        (q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (f[0], f[1], f[2], f[3]);
        (q.feeBps, q.premiumBps) = (f[0] == 0 ? 0 : 10000, premium);
        quote = encodeQuote(q);
        ContractTerms memory t = _good();
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond, t.offer.servingRowBy) = (fee_, periods, bond, rowBy);
        this.tryX(t, quote, abi.encodeWithSelector(want), what);
    }

    function _opens(uint256 fee_, uint256 bond, uint8 rowBy, uint256[4] memory f, uint16 premium) internal {
        Q memory q = _q6(true);
        (q.feeFixed, q.feeMin, q.feeMax, q.amountCap) = (f[0], f[1], f[2], f[3]);
        (q.feeBps, q.premiumBps) = (f[0] == 0 ? 0 : 10000, premium);
        quote = encodeQuote(q);
        ContractTerms memory t = _good();
        (t.offer.fee, t.offer.depositPeriods, t.offer.bond, t.offer.servingRowBy) = (fee_, periods, bond, rowBy);
        Miknah i = deployProxy(t);
        bytes[2] memory sg = _sigs(t);
        i.init(t, quote, sg[0], sg[1], new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(i)));
    }

    /// Each sum one unit past the last word a word holds, and at it: past it `FeeOverflow`; at it every test has
    /// passed and the pull is what fails, nobody holding such a sum.
    function test_a6_open_theSumsAtTheEdge() public {
        uint256 M = type(uint256).max;
        bytes4 over = MiknahStore.FeeOverflow.selector;
        bytes4 pull_ = MiknahStore.TransferFailed.selector;
        // a claim's fee before its maximum lowers it: the fixed part and the whole of the deposit
        _sum(100, 1, 0, [M - 99, 0, 1, 0], 0, over, "raw fee");
        _opens(100, 1, 0, [M - 100, 0, 1, 0], 0);
        // a period's dues with the standby fee over them, and the paying side's part: the two dues, no row
        _sum(M / 2 + 1, 1, 0, [uint256(0), 0, 0, 0], 10000, over, "dues and standby");
        _sum(M / 2, 1, 0, [uint256(0), 0, 0, 0], 10000, pull_, "at the word");
        // the deposit and the reserve of two periods, each period's dues and fee well inside the word
        periods = 2;
        _sum(M / 4 + 1, 1, 0, [uint256(0), 0, 0, 0], 10000, over, "deposit and reserve");
        _sum(M / 4, 1, 0, [uint256(0), 0, 0, 0], 10000, pull_, "deposit and reserve at the word");
        periods = 1;
        // the deposit and two rows; the deposit and one
        _sum(M - 9, 1, 0, [uint256(0), 5, 0, 0], 0, over, "two rows");
        _sum(M - 10, 1, 0, [uint256(0), 5, 0, 0], 0, pull_, "two rows at the word");
        _sum(M - 4, 1, 1, [uint256(0), 5, 0, 0], 0, over, "one row");
        _sum(M - 5, 1, 1, [uint256(0), 5, 0, 0], 0, pull_, "one row at the word");
        // the bond and the serving side's own row: the paying side's part is taken first and is small, so that at the
        // word it is the serving side's pull that fails
        _sum(100, M - 4, 1, [uint256(0), 5, 0, 0], 0, over, "bond and row");
        _sum(100, M - 5, 1, [uint256(0), 5, 0, 0], 0, pull_, "bond and row at the word");
        // the dues at the quote's cap, and one unit past it; zero is no cap
        _sum(101, 1, 0, [uint256(0), 0, 0, 100], 0, MiknahStore.OverCap.selector, "past the cap");
        _opens(100, 1, 0, [uint256(0), 0, 0, 100], 0);
        _opens(101, 1, 0, [uint256(0), 0, 0, 0], 0);
    }
}
