// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {VenueReplay} from "./replay/VenueReplay.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// What the two tracks share. One instance per contract and per case (`venueOf`); the family's succession book
/// at the constant the code names (`bookAt`); both sides' escrow by an allowance to the logic (standard s2). The
/// seating the replay follows is a claim's seat (standard s3): `openCase` activates a contract whose standing
/// seat carries the judge's consent and files the serving side's claim for the unpaid dues in the same block, so
/// that the seat it hands back is seated for JUDGE with consent carried and a ladder; `dispute` is the form
/// `outcomeOf` takes as made (standard s9): the paying side's `contest`, then the serving side's `followUp`. The
/// standing seat's offer and acceptance are measured by the standard's own suite.
abstract contract MiknahReplayBase is VenueReplay, MiknahBase {
    mapping(bytes32 => address) internal instanceByCase;
    bytes internal quote;

    function setUp() public virtual override {
        setUpBase();
        VenueReplay.setUp();
    }

    function bookAt() internal pure override returns (address) {
        return SUCCESSION;
    }

    function venueOf(bytes32 id) internal view override returns (IGaleedVenue) {
        return IGaleedVenue(instanceByCase[id]);
    }

    function seatsBeforeAcceptance() internal pure override returns (bool) {
        return false;
    }

    /// Both sides' allowances to the logic for every contract of the replay, in the harness token.
    function _allow() internal {
        tok = token;
        token.mint(SERVING, 1_000_000_000 ether);
        token.mint(PAYING, 1_000_000_000 ether);
        vm.prank(SERVING);
        token.approve(address(logic), type(uint256).max);
        vm.prank(PAYING);
        token.approve(address(logic), type(uint256).max);
    }

    function _instance(ContractTerms memory t) internal returns (bytes32 id, Miknah inst) {
        (id,) = contractIdOf(t);
        address a = instanceByCase[id];
        if (a == address(0)) {
            inst = deployProxy(t);
            instanceByCase[id] = address(inst);
        } else {
            inst = Miknah(a);
        }
    }

    /// The serving side files its claim for the unpaid dues at the ladder's last rung: the seat it opens.
    function _file(Miknah inst) internal returns (uint64 seat) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (0, 2);
        vm.prank(succession.current(SERVING));
        MiknahTerm(address(inst)).fileClaim(ty, rg, sg);
        return uint64(MiknahBench(address(MiknahTerm(address(inst)))).status().seats - 1);
    }

    /// A seated claim seat to `disputed`: the respondent contests, the claimant follows up.
    function dispute(bytes32 id, uint64 s) internal override {
        Miknah inst = Miknah(instanceByCase[id]);
        if (inst.seatOf(id, s).state == 1) return;
        MiknahTerm tm = MiknahTerm(address(inst));
        if (MiknahBench(address(tm)).claimOf(0).step == 1) {
            vm.prank(succession.current(PAYING));
            tm.contest(0, "");
        }
        vm.prank(succession.current(SERVING));
        tm.followUp(0, "");
    }

    function party(bytes32) internal view override returns (address) {
        return succession.current(PAYING);
    }

    function quoteOf(bytes32) internal view override returns (bool, bytes memory) {
        return (true, quote);
    }

    /// standard s9: the serving role is servingKey, servingPayout and servingFund; the paying role payingKey and payingFund.
    function roleAddresses(bytes32, uint256 role) internal view override returns (address[] memory xs) {
        if (role == 0) {
            xs = new address[](2);
            xs[0] = SERVING;
            xs[1] = SERVING_PAYOUT;
        } else {
            xs = new address[](1);
            xs[0] = PAYING;
        }
    }

    /// What the instance holds for an address of a role, a party's `sweep` pushes to it.
    function collect(bytes32 id, address who) internal override {
        vm.prank(succession.current(PAYING));
        Miknah(instanceByCase[id]).sweep(who, address(token));
    }
}

/// galeed.venue/1 s8 replayed against MIKNAH on the named track.
contract MiknahNamedReplay is MiknahReplayBase {
    ContractTerms internal firstTerms;
    bool internal firstOpened;

    function deployVenue() internal override returns (IGaleedVenue) {
        _allow();
        quote = encodeQuote(defaultQuote(true));
        _store(_fresh());
        Miknah inst = deployProxy(firstTerms);
        (bytes32 id,) = contractIdOf(firstTerms);
        instanceByCase[id] = address(inst);
        return IGaleedVenue(address(inst));
    }

    function _fresh() internal returns (ContractTerms memory t) {
        t = namedTerms(JUDGE, quote);
        t.offer.candidates[0].amanahHash = AMANAH;
        t.offer.expiry = vm.getBlockTimestamp() + 3650 days;
    }

    /// A memory struct with nested arrays into storage, member by member.
    function _store(ContractTerms memory t) internal {
        firstTerms.payingKey = t.payingKey;
        firstTerms.payingFund = t.payingFund;
        firstTerms.pick = t.pick;
        Offer storage o = firstTerms.offer;
        Offer memory m = t.offer;
        (o.servingKey, o.servingPayout, o.servingFund, o.payingKey, o.payingFund, o.token) =
            (m.servingKey, m.servingPayout, m.servingFund, m.payingKey, m.payingFund, m.token);
        (o.fee, o.period, o.inAdvance, o.dueOffset, o.depositPeriods, o.depositExtra, o.bond, o.notice) =
            (m.fee, m.period, m.inAdvance, m.dueOffset, m.depositPeriods, m.depositExtra, m.bond, m.notice);
        (o.servingRowBy, o.responseWindow, o.followUpWindow, o.nonce, o.expiry, o.termsHash) =
            (m.servingRowBy, m.responseWindow, m.followUpWindow, m.nonce, m.expiry, m.termsHash);
        for (uint256 i = 0; i < m.claimTypes.length; i++) {
            ClaimType storage c = o.claimTypes.push();
            (c.claimant, c.claimWindow, c.classHash, c.noJudgeRung) =
                (m.claimTypes[i].claimant, m.claimTypes[i].claimWindow, m.claimTypes[i].classHash, m.claimTypes[i].noJudgeRung);
            for (uint256 j = 0; j < m.claimTypes[i].ladder.length; j++) {
                c.ladder.push(m.claimTypes[i].ladder[j]);
            }
        }
        for (uint256 i = 0; i < m.candidates.length; i++) {
            o.candidates.push(m.candidates[i]);
        }
    }

    function venueDraws() internal pure override returns (bool) {
        return false;
    }

    function openCase() internal override returns (bytes32 id, uint64 seat) {
        ContractTerms memory t;
        if (!firstOpened) {
            firstOpened = true;
            t = firstTerms;
        } else {
            t = _fresh();
        }
        Miknah inst;
        (id, inst) = _instance(t);
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        seat = _file(inst);
    }
}

