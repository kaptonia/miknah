// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Vm} from "forge-std/Vm.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Rung, ClaimType, Candidate, Offer, ContractTerms, Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {vw} from "./Fuzz.Support.sol";
import {FuzzToken, ProgRouter, FuzzFeed} from "./Fuzz.Support.sol";

/// The deep stateful handler of the FUZZ seat: up to four contracts at once, each opened from a random seed on
/// either track (a named judge, with or without consent carried; a guild with no router or with a router whose
/// answer the fuzzer sets), each on its own token whose shape the fuzzer changes at any moment, each with random
/// parameters around every bound (payment in advance or in arrears, either row rule, periods of one second to
/// 2^32 - 1, windows of 0 to 2^32 - 1, a negative depositExtra, many claim types and rungs of every component,
/// quotes by reference). Every act anyone can take is here, under each of the three consent forms, with the keys
/// of the parties and the judges moved on the succession book, strangers calling every entry, and calls straight
/// to the modules. After every act the handler checks every contract and records each violation; the invariant
/// asserts that none was recorded.
contract FuzzHandler is MiknahBase {
    // ------------------------------------------------------------------ world

    struct Inst {
        Miknah m;
        bytes32 id;
        FuzzToken tk;
        address sKey;
        address pKey;
        address sp;
        address sf;
        address pf;
        bool guildTrack;
        address guildAddr;
        ProgRouter router;
        bool shrunk;
        uint256 absorbed;
        uint8 nTypes;
        bool balFail; // its token's balanceOf failed at some point: the reconciliation is the parties' risk (s2)
    }

    struct Prev {
        uint8 phase;
        bool noJudge;
        bool stopped;
        bool lastSet;
        uint64 settled;
        uint64 lastPeriod;
        uint64 tStop;
        uint256 deposit;
        uint256 reserve;
        uint256 bond;
        uint256 rowsLocked;
        uint256 onceHeld;
        uint256 pulled;
        uint256 absorbed;
        uint256 seats;
        uint256 claims;
    }

    Inst[] internal I;
    mapping(uint256 => address[]) internal membersOf;
    mapping(uint256 => bytes32[]) internal wordsOf;
    mapping(uint256 => Prev) internal prev;
    mapping(uint256 => mapping(uint256 => uint8)) internal seatState;
    mapping(uint256 => mapping(uint256 => uint64)) internal seatAccepted;
    mapping(uint256 => mapping(uint256 => uint256)) internal seatStandby;
    mapping(uint256 => mapping(uint256 => uint256)) internal seatRuling;
    mapping(uint256 => mapping(uint256 => uint8)) internal claimStep;
    mapping(uint256 => mapping(uint256 => uint256)) internal claimExec;
    mapping(uint256 => mapping(address => address)) internal payoutOf; // judge payouts the handler registered

    address public constant STRANGER = address(0x3000000000000000000000000000000000000001);
    uint256 internal constant MAXI = 10;
    uint256 internal constant NJ = 6;
    address[NJ] internal jRoot;
    uint256 internal sPk;
    uint256 internal pPk;
    address internal SROOT;
    address internal PROOT;
    uint256 internal rot; // keys moved so far
    /// Every key each side's record has had, in order (s2a): an end the terms write as the side's own key is
    /// read at the record's current key, so that side's money moves at these addresses.
    address[] internal sLine;
    address[] internal pLine;
    /// Places with known keys: an end of some contract that a party may later move its key to.
    uint256[4] internal poolPk;
    /// Per contract and address, at the last check: owed, sent out to it, pulled from it.
    mapping(uint256 => mapping(address => uint256)) internal endOwed;
    mapping(uint256 => mapping(address => uint256)) internal endOut;
    mapping(uint256 => mapping(address => uint256)) internal endIn;
    uint256 public keyRotations; // rotations of a party's record that landed
    uint256 public keyToPool; // of them, to an address that is already an end of a contract
    uint256 public keyBlocked; // of them, to an address the token refuses to pay
    uint256 public keyUnfunded; // of them, to an address with no money and no allowance
    uint256 public rotateThenActs; // a rotation and an act in one step
    uint256 public oldPushed; // money sent to an address no end is at now, out of what it was owed
    uint256 public oldChecks; // address checks of an address that is no end of the contract now
    uint256 public rootTerms; // contracts whose terms record a key out of office
    uint256 public sigRefused; // init slots refused for a signature by a key out of office
    uint256 public sigOpened; // contracts opened while a side's recorded key was out of office
    uint256[6] public endKinds; // ends written: own key, place, pool place, other side's key, own former key, payout as own key with a place fund
    address internal signerS; // the keys the last init's slots were signed by
    address internal signerP;
    uint256 internal opened;
    /// K2: the private key of each key in sLine and pLine, in the same order; each judge record's keys in order.
    uint256[] internal sPkLine;
    uint256[] internal pPkLine;
    mapping(uint256 => address[]) internal jLine;
    /// K2: a stand-in for one act, in one side's place: a key that handed the side's record on, or a key the
    /// side declared and that has not acceded. `_partyKey` and `_slot` answer with it; side 2 is none.
    uint8 internal fSide = 2;
    uint256 internal fPk;
    bool internal fUsed; // the stand-in's call, signature or record was put to the act
    bool internal fExcused; // every slot of the stand-in's was empty and the registry held its digest before
    uint256 internal fSlots;
    bool internal fDue; // a release open to anyone at the moment the act ran
    uint256 public formerActs; // acts run with a handed-on key in a side's place
    uint256 public formerUsed; // of them, acts the handed-on key was put to
    uint256 public formerHeld; // of those, landed on a digest recorded under the recorded key before (allowed)
    uint256 public formerRecords; // records a handed-on or declared key tried on the logic (each must be refused)
    uint256 public formerJudge; // judge entries a handed-on judge key tried (each must be refused)
    uint256 public pendingActs; // acts run with a declared key not yet acceded in the side's place
    uint256 public pendingUsed; // of them, acts the declared key was put to
    uint256 public movedBeforeInit; // a side moved its key between its consent to an offer and the init
    uint256 public heldOpened; // of those opened, by a digest the side recorded before it moved (allowed)
    uint256 public heldTries; // releases and notices sent on a record made in office, after the move
    /// K2: the handler's own ledger of the records it made on the logic, by the address recorded under: what an
    /// empty slot may stand on is read here, never from the registry under test.
    mapping(address => mapping(bytes32 => bool)) internal recorded;
    mapping(bytes32 => uint256) public formerHit; // by act: tries that put a stand-in to use
    mapping(bytes32 => uint256) public formerLanded; // by act: of them landed on a record made in office

    // ------------------------------------------------------------------ what the run found

    string[] internal violations;
    // storage of an instance (forge inspect MiknahStore storageLayout)
    uint256 internal constant SLOT_PAID = 42;
    uint256 internal constant OFF_PAID = 8;
    uint256 internal constant SLOT_ELIGIBLE = 52;
    uint256 internal constant SLOT_DRAWN = 53;
    mapping(uint256 => uint64) internal prevPaid;
    uint256 internal constant SLOT_HELD = 39; // heldPeriod, a uint64 at byte 0
    uint256 internal constant SEAT_BUDGET = 2048;
    uint256 internal constant TX_CAP = 16_777_216;
    uint256 public standbySilent; // advance moved a held standby fee on a seat with nothing due (a violation)
    uint256 public judgeLeftSeen; // judges' leavings checked: none of the judge's seats stayed in flight
    uint256 public lapsedSeen; // seats past their ruling window that moved, each to lapsed
    uint256 public closedPastWindow; // of those, ended closed by the parties' settlement or release (reported)
    uint256 public releaseSideSeen; // releases by both that ended claims: every one the sender side's
    uint256 public releaseSideRefused; // releases by both refused for the other side's open claim
    uint256 public budgetSeen; // router-track contracts checked at or past the seat budget
    uint256 public sharedOpened; // contracts opened on another contract's token and funds
    uint256 public pricedOpened; // contracts opened under a quote by reference
    uint256 public pricedRefused; // inits refused RateStale under a feed or decimals the law refuses
    uint256 public hookCalls; // calls the tokens' hooks made from inside a transfer
    uint256 public hookOther; // of them landed on another contract
    uint256 public balFailActs; // acts under a failing balanceOf
    mapping(address => uint256) internal reenteredSeen;
    bool internal expectStale;
    mapping(uint256 => mapping(uint256 => uint64)) internal seatWindowEnd;
    uint256 public takeRefused; // second contracts under one offer refused with OfferTaken
    uint256 public takeOther; // refused earlier than the offer's mark (reported)
    uint256 public partyJudged; // seats whose judge acts by a party's current key (a violation this round)
    uint256 public partyJudgedRouter; // of them, seats drawn by a router
    mapping(uint256 => mapping(uint256 => bool)) internal judgedSeen;
    string public partyJudgedWhere;
    uint256 public tStopWrapped; // a notice whose stop second did not fit 64 bits
    mapping(bytes32 => uint256) internal landed;
    mapping(bytes32 => uint256) public maxGas;
    bool internal inRegister;
    mapping(bytes4 => uint256) public initFail;
    bytes public lastInitFail;

    function landedOf(string memory name) external view returns (uint256) {
        return landed[keccak256(bytes(name))];
    }

    function violationCount() external view returns (uint256) {
        return violations.length;
    }

    function violation(uint256 i) external view returns (string memory) {
        return violations[i];
    }

    function _v(string memory what) internal {
        if (violations.length < 32) violations.push(what);
    }

    function _vk(uint256 k, string memory what) internal {
        _v(string.concat("instance ", vm.toString(k), ": ", what));
    }

    mapping(bytes32 => mapping(bytes4 => uint256)) public fails;
    mapping(bytes32 => bytes4[]) internal failSels;

    function _fail(string memory name, bytes memory why) internal {
        bytes4 sel = why.length >= 4 ? bytes4(why) : bytes4(0);
        bytes32 h = keccak256(bytes(name));
        if (fails[h][sel] == 0) failSels[h].push(sel);
        fails[h][sel]++;
    }

    function failsOf(string memory name) external view returns (bytes4[] memory sels, uint256[] memory n) {
        bytes32 h = keccak256(bytes(name));
        sels = failSels[h];
        n = new uint256[](sels.length);
        for (uint256 i = 0; i < sels.length; i++) n[i] = fails[h][sels[i]];
    }

    function _alive() internal view returns (uint256 n) {
        for (uint256 i = 0; i < I.length; i++) if (_st(i).phase != 3) n++;
    }

    function count() external view returns (uint256) {
        return I.length;
    }

    function instAt(uint256 k) external view returns (address) {
        return address(I[k].m);
    }

    // ------------------------------------------------------------------ setup

    constructor(uint256 seed) {
        setUpBase();
        sPk = SERVING_PK;
        pPk = PAYING_PK;
        SROOT = vm.addr(sPk);
        PROOT = vm.addr(pPk);
        sLine.push(SROOT);
        pLine.push(PROOT);
        sPkLine.push(SERVING_PK);
        pPkLine.push(PAYING_PK);
        for (uint256 i = 0; i < 4; i++) {
            poolPk[i] = _b(uint256(keccak256(abi.encode("pool", i, seed))), 1, 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364140);
        }
        for (uint256 i = 0; i < NJ; i++) {
            jRoot[i] = address(uint160(0x7A0000 + i));
            jLine[i].push(jRoot[i]);
        }
        _openOne(seed, false);
        _openOne(uint256(keccak256(abi.encode(seed, "guild"))), true);
        for (uint256 k = 0; k < I.length; k++) {
            _snap(k);
            _snapEnds(k);
        }
    }

    function _b(uint256 x, uint256 lo, uint256 hi) internal pure returns (uint256) {
        if (hi <= lo) return lo;
        return lo + (x % (hi - lo + 1));
    }

    function _r(uint256 seed, uint256 i) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(seed, i)));
    }

    function _pick(uint256 r, uint256[8] memory xs) internal pure returns (uint256) {
        return xs[r % 8];
    }

    function _jCur(uint256 i) internal view returns (address) {
        return sbook.current(jRoot[i]);
    }

    // ------------------------------------------------------------------ opening a contract

    function open(uint256 seed, bool guildTrack) external {
        if (I.length >= MAXI) return;
        vm.recordLogs();
        _openOne(seed, guildTrack);
        _checkAll("open");
    }

    function _rung(uint256 r, uint8 claimant, bool inAdv) internal pure returns (Rung memory g) {
        uint256 parts = r % 64;
        if (claimant == 0 && parts & 1 != 0) g.unpaidBps = uint16(_b(r >> 8, 1, 10000));
        if (claimant == 0 && parts & 2 != 0) g.noticeBps = uint16(_b(r >> 24, 1, 10000));
        if (parts & 4 != 0) g.periods = uint32((r >> 40) % 7 == 0 ? _b(r >> 44, 1, type(uint32).max) : _b(r >> 44, 1, 5));
        if (parts & 8 != 0) g.escrowBps = uint16(_b(r >> 80, 1, 10000));
        if (claimant == 1 && inAdv && parts & 16 != 0) g.prepaidBps = uint16(_b(r >> 96, 1, 10000));
        if (parts & 32 != 0) g.fixed_ = (r >> 112) % 9 == 0 ? (r >> 116) : _b(r >> 116, 1, 1e22);
        if (g.unpaidBps == 0 && g.noticeBps == 0 && g.periods == 0 && g.escrowBps == 0 && g.prepaidBps == 0 && g.fixed_ == 0) {
            g.fixed_ = _b(r >> 160, 1, 1e21);
        }
        g.feeBearer = uint8((r >> 250) % 2);
    }

    function _types(uint256 seed, bool inAdv) internal pure returns (ClaimType[] memory cts) {
        uint256 n = _r(seed, 0) % 11 == 0 ? 16 : _b(_r(seed, 1), 1, 4);
        cts = new ClaimType[](n);
        for (uint256 i = 0; i < n; i++) {
            uint256 r = _r(seed, 100 + i);
            uint256 m = r % 13 == 0 ? 16 : _b(r >> 8, 2, 5);
            Rung[] memory l = new Rung[](m);
            uint8 claimant = uint8((r >> 16) % 2);
            for (uint256 j = 1; j < m; j++) {
                l[j] = _rung(_r(r, j), claimant, inAdv);
            }
            uint32 cw = uint32(_pick(r >> 24, [uint256(0), 1, 30 days, 30 days, 7 days, 365 days, type(uint32).max, 2]));
            cts[i] = ClaimType(claimant, cw, keccak256(abi.encode("class", seed, i)), uint8((r >> 40) % m), l);
        }
    }

    function _quote(uint256 seed, address token, uint256 fee) internal returns (Q memory q) {
        q.token = token;
        q.premiumBps = uint16(_pick(_r(seed, 1), [uint256(0), 1, 100, 100, 250, 9999, 10000, 500]));
        q.feeBps = uint16(_pick(_r(seed, 2), [uint256(0), 1, 1000, 1000, 500, 9999, 10000, 50]));
        q.feeFixed = _pick(_r(seed, 3), [uint256(0), 0, 1, 1e18, 7e18, 0, 3, 1e20]);
        q.feeMin = _pick(_r(seed, 4), [uint256(0), 0, 5e18, 1, 1e21, 0, 2e18, 0]);
        q.feeMax = _pick(_r(seed, 5), [uint256(0), 0, 500e18, 1, 1e24, 0, 3e18, 1e19]);
        q.amountCap = _r(seed, 6) % 4 == 0 ? fee * _b(_r(seed, 7), 1, 3) : 0;
        q.rulingWindow = uint32(_pick(_r(seed, 8), [uint256(14 days), 14 days, 0, 1, 1 days, type(uint32).max, 7 days, 60]));
        q.offerWindow = uint32(_pick(_r(seed, 9), [uint256(3 days), 3 days, 3 days, 1, 1 days, type(uint32).max, 7 days, 3 days]));
        q.autoAccept = _r(seed, 10) % 2 == 0;
        expectStale = false;
        if (_r(seed, 11) % 4 == 0) {
            // by reference: two feeds (one may be absent), a unit of other decimals; now and then a feed or a
            // decimals the law refuses (late, ahead of the clock, non-positive, too large, decimals past 36)
            FuzzToken unit = new FuzzToken();
            if (_r(seed, 18) % 6 == 0) unit.setDecimals(uint8(_pick(_r(seed, 19), [uint256(0), 6, 36, 37, 255, 2, 18, 30])));
            q.maxStale = uint32(_b(_r(seed, 17), 0, 1 days));
            FuzzFeed ft = _feed(_r(seed, 12), q.maxStale);
            FuzzFeed fu = _feed(_r(seed, 14), q.maxStale);
            q.feeUnit = address(unit);
            q.feedToken = _r(seed, 16) % 3 == 0 ? address(0) : address(ft);
            q.feedUnit = address(fu);
            expectStale = (q.feedToken != address(0) && !_feedOk(ft, q.maxStale)) || !_feedOk(fu, q.maxStale)
                || FuzzToken(token).decimals() > 36 || unit.decimals() > 36;
        }
    }

    function _feed(uint256 r, uint32 maxStale) internal returns (FuzzFeed f) {
        f = new FuzzFeed();
        uint256 now_ = vm.getBlockTimestamp();
        int256 a = int256(_b(r, 1, 1e12));
        uint8 d = uint8(_b(r >> 64, 0, 18));
        uint256 u = now_;
        uint256 odd = (r >> 128) % 32;
        if (odd == 0) u = now_ - maxStale; // the last second still fresh
        else if (odd == 1) u = now_ - maxStale - 1; // late by one
        else if (odd == 2) u = now_ + 1; // ahead of the clock
        else if (odd == 3) a = 0;
        else if (odd == 4) a = -a;
        else if (odd == 5) a = int256(uint256(1) << 128);
        else if (odd == 6) a = int256((uint256(1) << 128) - 1);
        else if (odd == 7) d = 36;
        else if (odd == 8) d = 37;
        else if (odd == 9) u = uint256(type(uint64).max) + 1;
        f.set(a, d, u);
    }

    function _feedOk(FuzzFeed f, uint32 maxStale) internal view returns (bool) {
        int256 a = f.answer();
        uint256 u = f.updatedAt();
        uint256 now_ = vm.getBlockTimestamp();
        if (a <= 0 || uint256(a) >= (uint256(1) << 128)) return false;
        if (u > type(uint64).max || u > now_ || u + maxStale < now_) return false;
        return f.decimals() <= 36;
    }

    function _openOne(uint256 seed, bool guildTrack) internal {
        uint256 k = I.length;
        Inst memory x;
        // a third of the contracts after the first run on another contract's token and funds: one logic, one
        // registry, one allowance to the logic shared between contracts that run at once
        bool shared = k != 0 && _r(seed, 90) % 3 == 0;
        uint256 oi = shared ? _r(seed, 91) % k : 0;
        if (shared) {
            x.tk = I[oi].tk;
            x.balFail = I[oi].balFail;
        } else {
            x.tk = new FuzzToken();
            x.tk.setLogic(address(logic));
            if (_r(seed, 92) % 5 == 0) x.tk.setDecimals(uint8(_pick(_r(seed, 93), [uint256(0), 6, 8, 36, 37, 2, 18, 30])));
        }
        x.guildTrack = guildTrack;
        ContractTerms memory t;
        Offer memory o = t.offer;
        // the terms record the key in office, or now and then the record's first key, handed on or not
        o.servingKey = _r(seed, 80) % 4 == 0 ? sLine[_r(seed, 83) % sLine.length] : sbook.current(SROOT);
        t.payingKey = _r(seed, 81) % 4 == 0 ? pLine[_r(seed, 84) % pLine.length] : sbook.current(PROOT);
        if (o.servingKey != sbook.current(SROOT) || t.payingKey != sbook.current(PROOT)) rootTerms++;
        x.sKey = o.servingKey;
        x.pKey = t.payingKey;
        // funds and the payout: the side's own key, an outside place, a place a party may later move its key to,
        // the other side's key, the side's own former key; the payout also as the side's own key beside a place
        x.sf = _endPick(_r(seed, 20), o.servingKey, t.payingKey, sLine, "sfund");
        x.pf = _endPick(_r(seed, 21), t.payingKey, o.servingKey, pLine, "pfund");
        uint256 rp = _r(seed, 22) % 6;
        if (rp == 0) x.sp = x.sf;
        else if (rp == 1) {
            x.sp = o.servingKey;
            if (x.sf != o.servingKey) endKinds[5]++;
        } else x.sp = _endPick(_r(seed, 82), o.servingKey, t.payingKey, sLine, "spayout");
        if (shared) (x.sf, x.pf, x.sp) = (I[oi].sf, I[oi].pf, _r(seed, 94) % 2 == 0 ? I[oi].sp : x.sp);
        if (x.sf != o.servingKey) {
            vm.prank(x.sf);
            logic.acceptFunding(o.servingKey);
        }
        if (x.pf != t.payingKey) {
            vm.prank(x.pf);
            logic.acceptFunding(t.payingKey);
        }
        o.servingPayout = x.sp;
        o.servingFund = x.sf;
        o.token = address(x.tk);
        o.fee = _pick(_r(seed, 23), [uint256(100e18), 1, 7, 1e18, 33e18, 1e24, 100e18, 12345678901]);
        o.period = uint32(_pick(_r(seed, 24), [uint256(30 days), 1, 2, 61, 3600, 1 days, 365 days, type(uint32).max]));
        o.inAdvance = _r(seed, 25) % 2 == 0;
        o.dueOffset = uint32(_pick(_r(seed, 26), [uint256(5 days), 0, 1, o.period, 0, type(uint32).max, 3600, 1 days]));
        o.depositPeriods = uint32(_b(_r(seed, 27), 0, 4));
        uint256 part = uint256(o.depositPeriods) * o.fee;
        if (o.depositPeriods == 0) {
            o.depositExtra = int256(o.fee + _b(_r(seed, 28), 0, 3) * o.fee);
        } else if (_r(seed, 29) % 3 == 0) {
            o.depositExtra = -int256(_b(_r(seed, 30), 0, part - o.fee));
        } else {
            o.depositExtra = int256(_b(_r(seed, 31), 0, 2) * o.fee);
        }
        o.bond = o.inAdvance || _r(seed, 32) % 3 != 0 ? _b(_r(seed, 33), 1, 1e24) : 0;
        o.notice = uint32(_pick(_r(seed, 34), [uint256(1), 1, 2, 3, 10, type(uint32).max, 1, 5]));
        o.servingRowBy = uint8(_r(seed, 35) % 2);
        o.responseWindow = uint32(_pick(_r(seed, 36), [uint256(7 days), 0, 1, 1 days, 7 days, type(uint32).max, 60, 3 days]));
        o.followUpWindow = uint32(_pick(_r(seed, 37), [uint256(7 days), 0, 1, 1 days, 7 days, type(uint32).max, 60, 3 days]));
        o.claimTypes = _types(_r(seed, 38), o.inAdvance);
        x.nTypes = uint8(o.claimTypes.length);
        Q memory q = _quote(_r(seed, 39), address(x.tk), o.fee);
        bytes memory quote = encodeQuote(q);
        uint256 nc = _b(_r(seed, 40), 1, 3);
        o.candidates = new Candidate[](nc);
        uint8 pick = uint8(_r(seed, 41) % nc);
        bytes32 word = keccak256(abi.encode("word", seed));
        for (uint256 i = 0; i < nc; i++) {
            if (i == pick) continue;
            o.candidates[i] = Candidate(address(uint160(0xC0FFEE00 + i + 16 * opened)), address(0), keccak256("w"), keccak256(abi.encode("q", i)));
        }
        if (guildTrack) {
            x.guildAddr = address(uint160(0x6A0000 + opened));
            o.candidates[pick] = Candidate(address(0), x.guildAddr, word, keccak256(quote));
            _panel(k, seed, word, x);
        } else {
            o.candidates[pick] = Candidate(jRoot[_r(seed, 42) % NJ], address(0), word, keccak256(quote));
        }
        o.nonce = ++nonceCounter;
        o.expiry = vm.getBlockTimestamp() + 30 days;
        o.termsHash = keccak256(abi.encode("terms", seed));
        if (_r(seed, 43) % 4 == 0) {
            // a named offer: the paying side written in
            o.payingKey = t.payingKey;
            o.payingFund = x.pf;
        }
        t.payingFund = x.pf;
        t.pick = pick;
        // money and allowances
        x.tk.mint(x.sf, 1e40);
        x.tk.mint(x.pf, 1e40);
        // an end written as the side's own key draws on the key in office
        _fundNow(x, _now(x.sf, x.sKey));
        _fundNow(x, _now(x.pf, x.pKey));
        // the allowance to the logic, which every contract on this token and fund draws from: unbounded, or a
        // finite sum that contracts running at once use up
        uint256 allow = _r(seed, 95) % 5 == 0 ? _b(_r(seed, 96), 0, 1e24) : type(uint256).max;
        vm.prank(x.sf);
        x.tk.approve(address(logic), allow);
        vm.prank(x.pf);
        x.tk.approve(address(logic), _r(seed, 97) % 5 == 0 ? _b(_r(seed, 98), 0, 1e24) : type(uint256).max);
        if (shared) sharedOpened++;
        opened++;
        (bytes32 id,) = verifier.contractId(t);
        x.id = id;
        x.m = Miknah(deployThrough(id, proxyInitcode()));
        // consents to init in one of the three forms each
        (bytes memory ss, bytes memory ps, address sender) = _initConsents(t, seed);
        // K2: now and then a side moves its key between its consent and the init. A digest it recorded in office
        // still opens the contract, and its part then comes from the key in office; a signature by the key that
        // handed on, or that key's own call, no longer does (s2a)
        bool moved = _r(seed, 99) % 6 == 0;
        if (moved) {
            _rotateCore(_r(seed, 100) % 2 == 0 ? 0 : 1, _r(seed, 101));
            _fundNow(x, _now(x.sf, x.sKey));
            _fundNow(x, _now(x.pf, x.pKey));
            movedBeforeInit++;
        }
        // a slot that carries a signature opens only by the recorded key, in office; an empty one by the call of
        // the recorded key's current key or by the registry under the recorded key (s2a, s5)
        bool sigBad = !_initSlotOk(t, ss, signerS, sender, true) || !_initSlotOk(t, ps, signerP, sender, false);
        bool outOfOffice = sbook.current(o.servingKey) != o.servingKey || sbook.current(t.payingKey) != t.payingKey;
        vm.prank(sender);
        bool priced = q.feeUnit != address(0);
        try x.m.init(t, quote, ss, ps, membersOf[k], wordsOf[k]) {
            landed[keccak256("init")]++;
            if (priced) pricedOpened++;
            if (priced && expectStale) _vk(k, "init priced the fee under a feed or decimals the law refuses");
            if (sigBad) _vk(k, "init took a signature by a recorded key out of office");
            if (outOfOffice) sigOpened++;
            if (moved) heldOpened++;
            I.push(x);
            _snapEnds(k);
            delete prev[k];
            if (t.offer.payingKey == address(0)) _secondUnderOneOffer(t, quote, seed, k);
        } catch (bytes memory why) {
            landed[keccak256("initRefused")]++;
            bytes4 sel = why.length >= 4 ? bytes4(why) : bytes4(0);
            initFail[sel]++;
            if (sel == MiknahVerifier.BadServingSig.selector || sel == MiknahVerifier.BadPayingSig.selector) {
                if (sigBad) sigRefused++;
                else _vk(k, "init refused a slot a key in office or the registry filled");
            }
            if (sel == MiknahStore.RateStale.selector) {
                pricedRefused++;
                if (!priced || !expectStale) _vk(k, "init refused RateStale under good feeds");
            }
            lastInitFail = why;
            delete membersOf[k];
            delete wordsOf[k];
        }
    }

    /// One offer opens one contract (standard s5): another contract under the same open offer, with the paying
    /// side's other fund, both sides consenting, is refused with OfferTaken and moves nothing.
    function _secondUnderOneOffer(ContractTerms memory t, bytes memory quote, uint256 seed, uint256 k) internal {
        address other = t.payingFund == t.payingKey ? address(uint160(uint256(keccak256(abi.encode("pfund2", opened))))) : t.payingKey;
        if (other != t.payingKey) {
            vm.prank(other);
            logic.acceptFunding(t.payingKey);
        }
        t.payingFund = other;
        (bytes32 id2,) = verifier.contractId(t);
        Miknah m2 = Miknah(deployThrough(id2, proxyInitcode()));
        (bytes memory ss, bytes memory ps, address sender) = _initConsents(t, seed);
        vm.prank(sender);
        try m2.init(t, quote, ss, ps, membersOf[k], wordsOf[k]) {
            _vk(k, "a second contract opened under one offer");
        } catch (bytes memory why) {
            if (why.length >= 4 && bytes4(why) == MiknahStore.OfferTaken.selector) takeRefused++;
            else takeOther++;
        }
    }

    function _initConsents(ContractTerms memory t, uint256 seed) internal returns (bytes memory ss, bytes memory ps, address sender) {
        (bytes32 id, bytes32 oh) = verifier.contractId(t);
        address inst = instanceOf(t);
        bytes32 ds = verifier.digest(address(logic), oh);
        bytes32 dp = verifier.digest(inst, id);
        uint256 f = _r(seed, 50) % 5;
        sender = STRANGER;
        // a signature by the key in office, or now and then by the record's first key
        uint256 sk = _r(seed, 51) % 4 == 0 ? sPkLine[_r(seed, 53) % sPkLine.length] : sPk;
        uint256 pk_ = _r(seed, 52) % 4 == 0 ? pPkLine[_r(seed, 54) % pPkLine.length] : pPk;
        (signerS, signerP) = (vm.addr(sk), vm.addr(pk_));
        if (f == 0 || f == 3) ss = sign(sk, ds);
        if (f == 0 || f == 4) ps = sign(pk_, dp);
        if (f == 1 || f == 4) {
            vm.prank(vm.addr(sPk));
            logic.consent(t.offer.servingKey, ds);
            recorded[t.offer.servingKey][ds] = true;
        }
        if (f == 1 || f == 3) {
            vm.prank(vm.addr(pPk));
            logic.consent(t.payingKey, dp);
            recorded[t.payingKey][dp] = true;
        }
        if (f == 2) {
            // the serving side sends init itself and the paying side signed
            sender = vm.addr(sPk);
            ps = sign(pk_, dp);
        }
    }

    /// K2: whether one init slot opens, read at the init: a signature by the recorded key while it is in office,
    /// or, empty, the call of the recorded key's current key or the registry under the recorded key.
    function _initSlotOk(ContractTerms memory t, bytes memory sig, address signer, address sender, bool serving)
        internal
        view
        returns (bool)
    {
        address key = serving ? t.offer.servingKey : t.payingKey;
        if (sig.length != 0) return sbook.current(key) == key && signer == key;
        (bytes32 id, bytes32 oh) = verifier.contractId(t);
        bytes32 d = serving ? verifier.digest(address(logic), oh) : verifier.digest(instanceOf(t), id);
        return sender == sbook.current(key) || recorded[key][d];
    }

    /// The guild's panel: its members (the judges' current keys, sometimes a party's key, zero, a repeat), the
    /// one word, and a router or none; recorded a block before init.
    function _panel(uint256 k, uint256 seed, bytes32 word, Inst memory x) internal {
        uint256 n = _b(_r(seed, 60), 1, 6);
        for (uint256 i = 0; i < n; i++) {
            uint256 r = _r(seed, 61 + i);
            address m = _jCur(r % NJ);
            uint256 odd = (r >> 8) % 16;
            if (odd == 0) m = sbook.current(SROOT);
            else if (odd == 1) m = sbook.current(PROOT);
            else if (odd == 2) m = address(0);
            membersOf[k].push(m);
            wordsOf[k].push(word);
        }
        uint256 rk = _r(seed, 70) % 3;
        if (rk != 0) {
            x.router = new ProgRouter();
            x.router.set(uint8(_r(seed, 71) % 8), _r(seed, 72) % (n + 1));
        }
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(x.guildAddr, x.guildAddr);
        try pbook.engage(T, membersOf[k], wordsOf[k], keccak256("roster"), uint64(vm.getBlockTimestamp() + 3650 days), address(x.router)) {}
        catch {
            // a panel with a zero word or none: init will find no panel
        }
        vm.roll(vm.getBlockNumber() + 1);
    }

    // ------------------------------------------------------------------ views on an instance

    function _tm(uint256 k) internal view returns (MiknahTerm) {
        return MiknahTerm(address(I[k].m));
    }

    function _vw(uint256 k) internal view returns (MiknahBench) {
        return MiknahBench(address(I[k].m));
    }

    function _st(uint256 k) internal view returns (MiknahStore.Status memory) {
        return _vw(k).status();
    }

    function _esc(uint256 k) internal view returns (MiknahStore.Escrow memory) {
        return _vw(k).escrow();
    }

    function _paid(uint256 k) internal view returns (uint256[3] memory p) {
        (p[0], p[1], p[2]) = _vw(k).paidOut();
    }

    function _pulled(uint256 k) internal view returns (uint256 v) {
        Inst storage x = I[k];
        address inst = address(x.m);
        address[] memory fs = new address[](sLine.length + pLine.length + 2);
        uint256 n = _addEnd(fs, 0, x.sf, x.sKey, sLine);
        n = _addEnd(fs, n, x.pf, x.pKey, pLine);
        for (uint256 i = 0; i < n; i++) v += x.tk.moved(fs[i], inst);
    }

    function _parts(MiknahStore.Escrow memory e) internal pure returns (uint256) {
        return e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.onceHeld + e.standbyHeld;
    }

    function _digestState(uint256 k) internal view returns (bytes32) {
        return keccak256(abi.encode(_st(k), _esc(k), _paid(k)));
    }

    // ------------------------------------------------------------------ the checks after every act

    function _checkAll(string memory what) internal {
        Vm.Log[] memory logs = vm.getRecordedLogs();
        for (uint256 k = 0; k < I.length; k++) {
            _check(k, logs, what);
        }
    }

    function _snap(uint256 k) internal {
        MiknahStore.Status memory s = _st(k);
        MiknahStore.Escrow memory e = _esc(k);
        Prev storage p = prev[k];
        p.phase = s.phase;
        p.noJudge = s.noJudge;
        p.stopped = s.lastSet && vm.getBlockTimestamp() >= s.tStop;
        p.lastSet = s.lastSet;
        p.settled = s.settled;
        p.lastPeriod = s.lastPeriod;
        p.tStop = s.tStop;
        p.deposit = e.deposit;
        p.reserve = e.reserve;
        p.bond = e.bond;
        p.rowsLocked = e.rowPaying + e.rowServing + e.locked + e.standbyHeld;
        p.onceHeld = e.onceHeld;
        p.pulled = _pulled(k);
        p.absorbed = I[k].absorbed;
        p.seats = s.seats;
        p.claims = s.claims;
        for (uint256 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory st = I[k].m.seatOf(I[k].id, uint64(i));
            seatState[k][i] = st.state;
            seatWindowEnd[k][i] = st.windowEnd;
            seatAccepted[k][i] = st.accepted;
            seatStandby[k][i] = st.standbyCredited;
            seatRuling[k][i] = st.rulingCredited;
        }
        for (uint256 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64(i));
            claimStep[k][i] = c.step;
            claimExec[k][i] = c.executed;
        }
    }

    function _check(uint256 k, Vm.Log[] memory logs, string memory what) internal {
        Inst storage x = I[k];
        MiknahStore.Status memory s = _st(k);
        MiknahStore.Escrow memory e = _esc(k);
        uint256[3] memory pd = _paid(k);
        Prev storage p = prev[k];
        uint256 held = _parts(e) + e.unpaid;
        // solvency (venue/1 s3), unless the token took balance by itself
        bool real = !x.balFail;
        if (!real) balFailActs++;
        if (real && !x.shrunk && x.tk.realBalance(address(x.m)) < held) _vk(k, string.concat("insolvent after ", what));
        // nothing is credited that did not come in: credits and parts are what was pulled and what the ledger took in
        uint256 pulled = _pulled(k);
        if (real && pd[0] + pd[1] + pd[2] + _parts(e) != pulled + x.absorbed) _vk(k, string.concat("ledger does not balance after ", what));
        // unpaid is exactly what is owed to the parties' addresses and claimable by the seated judges
        if (real) _checkUnpaid(k, e.unpaid, pd, what);
        // a hook from inside a transfer never lands on the contract the transfer serves
        uint256 re = x.tk.hookReentered();
        if (re != reenteredSeen[address(x.tk)]) {
            reenteredSeen[address(x.tk)] = re;
            if (x.tk.hookReenteredSel() != Miknah.commit.selector) _vk(k, string.concat("a reentrant call landed in ", what));
        }
        // the parts of the escrow only shrink, outside register; rows and locked grow only by what was pulled
        if (real && (!inRegister && s.phase == p.phase || p.phase == 3)) {
            if (e.deposit > p.deposit || e.bond > p.bond || e.reserve > p.reserve) _vk(k, string.concat("an escrow part grew in ", what));
            if (e.rowPaying + e.rowServing + e.locked + e.standbyHeld > p.rowsLocked + (pulled - p.pulled) + (x.absorbed - p.absorbed)) {
                _vk(k, string.concat("rows grew beyond what was pulled in ", what));
            }
            if (e.onceHeld > p.onceHeld) _vk(k, string.concat("a held sum grew in ", what));
        }
        // clocks and phases
        if (s.settled < p.settled) _vk(k, string.concat("settled went back in ", what));
        if (s.phase < p.phase) _vk(k, string.concat("phase went back in ", what));
        if (p.noJudge && !s.noJudge) _vk(k, "noJudge cleared");
        if (p.lastSet && !s.lastSet) _vk(k, "lastSet cleared");
        if (p.stopped && (s.lastPeriod != p.lastPeriod || s.tStop != p.tStop)) _vk(k, string.concat("a stopped term moved its stop in ", what));
        if (s.lastSet && s.settled > uint256(s.lastPeriod) + 1) _vk(k, "a period past the last was settled");
        if (s.phase == 3 && e.deposit + e.reserve + e.bond + e.rowPaying + e.rowServing + e.locked + e.standbyHeld != 0) _vk(k, "an ended contract holds escrow");
        if (s.phase == 3 && s.openClaims != 0) _vk(k, "an ended contract has open claims");
        if (s.lastSet && s.phase == 2 && s.t0 != 0 && s.tStop > vm.getBlockTimestamp()) {
            // a notice still running stops at the start of the period after its last
            uint256 want = _sat(uint256(s.t0) + (uint256(s.lastPeriod) + 1) * uint256(_period(k)));
            if (want != s.tStop) {
                tStopWrapped++;
                _vk(k, "the stop second of a notice is not the start of the period after the last");
            }
        }
        if (s.lastSet && s.phase == 2 && !p.lastSet && s.tStop < vm.getBlockTimestamp() && s.t0 != 0) {
            uint256 want = _sat(uint256(s.t0) + (uint256(s.lastPeriod) + 1) * uint256(_period(k)));
            if (want != s.tStop && s.tStop != vm.getBlockTimestamp()) {
                tStopWrapped++;
                _vk(k, "a term stopped in the past by notice: the stop second wrapped");
            }
        }
        // this round's records: what was paid in full never passes what was settled; the pool's bits
        _checkRecords(k, s, what);
        // seats
        if (s.seats < p.seats) _vk(k, "seats shrank");
        if (p.noJudge && s.seats != p.seats) _vk(k, string.concat("a seat opened on a contract with no judge in ", what));
        if (p.phase == 3 && s.seats != p.seats) _vk(k, "a seat opened after the end");
        _checkSeated(k, logs, p.seats, s.seats, what);
        _checkSeats(k, s, what);
        _checkClaims(k, s, e, what);
        _checkFlight(k, s, what);
        _checkLeft(k, logs, what);
        _checkBudget(k, s, what);
        _checkEnds(k, what);
        _snap(k);
    }

    function _sat(uint256 t) internal pure returns (uint256) {
        return t > type(uint64).max ? type(uint64).max : t;
    }

    /// paidThrough (a uint64 packed in SLOT_PAID at byte OFF_PAID) and the bits of the pool and of the places drawn
    /// (two dynamic arrays at SLOT_ELIGIBLE, SLOT_DRAWN), read from the instance's storage (forge inspect
    /// MiknahStore storageLayout).
    function _paidThrough(uint256 k) internal view returns (uint64) {
        return uint64(uint256(vm.load(address(I[k].m), bytes32(SLOT_PAID))) >> (8 * OFF_PAID));
    }

    function _bits(uint256 k, uint256 slot) internal view returns (uint256[] memory b) {
        address a = address(I[k].m);
        uint256 n = uint256(vm.load(a, bytes32(slot)));
        b = new uint256[](n);
        uint256 base = uint256(keccak256(abi.encode(slot)));
        for (uint256 i = 0; i < n; i++) b[i] = uint256(vm.load(a, bytes32(base + i)));
    }

    function _checkRecords(uint256 k, MiknahStore.Status memory s, string memory what) internal {
        uint64 pt = _paidThrough(k);
        if (pt != s.paidThrough) _vk(k, "status().paidThrough is not the stored one");
        if (uint64(uint256(vm.load(address(I[k].m), bytes32(SLOT_HELD)))) != s.heldPeriod) _vk(k, "status().heldPeriod is not the stored one");
        if (pt > s.settled) _vk(k, string.concat("paidThrough passed settled in ", what));
        if (s.lastSet && pt > uint256(s.lastPeriod) + 1) _vk(k, string.concat("paidThrough passed the period after the last in ", what));
        if (pt < prevPaid[k]) _vk(k, string.concat("paidThrough went back in ", what));
        prevPaid[k] = pt;
        Inst storage x = I[k];
        if (!x.guildTrack || s.phase == 0) return;
        uint256[] memory el = _bits(k, SLOT_ELIGIBLE);
        uint256[] memory dr = _bits(k, SLOT_DRAWN);
        address[] storage ms = membersOf[k];
        if (el.length != (ms.length + 255) / 256 || dr.length != el.length) {
            _vk(k, "the pool's bits are not one per place");
            return;
        }
        address sk = sbook.current(x.sKey);
        address pk = sbook.current(x.pKey);
        // a place drawn is a place of the pool; every standing seat's judge has its first place drawn, once
        for (uint256 i = 0; i < ms.length; i++) {
            bool e = (el[i >> 8] >> (i & 255)) & 1 == 1;
            bool d = (dr[i >> 8] >> (i & 255)) & 1 == 1;
            if (d && !e) _vk(k, "a place drawn outside the pool");
            if (e && (ms[i] == address(0))) _vk(k, "the zero address in the pool");
            if (e && (sbook.current(ms[i]) == sk || sbook.current(ms[i]) == pk)) {
                _vk(k, "a party's record in the pool");
            }
        }
        uint256 standingSeats;
        for (uint256 q = 0; q < s.seats; q++) {
            IGaleedVenue.Seat memory st = x.m.seatOf(x.id, uint64(q));
            if (st.rungs != 0) continue;
            standingSeats++;
            uint256 first;
            while (first < ms.length && ms[first] != st.judge) first++;
            if (first == ms.length) {
                _vk(k, "a standing seat's judge is no member");
                continue;
            }
            if ((dr[first >> 8] >> (first & 255)) & 1 == 0) _vk(k, "a seated member's place is not marked drawn");
            for (uint256 r = 0; r < q; r++) {
                IGaleedVenue.Seat memory sr = x.m.seatOf(x.id, uint64(r));
                if (sr.rungs == 0 && sr.judge == st.judge) _vk(k, "a member seated twice");
            }
        }
        uint256 drawnCount;
        for (uint256 i = 0; i < dr.length; i++) {
            uint256 z = dr[i];
            while (z != 0) {
                z &= z - 1;
                drawnCount++;
            }
        }
        if (drawnCount != standingSeats) _vk(k, "places drawn and standing seats differ");
    }

    function _period(uint256 k) internal view returns (uint32) {
        // the dues of period 0 fall due at t0 + (inAdvance ? 0 : period) + dueOffset; the period is read from the
        // gap between two due seconds
        (,, uint256 d0) = _vw(k).dueOf(0);
        (,, uint256 d1) = _vw(k).dueOf(1);
        return uint32(d1 - d0);
    }

    function _checkUnpaid(uint256 k, uint256 unpaid, uint256[3] memory pd, string memory what) internal {
        Inst storage x = I[k];
        address inst = address(x.m);
        address t = address(x.tk);
        uint256 owedS;
        uint256 owedP;
        uint256 outS;
        uint256 outP;
        {
            (address[] memory es, uint256 ns) = _endsS(k);
            for (uint256 i = 0; i < ns; i++) {
                owedS += x.m.owed(es[i], t);
                outS += x.tk.moved(inst, es[i]);
            }
            (address[] memory ep, uint256 np) = _endsP(k);
            for (uint256 i = 0; i < np; i++) {
                owedP += x.m.owed(ep[i], t);
                outP += x.tk.moved(inst, ep[i]);
            }
        }
        // what the parties' addresses are owed, each address once (the two sides' ends may meet)
        uint256 owedParties = owedS + owedP;
        if (_endsMeet(k)) {
            // a side moved its key to an address the other side's end is at: one set of addresses, one sum
            (address[] memory es, uint256 ns) = _endsS(k);
            (address[] memory ep, uint256 np) = _endsP(k);
            uint256 both;
            owedParties = 0;
            for (uint256 i = 0; i < ns; i++) {
                both += x.m.owed(es[i], t) + x.tk.moved(inst, es[i]);
                owedParties += x.m.owed(es[i], t);
            }
            for (uint256 i = 0; i < np; i++) {
                bool dup;
                for (uint256 j = 0; j < ns; j++) if (es[j] == ep[i]) dup = true;
                if (!dup) {
                    both += x.m.owed(ep[i], t) + x.tk.moved(inst, ep[i]);
                    owedParties += x.m.owed(ep[i], t);
                }
            }
            if (both != pd[0] + pd[1]) _vk(k, string.concat("the two sides' credits do not reconcile after ", what));
        } else {
            if (outS + owedS != pd[0]) _vk(k, string.concat("the serving side's credits do not reconcile after ", what));
            if (outP + owedP != pd[1]) _vk(k, string.concat("the paying side's credits do not reconcile after ", what));
        }
        // judges: every judge a seat names
        uint256 seats = _st(k).seats;
        uint256 claimable;
        uint256 outJ;
        address[] memory seen = new address[](seats);
        uint256 ns;
        for (uint256 i = 0; i < seats; i++) {
            address j = x.m.seatOf(x.id, uint64(i)).judge;
            bool dup;
            for (uint256 q = 0; q < ns; q++) if (seen[q] == j) dup = true;
            if (dup) continue;
            seen[ns++] = j;
            (address po, uint256 c) = x.m.accountOf(j, t);
            claimable += c;
            if (po != address(0)) outJ += x.tk.moved(inst, po);
            // a judge's seats account for what it can claim and has taken
            uint256 credited;
            for (uint256 q = 0; q < seats; q++) {
                IGaleedVenue.Seat memory st = x.m.seatOf(x.id, uint64(q));
                if (st.judge == j) credited += st.standbyCredited + st.rulingCredited;
            }
            if (credited != c + (po == address(0) ? 0 : x.tk.moved(inst, po))) _vk(k, string.concat("a judge's seats do not reconcile after ", what));
        }
        if (outJ + claimable != pd[2]) _vk(k, string.concat("the judges' credits do not reconcile after ", what));
        if (owedParties + claimable != unpaid) _vk(k, string.concat("unpaid is not what is owed and claimable after ", what));
    }

    /// Every seat opened by the act has its Seated event naming its judge, and no Seated names a seat opened
    /// before the act. (The log recorder keeps the logs of frames that reverted, so an event for a seat past the
    /// last one is a reverted frame's.)
    function _checkSeated(uint256 k, Vm.Log[] memory logs, uint256 before, uint256 after_, string memory what) internal {
        bytes32 topic = keccak256("Seated(address,bytes32,uint64)");
        bool[] memory seen = new bool[](after_ - before);
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != address(I[k].m) || logs[i].topics.length == 0 || logs[i].topics[0] != topic) continue;
            uint64 seat = abi.decode(logs[i].data, (uint64));
            if (seat < before) _vk(k, string.concat("Seated again for an old seat in ", what));
            if (seat >= before && seat < after_) {
                address j = address(uint160(uint256(logs[i].topics[1])));
                if (I[k].m.seatOf(I[k].id, seat).judge == j) seen[seat - before] = true;
            }
        }
        for (uint256 i = 0; i < seen.length; i++) {
            if (!seen[i]) _vk(k, string.concat("a seat opened with no Seated event in ", what));
        }
    }

    function _checkSeats(uint256 k, MiknahStore.Status memory s, string memory what) internal {
        Inst storage x = I[k];
        uint256 old = prev[k].seats;
        for (uint256 i = 0; i < s.seats; i++) {
            IGaleedVenue.Seat memory st = x.m.seatOf(x.id, uint64(i));
            if (i < old) {
                uint8 a = seatState[k][i];
                uint8 b = st.state;
                bool okMove = a == b || (a == 0 && (b == 1 || b == 3 || b == 5)) || (a == 1 && b >= 2);
                if (!okMove) _vk(k, string.concat("a seat moved off the table in ", what));
                // a seat whose ruling window ran out with no ruling ends lapsed: by its own clock, or by its judge's
                // leaving from any seat; the parties' settlement or release of its claim closes it (standard s3)
                if (a == 1 && b != 1 && vm.getBlockTimestamp() > seatWindowEnd[k][i]) {
                    bool parties = _eq(what, "settle") || _eq(what, "release");
                    if (b == 4) lapsedSeen++;
                    else if (parties && b == 5) closedPastWindow++;
                    else _vk(k, string.concat("a seat past its ruling window ended other than lapsed in ", what));
                }
                if (b == 4 && a != 4 && !(a == 1 && vm.getBlockTimestamp() > seatWindowEnd[k][i])) {
                    _vk(k, string.concat("lapsed reported where no ruling window ran out, in ", what));
                }
                if (seatAccepted[k][i] != 0 && st.accepted != seatAccepted[k][i]) _vk(k, "an acceptance moved");
                if (st.standbyCredited < seatStandby[k][i] || st.rulingCredited < seatRuling[k][i]) _vk(k, "a seat's credit went down");
            } else if (st.state != 0 && st.state != 1) {
                _vk(k, "a seat opened in a final state");
            }
            if (st.state != 2 && st.rulingCredited != 0) _vk(k, "a ruling fee on a seat that did not rule");
            if (st.rungs != 0 && st.standbyCredited != 0) _vk(k, "a standby fee on a claim's seat");
            if (st.state == 2 && st.rungs == 0) _vk(k, "a standing seat ruled");
            if (s.phase == 3 && st.state <= 1) _vk(k, string.concat("a seat in flight after the end, after ", what));
            // a party's current key judging (reported, not a violation)
            address cj = sbook.current(st.judge);
            if ((cj == sbook.current(x.sKey) || cj == sbook.current(x.pKey)) && !judgedSeen[k][i]) {
                judgedSeen[k][i] = true;
                if (partyJudged == 0) partyJudgedWhere = string.concat("instance ", vm.toString(k), " seat ", vm.toString(i), " in ", what);
                partyJudged++;
                if (address(x.router) != address(0)) partyJudgedRouter++;
                _vk(k, string.concat("a seat's judge acts by a party's current key, in ", what));
            }
        }
        // the standing seat in flight, where one is, is a standing seat
        if (s.standing != 0 && x.m.seatOf(x.id, s.standing - 1).rungs != 0) _vk(k, "standing names a claim's seat");
    }

    function _eq(string memory a, string memory b) internal pure returns (bool) {
        return keccak256(bytes(a)) == keccak256(bytes(b));
    }

    /// The seats in flight are exactly the standing seat and the seat of each open claim, no seat named twice.
    function _checkFlight(uint256 k, MiknahStore.Status memory s, string memory what) internal {
        Inst storage x = I[k];
        bool[] memory want = new bool[](s.seats);
        if (s.standing != 0) want[s.standing - 1] = true;
        for (uint256 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64(i));
            if (c.seat == 0) continue;
            if (c.step == 0 || c.step >= 4) _vk(k, string.concat("an ended claim names a seat, after ", what));
            if (c.seat > s.seats || want[c.seat - 1]) {
                _vk(k, string.concat("a seat named twice, or past the last, after ", what));
                continue;
            }
            want[c.seat - 1] = true;
            if (x.m.seatOf(x.id, c.seat - 1).rungs == 0) _vk(k, "a claim names a standing seat");
        }
        for (uint256 q = 0; q < s.seats; q++) {
            bool flying = x.m.seatOf(x.id, uint64(q)).state <= 1;
            if (flying && !want[q]) _vk(k, string.concat("a seat in flight that is neither standing nor an open claim's, after ", what));
            if (!flying && want[q]) _vk(k, string.concat("the standing seat or an open claim's seat is not in flight, after ", what));
        }
        // live with nobody standing: a draw is armed, or the contract has no judge
        if (s.phase == 2 && s.standing == 0 && !s.pendingDraw && !s.noJudge) _vk(k, string.concat("nobody stands, no draw, and a judge, after ", what));
    }

    /// After a judge leaves, none of its seats is in flight. A JudgeLeft whose seat was in flight before the act and
    /// is final now is this act's (the recorder keeps the logs of frames that reverted).
    function _checkLeft(uint256 k, Vm.Log[] memory logs, string memory what) internal {
        Inst storage x = I[k];
        bytes32 topic = keccak256("JudgeLeft(address,uint64)");
        uint256 old = prev[k].seats;
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != address(x.m) || logs[i].topics.length < 2 || logs[i].topics[0] != topic) continue;
            address j = address(uint160(uint256(logs[i].topics[1])));
            uint64 kept = abi.decode(logs[i].data, (uint64));
            if (kept >= old || seatState[k][kept] > 1) continue;
            IGaleedVenue.Seat memory ks = x.m.seatOf(x.id, kept);
            if (ks.state <= 1 || ks.judge != j) continue;
            judgeLeftSeen++;
            uint256 n = _st(k).seats;
            for (uint256 q = 0; q < n; q++) {
                IGaleedVenue.Seat memory st = x.m.seatOf(x.id, uint64(q));
                if (st.judge == j && st.state <= 1) _vk(k, string.concat("a seat of a judge who left is in flight, after ", what));
            }
        }
    }

    /// The router track's seat budget: at or past it no draw is armed; a judge's leaving there leaves the contract
    /// with no judge.
    function _checkBudget(uint256 k, MiknahStore.Status memory s, string memory what) internal {
        Inst storage x = I[k];
        if (!x.guildTrack || address(x.router) == address(0) || s.seats < SEAT_BUDGET) return;
        budgetSeen++;
        if (s.pendingDraw) _vk(k, string.concat("a draw armed at or past the seat budget, after ", what));
        if (s.phase == 2 && s.standing == 0 && !s.noJudge) _vk(k, "past the budget with nobody standing and a judge");
    }

    /// Every address a party or an end has been at, or may be at: both records' keys, the recorded ends, the pool.
    function _watched(uint256 k) internal view returns (address[] memory w, uint256 n) {
        Inst storage x = I[k];
        w = new address[](sLine.length + pLine.length + 7);
        for (uint256 i = 0; i < sLine.length; i++) n = _once(w, n, sLine[i]);
        for (uint256 i = 0; i < pLine.length; i++) n = _once(w, n, pLine[i]);
        n = _once(w, n, x.sp);
        n = _once(w, n, x.sf);
        n = _once(w, n, x.pf);
        for (uint256 i = 0; i < 4; i++) n = _once(w, n, vm.addr(poolPk[i]));
    }

    /// The address-by-address record as the contract stands, at its opening.
    function _snapEnds(uint256 k) internal {
        Inst storage x = I[k];
        (address[] memory w, uint256 n) = _watched(k);
        for (uint256 i = 0; i < n; i++) {
            endOwed[k][w[i]] = x.m.owed(w[i], address(x.tk));
            endOut[k][w[i]] = x.tk.moved(address(x.m), w[i]);
            endIn[k][w[i]] = x.tk.moved(w[i], address(x.m));
        }
    }

    function _once(address[] memory w, uint256 n, address a) internal pure returns (uint256) {
        for (uint256 j = 0; j < n; j++) if (w[j] == a) return n;
        w[n] = a;
        return n + 1;
    }

    /// The re-keying revision's promise, address by address (s2, s2a): an address no end of the contract is at
    /// now is credited nothing new and receives only what it was owed already; nothing is pulled from an address
    /// that is no fund of the contract now.
    function _checkEnds(uint256 k, string memory what) internal {
        Inst storage x = I[k];
        if (x.balFail) return;
        address inst = address(x.m);
        address t = address(x.tk);
        address spN = _spNow(k);
        address sfN = _sfNow(k);
        address pfN = _pfNow(k);
        (address[] memory w, uint256 n) = _watched(k);
        for (uint256 i = 0; i < n; i++) {
            address a = w[i];
            uint256 ow = x.m.owed(a, t);
            uint256 out_ = x.tk.moved(inst, a);
            uint256 in_ = x.tk.moved(a, inst);
            if (a != spN && a != sfN && a != pfN) {
                oldChecks++;
                uint256 po = endOwed[k][a];
                if (ow > po) _vk(k, string.concat("a new credit to an address no end of the contract is at, in ", what));
                else if (out_ - endOut[k][a] != po - ow) _vk(k, string.concat("money sent to an address no end is at beyond what it was owed, in ", what));
                else if (po > ow) oldPushed += po - ow;
            }
            if (a != sfN && a != pfN && in_ != endIn[k][a]) _vk(k, string.concat("money pulled from an address that is no fund of the contract, in ", what));
            endOwed[k][a] = ow;
            endOut[k][a] = out_;
            endIn[k][a] = in_;
        }
    }

    function _checkClaims(uint256 k, MiknahStore.Status memory s, MiknahStore.Escrow memory e, string memory what) internal {
        uint256 open_;
        uint256 lockedSum;
        for (uint256 i = 0; i < s.claims; i++) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64(i));
            if (c.step < 4) open_++;
            lockedSum += c.lfRespondent + c.lfClaimant;
            if (c.executed > c.demand) _vk(k, "a claim executed more than its demand");
            if (i < prev[k].claims) {
                if (c.step < claimStep[k][i]) _vk(k, "a claim stepped back");
                if (claimStep[k][i] == 4 && c.executed != claimExec[k][i]) _vk(k, "an ended claim changed");
            }
            if (c.step == 4 && c.lfRespondent + c.lfClaimant != 0) _vk(k, "an ended claim holds a fee");
        }
        if (open_ != s.openClaims) _vk(k, string.concat("openClaims miscounted in ", what));
        if (lockedSum != e.locked) _vk(k, string.concat("locked is not the open claims' fees in ", what));
    }

    // ------------------------------------------------------------------ act scaffolding

    uint256 internal k_;

    modifier act(uint256 which, string memory name) {
        vm.recordLogs();
        // keep two contracts that have not ended, opening another where fewer are (and checking it at once)
        if (_alive() < 2 && I.length < MAXI) {
            uint8 fs = fSide;
            fSide = 2;
            _openOne(uint256(keccak256(abi.encode(which, I.length, "auto"))), which % 3 == 0);
            fSide = fs;
            _checkAll("open");
            vm.recordLogs();
        }
        if (I.length == 0) return;
        k_ = which % I.length;
        // seven picks in eight go to a contract that has not ended
        if ((which >> 128) % 8 != 0) {
            for (uint256 i = 0; i < I.length; i++) {
                uint256 kk = (k_ + i) % I.length;
                if (_st(kk).phase != 3) {
                    k_ = kk;
                    break;
                }
            }
        }
        _;
        _checkAll(name);
        inRegister = false;
    }

    /// The hook each contract's token carries: its target and selector (for replays).
    function hookOf(uint256 k) external view returns (address target, bytes4 sel, bool sharedTok) {
        target = I[k].tk.hookTarget();
        bytes memory d = I[k].tk.hookData();
        if (d.length >= 4) sel = bytes4(d);
        for (uint256 i = 0; i < I.length; i++) if (i != k && I[i].tk == I[k].tk) sharedTok = true;
    }

    /// The hooks' calls and landings over the distinct tokens.
    function hookStats() external view returns (uint256 tried, uint256 landedN) {
        for (uint256 i = 0; i < I.length; i++) {
            bool seen;
            for (uint256 j = 0; j < i; j++) if (I[j].tk == I[i].tk) seen = true;
            if (seen) continue;
            tried += I[i].tk.hookTried();
            landedN += I[i].tk.hookLanded();
        }
    }

    function _gas(string memory name, uint256 g0) internal {
        uint256 used = g0 - gasleft();
        bytes32 h = keccak256(bytes(name));
        if (used > maxGas[h]) maxGas[h] = used;
    }

    /// One consent of `side` to `d` in form `f` (0 a signature by the current key, 1 the logic's registry,
    /// 2 the sender's own call, 3 a signature by a key since handed on, which must be refused).
    function _slot(uint8 side, address key, bytes32 d, uint256 f) internal returns (bytes memory sig) {
        if (side == fSide) return _fSlot(key, d, f);
        uint256 pk = side == 0 ? sPk : pPk;
        if (f == 0) return sign(pk, d);
        if (f == 1) {
            vm.prank(vm.addr(pk));
            logic.consent(key, d);
            recorded[key][d] = true;
        }
        if (f == 3) {
            uint256 old = side == 0 ? SERVING_PK : PAYING_PK;
            return sign(old, d);
        }
    }

    function _partyKey(uint8 side) internal returns (address) {
        if (side == fSide) {
            fUsed = true;
            return vm.addr(fPk);
        }
        return vm.addr(side == 0 ? sPk : pPk);
    }

    /// K2: a slot in the stand-in's place. A signature by it (every signed form); its own record on the logic,
    /// which must be refused, the slot then left empty; its own call, the slot left empty. The act may land on
    /// an empty slot only where the registry held the digest under the recorded key before the act.
    function _fSlot(address key, bytes32 d, uint256 f) internal returns (bytes memory sig) {
        fUsed = true;
        fSlots++;
        if (f == 0 || f == 3) {
            fExcused = false;
            return sign(fPk, d);
        }
        if (!recorded[key][d]) fExcused = false;
        if (f == 1) _tryRecord(vm.addr(fPk), key, d);
    }

    /// A record on the logic by a key out of office (handed on, or declared and not yet acceded): refused, and
    /// nothing recorded.
    function _tryRecord(address a, address party, bytes32 d) internal {
        bool had = logic.consented(party, d);
        formerRecords++;
        vm.prank(a);
        try logic.consent(party, d) {
            _v("a key out of office recorded a consent");
        } catch {}
        if (!had && logic.consented(party, d)) _v("a record by a key out of office stands");
    }

    function _endsMeet(uint256 k) internal view returns (bool) {
        (address[] memory es, uint256 ns) = _endsS(k);
        (address[] memory ep, uint256 np) = _endsP(k);
        for (uint256 i = 0; i < ns; i++) for (uint256 j = 0; j < np; j++) if (es[i] == ep[j]) return true;
        return false;
    }

    /// An end at open: the side's own key, an outside place, a pool place, the other side's key, the side's own
    /// former key (a place: the terms do not write it as the side's own key).
    function _endPick(uint256 r, address key, address otherKey, address[] storage line, string memory tag) internal returns (address a) {
        uint256 c = r % 12;
        if (c < 6) {
            endKinds[0]++;
            return key;
        }
        if (c < 8) {
            endKinds[1]++;
            return address(uint160(uint256(keccak256(abi.encode(tag, opened, r)))));
        }
        if (c < 10) {
            endKinds[2]++;
            return vm.addr(poolPk[(r >> 8) % 4]);
        }
        if (c == 10) {
            endKinds[3]++;
            return otherKey;
        }
        // a key of this side's record that is neither the recorded key nor the one in office now
        for (uint256 i = 0; i < line.length; i++) {
            address o = line[(i + (r >> 16)) % line.length];
            if (o != key && o != sbook.current(key)) {
                endKinds[4]++;
                return o;
            }
        }
        endKinds[1]++;
        return address(uint160(uint256(keccak256(abi.encode(tag, opened, r)))));
    }

    /// Money and an allowance to the logic at the address a fund is read at now.
    function _fundNow(Inst memory x, address a) internal {
        x.tk.mint(a, 1e40);
        vm.prank(a);
        x.tk.approve(address(logic), type(uint256).max);
    }

    /// s2a: where an end is read now. An end written as the side's own key is the side's current key.
    function _now(address end, address key) internal view returns (address) {
        return end == key ? sbook.current(key) : end;
    }

    function _spNow(uint256 k) internal view returns (address) {
        return _now(I[k].sp, I[k].sKey);
    }

    function _sfNow(uint256 k) internal view returns (address) {
        return _now(I[k].sf, I[k].sKey);
    }

    function _pfNow(uint256 k) internal view returns (address) {
        return _now(I[k].pf, I[k].pKey);
    }

    /// Every address an end has been read at: the end itself, and where it is the side's own key every key of
    /// that side's record. Appended to `out` from `n` on, each address once; returns the new count.
    function _addEnd(address[] memory out, uint256 n, address end, address key, address[] storage line)
        internal
        view
        returns (uint256)
    {
        uint256 m = end == key ? line.length : 1;
        for (uint256 i = 0; i < m; i++) {
            address a = end == key ? line[i] : end;
            bool seen;
            for (uint256 j = 0; j < n; j++) if (out[j] == a) seen = true;
            if (!seen) out[n++] = a;
        }
        return n;
    }

    /// The addresses of the serving side's ends (payout and fund) and of the paying side's fund.
    function _endsS(uint256 k) internal view returns (address[] memory out, uint256 n) {
        Inst storage x = I[k];
        out = new address[](2 * sLine.length + 2);
        n = _addEnd(out, 0, x.sp, x.sKey, sLine);
        n = _addEnd(out, n, x.sf, x.sKey, sLine);
    }

    function _endsP(uint256 k) internal view returns (address[] memory out, uint256 n) {
        Inst storage x = I[k];
        out = new address[](pLine.length + 1);
        n = _addEnd(out, 0, x.pf, x.pKey, pLine);
    }

    function _side(uint256 k, uint8 claimType) internal view returns (uint8 claimant) {
        (claimant,,,,,) = _vw(k).typeOf(claimType);
    }

    // ------------------------------------------------------------------ the clock and the token

    function warp(uint256 dt, uint8 kind) external {
        vm.recordLogs();
        uint256 d;
        uint256 kk = kind % 50;
        if (kk < 20) d = _b(dt, 1, 60);
        else if (kk < 35) d = _b(dt, 1, 1 days);
        else if (kk < 44) d = _b(dt, 1, 10 days);
        else if (kk < 49) d = _b(dt, 1, 60 days);
        else d = _b(dt, 1, 1 << 33);
        vm.warp(vm.getBlockTimestamp() + d);
        vm.roll(vm.getBlockNumber() + _b(dt >> 64, 1, kind % 8 == 7 ? 300 : 3));
        _checkAll("warp");
    }

    function tokenMode(uint256 which, uint8 mode, uint8 target) external act(which, "tokenMode") {
        Inst storage x = I[k_];
        address[5] memory ts = [_spNow(k_), _sfNow(k_), _pfNow(k_), address(x.m), address(0x70A5)];
        address a = ts[target % 5];
        if (mode % 8 == 0) {
            x.tk.setRet(0);
            x.tk.setFee(0);
            for (uint256 i = 0; i < 5; i++) {
                x.tk.setBlocked(ts[i], false);
                x.tk.setHog(ts[i], false);
            }
        } else if (mode % 8 == 1) x.tk.setBlocked(a, true);
        else if (mode % 8 == 2) x.tk.setHog(a, true);
        else if (mode % 8 == 3) x.tk.setRet(1);
        else if (mode % 8 == 4) x.tk.setRet(2);
        else if (mode % 8 == 5) x.tk.setFee(100);
        else if (mode % 8 == 6) {
            x.tk.shrink(address(x.m), _b(uint256(keccak256(abi.encode(which))), 1, 1e18));
            x.shrunk = true;
        } else {
            x.tk.mint(address(x.m), _b(uint256(keccak256(abi.encode(which))), 1, 1e20));
        }
    }

    // ------------------------------------------------------------------ dues

    /// The token's hook, called from inside each of its transfers: into the contract the transfer serves (every
    /// guarded entry, which must refuse it), into another contract (its clocks, a draw, its release when due),
    /// into the logic's pull, or none.
    function hook(uint256 which, uint8 sel, uint8 tgt) external act(which, "hook") {
        Inst storage x = I[k_];
        uint256 f = sel % 10;
        if (f == 9) {
            x.tk.setHook(address(0), "", false);
            return;
        }
        bool self = tgt % 2 == 0 || I.length == 1;
        uint256 yi = self ? k_ : (k_ + 1 + tgt / 2) % I.length;
        Inst storage y = I[yi];
        // the entries that take in a stray balance (`sweep` after the end, `credit`) only from inside a transfer that
        // serves their own contract, where they must be refused: fired from another contract's transfer of a shared
        // token they would take in a stray the handler does not count, as anyone's call may
        bool onlyServed = self && (f == 5 || f == 6);
        bytes memory d;
        if (f == 0) d = abi.encodeWithSignature("advance(bytes32,uint64)", y.id, uint64(tgt % 4));
        else if (f == 1) d = abi.encodeCall(MiknahTerm.advanceClaim, (uint64(tgt % 3)));
        else if (f == 2) d = abi.encodeCall(MiknahTerm.release, ("", ""));
        else if (f == 3) d = abi.encodeCall(Miknah.redraw, (membersOf[yi], wordsOf[yi]));
        else if (f == 4) d = abi.encodeCall(Miknah.commit, (y.id, bytes32(uint256(tgt))));
        else if (f == 5 && self) d = abi.encodeWithSignature("sweep(address,address)", STRANGER, address(y.tk));
        else if (f == 6 && self) d = abi.encodeCall(MiknahTerm.credit, (uint64(_st(k_).settled)));
        else if (f == 7) d = abi.encodeCall(Miknah.withdraw, (address(y.tk), STRANGER, STRANGER));
        else {
            // the logic's one path for money in, from a caller that is no instance
            x.tk.setHook(address(logic), abi.encodeCall(Miknah.pull, (x.pKey, x.pf, address(x.tk), 1)), false);
            return;
        }
        x.tk.setHook(address(y.m), d, onlyServed);
    }

    /// The token's balanceOf fails from now on (always, by an empty answer, now and then) or answers again; the
    /// contracts on it are marked, since the standard leaves a failing balanceOf to the two sides' choice (s2).
    function balMode(uint256 which, uint8 mode) external act(which, "balMode") {
        Inst storage x = I[k_];
        uint8 m = mode % 4;
        x.tk.setBalMode(m);
        if (m != 0) {
            for (uint256 i = 0; i < I.length; i++) if (I[i].tk == x.tk) I[i].balFail = true;
        }
    }

    /// The paying side's fund sets its allowance to the logic, which every contract on its token draws from.
    function allowance(uint256 which, uint256 amount, bool serving) external act(which, "allowance") {
        Inst storage x = I[k_];
        vm.prank(serving ? _sfNow(k_) : _pfNow(k_));
        x.tk.approve(address(logic), amount % 7 == 0 ? type(uint256).max : _b(amount, 0, 1e22));
    }

    /// A live contract where there is one, for the acts only a live contract takes.
    function _live() internal {
        if (_st(k_).phase == 2) return;
        for (uint256 i = 0; i < I.length; i++) {
            if (_st(i).phase == 2) {
                k_ = i;
                return;
            }
        }
    }

    function pay(uint256 which, bool settledAgain) external act(which, "pay") {
        MiknahStore.Status memory s = _st(k_);
        uint64 n = s.settled;
        if (settledAgain && n != 0) {
            vm.prank(_partyKey(1));
            try _tm(k_).pay(n - 1) {
                _vk(k_, "a settled period was paid again");
            } catch {}
            return;
        }
        uint256 g0 = gasleft();
        vm.prank(_partyKey(1));
        try _tm(k_).pay(n) {
            landed[keccak256("pay")]++;
            _gas("pay", g0);
            if (_st(k_).settled != n + 1 && !_st(k_).noJudge) _vk(k_, "pay did not settle the period paid");
        } catch (bytes memory why) {
            _fail("pay", why);
        }
    }

    function credit(uint256 which, uint96 extra) external act(which, "credit") {
        Inst storage x = I[k_];
        uint64 n = _st(k_).settled;
        (bool ok, bytes memory ret) = address(x.m).staticcall(abi.encodeCall(MiknahBench.dueOf, (n)));
        if (!ok) return;
        (uint256 d, uint256 standby,) = abi.decode(ret, (uint256, uint256, uint256));
        if (d > 1e36) return;
        bool stands = _judgeStands(k_);
        uint256 need = d + (stands ? standby : 0);
        uint256 give = need + _b(extra, 0, 5e18);
        x.tk.mint(address(x.m), give);
        vm.prank(STRANGER);
        try _tm(k_).credit(n) {
            landed[keccak256("credit")]++;
            x.absorbed += need;
        } catch {}
    }

    function _judgeStands(uint256 k) internal view returns (bool) {
        MiknahStore.Status memory s = _st(k);
        return s.standing != 0 && I[k].m.seatOf(I[k].id, s.standing - 1).accepted != 0;
    }

    // ------------------------------------------------------------------ amendments

    function register(uint256 which, uint256 seed, uint8 forms) external act(which, "register") {
        if (seed % 4 != 0) _live();
        Inst storage x = I[k_];
        (bytes32 h, uint32 seq,,,) = _vw(k_).head();
        Amendment memory a;
        a.prev = seed % 29 == 0 ? keccak256("wrong") : h;
        a.seq = seed % 31 == 0 ? seq + 2 : seq + 1;
        uint256 n = seed % 5;
        a.items = new Item[](n);
        for (uint256 i = 0; i < n; i++) {
            uint256 r = _r(seed, i);
            uint8 form = uint8(r % 3);
            int256 amount = int256(_b(r >> 8, 1, (r >> 250) % 4 == 0 ? 1e30 : 60e18));
            if (form != 2 && (r >> 200) % 3 == 0) amount = -amount;
            uint32 per = form == 2 ? uint32(_pick(r >> 100, [uint256(1), 7 days, 30 days, 61, 3600, 365 days, 2, type(uint32).max])) : 0;
            uint64 at = form == 0 ? uint64(vm.getBlockTimestamp() + ((r >> 150) % 3 == 0 ? 0 : (r >> 152) % 60 days)) : 0;
            a.items[i] = Item(amount, form, per, at);
        }
        a.depositPeriods = uint32(_b(seed >> 16, (seed >> 20) % 8 == 0 ? 0 : 1, 4));
        a.depositExtra = int256(_b(seed >> 24, 0, 3)) * 1e18;
        if ((seed >> 30) % 4 == 0) a.depositExtra = -a.depositExtra;
        a.bond = _b(seed >> 32, (seed >> 40) % 3 == 0 ? 0 : 1, 100e18);
        a.notice = uint32(_pick(seed >> 48, [uint256(1), 1, 2, 3, 10, type(uint32).max, 1, 0]));
        a.amendmentHash = keccak256(abi.encode("amendment", seed, opened));
        bytes32 d = verifier.digest(address(x.m), verifier.hashAmendment(a));
        uint256 fs = forms % 3;
        uint256 fp = (forms / 3) % 3;
        bytes memory ss = _slot(0, x.sKey, d, fs);
        bytes memory ps = _slot(1, x.pKey, d, fp == 2 && fs == 2 ? 1 : fp);
        address sender = fs == 2 ? _partyKey(0) : (fp == 2 ? _partyKey(1) : STRANGER);
        inRegister = true;
        uint256 g0 = gasleft();
        vm.prank(sender);
        try _tm(k_).register(a, ss, ps) {
            landed[keccak256("register")]++;
            _gas("register", g0);
        } catch (bytes memory why) {
            _fail("register", why);
        }
    }

    function claimOnce(uint256 which, uint8 i) external act(which, "claimOnce") {
        if (i % 4 != 0) _live();
        (,, MiknahStore.Once[] memory once) = _vw(k_).items();
        if (once.length == 0) return;
        try _tm(k_).claimOnce(i % once.length) {
            landed[keccak256("claimOnce")]++;
        } catch {}
    }

    // ------------------------------------------------------------------ claims

    function fileClaim(uint256 which, uint16 mask, uint256 rungSeed, uint8 forms) external act(which, "fileClaim") {
        uint256 nt = I[k_].nTypes;
        // the types not yet filed (one pick in eight also offers the filed ones, which must be refused)
        uint8[] memory cand = new uint8[](nt);
        uint256 nc;
        bool any = rungSeed % 8 == 0;
        for (uint256 i = 0; i < nt; i++) {
            (,,, bool filed,,) = _vw(k_).typeOf(uint8(i));
            if (!filed || any) cand[nc++] = uint8(i);
        }
        if (nc == 0) return;
        uint256 cnt;
        for (uint256 i = 0; i < nc; i++) if (mask & (1 << i) != 0) cnt++;
        bool none = cnt == 0;
        if (none) cnt = 1;
        uint8[] memory ty = new uint8[](cnt);
        uint8[] memory rg = new uint8[](cnt);
        bytes[] memory sg = new bytes[](cnt);
        uint256 j;
        for (uint256 q = 0; q < nc && j < cnt; q++) {
            if (!none && mask & (1 << q) == 0) continue;
            uint8 i = none ? cand[mask % nc] : cand[q];
            ty[j] = i;
            (rg[j], sg[j]) = _fileSlot(i, rungSeed, (forms >> (j % 4)) % 3);
            j++;
        }
        address sender = forms % 2 == 0 ? _partyKey(0) : _partyKey(1);
        uint256 g0 = gasleft();
        vm.prank(sender);
        try _tm(k_).fileClaim(ty, rg, sg) {
            landed[keccak256("fileClaim")]++;
            _gas("fileClaim", g0);
        } catch (bytes memory why) {
            _fail("fileClaim", why);
        }
    }

    function _fileSlot(uint8 i, uint256 rungSeed, uint256 f) internal returns (uint8 rg, bytes memory sig) {
        Inst storage x = I[k_];
        (uint8 claimant,,,,, Rung[] memory ladder) = _vw(k_).typeOf(i);
        rg = uint8(_b(_r(rungSeed, i), 1, ladder.length - 1));
        bytes32 d = verifier.digest(address(x.m), fileHash(i, rg));
        // a call form is the sender's: the slot left empty is read from the registry
        sig = _slot(claimant, claimant == 0 ? x.sKey : x.pKey, d, f == 2 ? 1 : f);
    }

    function _claimPick(uint256 k, uint8 c) internal view returns (bool any, uint64 n, uint8 claimant) {
        return _claimAt(k, c, 0);
    }

    /// The (c mod m)-th of the m claims at `step` (0: any open one), or any claim where none is; one in eight
    /// picks ignore the step.
    function _claimAt(uint256 k, uint8 c, uint8 step) internal view returns (bool any, uint64 n, uint8 claimant) {
        uint256 cnt = _st(k).claims;
        if (cnt == 0) return (false, 0, 0);
        uint256 m;
        uint64[] memory at = new uint64[](cnt);
        if (c % 8 != 0) {
            for (uint256 i = 0; i < cnt; i++) {
                uint8 st = _vw(k).claimOf(uint64(i)).step;
                if (step == 0 ? st < 4 : st == step) at[m++] = uint64(i);
            }
        }
        n = m == 0 ? uint64(c % cnt) : at[c % m];
        claimant = _side(k, _vw(k).claimOf(n).ctype);
        any = true;
    }

    /// A seat in `state` (255: a standing offer; 254: a claim's seat in flight), else any seat.
    function _seatIn(uint256 k, uint8 seat, uint8 state) internal view returns (bool any, uint64 s) {
        uint256 n = _st(k).seats;
        if (n == 0) return (false, 0);
        uint256 m;
        uint64[] memory at = new uint64[](n);
        if (seat % 8 != 0) {
            for (uint256 i = 0; i < n; i++) {
                IGaleedVenue.Seat memory st = I[k].m.seatOf(I[k].id, uint64(i));
                bool want = state == 255 ? (st.rungs == 0 && st.state == 0 && st.accepted == 0)
                    : state == 254 ? (st.rungs != 0 && st.state <= 1) : st.state == state;
                if (want) at[m++] = uint64(i);
            }
        }
        return (true, m == 0 ? uint64(seat % n) : at[seat % m]);
    }

    function respondPay(uint256 which, uint8 c, uint8 form) external act(which, "respondPay") {
        (bool any, uint64 n, uint8 claimant) = _claimAt(k_, c, 1);
        if (!any) return;
        uint8 resp = 1 - claimant;
        bytes32 d = verifier.digest(address(I[k_].m), claimHash("RespondPay", n));
        bytes memory sig = _slot(resp, resp == 0 ? I[k_].sKey : I[k_].pKey, d, form % 3);
        uint256 demand = _vw(k_).claimOf(n).demand;
        uint256 pulled0 = _pulled(k_);
        uint256[3] memory p0 = _paid(k_);
        vm.prank(form % 3 == 2 ? _partyKey(resp) : _partyKey(claimant));
        try _tm(k_).respondPay(n, sig) {
            landed[keccak256("respondPay")]++;
            // what the respondent paid is at most the demand, and all of it is the claimant's
            uint256 got = _pulled(k_) - pulled0;
            if (got > demand) _vk(k_, "respondPay pulled more than the demand");
            if (_paid(k_)[claimant] - p0[claimant] < got) _vk(k_, "respondPay credited less than it pulled");
        } catch {}
    }

    function contest(uint256 which, uint8 c, uint8 form) external act(which, "contest") {
        (bool any, uint64 n, uint8 claimant) = _claimAt(k_, c, 1);
        if (!any) return;
        uint8 resp = 1 - claimant;
        bytes32 d = verifier.digest(address(I[k_].m), claimHash("Contest", n));
        bytes memory sig = _slot(resp, resp == 0 ? I[k_].sKey : I[k_].pKey, d, form % 4);
        vm.prank(form % 4 == 2 ? _partyKey(resp) : _partyKey(claimant));
        try _tm(k_).contest(n, sig) {
            landed[keccak256("contest")]++;
            if (form % 4 == 3 && (resp == 0 ? sPk != SERVING_PK : pPk != PAYING_PK)) _vk(k_, "a contest signed by a handed-on key landed");
        } catch (bytes memory why) {
            _fail("contest", why);
        }
    }

    function followUp(uint256 which, uint8 c, uint8 form) external act(which, "followUp") {
        (bool any, uint64 n, uint8 claimant) = _claimAt(k_, c, 2);
        if (!any) return;
        bytes32 d = verifier.digest(address(I[k_].m), claimHash("FollowUp", n));
        bytes memory sig = _slot(claimant, claimant == 0 ? I[k_].sKey : I[k_].pKey, d, form % 3);
        vm.prank(form % 3 == 2 ? _partyKey(claimant) : _partyKey(1 - claimant));
        try _tm(k_).followUp(n, sig) {
            landed[keccak256("followUp")]++;
        } catch (bytes memory why) {
            _fail("followUp", why);
        }
    }

    function settle(uint256 which, uint8 c, uint256 amount, uint8 forms) external act(which, "settle") {
        (bool any, uint64 n,) = _claimPick(k_, c);
        if (!any) return;
        Inst storage x = I[k_];
        uint256 demand = _vw(k_).claimOf(n).demand;
        uint256 a = demand == 0 ? 0 : _b(amount, 0, demand);
        uint256 expiry = vm.getBlockTimestamp() + _b(amount >> 128, 0, 2 days);
        bytes32 d = verifier.digest(address(x.m), settleHash(n, a, expiry));
        uint256 fs = forms % 3;
        uint256 fp = (forms / 3) % 3;
        bytes memory ss = _slot(0, x.sKey, d, fs);
        bytes memory ps = _slot(1, x.pKey, d, fp == 2 && fs == 2 ? 1 : fp);
        vm.prank(fs == 2 ? _partyKey(0) : _partyKey(1));
        try _tm(k_).settle(n, a, expiry, ss, ps) {
            landed[keccak256("settle")]++;
            if (_vw(k_).claimOf(n).executed > a) _vk(k_, "a settlement executed more than its amount");
        } catch {}
    }

    function advanceClaim(uint256 which, uint8 c) external act(which, "advanceClaim") {
        (bool any, uint64 n,) = _claimPick(k_, c);
        if (!any) return;
        vm.prank(STRANGER);
        try _tm(k_).advanceClaim(n) {
            landed[keccak256("advanceClaim")]++;
        } catch {}
    }

    // ------------------------------------------------------------------ the judge

    function _seatPick(uint256 k, uint8 seat) internal view returns (bool any, uint64 s) {
        uint256 n = _st(k).seats;
        if (n == 0) return (false, 0);
        return (true, uint64(seat % n));
    }

    function _judgeOf(uint256 k, uint64 seat) internal view returns (address) {
        return sbook.current(I[k].m.seatOf(I[k].id, seat).judge);
    }

    function accept(uint256 which, uint8 seat) external act(which, "accept") {
        (bool any, uint64 s) = _seatIn(k_, seat, 255);
        if (!any) return;
        address j = _judgeOf(k_, s);
        uint256 g0 = gasleft();
        vm.prank(j, j);
        try I[k_].m.accept(I[k_].id, s) {
            landed[keccak256("accept")]++;
            _gas("accept", g0);
        } catch (bytes memory why) {
            _fail("accept", why);
        }
    }

    function resign(uint256 which, uint8 seat) external act(which, "resign") {
        (bool any, uint64 s) = _seatIn(k_, seat, seat % 2 == 0 ? 0 : 1);
        if (!any) return;
        address j = _judgeOf(k_, s);
        bytes32 h = sha256(RESIGNATION);
        uint256 g0 = gasleft();
        vm.prank(j, j);
        try I[k_].m.resign(I[k_].id, s, h, RESIGNATION) {
            landed[keccak256("resign")]++;
            _gas("resign", g0);
        } catch {}
    }

    /// The ruling, with outcomeOf checked against what each rung the seat can take does, each on a snapshot; then
    /// the ruling at the rung chosen.
    function rule(uint256 which, uint8 seat, uint8 rung) external act(which, "rule") {
        (bool any, uint64 s) = _seatIn(k_, seat, 1);
        if (!any) return;
        Inst storage x = I[k_];
        IGaleedVenue.Seat memory st = x.m.seatOf(x.id, s);
        if (st.state == 1 && st.windowEnd >= vm.getBlockTimestamp()) {
            for (uint64 r = 0; r <= st.rungMax; r++) {
                _ruleOnSnapshot(k_, s, r);
            }
            vm.getRecordedLogs();
        }
        uint64 rr = st.rungMax == 0 ? 0 : uint64(rung % (st.rungMax + 1));
        address j = sbook.current(st.judge);
        bytes32 h = sha256(ENTRY);
        uint256 g0 = gasleft();
        vm.prank(j, j);
        try x.m.rule(x.id, s, h, rr, ENTRY, "") {
            landed[keccak256("rule")]++;
            _gas("rule", g0);
        } catch (bytes memory why) {
            _fail("rule", why);
        }
    }

    function _ruleOnSnapshot(uint256 k, uint64 s, uint64 r) internal {
        Inst storage x = I[k];
        IGaleedVenue.Seat memory st = x.m.seatOf(x.id, s);
        IGaleedVenue.Outcome memory o;
        try x.m.outcomeOf(x.id, s, r, "") returns (IGaleedVenue.Outcome memory oo) {
            o = oo;
        } catch {
            _vk(k, "outcomeOf refused a rung a disputed seat takes");
            return;
        }
        MiknahStore.Claim memory c = _vw(k).claimOf(uint64(_claimOfSeat(k, s)));
        uint8 claimant = _side(k, c.ctype);
        (,,,,, Rung[] memory ladder) = _vw(k).typeOf(c.ctype);
        uint256[3] memory p0 = _paid(k);
        uint256 snap = vm.snapshotState();
        address j = sbook.current(st.judge);
        bytes32 h = sha256(ENTRY);
        vm.prank(j, j);
        try x.m.rule(x.id, s, h, r, ENTRY, "") {
            uint256[3] memory p1 = _paid(k);
            IGaleedVenue.Seat memory st1 = x.m.seatOf(x.id, s);
            if (p1[claimant] - p0[claimant] != o.shares[claimant]) _vk(k, "outcomeOf's share differs from the ruling's");
            if (p1[1 - claimant] != p0[1 - claimant] || o.shares[1 - claimant] != 0) _vk(k, "a ruling credited the respondent");
            if (st1.rulingCredited - st.rulingCredited != o.rulingFee) _vk(k, "outcomeOf's ruling fee differs from the ruling's");
            uint8 bearer = ladder[r].feeBearer == 0 ? claimant : 1 - claimant;
            if (o.rulingFeeFrom[bearer] != o.rulingFee || o.rulingFeeFrom[1 - bearer] != 0) _vk(k, "outcomeOf's fee bearer");
            if (st1.state != o.state) _vk(k, "outcomeOf's state differs");
            // and on the ruled seat the view answers what the ruling did
            try x.m.outcomeOf(x.id, s, r, "") returns (IGaleedVenue.Outcome memory o2) {
                if (o2.shares[claimant] != o.shares[claimant] || o2.rulingFee != o.rulingFee) _vk(k, "outcomeOf on a ruled seat differs");
            } catch {
                _vk(k, "outcomeOf refused the rung ruled");
            }
        } catch {
            _vk(k, "rule refused a rung outcomeOf answered");
        }
        vm.revertToStateAndDelete(snap);
    }

    function _claimOfSeat(uint256 k, uint64 s) internal view returns (uint256) {
        // the claim a seat serves: the claim whose seat it is, else the one whose filing seated it
        uint256 cnt = _st(k).claims;
        for (uint256 i = 0; i < cnt; i++) {
            if (_vw(k).claimOf(uint64(i)).seat == s + 1) return i;
        }
        return type(uint256).max;
    }

    /// outcomeOf on a claim's seat before the contest: the contest and the follow-up taken as made, then the
    /// ruling at the rung, on a snapshot, against the answer.
    function probeEarly(uint256 which, uint8 seat, uint8 rung) external act(which, "probeEarly") {
        (bool any, uint64 s) = _seatIn(k_, seat, 254);
        if (!any) return;
        Inst storage x = I[k_];
        IGaleedVenue.Seat memory st = x.m.seatOf(x.id, s);
        if (st.rungs == 0 || st.state != 0) return;
        uint256 ci = _claimOfSeat(k_, s);
        if (ci == type(uint256).max) return;
        uint64 r = uint64(rung % (st.rungMax + 1));
        IGaleedVenue.Outcome memory o;
        try x.m.outcomeOf(x.id, s, r, "") returns (IGaleedVenue.Outcome memory oo) {
            o = oo;
        } catch {
            _vk(k_, "outcomeOf refused a claim seat in flight");
            return;
        }
        MiknahStore.Claim memory c = _vw(k_).claimOf(uint64(ci));
        uint8 claimant = _side(k_, c.ctype);
        uint256 snap = vm.snapshotState();
        bool made = true;
        if (c.step == 1) {
            vm.prank(_partyKey(1 - claimant));
            try _tm(k_).contest(uint64(ci), "") {} catch {
                made = false;
            }
        }
        if (made) {
            vm.prank(_partyKey(claimant));
            try _tm(k_).followUp(uint64(ci), "") {} catch {
                made = false;
            }
        }
        if (made) {
            uint256[3] memory p0 = _paid(k_);
            IGaleedVenue.Seat memory sb = x.m.seatOf(x.id, s);
            address j = sbook.current(st.judge);
            bytes32 h = sha256(ENTRY);
            vm.prank(j, j);
            try x.m.rule(x.id, s, h, r, ENTRY, "") {
                uint256[3] memory p1 = _paid(k_);
                if (p1[claimant] - p0[claimant] != o.shares[claimant]) _vk(k_, "outcomeOf before the contest: share differs");
                if (x.m.seatOf(x.id, s).rulingCredited - sb.rulingCredited != o.rulingFee) _vk(k_, "outcomeOf before the contest: fee differs");
                landed[keccak256("probeEarly")]++;
            } catch {}
        }
        vm.revertToStateAndDelete(snap);
        vm.getRecordedLogs();
    }

    /// advance, with advanceOf's answer checked against what the call did.
    function advance(uint256 which, uint8 seat) external act(which, "advance") {
        Inst storage x = I[k_];
        uint256 n = _st(k_).seats;
        uint64 s = uint64(n == 0 ? 0 : seat % (n + 1));
        bool inRange = s < n;
        IGaleedVenue.Outcome memory o;
        uint8 before;
        uint256 ci = type(uint256).max;
        if (inRange) {
            o = x.m.advanceOf(x.id, s);
            before = x.m.seatOf(x.id, s).state;
            ci = _claimOfSeat(k_, s);
        }
        MiknahStore.Status memory s0 = _st(k_);
        uint256[3] memory p0 = _paid(k_);
        bytes32 d0 = _digestState(k_);
        uint256 held0 = _esc(k_).standbyHeld;
        uint256 sc0 = inRange ? x.m.seatOf(x.id, s).standbyCredited : 0;
        uint256 g0 = gasleft();
        vm.prank(STRANGER);
        x.m.advance(x.id, s);
        _gas("advance", g0);
        if (!inRange) return;
        uint8 after_ = x.m.seatOf(x.id, s).state;
        bool drawClock = s0.phase == 1 && s0.pendingDraw;
        if (after_ != o.state && !(drawClock && _st(k_).phase == 3)) _vk(k_, "advanceOf's state differs from advance's");
        // the standing seat's own due: the standby fee of a period that ran out, as advanceOf reports it
        uint256 credited = x.m.seatOf(x.id, s).standbyCredited - sc0;
        if (credited != o.standbyFee && after_ == before) _vk(k_, "advanceOf's standby fee differs from advance's");
        bool heldMoved = _esc(k_).standbyHeld != held0;
        if (o.standbyFee != 0) _vk(k_, "advanceOf reported a standby fee");
        if (heldMoved && after_ == before) {
            standbySilent++;
            _vk(k_, "advance moved a held standby fee on a seat with nothing due");
        }
        if (o.state == before && after_ == before && !drawClock && _digestState(k_) != d0) {
            _vk(k_, "advance changed state where nothing was due");
        }
        uint256[3] memory p1 = _paid(k_);
        if (ci != type(uint256).max && before <= 1 && after_ != before) {
            uint8 claimant = _side(k_, _vw(k_).claimOf(uint64(ci)).ctype);
            if (p1[claimant] - p0[claimant] != o.shares[claimant]) _vk(k_, "advanceOf's share differs from advance's");
            if (p1[1 - claimant] != p0[1 - claimant]) _vk(k_, "advance credited the respondent");
        }
        if (o.state == 4 && (p1[0] != p0[0] || p1[1] != p0[1])) _vk(k_, "a lapse moved a party's money");
        if (after_ != before) landed[keccak256("advance")]++;
    }

    function redraw(uint256 which, uint16 blocks) external act(which, "redraw") {
        Inst storage x = I[k_];
        if (!x.guildTrack) return;
        vm.roll(vm.getBlockNumber() + _b(blocks, 0, blocks % 16 == 0 ? 300 : 2));
        uint256 g0 = gasleft();
        vm.prank(STRANGER);
        try x.m.redraw(membersOf[k_], wordsOf[k_]) {
            landed[keccak256("redraw")]++;
            if (g0 - gasleft() >= TX_CAP) _vk(k_, "a draw past the transaction cap");
            _gas("redraw", g0);
        } catch (bytes memory why) {
            _fail("redraw", why);
        }
    }

    function routerMode(uint256 which, uint8 mode, uint256 idx) external act(which, "routerMode") {
        Inst storage x = I[k_];
        if (address(x.router) == address(0)) return;
        x.router.set(mode % 8, idx % (membersOf[k_].length + 2));
    }

    /// The guild records another panel after the freezing: no case created before it may draw from it.
    function engageAgain(uint256 which) external act(which, "engageAgain") {
        Inst storage x = I[k_];
        if (!x.guildTrack) return;
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (address(0xBAD), wordsOf[k_][0]);
        bytes32 T = logic.PROXY_CODEHASH();
        vm.prank(x.guildAddr, x.guildAddr);
        try pbook.engage(T, m, w, keccak256("r2"), uint64(vm.getBlockTimestamp() + 1 days), address(0)) {} catch {}
    }

    // ------------------------------------------------------------------ notice and release

    function terminate(uint256 which, uint8 by, uint8 form) external act(which, "terminate") {
        Inst storage x = I[k_];
        uint8 side = by % 2;
        bytes32 d = verifier.digest(address(x.m), keccak256(abi.encode(keccak256("Terminate()"))));
        bytes memory sig = _slot(side, side == 0 ? x.sKey : x.pKey, d, form % 3);
        vm.prank(form % 3 == 2 ? _partyKey(side) : _partyKey(1 - side));
        try _tm(k_).terminate(side, sig) {
            landed[keccak256("terminate")]++;
        } catch {}
    }

    function release(uint256 which, bool both, uint8 forms) external act(which, "release") {
        Inst storage x = I[k_];
        if (both) {
            if (fSide != 2) {
                // whether anyone could release now: then the release is no one's act
                bool due;
                uint256 snap = vm.snapshotState();
                vm.prank(STRANGER);
                try _tm(k_).release("", "") {
                    due = true;
                } catch {}
                vm.revertToStateAndDelete(snap);
                fDue = due;
            }
            bytes32 d = verifier.digest(address(x.m), keccak256(abi.encode(keccak256("Release()"))));
            uint256 fs = forms % 3;
            uint256 fp = (forms / 3) % 3;
            bytes memory ss = _slot(0, x.sKey, d, fs);
            bytes memory ps = _slot(1, x.pKey, d, fp == 2 && fs == 2 ? 1 : fp);
            uint8 side = fs == 2 ? 0 : 1;
            (bool other, uint256 own) = _openBySide(k_, side);
            vm.prank(_partyKey(side));
            try _tm(k_).release(ss, ps) {
                landed[keccak256("releaseBoth")]++;
                if (other) _vk(k_, "a release by both ended a claim of the side that did not send it");
                if (own != 0) releaseSideSeen++;
                _checkReleasedClaims(k_, side);
            } catch (bytes memory why) {
                if (other && why.length >= 4 && bytes4(why) == MiknahStore.NotOpen.selector) releaseSideRefused++;
            }
        } else {
            vm.prank(STRANGER);
            try _tm(k_).release("", "") {
                landed[keccak256("releaseDue")]++;
            } catch {}
        }
    }

    /// Whether a claim of the other side is open, and how many of the sender side's are.
    function _openBySide(uint256 k, uint8 side) internal view returns (bool other, uint256 own) {
        uint256 n = _st(k).claims;
        for (uint256 i = 0; i < n; i++) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64(i));
            if (c.step == 0 || c.step >= 4) continue;
            if (_side(k, c.ctype) == side) own++;
            else other = true;
        }
    }

    /// After a release by both: every claim it ended (open before, settled at nothing now) was the sender side's.
    function _checkReleasedClaims(uint256 k, uint8 side) internal {
        uint256 n = _st(k).claims;
        for (uint256 i = 0; i < n && i < prev[k].claims; i++) {
            MiknahStore.Claim memory c = _vw(k).claimOf(uint64(i));
            if (claimStep[k][i] < 4 && claimStep[k][i] != 0 && c.step == 4) {
                if (_side(k, c.ctype) != side) _vk(k, "a release by both ended the other side's claim");
                if (c.outcome != 4 || c.executed != 0) _vk(k, "a release by both ended a claim other than settled at nothing");
            }
        }
    }

    // ------------------------------------------------------------------ money out

    function sweep(uint256 which, uint8 who, bool foreign) external act(which, "sweep") {
        Inst storage x = I[k_];
        // the ends as they are read now, a stranger, and a key either side has handed on: a push of what was
        // credited there before the move
        address former = (who / 5) % 2 == 0 ? sLine[(who / 10) % sLine.length] : pLine[(who / 10) % pLine.length];
        address[5] memory a = [_spNow(k_), _sfNow(k_), _pfNow(k_), STRANGER, former];
        if (foreign) {
            FuzzToken f = new FuzzToken();
            f.mint(address(x.m), 1e18);
            vm.prank(STRANGER);
            try x.m.sweep(a[who % 5], address(f)) {
                if (f.balanceOf(_pfNow(k_)) != 1e18 && _st(k_).phase != 0) _vk(k_, "a foreign token did not go to the paying fund");
            } catch {}
            return;
        }
        MiknahStore.Status memory s = _st(k_);
        uint256 stray;
        if (s.phase == 3) {
            MiknahStore.Escrow memory e = _esc(k_);
            uint256 bal = x.tk.realBalance(address(x.m));
            uint256 held = _parts(e) + e.unpaid;
            stray = bal > held ? bal - held : 0;
        }
        vm.prank(STRANGER);
        try x.m.sweep(a[who % 5], address(x.tk)) {
            landed[keccak256("sweep")]++;
            x.absorbed += stray;
        } catch {}
    }

    function withdraw(uint256 which, uint8 seat) external act(which, "withdraw") {
        (bool any, uint64 s) = _seatPick(k_, seat);
        if (!any) return;
        Inst storage x = I[k_];
        address j = x.m.seatOf(x.id, s).judge;
        address po = payoutOf[k_][j];
        if (po == address(0)) {
            po = address(uint160(uint256(keccak256(abi.encode("payout", k_, j)))));
            payoutOf[k_][j] = po;
        }
        vm.prank(sbook.current(j));
        try x.m.withdraw(address(x.tk), j, po) {
            landed[keccak256("withdraw")]++;
        } catch {}
    }

    // ------------------------------------------------------------------ keys

    /// A party or a judge hands its record on to a new key (declare, accede).
    function rotate(uint8 who, uint256 salt) external {
        vm.recordLogs();
        _rotateCore(who, salt);
        _checkAll("rotate");
    }

    /// A rotation and an act on one contract in the same step: the act runs at the new key.
    function rotateThen(uint256 which, uint8 who, uint256 salt, uint8 sel, uint8 a1, uint8 a2) external {
        vm.recordLogs();
        _rotateCore(who % 2 == 0 ? 0 : 1, salt);
        rotateThenActs++;
        uint256 f = sel % 12;
        if (f == 0) this.pay(which, false);
        else if (f == 1) this.fileClaim(which, uint16(salt), salt >> 32, a1);
        else if (f == 2) this.respondPay(which, a1, a2);
        else if (f == 3) this.contest(which, a1, a2);
        else if (f == 4) this.followUp(which, a1, a2);
        else if (f == 5) this.settle(which, a1, salt, a2);
        else if (f == 6) this.release(which, true, a1);
        else if (f == 7) this.sweep(which, a1, false);
        else if (f == 8) this.claimOnce(which, a1);
        else if (f == 9) this.register(which, salt, a1);
        else if (f == 10) this.terminate(which, a1, a2);
        else this.credit(which, uint96(salt));
    }

    function _rotateCore(uint8 who, uint256 salt) internal {
        rot++;
        if (who % 3 == 2) {
            uint256 i = salt % NJ;
            address cur = _jCur(i);
            address next = address(uint160(uint256(keccak256(abi.encode("jkey", i, rot)))));
            vm.prank(cur);
            try sbook.declare(next) {} catch {
                return;
            }
            vm.prank(next);
            try sbook.accede(cur) {
                jLine[i].push(next);
            } catch {}
        } else {
            uint8 side = who % 3 == 0 ? 0 : 1;
            uint256 pk = _b(uint256(keccak256(abi.encode("pk", side, rot, salt))), 1, 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364140);
            // now and then to a pool place, already an end of some contract
            bool toPool = (salt >> 64) % 4 == 0;
            if (toPool) pk = poolPk[(salt >> 72) % 4];
            address cur = vm.addr(side == 0 ? sPk : pPk);
            address next = vm.addr(pk);
            vm.prank(cur);
            try sbook.declare(next) {} catch {
                return;
            }
            vm.prank(next);
            try sbook.accede(cur) {
                if (side == 0) {
                    sPk = pk;
                    sLine.push(next);
                    sPkLine.push(pk);
                } else {
                    pPk = pk;
                    pLine.push(next);
                    pPkLine.push(pk);
                }
                keyRotations++;
                if (toPool) keyToPool++;
                // a fund written as the side's own key is now the new key's address (s2a): the new key holds the
                // money and grants the logic its allowance, as the key before it did; now and then it has neither
                // (the side's own pulls fail), or the token refuses to pay it (pushes to it fail and stay owed)
                bool unfunded = (salt >> 80) % 5 == 0;
                bool blocked = (salt >> 88) % 5 == 0;
                if (unfunded) keyUnfunded++;
                if (blocked) keyBlocked++;
                for (uint256 k = 0; k < I.length; k++) {
                    Inst storage x = I[k];
                    if (blocked) x.tk.setBlocked(next, true);
                    if (unfunded) continue;
                    if (side == 0 ? x.sf != x.sKey : x.pf != x.pKey) continue;
                    x.tk.mint(next, 1e40);
                    vm.prank(next);
                    x.tk.approve(address(logic), type(uint256).max);
                }
            } catch {}
        }
    }

    // ------------------------------------------------------------------ K2: keys out of office

    string[10] internal FN = [
        "pay", "fileClaim", "respondPay", "contest", "followUp", "settle", "releaseBoth", "register", "terminate", "register"
    ];

    /// K2, the boundary (judge, 2026-12-02): from its accession on, a key that handed its record on calls, signs
    /// and records to no effect. One act of a party's, run with a handed-on key of that side in the side's place
    /// (modes 0-9): any landing that put the key to use is a violation, save an empty slot whose digest the
    /// registry held under the recorded key before the act (a record made while a key was in office holds after
    /// the move) and a release open to anyone (no one's act). Mode 10: records on the logic by a handed-on key.
    /// Mode 11: a handed-on judge key at every judge's entry. Mode 12: one act with a key the side declared and
    /// that has not acceded, which is not yet in office either; the record does not move, the declare stays.
    /// Mode 13: the side's key in office records its consent to every contract's release and notice, the side
    /// moves, and the release or the notice is sent on the record with the key that handed on in the side's
    /// place: the record holds (settled), the key's own part takes nothing.
    function formerTries(uint256 which, uint8 sel, uint256 pick, uint256 salt, uint8 a1, uint8 a2) external {
        vm.recordLogs();
        uint256 m = sel % 14;
        if (m == 11) return _formerJudge(which, pick, salt);
        uint8 side = uint8(pick % 2);
        bool pending = m == 12;
        uint256 pk;
        if (m == 13) {
            pk = side == 0 ? sPk : pPk;
            address cur = vm.addr(pk);
            for (uint256 k = 0; k < I.length; k++) {
                address key = side == 0 ? I[k].sKey : I[k].pKey;
                if (sbook.current(key) != cur) continue;
                vm.startPrank(cur);
                bytes32 dr = verifier.digest(address(I[k].m), keccak256(abi.encode(keccak256("Release()"))));
                bytes32 dt = verifier.digest(address(I[k].m), keccak256(abi.encode(keccak256("Terminate()"))));
                logic.consent(key, dr);
                logic.consent(key, dt);
                (recorded[key][dr], recorded[key][dt]) = (true, true);
                vm.stopPrank();
            }
            uint256 n0 = (side == 0 ? sLine : pLine).length;
            _rotateCore(side == 0 ? 0 : 1, salt);
            if ((side == 0 ? sLine : pLine).length == n0) return;
            heldTries++;
            if ((salt >> 8) % 2 == 0) {
                m = 6;
                a1 = side == 0 ? uint8(1 + 3 * (a1 % 3)) : 5;
            } else {
                m = 8;
                (a1, a2) = (side, 1);
            }
        } else if (pending) {
            pk = _b(uint256(keccak256(abi.encode("declared", side, rot, salt))), 1, 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364140);
            address cur = vm.addr(side == 0 ? sPk : pPk);
            vm.prank(cur);
            try sbook.declare(vm.addr(pk)) {} catch {
                return;
            }
            if (sbook.current(cur) != cur) _v("a declare moved the record");
            m = salt % 11;
            if (m == 10) {
                _formerRecordsBy(vm.addr(pk), side, salt);
                return;
            }
        } else {
            address[] storage line = side == 0 ? sLine : pLine;
            if (line.length < 2) _rotateCore(side == 0 ? 0 : 1, salt);
            if (line.length < 2) return;
            uint256 i = (pick >> 8) % (line.length - 1);
            if (sbook.current(line[i]) == line[i]) {
                _v("a key before the last of its record is in office");
                return;
            }
            pk = (side == 0 ? sPkLine : pPkLine)[i];
            if (m == 10) {
                _formerRecordsBy(line[i], side, salt);
                return;
            }
        }
        bytes32 h = keccak256(bytes(FN[m]));
        uint256 before = landed[h];
        (fSide, fPk, fUsed, fExcused, fSlots, fDue) = (side, pk, false, true, 0, false);
        _formerAct(m, which, salt, a1, a2);
        fSide = 2;
        if (pending) pendingActs++;
        else formerActs++;
        if (!fUsed) return;
        if (pending) pendingUsed++;
        else formerUsed++;
        formerHit[h]++;
        if (landed[h] == before) return;
        if (fSlots != 0 && fExcused) {
            formerHeld++;
            formerLanded[h]++;
            return;
        }
        if (m == 6 && fDue) return;
        _v(string.concat(pending ? "a key declared and not yet acceded acted: " : "a key that handed its record on acted: ", FN[m]));
    }

    function _formerAct(uint256 m, uint256 which, uint256 salt, uint8 a1, uint8 a2) internal {
        if (m == 0) this.pay(which, false);
        else if (m == 1) this.fileClaim(which, uint16(salt), salt >> 32, a1);
        else if (m == 2) this.respondPay(which, a1, a2);
        else if (m == 3) this.contest(which, a1, a2);
        else if (m == 4) this.followUp(which, a1, a2);
        else if (m == 5) this.settle(which, a1, salt, a2);
        else if (m == 6) this.release(which, true, a1);
        else if (m == 8) this.terminate(which, a1, a2);
        else this.register(which, salt, a1);
    }

    /// Records on the logic by a key out of office of the side's record, under every address of that record: the
    /// side's recorded key in a contract, the record's first key, the key itself where it handed the record on,
    /// the key in office; to a fresh digest and to the release and notice digests every contract reads: each
    /// refused. A key declared and not yet acceded is still the current key of its own address's record, so its
    /// own address is left out for it.
    function _formerRecordsBy(address a, uint8 side, uint256 salt) internal {
        uint256 k = I.length == 0 ? 0 : salt % I.length;
        address r = side == 0 ? SROOT : PROOT;
        address rec = I.length == 0 ? r : (side == 0 ? I[k].sKey : I[k].pKey);
        address self_ = sbook.current(a) == a ? r : a;
        address[5] memory parties = [rec, r, self_, sbook.current(r), side == 0 ? sLine[salt % sLine.length] : pLine[salt % pLine.length]];
        bytes32[3] memory ds = [
            keccak256(abi.encode("record", salt)),
            I.length == 0 ? bytes32(0) : verifier.digest(address(I[k].m), keccak256(abi.encode(keccak256("Release()")))),
            I.length == 0 ? bytes32(0) : verifier.digest(address(I[k].m), keccak256(abi.encode(keccak256("Terminate()"))))
        ];
        for (uint256 q = 0; q < 3; q++) {
            _tryRecord(a, parties[(salt >> (8 * q)) % 5], ds[(salt >> (8 * q + 4)) % 3]);
        }
    }

    /// A handed-on key of a seat's judge at accept, resign, rule, withdraw and setPayout: each refused.
    function _formerJudge(uint256 which, uint256 pick, uint256 salt) internal {
        if (I.length == 0) return;
        uint256 k = which % I.length;
        Inst storage x = I[k];
        uint256 n = _st(k).seats;
        if (n == 0) return;
        uint64 s = uint64(pick % n);
        address rec = x.m.seatOf(x.id, s).judge;
        address r = sbook.root(rec);
        uint256 ji = NJ;
        for (uint256 i = 0; i < NJ; i++) if (jRoot[i] == r) ji = i;
        if (ji == NJ && r != SROOT && r != PROOT) return;
        if (ji != NJ && jLine[ji].length < 2) {
            // a salt among the last words of 256 bits wraps: any salt will do here
            unchecked {
                salt = salt - (salt % NJ) + ji;
            }
            _rotateCore(2, salt);
        }
        address[] storage line = r == SROOT ? sLine : (r == PROOT ? pLine : jLine[ji]);
        if (line.length < 2) return;
        address f = line[(pick >> 8) % (line.length - 1)];
        if (sbook.current(f) == f) {
            _v("a judge key before the last of its record is in office");
            return;
        }
        address po = address(uint160(uint256(keccak256(abi.encode("formerPayout", salt)))));
        formerJudge += 5;
        vm.prank(f, f);
        try x.m.accept(x.id, s) {
            _vk(k, "a judge key out of office accepted a seat");
        } catch {}
        vm.prank(f, f);
        try x.m.resign(x.id, s, sha256(RESIGNATION), RESIGNATION) {
            _vk(k, "a judge key out of office resigned a seat");
        } catch {}
        vm.prank(f, f);
        try x.m.rule(x.id, s, sha256(ENTRY), 0, ENTRY, "") {
            _vk(k, "a judge key out of office ruled");
        } catch {}
        vm.prank(f, f);
        try x.m.withdraw(address(x.tk), rec, po) {
            _vk(k, "a judge key out of office withdrew");
        } catch {}
        vm.prank(f, f);
        try x.m.setPayout(rec, po) {
            _vk(k, "a judge key out of office set a payout");
        } catch {}
        _checkAll("formerJudge");
    }

    // ------------------------------------------------------------------ strangers and the modules

    /// A stranger calls an entry only a party or a judge may call: it must not land.
    function stranger(uint256 which, uint8 sel) external act(which, "stranger") {
        Inst storage x = I[k_];
        MiknahTerm tm = _tm(k_);
        bytes memory e;
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        rg[0] = 1;
        uint256 f = sel % 12;
        bytes32 h = sha256(ENTRY);
        // read before the prank: a contract with no seat yet reverts here, and the prank would outlive the act
        address j = _st(k_).seats == 0 ? address(0) : x.m.seatOf(x.id, 0).judge;
        vm.startPrank(STRANGER, STRANGER);
        bool ok;
        if (f == 0) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.pay, (_st(k_).settled)));
        else if (f == 1) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg)));
        else if (f == 2) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        else if (f == 3) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.contest, (0, "")));
        else if (f == 4) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.followUp, (0, "")));
        else if (f == 5) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.terminate, (0, "")));
        else if (f == 6) (ok, e) = address(tm).call(abi.encodeCall(MiknahTerm.settle, (0, 0, vm.getBlockTimestamp(), "", "")));
        else if (f == 7) (ok, e) = address(x.m).call(abi.encodeCall(Miknah.accept, (x.id, 0)));
        else if (f == 8) (ok, e) = address(x.m).call(abi.encodeCall(Miknah.rule, (x.id, 0, h, 0, ENTRY, "")));
        else if (f == 9) (ok, e) = address(x.m).call(abi.encodeCall(Miknah.resign, (x.id, 0, h, ENTRY)));
        else if (f == 10) (ok, e) = address(x.m).call(abi.encodeCall(Miknah.withdraw, (address(x.tk), j, STRANGER)));
        else (ok, e) = address(x.m).call(abi.encodeCall(Miknah.setPayout, (j, STRANGER)));
        vm.stopPrank();
        if (ok) _vk(k_, string.concat("a stranger's call landed: ", vm.toString(f)));
    }

    /// Calls straight to the two modules and to the verifier, and an act sent under the bench's view tag: none may
    /// move an instance's state but the tagged act, which must do what the untagged one does.
    function modules(uint256 which, uint8 sel) external act(which, "modules") {
        Inst storage x = I[k_];
        bytes32 d0 = _digestState(k_);
        address tmod = address(termModule);
        address bmod = address(benchModule);
        uint256 f = sel % 11;
        if (f >= 8) {
            // the offer's mark is the instances' alone; an unknown selector and a term selector whose calldata does
            // not decode both fall through the term module to the bench and revert there
            vm.startPrank(STRANGER, STRANGER);
            bool ok8;
            if (f == 8) (ok8,) = address(logic).call(abi.encodeWithSignature("take(bytes32,bytes32)", x.id, bytes32(uint256(sel))));
            else if (f == 9) (ok8,) = address(x.m).call(abi.encodePacked(bytes4(keccak256(abi.encode(sel))), uint256(sel)));
            else (ok8,) = address(x.m).call(abi.encodePacked(MiknahTerm.pay.selector, uint8(1)));
            vm.stopPrank();
            if (ok8) _vk(k_, string.concat("a stray call landed: ", vm.toString(f)));
            if (_digestState(k_) != d0) _vk(k_, "a stray call moved an instance");
            return;
        }
        vm.startPrank(STRANGER, STRANGER);
        if (f == 0) tmod.call(abi.encodeCall(MiknahTerm.pay, (0)));
        else if (f == 1) tmod.call(abi.encodeCall(MiknahTerm.claimOnce, (0)));
        else if (f == 2) bmod.call(abi.encodeWithSignature("sweep(address,address)", _pfNow(k_), address(x.tk)));
        else if (f == 3) bmod.call(abi.encodeWithSignature("advance(bytes32,uint64)", x.id, uint64(0)));
        else if (f == 4) tmod.call(abi.encodeCall(MiknahTerm.release, ("", "")));
        else if (f == 5) address(logic).call(abi.encodeCall(MiknahTerm.credit, (0)));
        else if (f == 6) address(x.m).call(abi.encodePacked(bytes4(0xffffffff), abi.encodeCall(MiknahTerm.pay, (0))));
        else address(x.m).call(abi.encodePacked(bytes4(0xffffffff), abi.encodeWithSignature("outcomeOf(bytes32,uint64,uint64,bytes)", x.id, uint64(0), uint64(0), "")));
        vm.stopPrank();
        if (_digestState(k_) != d0) _vk(k_, string.concat("a module call moved an instance: ", vm.toString(f)));
    }

    /// The bench's acts under the view tag: the same success and the same state as the untagged call.
    function tagged(uint256 which, uint8 seat) external act(which, "tagged") {
        Inst storage x = I[k_];
        uint64 s = uint64(seat % (_st(k_).seats + 1));
        bytes memory call_ = abi.encodeWithSignature("advance(bytes32,uint64)", x.id, s);
        uint256 snap = vm.snapshotState();
        (bool ok1,) = address(x.m).call(call_);
        bytes32 h1 = _digestState(k_);
        vm.revertToState(snap);
        (bool ok2,) = address(x.m).call(abi.encodePacked(bytes4(0xffffffff), call_));
        bytes32 h2 = _digestState(k_);
        vm.revertToStateAndDelete(snap);
        if (ok1 != ok2 || h1 != h2) _vk(k_, "an act under the view tag differs from the act");
        vm.getRecordedLogs();
    }

    /// A claim's whole dispute in one act: filed, contested and followed up, each step its own act and check.
    function dispute(uint256 which, uint16 mask, uint256 rungSeed, uint8 forms) external {
        this.fileClaim(which, mask, rungSeed, forms);
        this.contest(which, uint8(rungSeed >> 8) | 1, forms >> 2);
        this.followUp(which, uint8(rungSeed >> 16) | 1, forms >> 4);
    }

    /// Several periods paid in a row.
    function payRun(uint256 which, uint8 n) external {
        for (uint256 i = 0; i < 1 + n % 4; i++) this.pay(which, false);
    }

    function commit(uint256 which, bytes32 m) external act(which, "commit") {
        vm.prank(STRANGER);
        try I[k_].m.commit(I[k_].id, m) {
            if (_st(k_).phase == 3) _vk(k_, "commit after the end");
        } catch {}
    }
}
