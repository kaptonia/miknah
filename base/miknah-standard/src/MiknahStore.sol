// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

import {IGaleedVenue, IGaleedSuccessionBook} from "./IGaleedVenue.sol";
import {IERC20, IMiknahLogic, Rung} from "./interfaces.sol";
import {MiknahVerifier} from "./MiknahVerifier.sol";

/// The storage of a MIKNAH instance and the machine both halves of the
/// standard run on it (docs/miknah-standard-v1.md): the logic (`Miknah`), the
/// term module (`MiknahTerm`) and the bench module (`MiknahBench`) inherit
/// this contract, so that the three
/// read and write one layout and one set of internal functions. Section
/// numbers refer to the standard's document unless marked venue/1
/// (galeed.venue/1), terms/1 or amendment/1.
abstract contract MiknahStore {
    // ------------------------------------------------------------------
    // constants
    // ------------------------------------------------------------------

    /// The public keyless CREATE2 deployer (s1).
    address internal constant DEPLOYER = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    /// The family's succession book for chains 1 and 11155111 (s1, s9; galeed.roster/1 s4, s9).
    address internal constant SUCCESSION_BOOK = 0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c;
    /// The gas a router is handed at a draw (s4, venue/1 s4).
    uint64 internal constant ROUTE_GAS = 1_000_000;
    /// The seats a contract whose panel names a router may open before a judge's leaving is followed by no draw.
    uint256 internal constant SEAT_BUDGET = 2048;
    /// The gas a best-effort push hands the token (s2).
    uint256 internal constant PUSH_GAS = 1_000_000;
    uint256 internal constant MAX = type(uint256).max;
    /// The ten bytes before the runtime in a minimal proxy's creation code (EIP-1167; terms/1 s1).
    bytes10 internal constant INIT_PREFIX = 0x3d602d80600a3d3981f3;

    // EIP-712 (terms/1 s4.1, s4.4)
    bytes32 internal constant TH_DOMAIN =
        keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)");
    bytes32 internal constant NAME_HASH = keccak256("MIKNAH");
    bytes32 internal constant VERSION_HASH = keccak256("1");

    /// The panel book's and the verifier's initcode and runtime code hashes (s1), as CODEHASH.md lists them;
    /// `pin-hashes.py` writes them from the compiled sources and the identity test recomputes them.
    // pinned hashes: begin
    bytes32 internal constant PANEL_INITCODE_HASH = 0x7a8e34943181637c413e9889d06e945dfd2ed5496eac89f445e9f099f401e864;
    bytes32 internal constant PANEL_CODEHASH = 0x91dc1b8a8092f9a24232897224f2cef9234c75b42e625d3b162092b49f5073d8;
    bytes32 internal constant VERIFIER_INITCODE_HASH = 0xdf3af8ee631406fa1069d390ca9e4858884334040fb149226a1f60fa2a09046c;
    bytes32 internal constant VERIFIER_CODEHASH = 0xd9036196c38dcec73cd6ba3a12a5a4ca2f7de7ecc62784cf25db98fd1623d8b3;
    // pinned hashes: end
    /// The verifier, designated by code at the address the deployer yields under its salt. A constant, so that
    /// a module's runtime code carries no immutable and is the code its artifact states.
    address internal constant VERIFIER = address(
        uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, keccak256("miknah/1/verify"), VERIFIER_INITCODE_HASH))))
    );

    // ------------------------------------------------------------------
    // types
    // ------------------------------------------------------------------

    struct TypeRec {
        uint8 claimant; // 0 the serving side, 1 the paying side
        uint32 claimWindow;
        uint8 noJudgeRung;
        bool filed;
        bytes32 classHash;
        Rung[] ladder;
    }

    /// One seating (venue/1 s2.2).
    struct SeatRec {
        address judge;
        uint64 accepted;
        uint8 state; // venue/1 s2.6
        uint64 windowStart;
        uint64 windowEnd;
        uint32 claim; // the claim's number plus one; zero on a standing seat
        uint256 standbyCredited;
        uint256 rulingCredited;
    }

    /// One claim (s8). `step`: 1 filed, 2 contested, 3 followed up, 4 ended.
    struct Claim {
        uint8 ctype;
        uint8 rung;
        uint8 step;
        uint8 outcome; // 1 paid, 2 executed, 3 ruled, 4 settled, 5 lapsed, 6 noJudge
        uint8 ruledRung;
        uint32 seat; // its seat in flight, plus one; zero where it has none
        uint64 respondBy;
        uint64 followBy;
        uint256 demand;
        uint256 lfRespondent; // the respondent's fee locked at the contest
        uint256 lfClaimant; // the claimant's fee locked at the follow-up
        // what its end moved, for outcomeOf on a ruled seat
        uint256 executed;
        uint256 standby;
        uint256 ruling;
    }

    /// One own-period item (amendment/1 s2.5): its units fall due every `period` seconds from `start`.
    struct Own {
        uint256 amount;
        uint32 period;
        uint64 start;
    }

    /// The base dues from one period on (s7).
    struct Step {
        uint64 from;
        uint256 dues;
    }

    /// A link's one-time sum, held until `at` (s7).
    struct Once {
        uint256 amount;
        uint64 at;
        bool toServing;
    }

    // ------------------------------------------------------------------
    // storage (one instance = one contract = one case)
    // ------------------------------------------------------------------

    /// 0 none, 1 activating (no standing seat accepted yet), 2 live, 3 ended.
    uint8 internal _phase;
    /// The terminal once ended (s10): 0 Released, 1 NoJudge, 2 Voided.
    uint8 internal _terminal;
    /// The contract has no judge and will have none (s6).
    bool internal _noJudge;
    uint256 internal _entered;

    // the frozen terms
    address internal _logic;
    address internal servingKey;
    address internal payingKey;
    address internal servingPayout;
    address internal servingFund;
    address internal payingFund;
    address internal _token;
    address internal guild; // zero where a named judge was picked
    uint32 internal period;
    uint32 internal dueOffset;
    uint32 internal responseWindow;
    uint32 internal followUpWindow;
    bool internal inAdvance;
    uint8 internal servingRowBy;
    bytes32 internal _termsHash;
    bytes32 internal _amanahHash;
    bytes32 internal _quoteHash;
    bytes32 internal caseId;
    TypeRec[] internal _types;

    // the pinned quote, its amounts in the settlement token (s5)
    uint16 internal premiumBps;
    uint16 internal feeBps;
    uint32 internal rulingWindow;
    uint32 internal offerWindow;
    bool internal autoAccept;
    uint256 internal feeFixed;
    uint256 internal feeMin;
    uint256 internal feeMax;
    uint256 internal _cap;

    // the chain's end (s7, amendment/1 s5)
    bytes32 internal headHash;
    uint32 internal headSeq;
    uint32 internal notice;
    uint256 internal dues;
    uint256 internal ownSum;
    Own[] internal _own;
    Step[] internal _steps;
    Once[] internal _once;

    // the escrow (s2): what the instance holds of each part
    uint256 internal deposit;
    uint256 internal reserve;
    uint256 internal bond;
    /// The two litigation rows, the paying side's and the serving side's, and what one row is funded to.
    uint256 internal rowPaying;
    uint256 internal rowServing;
    uint256 internal _lf;
    /// The deposit's and the bond's targets at the chain's end, which a rung's `escrowBps` reads.
    uint256 internal depositTarget;
    uint256 internal bondTarget;
    /// Fees locked on open claims, and one-time sums not yet credited.
    uint256 internal locked;
    uint256 internal onceHeld;
    /// The standby fee paid with a period that has not yet run out (s7), and that period.
    uint256 internal standbyHeld;
    uint64 internal heldPeriod;
    /// Credits not yet pushed out, in the settlement token: owed to parties plus claimable by seats.
    uint256 internal unpaid;

    // the term's clocks (s7, s8)
    uint64 internal t0; // the first period's start: the first acceptance of a standing seat
    uint64 internal lastPeriod; // the last period, once `lastSet`
    bool internal lastSet;
    uint64 internal tStop; // the second the term stopped or will stop; zero while it runs with no notice
    uint64 internal settled; // every period below this is settled
    uint64 internal paidThrough; // past the term's last period exactly where that period's dues were paid in full (s8)
    bool internal prepaidDone; // the paid-ahead part of the last period has been counted once (s8)

    Claim[] internal _claims;
    uint32 internal openClaims;

    SeatRec[] internal _seats;
    /// The standing seat in flight, plus one; zero where none is.
    uint32 internal standing;

    // the guild track (s4)
    address internal _root;
    uint256 internal panelIndex;
    bytes32 internal panelHash;
    uint256 internal panelSize;
    address internal _router;
    bytes32 internal _routerHash;
    /// The pool, one bit for each place in the frozen panel, and the places drawn so far.
    uint256[] internal _eligible;
    uint256[] internal _drawn;
    bool internal pendingDraw;
    uint64 internal drawDeadline; // nonzero only while activating
    uint64 internal drawBlock;

    // the economic face (venue/1 s3)
    mapping(address => address) internal _payoutOf;
    mapping(address => mapping(address => uint256)) internal _claimable;
    /// Parties' money by address and token (s2); never through the seat ledger.
    mapping(address => mapping(address => uint256)) internal _owed;
    /// What the contract has credited over its life, by receiver (s10): the serving side, the paying side, seats.
    uint256[3] internal _paidOut;

    /// On the logic alone (s1, s2a): the registry of consent and the funding bonds.
    mapping(address => mapping(bytes32 => bool)) internal _consented;
    mapping(address => mapping(address => bool)) internal _funds;
    /// On the logic alone (s5): the offers a contract has been opened under.
    mapping(bytes32 => bool) internal _taken;
    /// On the logic alone (s1): the instances whose `init` has passed the gate, the only accounts `pull` serves.
    mapping(address => bool) internal _opened;

    /// The base dues of every period before a step, exact in 320 bits (at most 2^64 periods of a word each):
    /// `_sums[i]` is written once, with step `i + 1`, so that the dues of any range of periods are read in two
    /// places however many steps the amendments have made (s7).
    struct Sum {
        uint256 lo;
        uint64 hi;
    }

    Sum[] internal _sums;

    // ------------------------------------------------------------------
    // events (s11)
    // ------------------------------------------------------------------

    event Opened(bytes32 indexed caseId, address indexed serving, address indexed paying, uint8 pick, bytes32 termsHash);
    event Priced(address feeUnit, uint256 feeFixed, uint256 feeMin, uint256 feeMax, uint256 cap, uint256 priceToken, uint256 priceUnit, uint64 rateAt);
    event PanelFrozen(address indexed guild, address root, uint256 index, bytes32 panelHash, address router);
    event DrawArmed(uint64 drawBlock, uint64 deadline);
    event Activated(uint64 at);
    event PeriodPaid(uint64 indexed period, uint256 dues, uint256 standby, bool byCredit);
    event StandbySettled(uint64 indexed period, uint256 amount, bool toJudge);
    event Registered(uint32 indexed seq, bytes32 amendmentHash, uint256 dues, uint256 counted);
    event OnceCredited(uint256 indexed index, uint256 amount, bool toServing);
    event Noticed(uint8 by, uint64 lastPeriod);
    event TermStopped(uint64 at, uint64 lastPeriod, uint8 cause); // 1 a claim, 2 no judge
    event ClaimFiled(uint64 indexed claim, uint8 claimType, uint8 rung, uint256 demand);
    event ClaimContested(uint64 indexed claim, uint256 fee);
    event ClaimFollowedUp(uint64 indexed claim, uint256 fee);
    event ClaimEnded(uint64 indexed claim, uint8 outcome, uint8 rung, uint256 executed);
    event OverduePaid(uint64 through, uint256 amount);
    event JudgeLeft(address indexed judge, uint64 seat);
    event NoJudge();
    event Closed(uint8 terminal, uint256 servingPaid, uint256 payingPaid, uint256 judgePaid);
    event Swept(address indexed who, address token, uint256 amount);
    /// On the logic alone.
    event Consented(address indexed who, bytes32 indexed digest);
    event Pulled(address indexed key, address indexed fund, address token, address instance, uint256 amount);
    event FundBound(address indexed key, address indexed fund);

    // ------------------------------------------------------------------
    // errors
    // ------------------------------------------------------------------

    error Reentered();
    error AlreadyInitialized();
    error Expired();
    error BadTerms(uint8 guard);
    error BadQuote();
    error RateStale();
    error FeeOverflow();
    error OverCap();
    error FundUnbound();
    error PullShort();
    error VerifierMissing();
    error ModuleMissing();
    error NotPendingDraw();
    error RouterGas();
    error WrongPhase();
    error NotDirect();
    error UnknownSeat();
    error NotOpen();
    error WindowClosed();
    error NotParty();
    error OfferTaken();
    error PartyJudge();
    error NotCurrent();
    error NotInstance();
    error NotRegistry();
    error BadConsent();
    error RungOutOfRange();
    error ExtraNotEmpty();
    error EntryMismatch();
    error BadClaim();
    error TypeFiled();
    error NotYet();
    error SettleExpired();
    error BadPeriod();
    error Underfunded();
    error PayoutSet();
    error ZeroPayout();
    error NoPayout();
    error TransferFailed();
    error NoPanelFace();
    error NotForeign();

    modifier nonReentrant() {
        if (_entered != 0) revert Reentered();
        _entered = 1;
        _;
        _entered = 0;
    }

    // ------------------------------------------------------------------
    // what the views answer (s12)
    // ------------------------------------------------------------------

    struct Status {
        uint8 phase; // 0 none, 1 activating, 2 live, 3 ended
        uint8 terminal; // once ended: 0 Released, 1 NoJudge, 2 Voided
        bool noJudge;
        uint64 t0;
        bool lastSet;
        uint64 lastPeriod;
        uint64 tStop;
        uint64 settled;
        uint32 openClaims;
        uint32 standing;
        uint256 seats;
        uint256 claims;
        bool pendingDraw;
        uint64 drawBlock;
        uint64 drawDeadline;
        uint64 paidThrough; // past the term's last period exactly where that period was paid in full (s8)
        uint64 heldPeriod; // the period whose standby fee is held, where `standbyHeld` is nonzero (s7)
    }

    struct Escrow {
        uint256 deposit;
        uint256 reserve;
        uint256 bond;
        uint256 rowPaying;
        uint256 rowServing;
        uint256 lf;
        uint256 depositTarget;
        uint256 bondTarget;
        uint256 locked;
        uint256 onceHeld;
        uint256 standbyHeld;
        uint256 unpaid;
    }

    // ------------------------------------------------------------------
    // helpers
    // ------------------------------------------------------------------

    function _create2(bytes32 salt, bytes32 initHash) internal pure returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, initHash)))));
    }

    /// The key that acts for `a` now, the succession book's answer (s2a, venue/1 s1).
    function _cur(address a) internal view returns (address) {
        return IGaleedSuccessionBook(SUCCESSION_BOOK).current(a);
    }

    /// A static call to the verifier designated by code; a revert there is a revert here, same bytes.
    function _verify(bytes memory data) internal view returns (bytes memory ret) {
        if (VERIFIER.codehash != VERIFIER_CODEHASH) revert VerifierMissing();
        bool ok;
        (ok, ret) = VERIFIER.staticcall(data);
        if (!ok) {
            assembly ("memory-safe") {
                revert(add(ret, 32), mload(ret))
            }
        }
    }

    /// The EIP-712 digest of an action message under this instance's domain (terms/1 s4.4).
    function _digest(bytes32 structHash) internal view returns (bytes32) {
        return _digestFor(address(this), structHash);
    }

    function _digestFor(address verifying, bytes32 structHash) internal view returns (bytes32) {
        bytes32 domain = keccak256(abi.encode(TH_DOMAIN, NAME_HASH, VERSION_HASH, block.chainid, verifying));
        return keccak256(abi.encodePacked(hex"1901", domain, structHash));
    }

    /// s2a: a call that carries a consent is sent by either party's current key.
    function _party() internal view {
        if (msg.sender != _cur(servingKey) && msg.sender != _cur(payingKey)) revert NotParty();
    }

    /// s2a: one party's consent to one digest, in any of the three forms; BadConsent where it has none.
    function _consent(address key, bytes32 d, bytes calldata sig) internal view {
        bool ok = abi.decode(
            _verify(abi.encodeWithSelector(MiknahVerifier.consents.selector, _logic, msg.sender, key, d, sig)), (bool)
        );
        if (!ok) revert BadConsent();
    }

    function _key(uint8 side) internal view returns (address) {
        return side == 0 ? servingKey : payingKey;
    }

    /// s2a: an end the terms write as the side's own key is the side itself, read at that key's current key at
    /// every transfer; any other address is a place and is read as recorded.
    function _end(address a, address key) internal view returns (address) {
        return a == key ? _cur(key) : a;
    }

    /// The fund a side's money is pulled from and returned to now (s2, s2a).
    function _fund(uint8 side) internal view returns (address) {
        return side == 0 ? _end(servingFund, servingKey) : _end(payingFund, payingKey);
    }

    /// The address the serving side is paid at now (s2, s2a).
    function _payout() internal view returns (address) {
        return _end(servingPayout, servingKey);
    }

    /// terms/1 s6.1 on the pinned quote: the litigation fee of an amount; 2^256 - 1 where the sum would pass it.
    function _fee(uint256 amount) internal view returns (uint256 lf) {
        uint256 part = _mulDiv(amount, feeBps);
        lf = feeFixed > MAX - part ? MAX : feeFixed + part;
        if (feeMin != 0 && lf < feeMin) lf = feeMin;
        if (feeMax != 0 && lf > feeMax) lf = feeMax;
    }

    /// floor(x * bps / 10000) for bps at most 10000, with no intermediate overflow.
    function _mulDiv(uint256 x, uint256 bps) internal pure returns (uint256) {
        unchecked {
            return (x / 10000) * bps + ((x % 10000) * bps) / 10000;
        }
    }

    function _addSat(uint256 a, uint256 b) internal pure returns (uint256) {
        unchecked {
            uint256 c = a + b;
            return c < a ? MAX : c;
        }
    }

    function _mulSat(uint256 a, uint256 b) internal pure returns (uint256) {
        if (a == 0 || b == 0) return 0;
        return a > MAX / b ? MAX : a * b;
    }

    // ------------------------------------------------------------------
    // seats: reading and the direct call (venue/1 s2.3, s2.9)
    // ------------------------------------------------------------------

    /// s1: this account is the instance of the contract `id` names: its address is the one the public deployer
    /// gives, under that salt, the proxy creation code made of this account's own runtime code. A judge's desk
    /// knows a venue by its code hash (venue/1 s1), which says that this code runs and nothing of how the
    /// account came to be; an account of the same runtime code created by other creation code, over storage of
    /// its creator's writing, fails here unless its address collides with the one this test computes. Read
    /// from the account's own code, so that a module carries no immutable; the code hash the desk tests makes
    /// that code this standard's proxy.
    function _isInstance(bytes32 id) internal view returns (bool) {
        return address(this) == _create2(id, keccak256(abi.encodePacked(INIT_PREFIX, address(this).code)));
    }

    /// venue/1 s2.3: the seat `seat` of the case `id`, at the case's instance alone (s1, s3); UnknownSeat for a
    /// seat never opened, at any other account whatever its storage says.
    function _seatChecked(bytes32 id, uint64 seat) internal view returns (SeatRec storage) {
        if (_phase == 0 || id != caseId || seat >= _seats.length || !_isInstance(id)) revert UnknownSeat();
        return _seats[seat];
    }

    /// venue/1 s2.9: a direct call from the seated judge's current key.
    function _direct(SeatRec storage s) internal view {
        if (msg.sender != _cur(s.judge) || msg.sender != tx.origin || msg.sender.code.length != 0) revert NotDirect();
    }

    // ------------------------------------------------------------------
    // money (s2)
    // ------------------------------------------------------------------

    /// The token's balance of this account, zero where the token does not answer.
    function _balance(address token_) internal view returns (uint256) {
        (bool ok, bytes memory r) = token_.staticcall(abi.encodeWithSelector(IERC20.balanceOf.selector, address(this)));
        if (!ok || r.length < 32) return 0;
        return abi.decode(r, (uint256));
    }

    /// Everything the ledger accounts for in the settlement token.
    function _held() internal view returns (uint256) {
        return deposit + reserve + bond + rowPaying + rowServing + locked + onceHeld + standbyHeld + unpaid;
    }

    /// Balance beyond everything the ledger accounts for.
    function _stray() internal view returns (uint256) {
        uint256 bal = _balance(_token);
        uint256 held = _held();
        return bal > held ? bal - held : 0;
    }

    /// s2: `amount` of the settlement token from a side's fund into this instance, through the logic, which
    /// pulls for the accounts whose `init` it has let through and for no other (s1); measured by what arrived,
    /// PullShort where less did.
    function _pullFrom(uint8 side, uint256 amount) internal {
        if (amount == 0) return;
        uint256 before = _balance(_token);
        IMiknahLogic(_logic).pull(_key(side), _fund(side), _token, amount);
        uint256 after_ = _balance(_token);
        if (after_ < before || after_ - before < amount) revert PullShort();
    }

    /// A credit to a party's address: `who` 0 the serving side, 1 the paying side.
    function _credit(uint8 who, address to, uint256 v) internal {
        if (v == 0) return;
        _owed[to][_token] += v;
        unpaid += v;
        _count(who, v);
    }

    /// The three sums of s10 are a record and never a balance: they stop at 2^256 - 1.
    function _count(uint8 who, uint256 v) internal {
        _paidOut[who] = _addSat(_paidOut[who], v);
    }

    /// A credit to a seat's judge, counted on the seating (venue/1 s2.3, s3).
    function _creditSeat(SeatRec storage s, uint256 v, bool rulingFee) internal {
        if (v == 0) return;
        // the two counts of a seating only grow: they saturate, so that no sum of fees ever stops a call
        if (rulingFee) s.rulingCredited = _addSat(s.rulingCredited, v);
        else s.standbyCredited = _addSat(s.standbyCredited, v);
        _claimable[s.judge][_token] += v;
        unpaid += v;
        _count(2, v);
    }

    /// A push counts by what left this account, whatever the token answered.
    function _transfer(address token_, address to, uint256 v, uint256 gasCap) internal returns (uint256) {
        uint256 before = _balance(token_);
        bytes memory data = abi.encodeWithSelector(IERC20.transfer.selector, to, v);
        uint256 g = gasCap == 0 ? gasleft() : gasCap;
        bool ok;
        assembly ("memory-safe") {
            ok := call(g, token_, 0, add(data, 32), mload(data), 0, 0)
        }
        if (!ok) return 0;
        uint256 after_ = _balance(token_);
        return after_ < before ? before - after_ : 0;
    }

    /// Best effort, under PUSH_GAS: a failed push leaves the credit for `sweep`.
    function _pushOwed(address to) internal {
        uint256 o = _owed[to][_token];
        if (o == 0) return;
        _owed[to][_token] = 0;
        uint256 sent = _transfer(_token, to, o, PUSH_GAS);
        uint256 d = sent < o ? sent : o;
        _owed[to][_token] = o - d;
        if (d != 0) {
            unpaid -= d;
            emit Swept(to, _token, d);
        }
    }

    // ------------------------------------------------------------------
    // periods and dues (s7)
    // ------------------------------------------------------------------

    /// The period running at `t`, for t at or after t0.
    function _periodAt(uint256 t) internal view returns (uint64) {
        return uint64((t - t0) / period);
    }

    function _periodStart(uint256 n) internal view returns (uint256) {
        return uint256(t0) + n * uint256(period);
    }

    /// A second as the store keeps it: itself where 64 bits hold it, and otherwise the last second they hold,
    /// which no clock reaches.
    function _sat64(uint256 t) internal pure returns (uint64) {
        return t > type(uint64).max ? type(uint64).max : uint64(t);
    }

    /// The base dues of periods 0 through `n` - 1 together, exact in two words: the sum kept with the last step
    /// at or before `n`, and that step's dues for the periods from it up to `n`.
    function _baseBefore(uint256 n) internal view returns (uint256 lo, uint256 hi) {
        uint256 i = 0;
        uint256 j = _steps.length;
        while (j - i > 1) {
            uint256 mid = (i + j) / 2;
            if (_steps[mid].from <= n) i = mid;
            else j = mid;
        }
        Step storage s = _steps[i];
        (uint256 x, uint256 y) = (s.dues, n - s.from);
        // the 512-bit product of x and y, of which the high word stays under 2^64
        assembly ("memory-safe") {
            let mm := mulmod(x, y, not(0))
            lo := mul(x, y)
            hi := sub(sub(mm, lo), lt(mm, lo))
        }
        if (i != 0) {
            Sum storage p = _sums[i - 1];
            unchecked {
                uint256 t = lo + p.lo;
                hi += p.hi + (t < lo ? 1 : 0);
                lo = t;
            }
        }
    }

    /// The units of own-period item `o` due in periods 0 through `n`: under payment in arrears a unit falls due
    /// at the end of each of its own periods, under payment in advance at the start.
    function _unitsThrough(Own storage o, uint256 n) internal view returns (uint256) {
        uint256 end = _periodStart(n + 1);
        if (inAdvance) {
            if (end <= o.start) return 0;
            return (end - 1 - o.start) / o.period + 1;
        }
        if (end < o.start) return 0;
        return (end - o.start) / o.period;
    }

    /// The dues of periods `a` through `b`, both inside the term: base dues and the own-period units due in
    /// them; 2^256 - 1 where the sum would pass it.
    function _duesOf(uint256 a, uint256 b) internal view returns (uint256 sum) {
        if (b < a) return 0;
        // the base dues: what the periods through `b` come to, less what those before `a` do
        {
            (uint256 lo, uint256 hi) = _baseBefore(b + 1);
            (uint256 lo0, uint256 hi0) = _baseBefore(a);
            unchecked {
                hi = hi - hi0 - (lo < lo0 ? 1 : 0);
                sum = hi != 0 ? MAX : lo - lo0;
            }
        }
        for (uint256 j = 0; j < _own.length; j++) {
            Own storage o = _own[j];
            uint256 units = _unitsThrough(o, b) - (a == 0 ? 0 : _unitsThrough(o, a - 1));
            sum = _addSat(sum, _mulSat(o.amount, units));
        }
    }

    /// The second the dues of period `n` fall due.
    function _dueTime(uint256 n) internal view returns (uint256) {
        return _periodStart(inAdvance ? n : n + 1) + dueOffset;
    }

    /// The term has stopped: its last period is fixed and its stop second has come.
    function _stopped() internal view returns (bool) {
        return lastSet && block.timestamp >= tStop;
    }

    /// The term stops now at the period running (s6, s8), unless it stopped already; a notice still running is
    /// overtaken.
    function _stopNow(uint8 cause) internal {
        if (_stopped()) return;
        lastSet = true;
        lastPeriod = _periodAt(block.timestamp);
        tStop = uint64(block.timestamp);
        emit TermStopped(tStop, lastPeriod, cause);
    }

    // ------------------------------------------------------------------
    // seats (s3)
    // ------------------------------------------------------------------

    function _seated() internal view returns (address[] memory s) {
        s = new address[](_seats.length);
        for (uint256 i = 0; i < s.length; i++) {
            s[i] = _seats[i].judge;
        }
    }

    /// The standing judge has taken the seat: a standing seat is in flight and accepted.
    function _judgeStands() internal view returns (bool) {
        return standing != 0 && _seats[standing - 1].accepted != 0;
    }

    /// The held standby fee is due: its period has run out, or the term has stopped.
    function _standbyDue() internal view returns (bool) {
        return standbyHeld != 0 && (block.timestamp >= _periodStart(uint256(heldPeriod) + 1) || _stopped());
    }

    /// s7: a period's standby fee is the judge's once the period has run out, and goes to the judge who stands
    /// by at that moment; where nobody does it returns to the paying side's fund. Run before every change of
    /// the standing seat, so that the judge found standing here stood by when the fee fell due.
    function _settleStandby() internal {
        if (!_standbyDue()) return;
        uint256 v = standbyHeld;
        standbyHeld = 0;
        bool toJudge = _judgeStands();
        if (toJudge) _creditSeat(_seats[standing - 1], v, false);
        else _credit(1, _fund(1), v);
        emit StandbySettled(heldPeriod, v, toJudge);
    }

    /// Opens the next standing seat for `judge`: consent carried under autoAccept, an offer clock otherwise.
    function _openStanding(address judge) internal {
        uint64 seat = uint64(_seats.length);
        SeatRec storage s = _seats.push();
        s.judge = judge;
        standing = uint32(seat) + 1;
        emit IGaleedVenue.Seated(judge, caseId, seat);
        if (autoAccept) {
            _beforeStanding();
            s.accepted = uint64(block.timestamp);
            _standingAccepted();
        } else {
            s.windowStart = uint64(block.timestamp);
            s.windowEnd = uint64(block.timestamp) + offerWindow;
        }
    }

    /// The moment a standing seat is accepted: the first one starts the first period (s5); a later one gives
    /// every open claim a seat (s4).
    function _standingAccepted() internal {
        if (_phase == 1) {
            _phase = 2;
            t0 = uint64(block.timestamp);
            drawDeadline = 0;
            emit Activated(t0);
            return;
        }
        for (uint256 i = 0; i < _claims.length; i++) {
            if (_claims[i].step != 0 && _claims[i].step < 4) _openClaimSeat(uint32(i));
        }
    }

    /// Before a standing seat is taken after activation: a held standby fee that fell due while nobody stood
    /// by returns to the paying side.
    function _beforeStanding() internal {
        if (_phase == 2 && _standbyDue()) {
            uint256 v = standbyHeld;
            standbyHeld = 0;
            _credit(1, _fund(1), v);
            emit StandbySettled(heldPeriod, v, false);
        }
    }

    /// Opens the seat of claim `i` for the standing judge, consent carried: in the response or follow-up window
    /// it is `seated` under that window; once followed up it is `disputed` under a ruling window that starts now.
    function _openClaimSeat(uint32 i) internal {
        Claim storage c = _claims[i];
        uint64 seat = uint64(_seats.length);
        SeatRec storage s = _seats.push();
        s.judge = _seats[standing - 1].judge;
        s.accepted = uint64(block.timestamp);
        s.claim = i + 1;
        s.windowStart = uint64(block.timestamp);
        if (c.step == 3) {
            s.state = 1;
            s.windowEnd = uint64(block.timestamp) + rulingWindow;
        } else {
            s.windowEnd = c.step == 1 ? c.respondBy : c.followBy;
        }
        c.seat = uint32(seat) + 1;
        emit IGaleedVenue.Seated(s.judge, caseId, seat);
    }

    /// Closes the seat of a claim that ended otherwise than by its own ruling or lapse.
    function _closeClaimSeat(Claim storage c) internal {
        if (c.seat == 0) return;
        SeatRec storage s = _seats[c.seat - 1];
        if (s.state <= 1) s.state = 5;
        c.seat = 0;
    }

    /// The standing judge has left the contract (s3, s4, s6): every other seat of its in flight closes, and a
    /// draw is armed on the guild track or the contract has no judge. `kept` is the seat whose own state the
    /// caller has set.
    function _judgeLeft(uint64 kept) internal {
        _settleStandby();
        address judge = _seats[kept].judge;
        // the judge's seats in flight are the standing seat and the seat of each open claim, and no other: the
        // walk is over the claims, so that a judge's leaving costs the same however many seats the case has opened
        if (standing != 0) _leaveSeat(standing - 1, kept);
        for (uint256 i = 0; i < _claims.length; i++) {
            uint32 cs = _claims[i].seat;
            if (cs != 0) {
                _leaveSeat(cs - 1, kept);
                _claims[i].seat = 0;
            }
        }
        standing = 0;
        emit JudgeLeft(judge, kept);
        // a router is handed one entry for every seat the case has opened (venue/1 s4), so a draw by a router
        // costs more with every seat: past SEAT_BUDGET no draw follows and the contract has no judge, so that no
        // case ever waits on a draw too large to make
        if (guild == address(0) || (_router != address(0) && _seats.length >= SEAT_BUDGET)) _lost();
        else _armDraw();
    }

    /// A seat of a judge who leaves by seat `kept`: closed, or lapsed where a ruling was due on it and its
    /// window has run out, the judge's silence standing on the record whichever seat it left by (venue/1 s2.6).
    function _leaveSeat(uint256 i, uint64 kept) private {
        SeatRec storage s = _seats[i];
        if (i != kept && s.state <= 1) s.state = s.state == 1 && block.timestamp > s.windowEnd ? 4 : 5;
    }

    /// s6: the contract has no judge. The term stops at the period running; no party's money moves here.
    function _lost() internal {
        _noJudge = true;
        pendingDraw = false;
        emit NoJudge();
        _stopNow(2);
    }

    /// Arms a draw (s4): the seed is the hash of this block; the draw is open to anyone from the next block.
    /// While activating it runs under the offer window; after activation it has no deadline.
    function _armDraw() internal {
        pendingDraw = true;
        drawBlock = uint64(block.number);
        drawDeadline = _phase == 1 ? uint64(block.timestamp) + offerWindow : 0;
        emit DrawArmed(drawBlock, drawDeadline);
    }

    // ------------------------------------------------------------------
    // claims (s8)
    // ------------------------------------------------------------------

    /// The amount of rung `r` of claim type `t` on the state found (s8): six components, each floor'd, summed
    /// and saturating; the unpaid dues are those of the unsettled periods through the last.
    function _rungAmount(TypeRec storage t, uint256 r) internal view returns (uint256 a) {
        Rung storage g = t.ladder[r];
        uint256 counted = dues + ownSum;
        if (g.unpaidBps != 0) a = _mulDiv(_unsettled(), g.unpaidBps);
        if (g.noticeBps != 0) a = _addSat(a, _mulDiv(_mulSat(counted, notice), g.noticeBps));
        if (g.periods != 0) a = _addSat(a, _mulSat(counted, g.periods));
        if (g.escrowBps != 0) a = _addSat(a, _mulDiv(t.claimant == 0 ? depositTarget : bondTarget, g.escrowBps));
        if (g.prepaidBps != 0) a = _addSat(a, _mulDiv(_prepaid(), g.prepaidBps));
        a = _addSat(a, g.fixed_);
    }

    /// The dues of every unsettled period through the last.
    function _unsettled() internal view returns (uint256) {
        return settled > lastPeriod ? 0 : _duesOf(settled, lastPeriod);
    }

    /// Under payment in advance, the dues paid for the last period where the term stopped before that period
    /// ran out, counted once (s8).
    function _prepaid() internal view returns (uint256) {
        // paid, and not merely settled: a period a claim wrote off was never paid ahead
        if (!inAdvance || prepaidDone || paidThrough <= lastPeriod) return 0;
        if (tStop >= _sat64(_periodStart(uint256(lastPeriod) + 1))) return 0;
        return _duesOf(lastPeriod, lastPeriod);
    }

    /// What ending claim `c` at rung `r` moves (s8): the rung's amount, bounded by the demand and by what the
    /// respondent's part of the escrow holds; and the standby fee the reserve owes the standing judge on the
    /// unpaid periods the end writes off, the same at every rung, where the claim's seat is in flight.
    function _endAmounts(Claim storage c, uint256 r) internal view returns (uint256 amount, uint256 standby) {
        TypeRec storage t = _types[c.ctype];
        amount = _bounded(c, _rungAmount(t, r));
        if (c.seat != 0 && t.ladder[c.rung].unpaidBps != 0) {
            standby = _mulDiv(_unsettled(), premiumBps);
            if (standby > reserve) standby = reserve;
        }
    }

    /// An amount bounded by the claim's demand and by what the respondent's part of the escrow holds.
    function _bounded(Claim storage c, uint256 amount) internal view returns (uint256) {
        if (amount > c.demand) amount = c.demand;
        uint256 part = _types[c.ctype].claimant == 0 ? deposit : bond;
        return amount > part ? part : amount;
    }

    /// The two clocks of a claim, run by anyone (s8): a response window that ran out executes the rung filed, a
    /// follow-up window that ran out ends the claim with nothing; on a contract with no judge a contested claim
    /// ends at its default rung (s6). False where nothing is due.
    function _stepClaim(uint32 i) internal returns (bool) {
        Claim storage c = _claims[i];
        // a claim's own clocks come first: a window that ran out decides the claim, judge or no judge
        if (c.step == 1 && block.timestamp > c.respondBy) {
            (uint256 amount, uint256 standby) = _endAmounts(c, c.rung);
            _endClaim(i, 2, c.rung, amount, standby, 0);
        } else if (c.step == 2 && block.timestamp > c.followBy) {
            (, uint256 standby) = _endAmounts(c, 0);
            _endClaim(i, 5, 0, 0, standby, 0);
        } else if (_noJudge && (c.step == 2 || c.step == 3)) {
            _endByDefault(i);
        } else {
            return false;
        }
        return true;
    }

    /// Ends claim `i` (s8): executes `amount` against the respondent's part of the escrow, pays the judge's
    /// fees, returns what was locked, marks what its rung counted as settled, and closes its seat unless the
    /// caller set that seat's state. `feeFrom`: 0 no ruling fee, 1 the claimant's locked fee, 2 the respondent's.
    function _endClaim(uint32 i, uint8 outcome, uint8 rung, uint256 amount, uint256 standby, uint8 feeFrom) internal {
        Claim storage c = _claims[i];
        TypeRec storage t = _types[c.ctype];
        uint256 ruling;
        if (c.seat != 0) {
            // a ruling fee is taken only where a seat is there to earn it; every fee not taken returns below
            if (feeFrom == 1) (ruling, c.lfClaimant) = (c.lfClaimant, 0);
            else if (feeFrom == 2) (ruling, c.lfRespondent) = (c.lfRespondent, 0);
            // the standby fee on the standing seat, the ruling fee on the claim's (s9)
            if (standby != 0) {
                reserve -= standby;
                _creditSeat(_seats[standing - 1], standby, false);
            }
            if (ruling != 0) {
                locked -= ruling;
                _creditSeat(_seats[c.seat - 1], ruling, true);
            }
        }
        // the fees still locked go back to the rows they came from
        uint8 claimantSide = t.claimant;
        if (c.lfClaimant != 0) {
            locked -= c.lfClaimant;
            if (claimantSide == 0) rowServing += c.lfClaimant;
            else rowPaying += c.lfClaimant;
            c.lfClaimant = 0;
        }
        if (c.lfRespondent != 0) {
            locked -= c.lfRespondent;
            if (claimantSide == 0) rowPaying += c.lfRespondent;
            else rowServing += c.lfRespondent;
            c.lfRespondent = 0;
        }
        address to = claimantSide == 0 ? _payout() : _fund(1);
        if (amount != 0) {
            if (claimantSide == 0) deposit -= amount;
            else bond -= amount;
            _credit(claimantSide, to, amount);
        }
        // the same money is collected once (s8): what the rung filed counts, and what the rung executed counts
        Rung storage g = t.ladder[c.rung];
        Rung storage x = t.ladder[rung];
        _paidBy(x, amount);
        if ((g.unpaidBps != 0 || x.unpaidBps != 0) && settled <= lastPeriod) settled = lastPeriod + 1;
        if (g.prepaidBps != 0 || x.prepaidBps != 0) prepaidDone = true;
        (c.step, c.outcome, c.ruledRung) = (4, outcome, rung);
        (c.executed, c.standby, c.ruling) = (amount, standby, ruling);
        if (outcome != 3) _closeClaimSeat(c);
        else c.seat = 0;
        openClaims--;
        emit ClaimEnded(i, outcome, rung, amount);
        _pushOwed(to);
    }

    /// Dues a claim collected in full were paid, by whatever way the money came (s8): where the rung taken
    /// carries the whole of the unpaid dues and what it moved covers every unsettled period, those periods count
    /// as paid. Read before the periods are marked settled.
    function _paidBy(Rung storage x, uint256 moved) internal {
        if (x.unpaidBps == 10000 && moved != 0 && settled <= lastPeriod && moved >= _unsettled()) paidThrough = lastPeriod + 1;
    }

    /// s6: a contested claim of a contract with no judge ends at the earlier of its type's default rung and the
    /// rung filed; no fee is taken.
    function _endByDefault(uint32 i) internal {
        Claim storage c = _claims[i];
        uint8 r = _types[c.ctype].noJudgeRung;
        if (r > c.rung) r = c.rung;
        (uint256 amount,) = _endAmounts(c, r);
        _endClaim(i, 6, r, amount, 0, 0);
    }

    /// s6: on a contract with no judge, the dues that have fallen due and stand unsettled are paid to the
    /// serving side out of the deposit, as far as it reaches, and marked settled; run first by every call from
    /// the parties' side.
    function _payOverdue() internal {
        if (!_noJudge || _phase != 2 || settled > lastPeriod) return;
        // the last period whose dues have fallen due: the due second rises with the period
        if (_dueTime(settled) >= block.timestamp) return;
        uint256 through = settled;
        uint256 hi = lastPeriod;
        while (through < hi) {
            uint256 mid = (through + hi + 1) / 2;
            if (_dueTime(mid) < block.timestamp) through = mid;
            else hi = mid - 1;
        }
        uint256 amount = _duesOf(settled, through);
        if (amount > deposit) amount = deposit;
        else paidThrough = uint64(through) + 1;
        settled = uint64(through) + 1;
        if (amount != 0) {
            deposit -= amount;
            address to = _payout();
            _credit(0, to, amount);
            _pushOwed(to);
        }
        emit OverduePaid(uint64(through), amount);
    }

    // ------------------------------------------------------------------
    // terminals (s10)
    // ------------------------------------------------------------------

    /// Voided (s5): the contract never began; every sum goes back to the fund it came from.
    function _void() internal {
        pendingDraw = false;
        uint256 toPaying = deposit + reserve + rowPaying + (servingRowBy == 0 ? rowServing : 0);
        uint256 toServing = bond + (servingRowBy == 1 ? rowServing : 0);
        (deposit, reserve, bond, rowPaying, rowServing) = (0, 0, 0, 0, 0);
        _phase = 3;
        _terminal = 2;
        standing = 0;
        (address pf, address sf) = (_fund(1), _fund(0));
        _credit(1, pf, toPaying);
        _credit(0, sf, toServing);
        emit Closed(2, _paidOut[0], _paidOut[1], _paidOut[2]);
        _pushOwed(pf);
        _pushOwed(sf);
    }

    /// Released or NoJudge (s10): the deposit and the reserve back to the paying side's fund with its row; the
    /// bond back to the serving side's fund, with its row where it funded it; a serving row the paying side
    /// funded goes to the serving side's payout.
    function _release() internal {
        _settleStandby();
        // a held standby fee whose period still runs when the contract ends goes back with the rest
        uint256 toPayingFund = deposit + reserve + rowPaying + standbyHeld;
        standbyHeld = 0;
        // of a serving row the paying side funded, what the row holds beyond its funding came from the serving
        // side's own fund and returns there
        uint256 own = servingRowBy == 0 && rowServing > _lf ? rowServing - _lf : 0;
        uint256 toServingFund = bond + (servingRowBy == 1 ? rowServing : own);
        uint256 toServingPayout = servingRowBy == 0 ? rowServing - own : 0;
        (deposit, reserve, bond, rowPaying, rowServing) = (0, 0, 0, 0, 0);
        if (standing != 0) {
            SeatRec storage s = _seats[standing - 1];
            if (s.state <= 1) s.state = 5;
            standing = 0;
        }
        pendingDraw = false;
        _phase = 3;
        _terminal = _noJudge ? 1 : 0;
        (address pf, address sf, address sp) = (_fund(1), _fund(0), _payout());
        _credit(1, pf, toPayingFund);
        _credit(0, sf, toServingFund);
        _credit(0, sp, toServingPayout);
        emit Closed(_terminal, _paidOut[0], _paidOut[1], _paidOut[2]);
        _pushOwed(pf);
        _pushOwed(sf);
        if (sp != sf) _pushOwed(sp);
    }
}