/// The same replay on the guild track: the standing judge drawn from the chain's panel book under the guild's
/// root. The contract names the guild's covenant word, so the path reads the panel the contract will freeze
/// (standard s4: the latest record under the root and proxyCodeHash recorded before init's block and unexpired)
/// from the replay's own record of the panels it engaged, puts that panel's word in the terms, activates with
/// the panel in calldata, draws the standing seat in the next block by `redraw`, and files the serving side's
/// claim. A contract whose draw seats nobody is void: the hook reverts and takes the creation back.
contract MiknahGuildReplay is MiknahReplayBase {
    bytes32 internal firstId;
    uint256 internal firstNonce;
    bool internal firstOpened;

    function deployVenue() internal override returns (IGaleedVenue) {
        _allow();
        quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = _fresh(GUILD, AMANAH);
        (firstId,) = contractIdOf(t);
        firstNonce = t.offer.nonce;
        Miknah inst = deployProxy(t);
        instanceByCase[firstId] = address(inst);
        return IGaleedVenue(address(inst));
    }

    function _fresh(address g, bytes32 word) internal returns (ContractTerms memory t) {
        t = guildTerms(g, word, quote);
        t.offer.expiry = 1_800_000_000 + 3650 days;
    }

    function venueDraws() internal pure override returns (bool) {
        return true;
    }

    function panelTerms() internal view override returns (bytes32) {
        return logic.PROXY_CODEHASH();
    }

    function panelBook() internal view override returns (address) {
        return address(pbook);
    }

    function opensCaseNaming() internal pure override returns (bool) {
        return true;
    }

    function openCase() internal override returns (bytes32 id, uint64 seat) {
        return _openGuild(GUILD);
    }

    function openCaseNaming(address g) internal override returns (bytes32 id, uint64 seat) {
        return _openGuild(g);
    }

    /// The draw opens the standing seats (standard s3: `rungs` zero); a claim's seat is opened for the judge who
    /// stands by.
    function seatDrawn(bytes32 id, uint64 s) internal view override returns (bool) {
        return Miknah(instanceByCase[id]).seatOf(id, s).rungs == 0;
    }

    /// The record s4 freezes for a contract naming `named`, read from the replay's own record of its panels.
    function _latest(address named) internal view returns (bool, uint256) {
        address root = succession.root(named);
        bytes32 T = logic.PROXY_CODEHASH();
        for (uint256 i = _rec.length; i > 0; i--) {
            RPanel storage p = _rec[i - 1];
            if (p.root == root && p.terms == T && p.recorded < vm.getBlockNumber() && p.expires >= vm.getBlockTimestamp()) {
                return (true, i - 1);
            }
        }
        return (false, 0);
    }

    function _openGuild(address named) internal returns (bytes32 id, uint64 seat) {
        (bool has, uint256 pi) = _latest(named);
        address[] memory m;
        bytes32[] memory w;
        bytes32 word = AMANAH;
        if (has) {
            m = _rec[pi].members;
            word = _rec[pi].word;
            w = new bytes32[](m.length);
            for (uint256 i = 0; i < m.length; i++) w[i] = word;
        }
        ContractTerms memory t;
        if (!firstOpened && named == GUILD && word == AMANAH) {
            // the instance `deployVenue` prepared: the same terms, rebuilt under the nonce it took
            firstOpened = true;
            uint256 keep = nonceCounter;
            nonceCounter = firstNonce - 1;
            t = _fresh(GUILD, AMANAH);
            nonceCounter = keep;
        } else {
            t = _fresh(named, word);
        }
        Miknah inst;
        (id, inst) = _instance(t);
        inst.init(t, quote, servingSig(t), payingSig(t), m, w);
        // the draw, in the block after the arming; a failed draw leaves the block where the creation found it
        uint256 n = vm.getBlockNumber();
        vm.roll(n + 1);
        try inst.redraw(m, w) {}
        catch (bytes memory err) {
            vm.roll(n);
            assembly ("memory-safe") {
                revert(add(err, 32), mload(err))
            }
        }
        if (MiknahBench(address(MiknahTerm(address(inst)))).status().phase != 2) {
            vm.roll(n);
            revert("the draw seated nobody");
        }
        seat = _file(inst);
    }
}
