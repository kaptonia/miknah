// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {MockERC20} from "./replay/MockERC20.sol";

/// The contract against the miknah.terms/1 and miknah.amendment/1 criteria: every EIP-712 value the three share
/// (hashStruct(Offer), the contract id, the instance address, the offer and contract digests, the seven action
/// struct hashes and their digests, the amendment digest) is read from test/vectors/terms-eip712.json, which
/// `mkt offer|contract|action` and `mka check` produced over the documents test/vectors/gen-vectors.py wrote,
/// and asserted here. The values the contract computes internally are proved by driving live contracts with
/// signatures over the criteria's struct hashes: a contract opens only if its id is the criterion's, and a
/// signed act lands only if its struct hash is.
contract MiknahVectors is MiknahBase {
    string internal json;
    uint256 internal servingPriv;
    uint256 internal payingPriv;

    function setUp() public {
        setUpBase();
        json = vm.readFile("test/vectors/terms-eip712.json");
        servingPriv = vm.parseJsonUint(json, ".servingPriv");
        payingPriv = vm.parseJsonUint(json, ".payingPriv");
    }

    function _p(uint256 i, string memory tail) internal pure returns (string memory) {
        return string.concat(".vectors[", vm.toString(i), "]", tail);
    }

    function _u(string memory path) internal view returns (uint256) {
        return vm.parseUint(vm.parseJsonString(json, path));
    }

    function _n(string memory path) internal view returns (uint256) {
        return vm.parseJsonUint(json, path);
    }

    function _ladder(string memory c) internal view returns (Rung[] memory ladder) {
        uint256 n = 0;
        while (vm.keyExistsJson(json, string.concat(c, ".ladder[", vm.toString(n), "].feeBearer"))) n++;
        ladder = new Rung[](n);
        for (uint256 j = 0; j < n; j++) {
            string memory r = string.concat(c, ".ladder[", vm.toString(j), "]");
            ladder[j] = Rung(
                uint16(_n(string.concat(r, ".unpaidBps"))),
                uint16(_n(string.concat(r, ".noticeBps"))),
                uint32(_n(string.concat(r, ".periods"))),
                uint16(_n(string.concat(r, ".escrowBps"))),
                uint16(_n(string.concat(r, ".prepaidBps"))),
                _u(string.concat(r, ".fixed")),
                uint8(_n(string.concat(r, ".feeBearer")))
            );
        }
    }

    function _terms(uint256 i) internal view returns (ContractTerms memory t) {
        string memory o = _p(i, ".offer");
        Offer memory f = t.offer;
        f.servingKey = vm.parseJsonAddress(json, string.concat(o, ".servingKey"));
        f.servingPayout = vm.parseJsonAddress(json, string.concat(o, ".servingPayout"));
        f.servingFund = vm.parseJsonAddress(json, string.concat(o, ".servingFund"));
        f.payingKey = vm.parseJsonAddress(json, string.concat(o, ".payingKey"));
        f.payingFund = vm.parseJsonAddress(json, string.concat(o, ".payingFund"));
        f.token = vm.parseJsonAddress(json, string.concat(o, ".token"));
        f.fee = _u(string.concat(o, ".fee"));
        f.period = uint32(_n(string.concat(o, ".period")));
        f.inAdvance = vm.parseJsonBool(json, string.concat(o, ".inAdvance"));
        f.dueOffset = uint32(_n(string.concat(o, ".dueOffset")));
        f.depositPeriods = uint32(_n(string.concat(o, ".depositPeriods")));
        f.depositExtra = vm.parseInt(vm.parseJsonString(json, string.concat(o, ".depositExtra")));
        f.bond = _u(string.concat(o, ".bond"));
        f.notice = uint32(_n(string.concat(o, ".notice")));
        f.servingRowBy = uint8(_n(string.concat(o, ".servingRowBy")));
        f.responseWindow = uint32(_n(string.concat(o, ".responseWindow")));
        f.followUpWindow = uint32(_n(string.concat(o, ".followUpWindow")));
        uint256 n = 0;
        while (vm.keyExistsJson(json, string.concat(o, ".claimTypes[", vm.toString(n), "].claimant"))) n++;
        f.claimTypes = new ClaimType[](n);
        for (uint256 j = 0; j < n; j++) {
            string memory c = string.concat(o, ".claimTypes[", vm.toString(j), "]");
            f.claimTypes[j] = ClaimType(
                uint8(_n(string.concat(c, ".claimant"))),
                uint32(_n(string.concat(c, ".claimWindow"))),
                vm.parseJsonBytes32(json, string.concat(c, ".classHash")),
                uint8(_n(string.concat(c, ".noJudgeRung"))),
                _ladder(c)
            );
        }
        n = 0;
        while (vm.keyExistsJson(json, string.concat(o, ".candidates[", vm.toString(n), "].judge"))) n++;
        f.candidates = new Candidate[](n);
        for (uint256 j = 0; j < n; j++) {
            string memory c = string.concat(o, ".candidates[", vm.toString(j), "]");
            f.candidates[j] = Candidate(
                vm.parseJsonAddress(json, string.concat(c, ".judge")),
                vm.parseJsonAddress(json, string.concat(c, ".guild")),
                vm.parseJsonBytes32(json, string.concat(c, ".amanahHash")),
                vm.parseJsonBytes32(json, string.concat(c, ".quoteHash"))
            );
        }
        f.nonce = _u(string.concat(o, ".nonce"));
        f.expiry = _u(string.concat(o, ".expiry"));
        f.termsHash = vm.parseJsonBytes32(json, string.concat(o, ".termsHash"));
        t.payingKey = vm.parseJsonAddress(json, _p(i, ".payingKey"));
        t.payingFund = vm.parseJsonAddress(json, _p(i, ".payingFund"));
        t.pick = uint8(_n(_p(i, ".pick")));
    }

    function _amendment(uint256 i) internal view returns (Amendment memory a) {
        string memory m = _p(i, ".amendment");
        a.prev = vm.parseJsonBytes32(json, string.concat(m, ".prev"));
        a.seq = uint32(_n(string.concat(m, ".seq")));
        uint256 n = 0;
        while (vm.keyExistsJson(json, string.concat(m, ".items[", vm.toString(n), "].form"))) n++;
        a.items = new Item[](n);
        for (uint256 j = 0; j < n; j++) {
            string memory it = string.concat(m, ".items[", vm.toString(j), "]");
            a.items[j] = Item(
                vm.parseInt(vm.parseJsonString(json, string.concat(it, ".amount"))),
                uint8(_n(string.concat(it, ".form"))),
                uint32(_n(string.concat(it, ".period"))),
                uint64(_u(string.concat(it, ".at")))
            );
        }
        a.depositPeriods = uint32(_n(string.concat(m, ".depositPeriods")));
        a.depositExtra = vm.parseInt(vm.parseJsonString(json, string.concat(m, ".depositExtra")));
        a.bond = _u(string.concat(m, ".bond"));
        a.notice = uint32(_n(string.concat(m, ".notice")));
        a.amendmentHash = vm.parseJsonBytes32(json, string.concat(m, ".amendmentHash"));
    }

    function _action(uint256 i, string memory name) internal view returns (bytes32 sh, bytes32 d) {
        sh = vm.parseJsonBytes32(json, _p(i, string.concat(".actions.", name, ".structHash")));
        d = vm.parseJsonBytes32(json, _p(i, string.concat(".actions.", name, ".digest")));
    }

    function _checkAction(uint256 i, address vInstance, string memory name, bytes32 expected) internal view {
        (bytes32 sh, bytes32 d) = _action(i, name);
        assertEq(sh, expected, string.concat(name, " struct hash"));
        assertEq(verifier.digest(vInstance, sh), d, string.concat(name, " digest"));
    }

    function _word(bytes memory b, uint256 i) internal pure returns (uint256 w) {
        assembly {
            w := mload(add(add(b, 32), mul(i, 32)))
        }
    }

    function test_vectors() public {
        uint256 i = 0;
        uint256 live = 0;
        while (vm.keyExistsJson(json, _p(i, ".contractId"))) {
            vm.chainId(_n(_p(i, ".chainId")));
            ContractTerms memory t = _terms(i);
            bytes32 offerHash = vm.parseJsonBytes32(json, _p(i, ".offerStructHash"));
            bytes32 cid = vm.parseJsonBytes32(json, _p(i, ".contractId"));
            address vLogic = vm.parseJsonAddress(json, _p(i, ".logic"));
            address vInstance = vm.parseJsonAddress(json, _p(i, ".instance"));
            bytes memory quote = vm.parseJsonBytes(json, _p(i, ".quote"));
            assertEq(keccak256(quote), t.offer.candidates[t.pick].quoteHash, "the quote bytes are the picked candidate's");
            // the contract's hashStruct(Offer) and contract id are the criterion's
            assertEq(verifier.hashOffer(t.offer), offerHash, "hashStruct(Offer)");
            (bytes32 id, bytes32 oh) = verifier.contractId(t);
            assertEq(id, cid, "contractId");
            assertEq(oh, offerHash, "the offer hash beside the contract id");
            // the domain, the two digests and the instance address agree with the criterion
            assertEq(verifier.digest(vLogic, offerHash), vm.parseJsonBytes32(json, _p(i, ".offerDigest")), "offer digest");
            bytes memory vInit = abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", vLogic, hex"5af43d82803e903d91602b57fd5bf3");
            assertEq(
                address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, cid, keccak256(vInit)))))),
                vInstance,
                "CREATE2 instance"
            );
            assertEq(verifier.digest(vInstance, cid), vm.parseJsonBytes32(json, _p(i, ".contractDigest")), "contract digest");
            // the seven action struct hashes and their digests under the instance's domain
            _checkAction(i, vInstance, "FileClaim", fileHash(0, 1));
            _checkAction(i, vInstance, "RespondPay", claimHash("RespondPay", 0));
            _checkAction(i, vInstance, "Contest", claimHash("Contest", 0));
            _checkAction(i, vInstance, "FollowUp", claimHash("FollowUp", 0));
            _checkAction(i, vInstance, "Settle", settleHash(0, 5000, 1860000000));
            _checkAction(i, vInstance, "Terminate", keccak256(abi.encode(keccak256("Terminate()"))));
            _checkAction(i, vInstance, "Release", keccak256(abi.encode(keccak256("Release()"))));
            // the amendment digest
            Amendment memory a = _amendment(i);
            assertEq(
                verifier.digest(vInstance, verifier.hashAmendment(a)),
                vm.parseJsonBytes32(json, _p(i, ".amendment.amendDigest")),
                "amendment digest"
            );
            if (vm.parseJsonBool(json, _p(i, ".named")) && _word(quote, 2) == 0 && t.offer.fee < type(uint96).max) {
                _live(i, t, a, quote);
                live++;
            }
            i++;
        }
        assertTrue(i >= 11 && live >= 8, "vector file read");
    }

    function _sigS(Miknah inst, bytes32 structHash) internal view returns (bytes memory) {
        return sign(servingPriv, verifier.digest(address(inst), structHash));
    }

    function _sigP(Miknah inst, bytes32 structHash) internal view returns (bytes memory) {
        return sign(payingPriv, verifier.digest(address(inst), structHash));
    }

    function _fund(MockERC20 token_, address fund, address key) internal {
        token_.mint(fund, 1e30);
        vm.prank(fund);
        token_.approve(address(logic), type(uint256).max);
        if (fund != key) {
            vm.prank(fund);
            logic.acceptFunding(key);
        }
    }

    /// Opens the vector's contract under this test's logic with signatures over the criterion's struct hashes,
    /// then lands signed acts whose struct hashes are the criterion's, each sent by a stranger to the act.
    function _live(uint256 i, ContractTerms memory t, Amendment memory a, bytes memory quote) internal {
        if (t.offer.token.code.length == 0) vm.etch(t.offer.token, address(tok).code);
        MockERC20 token_ = MockERC20(t.offer.token);
        address serving = vm.addr(servingPriv);
        address paying = vm.addr(payingPriv);
        assertEq(serving, t.offer.servingKey, "the vector's serving key");
        assertEq(paying, t.payingKey, "the vector's paying key");
        _fund(token_, t.offer.servingFund, serving);
        _fund(token_, t.payingFund, paying);
        bytes32 offerHash = vm.parseJsonBytes32(json, _p(i, ".offerStructHash"));
        bytes32 cid = vm.parseJsonBytes32(json, _p(i, ".contractId"));
        Miknah inst = deployProxy(t);
        inst.init(
            t,
            quote,
            sign(servingPriv, verifier.digest(address(logic), offerHash)),
            sign(payingPriv, verifier.digest(address(inst), cid)),
            new address[](0),
            new bytes32[](0)
        );
        address judge = t.offer.candidates[t.pick].judge;
        assertEq(inst.seatOf(cid, 0).judge, judge, "caseId is the criterion's contract id");
        if (_word(quote, 13) != 1) {
            vm.prank(judge, judge);
            inst.accept(cid, 0);
        }
        MiknahTerm tm = MiknahTerm(address(inst));
        assertEq(MiknahBench(address(tm)).status().phase, 2, "live");
        uint256 path = i % 4;
        if (path == 3) {
            // the amendment, under both sides' signatures over the criterion's struct hash, then notice and release
            bytes32 ah = verifier.hashAmendment(a);
            a.prev = t.offer.termsHash;
            assertEq(verifier.hashAmendment(a), ah, "the vector's amendment follows the head");
            (bytes memory as_, bytes memory ap) = (_sigS(inst, ah), _sigP(inst, ah));
            vm.prank(serving);
            tm.register(a, as_, ap);
            (, uint32 seq,,,) = MiknahBench(address(tm)).head();
            assertEq(seq, 1, "the amendment registered");
            (bytes32 th,) = _action(i, "Terminate");
            bytes memory ts = _sigP(inst, th);
            vm.prank(serving);
            tm.terminate(1, ts);
            assertTrue(MiknahBench(address(tm)).status().lastSet, "Terminate() by the paying side's signature");
            (bytes32 rh,) = _action(i, "Release");
            (bytes memory rs, bytes memory rp) = (_sigS(inst, rh), _sigP(inst, rh));
            vm.prank(paying);
            tm.release(rs, rp);
            assertEq(MiknahBench(address(tm)).status().phase, 3, "Release() by both");
            return;
        }
        // FileClaim(0, 1) by the serving side's signature, sent by the paying side
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = 1;
        (bytes32 fh,) = _action(i, "FileClaim");
        sg[0] = _sigS(inst, fh);
        vm.prank(paying);
        tm.fileClaim(ty, rg, sg);
        assertEq(MiknahBench(address(tm)).claimOf(0).step, 1, "FileClaim(0, 1)");
        if (path == 0) {
            (bytes32 ph,) = _action(i, "RespondPay");
            bytes memory ps = _sigP(inst, ph);
            vm.prank(serving);
            tm.respondPay(0, ps);
            assertEq(MiknahBench(address(tm)).claimOf(0).outcome, 1, "RespondPay(0)");
        } else if (path == 1) {
            (bytes32 ch,) = _action(i, "Contest");
            bytes memory cs = _sigP(inst, ch);
            vm.prank(serving);
            tm.contest(0, cs);
            assertEq(MiknahBench(address(tm)).claimOf(0).step, 2, "Contest(0)");
            (bytes32 uh,) = _action(i, "FollowUp");
            bytes memory us = _sigS(inst, uh);
            vm.prank(paying);
            tm.followUp(0, us);
            assertEq(MiknahBench(address(tm)).claimOf(0).step, 3, "FollowUp(0)");
        } else {
            (bytes32 sh,) = _action(i, "Settle");
            (bytes memory ss, bytes memory sp) = (_sigS(inst, sh), _sigP(inst, sh));
            vm.prank(serving);
            tm.settle(0, 5000, 1860000000, ss, sp);
            assertEq(MiknahBench(address(tm)).claimOf(0).outcome, 4, "Settle(0, 5000, 1860000000)");
        }
    }

    /// A signature over a struct hash that is not the act's does not land: the contract hashes what it is given.
    function test_signatureOverAnotherMessageIsRefused() public {
        (Miknah inst,,,) = openLive();
        MiknahTerm tm = MiknahTerm(address(inst));
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = 1;
        sg[0] = sign(SERVING_PK, verifier.digest(address(inst), fileHash(0, 2)));
        vm.prank(PAYING);
        vm.expectRevert();
        tm.fileClaim(ty, rg, sg);
        sg[0] = sign(SERVING_PK, verifier.digest(address(inst), fileHash(0, 1)));
        vm.prank(PAYING);
        tm.fileClaim(ty, rg, sg);
        bytes memory wrong = sign(PAYING_PK, verifier.digest(address(inst), claimHash("Contest", 1)));
        vm.prank(SERVING);
        vm.expectRevert();
        tm.contest(0, wrong);
        bytes memory other = sign(PAYING_PK, verifier.digest(address(inst), claimHash("RespondPay", 0)));
        vm.prank(SERVING);
        vm.expectRevert();
        tm.contest(0, other);
    }
}
