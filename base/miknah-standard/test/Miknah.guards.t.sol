// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// The contract's guards against the miknah.terms/1 criterion (standard s5): test/vectors/terms-guards.json holds
/// terms whose values are drawn around every rule of the law that a value of the typed data can break, each
/// decided by `mkt contract` and `mkt escrow`. Every one is handed here to the verifier's `check`, from the
/// instance its terms fix: the contract takes exactly the terms the law takes, and where it takes them its
/// deposit, reserve and litigation fee are the law's figures.
contract MiknahGuards is MiknahBase {
    // the JSON objects, read under the type below
    string internal constant SAMPLE_TYPE =
        "SampleJ(string bond,CandJ[] candidates,TypeJ[] claimTypes,string deposit,string depositExtra,uint256 depositPeriods,string doc,uint256 dueOffset,string expiry,string fee,uint256 followUpWindow,bool inAdvance,bool lawOk,string lawToken,string lf,string nonce,uint256 notice,address offerPayingFund,address offerPayingKey,address payingFund,address payingKey,uint256 period,uint256 pick,bytes quote,string reserve,uint256 responseWindow,address servingFund,address servingKey,address servingPayout,uint256 servingRowBy,bytes32 termsHash,address token)"
        "CandJ(bytes32 amanahHash,address guild,address judge,bytes32 quoteHash)"
        "RungJ(uint256 escrowBps,uint256 feeBearer,string fixedAmount,uint256 noticeBps,uint256 periods,uint256 prepaidBps,uint256 unpaidBps)"
        "TypeJ(uint256 claimWindow,uint256 claimant,bytes32 classHash,RungJ[] ladder,uint256 noJudgeRung)";

    struct CandJ {
        bytes32 amanahHash;
        address guild;
        address judge;
        bytes32 quoteHash;
    }

    struct RungJ {
        uint256 escrowBps;
        uint256 feeBearer;
        string fixedAmount;
        uint256 noticeBps;
        uint256 periods;
        uint256 prepaidBps;
        uint256 unpaidBps;
    }

    struct TypeJ {
        uint256 claimWindow;
        uint256 claimant;
        bytes32 classHash;
        RungJ[] ladder;
        uint256 noJudgeRung;
    }

    struct SampleJ {
        string bond;
        CandJ[] candidates;
        TypeJ[] claimTypes;
        string deposit;
        string depositExtra;
        uint256 depositPeriods;
        string doc;
        uint256 dueOffset;
        string expiry;
        string fee;
        uint256 followUpWindow;
        bool inAdvance;
        bool lawOk;
        string lawToken;
        string lf;
        string nonce;
        uint256 notice;
        address offerPayingFund;
        address offerPayingKey;
        address payingFund;
        address payingKey;
        uint256 period;
        uint256 pick;
        bytes quote;
        string reserve;
        uint256 responseWindow;
        address servingFund;
        address servingKey;
        address servingPayout;
        uint256 servingRowBy;
        bytes32 termsHash;
        address token;
    }

    function setUp() public {
        setUpBase();
    }

    function _terms(SampleJ memory s) internal pure returns (ContractTerms memory t) {
        Offer memory o = t.offer;
        (o.servingKey, o.servingPayout, o.servingFund) = (s.servingKey, s.servingPayout, s.servingFund);
        (o.payingKey, o.payingFund, o.token) = (s.offerPayingKey, s.offerPayingFund, s.token);
        o.fee = vm.parseUint(s.fee);
        (o.period, o.inAdvance, o.dueOffset) = (uint32(s.period), s.inAdvance, uint32(s.dueOffset));
        (o.depositPeriods, o.depositExtra) = (uint32(s.depositPeriods), vm.parseInt(s.depositExtra));
        (o.bond, o.notice, o.servingRowBy) = (vm.parseUint(s.bond), uint32(s.notice), uint8(s.servingRowBy));
        (o.responseWindow, o.followUpWindow) = (uint32(s.responseWindow), uint32(s.followUpWindow));
        o.claimTypes = new ClaimType[](s.claimTypes.length);
        for (uint256 i = 0; i < s.claimTypes.length; i++) {
            TypeJ memory c = s.claimTypes[i];
            Rung[] memory ladder = new Rung[](c.ladder.length);
            for (uint256 j = 0; j < c.ladder.length; j++) {
                RungJ memory r = c.ladder[j];
                ladder[j] = Rung(
                    uint16(r.unpaidBps), uint16(r.noticeBps), uint32(r.periods), uint16(r.escrowBps), uint16(r.prepaidBps),
                    vm.parseUint(r.fixedAmount), uint8(r.feeBearer)
                );
            }
            o.claimTypes[i] = ClaimType(uint8(c.claimant), uint32(c.claimWindow), c.classHash, uint8(c.noJudgeRung), ladder);
        }
        o.candidates = new Candidate[](s.candidates.length);
        for (uint256 i = 0; i < s.candidates.length; i++) {
            CandJ memory c = s.candidates[i];
            o.candidates[i] = Candidate(c.judge, c.guild, c.amanahHash, c.quoteHash);
        }
        (o.nonce, o.expiry, o.termsHash) = (vm.parseUint(s.nonce), vm.parseUint(s.expiry), s.termsHash);
        (t.payingKey, t.payingFund, t.pick) = (s.payingKey, s.payingFund, uint8(s.pick));
    }

    function test_guards() public {
        SampleJ[] memory ss =
            abi.decode(vm.parseJsonTypeArray(vm.readFile("test/vectors/terms-guards.json"), ".samples", SAMPLE_TYPE), (SampleJ[]));
        uint256 taken;
        uint256 refused;
        address[] memory none = new address[](0);
        bytes32[] memory noWords = new bytes32[](0);
        for (uint256 i = 0; i < ss.length; i++) {
            SampleJ memory s = ss[i];
            ContractTerms memory t = _terms(s);
            Miknah inst = deployProxy(t);
            vm.prank(address(inst));
            MiknahVerifier.Checked memory c = verifier.check(t, s.quote, "", "", none, noWords);
            assertFalse(c.stale, string.concat("a direct quote reads no feed: ", s.doc));
            bool ok = c.fault == 0 && !c.quoteBad && !c.overflow && !(c.cap != 0 && t.offer.fee > c.cap);
            assertEq(ok, s.lawOk, string.concat("the contract takes what the law takes: ", s.doc, " ", s.lawToken));
            if (ok) {
                taken++;
                assertEq(c.deposit, vm.parseUint(s.deposit), string.concat("deposit: ", s.doc));
                assertEq(c.reserve, vm.parseUint(s.reserve), string.concat("reserve: ", s.doc));
                assertEq(c.lf, vm.parseUint(s.lf), string.concat("lf: ", s.doc));
            } else {
                refused++;
            }
        }
        assertTrue(ss.length >= 300 && taken >= 60 && refused >= 150, "sample file read");
    }
}
