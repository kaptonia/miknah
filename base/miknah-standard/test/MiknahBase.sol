// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahPanelBook} from "../src/MiknahPanelBook.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {GaleedSuccessionBook} from "./replay/GaleedSuccessionBook.sol";

/// Shared fixture: the public deployer etched at its mainnet address, the
/// family's succession book etched at the address the code names, the logic,
/// the verifier, the two modules and the chain's panel book deployed through
/// the deployer under their salts, terms and quote builders, the consents,
/// both sides' allowances, and the two-step deployment of an instance.
abstract contract MiknahBase is Test {
    address internal constant DEPLOYER = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    // Arachnid's deterministic deployment proxy, runtime code
    bytes internal constant DEPLOYER_CODE =
        hex"7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe03601600081602082378035828234f58015156039578182fd5b8082525050506014600cf3";
    address internal constant SUCCESSION = 0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c;

    uint256 internal constant SERVING_PK = 0xA11CE;
    uint256 internal constant PAYING_PK = 0xB0B;
    uint256 internal constant JUDGE_PK = 0x10D6E;
    address internal SERVING;
    address internal PAYING;
    address internal JUDGE_A;
    address internal constant SERVING_PAYOUT = address(0x5E11E7);
    bytes32 internal constant WORD = keccak256("the judge's covenant word");

    Miknah internal logic;
    MiknahVerifier internal verifier;
    MiknahTerm internal termModule;
    MiknahBench internal benchModule;
    MiknahPanelBook internal pbook;
    GaleedSuccessionBook internal sbook;
    MockERC20 internal tok;
    uint256 internal nonceCounter;

    uint32 internal constant PERIOD = 30 days;

    function setUpBase() internal {
        vm.warp(1_800_000_000);
        vm.etch(DEPLOYER, DEPLOYER_CODE);
        vm.etch(SUCCESSION, vm.getDeployedCode("GaleedSuccessionBook.sol:GaleedSuccessionBook"));
        sbook = GaleedSuccessionBook(SUCCESSION);
        verifier = MiknahVerifier(deployThrough(keccak256("miknah/1/verify"), vm.getCode("MiknahVerifier.sol:MiknahVerifier")));
        pbook = MiknahPanelBook(deployThrough(keccak256("miknah/1/panel"), vm.getCode("MiknahPanelBook.sol:MiknahPanelBook")));
        termModule = MiknahTerm(deployThrough(keccak256("miknah/1/term"), vm.getCode("MiknahTerm.sol:MiknahTerm")));
        benchModule = MiknahBench(deployThrough(keccak256("miknah/1/bench"), vm.getCode("MiknahBench.sol:MiknahBench")));
        logic = Miknah(deployThrough(keccak256("miknah/1"), vm.getCode("Miknah.sol:Miknah")));
        require(address(pbook) == logic.panelBook(), "book address");
        (address tm, address bm) = logic.modules();
        require(tm == address(termModule) && bm == address(benchModule), "module addresses");
        tok = new MockERC20();
        SERVING = vm.addr(SERVING_PK);
        PAYING = vm.addr(PAYING_PK);
        JUDGE_A = vm.addr(JUDGE_PK);
    }

    /// CREATE2 through the public deployer: calldata is salt || initcode.
    function deployThrough(bytes32 salt, bytes memory initcode) internal returns (address a) {
        (bool ok, bytes memory ret) = DEPLOYER.call(abi.encodePacked(salt, initcode));
        require(ok && ret.length == 20, "deployer");
        a = address(bytes20(ret));
        require(a.code.length != 0, "no code");
    }

    function proxyInitcode() internal view returns (bytes memory) {
        return abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3");
    }

    // ---- quotes ----

    struct Q {
        address token;
        uint16 premiumBps;
        address feeUnit;
        address feedToken;
        address feedUnit;
        uint32 maxStale;
        uint256 feeFixed;
        uint16 feeBps;
        uint256 feeMin;
        uint256 feeMax;
        uint256 amountCap;
        uint32 rulingWindow;
        uint32 offerWindow;
        bool autoAccept;
    }

    function defaultQuote(bool auto_) internal view returns (Q memory q) {
        q.token = address(tok);
        q.premiumBps = 100; // 1%
        q.feeBps = 1000; // 10%
        q.feeMin = 5 ether;
        q.feeMax = 500 ether;
        q.rulingWindow = 14 days;
        q.offerWindow = 3 days;
        q.autoAccept = auto_;
    }

    /// The fourteen words in quoteType() order, no tuple wrapping.
    function encodeQuote(Q memory q) internal pure returns (bytes memory) {
        bytes memory a = abi.encode(q.token, q.premiumBps, q.feeUnit, q.feedToken, q.feedUnit, q.maxStale, q.feeFixed);
        bytes memory b = abi.encode(q.feeBps, q.feeMin, q.feeMax, q.amountCap, q.rulingWindow, q.offerWindow, q.autoAccept);
        return abi.encodePacked(a, b);
    }

    function lfOf(Q memory q, uint256 amount) internal pure returns (uint256 lf) {
        lf = q.feeFixed + (amount * q.feeBps) / 10000;
        if (q.feeMin != 0 && lf < q.feeMin) lf = q.feeMin;
        if (q.feeMax != 0 && lf > q.feeMax) lf = q.feeMax;
    }

    // ---- terms ----

    function rung(uint16 unpaid, uint16 noticeBps, uint32 periods, uint16 escrowBps, uint16 prepaid, uint256 fixed_, uint8 bearer)
        internal
        pure
        returns (Rung memory)
    {
        return Rung(unpaid, noticeBps, periods, escrowBps, prepaid, fixed_, bearer);
    }

    /// Two claim types: the serving side's for unpaid dues (rung 1 the dues unpaid, rung 2 those and the notice
    /// periods), default rung 1; the paying side's against the bond (rung 1 half, rung 2 all), default rung 0.
    function defaultClaimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](2);
        Rung[] memory a = new Rung[](3);
        a[0] = rung(0, 0, 0, 0, 0, 0, 0);
        a[1] = rung(10000, 0, 0, 0, 0, 0, 1);
        a[2] = rung(10000, 10000, 0, 0, 0, 0, 1);
        cts[0] = ClaimType(0, 30 days, keccak256("class: unpaid dues"), 1, a);
        Rung[] memory b = new Rung[](3);
        b[0] = rung(0, 0, 0, 0, 0, 0, 0);
        b[1] = rung(0, 0, 0, 5000, 0, 0, 1);
        b[2] = rung(0, 0, 0, 10000, 0, 0, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("class: service failure"), 0, b);
    }

    /// A contract on the named track for `judge` under `quote`: dues 100 a period of thirty days in arrears, a
    /// deposit of three periods, a bond of 50, notice one period, the paying side funding both rows.
    function namedTerms(address judge, bytes memory quote) internal returns (ContractTerms memory t) {
        Offer memory o = t.offer;
        o.servingKey = SERVING;
        o.servingPayout = SERVING_PAYOUT;
        o.servingFund = SERVING;
        o.token = address(tok);
        o.fee = 100 ether;
        o.period = PERIOD;
        o.dueOffset = 5 days;
        o.depositPeriods = 3;
        o.bond = 50 ether;
        o.notice = 1;
        o.responseWindow = 7 days;
        o.followUpWindow = 7 days;
        o.claimTypes = defaultClaimTypes();
        o.candidates = new Candidate[](1);
        o.candidates[0] = Candidate(judge, address(0), WORD, keccak256(quote));
        o.nonce = ++nonceCounter;
        o.expiry = vm.getBlockTimestamp() + 30 days;
        o.termsHash = keccak256("terms document");
        t.payingKey = PAYING;
        t.payingFund = PAYING;
        t.pick = 0;
    }

    function guildTerms(address g, bytes32 word, bytes memory quote) internal returns (ContractTerms memory t) {
        t = namedTerms(address(0), quote);
        t.offer.candidates[0] = Candidate(address(0), g, word, keccak256(quote));
    }

    // ---- hashing and signing (the verifier's own words; the vectors test pins them to the law's) ----

    function contractIdOf(ContractTerms memory t) internal view returns (bytes32 id, bytes32 offerHash) {
        return verifier.contractId(t);
    }

    function instanceOf(ContractTerms memory t) internal view returns (address) {
        (bytes32 id,) = contractIdOf(t);
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, id, keccak256(proxyInitcode()))))));
    }

    function sign(uint256 pk, bytes32 digest) internal pure returns (bytes memory) {
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(pk, digest);
        return abi.encodePacked(r, s, v);
    }

    function servingSig(ContractTerms memory t) internal view returns (bytes memory) {
        (, bytes32 oh) = contractIdOf(t);
        return sign(SERVING_PK, verifier.digest(address(logic), oh));
    }

    function payingSig(ContractTerms memory t) internal view returns (bytes memory) {
        (bytes32 id,) = contractIdOf(t);
        return sign(PAYING_PK, verifier.digest(instanceOf(t), id));
    }

    /// The digest of an action message under the instance's domain.
    function actionDigest(address inst, bytes32 structHash) internal view returns (bytes32) {
        return verifier.digest(inst, structHash);
    }

    function fileHash(uint8 ctype, uint8 r) internal pure returns (bytes32) {
        return keccak256(abi.encode(keccak256("FileClaim(uint8 claimType,uint8 rung)"), uint256(ctype), uint256(r)));
    }

    function claimHash(string memory name, uint64 claim) internal pure returns (bytes32) {
        return keccak256(abi.encode(keccak256(bytes(string.concat(name, "(uint64 claim)"))), uint256(claim)));
    }

    function settleHash(uint64 claim, uint256 amount, uint256 expiry) internal pure returns (bytes32) {
        return keccak256(abi.encode(keccak256("Settle(uint64 claim,uint256 amount,uint256 expiry)"), uint256(claim), amount, expiry));
    }

    // ---- deployment and activation ----

    function deployProxy(ContractTerms memory t) internal returns (Miknah inst) {
        (bytes32 id,) = contractIdOf(t);
        inst = Miknah(deployThrough(id, proxyInitcode()));
        require(address(inst) == instanceOf(t), "instance address");
    }

    /// Both sides' funds: balances and allowances to the logic.
    function fundBoth() internal {
        tok.mint(SERVING, 1_000_000 ether);
        tok.mint(PAYING, 1_000_000 ether);
        vm.prank(SERVING);
        tok.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        tok.approve(address(logic), type(uint256).max);
    }

    /// Deploys the instance of `t` and activates it under both sides' signatures.
    function open(ContractTerms memory t, bytes memory quote) internal returns (Miknah inst, bytes32 id) {
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
    }

    /// A live contract on the named track, the judge's consent carried by the quote.
    function openLive() internal returns (Miknah inst, bytes32 id, ContractTerms memory t, Q memory q) {
        fundBoth();
        q = defaultQuote(true);
        bytes memory quote = encodeQuote(q);
        t = namedTerms(JUDGE_A, quote);
        (inst, id) = open(t, quote);
    }

    /// The term module's face of an instance.
    function term(Miknah inst) internal pure returns (MiknahTerm) {
        return MiknahTerm(address(inst));
    }

    function judgeCall() internal {
        vm.prank(JUDGE_A, JUDGE_A);
    }

    bytes internal constant ENTRY = "judgment entry";
    bytes internal constant RESIGNATION = "resignation entry";
}
