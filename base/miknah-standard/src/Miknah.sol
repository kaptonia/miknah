// SPDX-License-Identifier: MIT
pragma solidity 0.8.28;

import {IGaleedVenue} from "./IGaleedVenue.sol";
import {IERC20, Rung, ClaimType, Candidate, Offer, ContractTerms} from "./interfaces.sol";
import {MiknahVerifier} from "./MiknahVerifier.sol";
import {MiknahStore} from "./MiknahStore.sol";

/// MIKNAH, the standard (docs/miknah-standard-v1.md).
///
/// One immutable logic contract; one EIP-1167 minimal proxy per contract,
/// deployed by anyone through the public CREATE2 deployer at the address the
/// signed contract determines; every instance is one galeed.venue/1
/// deployment and one case. No owner, no upgrade, no pause, no allow-list, no
/// selfdestruct, no privileged address anywhere. The logic holds no money:
/// each side's escrow is an allowance its fund grants on the token, pulled
/// into the instance at the act the side consented to (s2); the logic's own
/// storage holds the registry of consent (s2a), the registry of funding
/// bonds (s2), the offers taken and the instances opened (s1, s5) and its
/// reentry guard, nothing else.
/// This contract carries the gate (`init`), the
/// seats' reading and acceptance, the draw, the economic face and the logic's
/// registries; rulings, resignations and the seats' clocks run in the bench
/// module `MiknahBench`, and the parties' acts (dues, amendments, claims,
/// notice, release) in the term module `MiknahTerm`, each of which this
/// contract reaches by `delegatecall` at the address and under the code hash
/// it pins. Which key acts for a party, a
/// judge or a guild is read at every act from the family's succession book.
contract Miknah is MiknahStore, IGaleedVenue {
    /// venue/1 s2.5: the quote form, constant for the life of the standard (s9).
    string internal constant QUOTE_TYPE =
        "(address token,uint16 premiumBps,address feeUnit,address feedToken,address feedUnit,uint32 maxStale,uint256 feeFixed,uint16 feeBps,uint256 feeMin,uint256 feeMax,uint256 amountCap,uint32 rulingWindow,uint32 offerWindow,bool autoAccept)";

    bytes10 internal constant RUNTIME_PREFIX = 0x363d3d373d3d3d363d73;
    bytes15 internal constant RUNTIME_SUFFIX = 0x5af43d82803e903d91602b57fd5bf3;

    /// The two modules' initcode and runtime code hashes (s1), pinned as the panel book's and the verifier's are.
    // pinned module hashes: begin
    bytes32 internal constant TERM_INITCODE_HASH = 0x1e2ac5ba063b6427126d0e30644882139c565083a880e3dcf2eee195c3cfd3b0;
    bytes32 internal constant TERM_CODEHASH = 0x807702636c077129384b36b842565d6d52cc631785347e04df051b9f614f0067;
    bytes32 internal constant BENCH_INITCODE_HASH = 0x9f9132a5040e44b0920ac04a0be533d134a853883bd46d83a4672556c2e6bb57;
    bytes32 internal constant BENCH_CODEHASH = 0x6ecf712851dde0e8e0123dccb8d94e46905c226839b5099140c89d426776180e;
    // pinned module hashes: end
    /// The four bytes a view of the bench module is sent to this instance under (no member's selector).
    bytes4 internal constant VIEW_TAG = 0xffffffff;

    /// The logic's own address, the serving side's EIP-712 verifying contract (s14).
    address public immutable LOGIC;
    /// keccak256 of the proxy runtime code: the standard's identity, the judge's declared codeHash.
    bytes32 public immutable PROXY_CODEHASH;
    /// keccak256 of the proxy creation code: with a contract's salt it gives the one address its instance has.
    bytes32 internal immutable PROXY_INITCODE_HASH;
    /// The term module and the bench module, designated by code at the addresses the deployer yields.
    address internal immutable TERM;
    address internal immutable BENCH;

    constructor() {
        LOGIC = address(this);
        PROXY_CODEHASH = keccak256(abi.encodePacked(RUNTIME_PREFIX, address(this), RUNTIME_SUFFIX));
        PROXY_INITCODE_HASH = keccak256(abi.encodePacked(INIT_PREFIX, RUNTIME_PREFIX, address(this), RUNTIME_SUFFIX));
        TERM = _create2(keccak256("miknah/1/term"), TERM_INITCODE_HASH);
        BENCH = _create2(keccak256("miknah/1/bench"), BENCH_INITCODE_HASH);
    }

    // ------------------------------------------------------------------
    // s5: the gate
    // ------------------------------------------------------------------

    /// Activates the contract: the address proves itself, both sides consent, both funds are bound, the fee is
    /// priced, the panel is frozen where a guild was picked, both sides' money is pulled in one transaction, and
    /// the standing seat opens or its draw is armed. `members` and `amanahHashes` are empty where a named judge
    /// was picked. The order of decision is s5's.
    function init(
        ContractTerms calldata t,
        bytes calldata quote,
        bytes calldata sigServing,
        bytes calldata sigPaying,
        address[] calldata members,
        bytes32[] calldata amanahHashes
    ) external nonReentrant {
        if (_phase != 0) revert AlreadyInitialized();
        if (address(this) == LOGIC) revert NotInstance();
        // the verifier reads the whole calldata once: the address proof, the terms guards, the quote, the pricing
        MiknahVerifier.Checked memory c =
            abi.decode(_verify(abi.encodePacked(MiknahVerifier.check.selector, msg.data[4:])), (MiknahVerifier.Checked));
        Offer calldata o = t.offer;
        if (block.timestamp > o.expiry) revert Expired();
        if (c.fault != 0) revert BadTerms(c.fault);
        if (c.judgeParty) revert PartyJudge();
        if (c.quoteBad) revert BadQuote();
        // two consents (s2a): a signature by the key the terms record while it is in office, or, by the
        // party's current key, the sender or the registry
        _verify(
            abi.encodeWithSelector(
                MiknahVerifier.opens2.selector,
                LOGIC,
                msg.sender,
                o.servingKey,
                _digestFor(LOGIC, c.offerHash),
                sigServing,
                t.payingKey,
                _digestFor(address(this), c.id),
                sigPaying
            )
        );
        if (c.servingUnbound || c.payingUnbound) revert FundUnbound();
        // one offer opens one contract: the serving side's consent is spent here
        Miknah(LOGIC).take(c.id, c.offerHash);
        if (c.stale) revert RateStale();
        if (c.overflow) revert FeeOverflow();
        if (c.cap != 0 && o.fee > c.cap) revert OverCap();
        _store(t, c);
        Candidate calldata pk = o.candidates[t.pick];
        if (pk.judge != address(0)) {
            if (members.length != 0 || amanahHashes.length != 0) revert BadTerms(21);
        } else {
            _freezePanel(pk.guild, members, amanahHashes, pk.amanahHash);
        }
        // both sides' money, each from its own fund, in this one transaction (s2)
        _pullFrom(1, c.deposit + c.reserve + (o.servingRowBy == 0 ? 2 : 1) * c.lf);
        _pullFrom(0, o.bond + (o.servingRowBy == 1 ? c.lf : 0));
        (deposit, depositTarget, reserve) = (c.deposit, c.deposit, c.reserve);
        (bond, bondTarget) = (o.bond, o.bond);
        (rowPaying, rowServing, _lf) = (c.lf, c.lf, c.lf);
        _phase = 1;
        emit Opened(c.id, o.servingKey, t.payingKey, t.pick, o.termsHash);
        if (pk.judge != address(0)) _openStanding(pk.judge);
        else _armDraw();
    }

    /// The contract's terms and the picked quote, frozen.
    function _store(ContractTerms calldata t, MiknahVerifier.Checked memory c) internal {
        Offer calldata o = t.offer;
        Candidate calldata pk = o.candidates[t.pick];
        _logic = LOGIC;
        (servingKey, payingKey) = (o.servingKey, t.payingKey);
        (servingPayout, servingFund, payingFund) = (o.servingPayout, o.servingFund, t.payingFund);
        (_token, guild) = (o.token, pk.guild);
        (period, dueOffset, inAdvance, servingRowBy) = (o.period, o.dueOffset, o.inAdvance, o.servingRowBy);
        (responseWindow, followUpWindow) = (o.responseWindow, o.followUpWindow);
        (_termsHash, _amanahHash, _quoteHash, caseId) = (o.termsHash, pk.amanahHash, pk.quoteHash, c.id);
        for (uint256 i = 0; i < o.claimTypes.length; i++) {
            ClaimType calldata ct = o.claimTypes[i];
            TypeRec storage r = _types.push();
            (r.claimant, r.claimWindow, r.noJudgeRung, r.classHash) = (ct.claimant, ct.claimWindow, ct.noJudgeRung, ct.classHash);
            for (uint256 j = 0; j < ct.ladder.length; j++) {
                r.ladder.push(ct.ladder[j]);
            }
        }
        uint256[14] memory q = c.q;
        (premiumBps, feeBps) = (uint16(q[1]), uint16(q[7]));
        (rulingWindow, offerWindow, autoAccept) = (uint32(q[11]), uint32(q[12]), q[13] == 1);
        (feeFixed, feeMin, feeMax, _cap) = (c.feeFixed, c.feeMin, c.feeMax, c.cap);
        (headHash, dues, notice) = (o.termsHash, o.fee, o.notice);
        _steps.push(Step({from: 0, dues: o.fee}));
        if (q[2] != 0) emit Priced(address(uint160(q[2])), c.feeFixed, c.feeMin, c.feeMax, c.cap, c.priceToken, c.priceUnit, c.rateAt);
    }

    // ------------------------------------------------------------------
    // s1, s2, s2a: the logic's registries and the one path money comes in by (on the logic alone)
    // ------------------------------------------------------------------

    /// s2: the one path by which the standard moves a side's money into an instance. Accepted on the logic
    /// alone, only from an account whose `init` passed the gate (`take` recorded it, s1), and the receiver is
    /// that caller and never another address: `transferFrom(fund, instance, amount)` under `fund`'s allowance
    /// to the logic. `init` wrote the keys, the funds and the token that instance pulls with from terms both
    /// sides consented to, each fund tested as the side's key or an address bound to it here, and a fund
    /// written as the side's own key is read at that key's current key (s2a); the instance pulls only under
    /// that side's consent to the act (s2).
    function pull(address key, address fund, address token_, uint256 amount) external nonReentrant {
        _onLogic();
        if (!_opened[msg.sender]) revert NotInstance();
        (bool ok, bytes memory ret) = token_.call(abi.encodeWithSelector(IERC20.transferFrom.selector, fund, msg.sender, amount));
        if (!ok || !(ret.length == 0 || (ret.length == 32 && abi.decode(ret, (uint256)) == 1))) revert TransferFailed();
        emit Pulled(key, fund, token_, msg.sender, amount);
    }

    /// s2: the sender binds itself as a fund of `key`, on the logic alone; only ever set, never cleared (a fund
    /// withdraws by setting its allowance to zero).
    function acceptFunding(address key) external {
        _onLogic();
        _funds[key][msg.sender] = true;
        emit FundBound(key, msg.sender);
    }

    function funds(address key, address fund) external view returns (bool) {
        return _funds[key][fund];
    }

    /// s1, s5: an instance passing `init`'s gate marks the offer it opens under, and the logic records the
    /// instance; a second contract under one offer is refused, whatever its pick and whoever its paying side.
    /// On the logic alone. The caller runs this standard's proxy code, so that it calls here from `init` alone,
    /// after the verifier's proof of its address under the terms it was handed and after both consents; and it
    /// stands at the address the public deployer gives the proxy's creation code under `salt`, its
    /// `contractId`. A code hash alone would not tell an instance (other creation code leaves the same runtime
    /// code over storage of its own writing), and an address under a salt of the caller's choosing alone would
    /// hold only as far as addresses do not collide. What a collision still reaches is one contract: whoever
    /// held the address of terms both sides consented to before the instance did can have left there what the
    /// address carries into that contract, against its two sides and its judges and nobody else (standard s1).
    function take(bytes32 salt, bytes32 offerHash) external {
        _onLogic();
        if (msg.sender.codehash != PROXY_CODEHASH || msg.sender != _create2(salt, PROXY_INITCODE_HASH)) revert NotInstance();
        if (_taken[offerHash]) revert OfferTaken();
        _taken[offerHash] = true;
        _opened[msg.sender] = true;
    }

    /// s1: whether `account` is an instance whose `init` has passed the gate.
    function opened(address account) external view returns (bool) {
        return _opened[account];
    }

    function taken(bytes32 offerHash) external view returns (bool) {
        return _taken[offerHash];
    }

    /// s2a: `party`'s current key records a digest under `party`; no removal. On the logic alone.
    function consent(address party, bytes32 digest) external {
        _onLogic();
        if (msg.sender != _cur(party)) revert NotCurrent();
        _consented[party][digest] = true;
        emit Consented(party, digest);
    }

    function consented(address who, bytes32 digest) external view returns (bool) {
        return _consented[who][digest];
    }

    function _onLogic() internal view {
        if (address(this) != LOGIC) revert NotRegistry();
    }

    /// Parties' money held for an address, by token (s2).
    function owed(address who, address token_) external view returns (uint256) {
        return _owed[who][token_];
    }

    // ------------------------------------------------------------------
    // s4: the guild track
    // ------------------------------------------------------------------

    /// The guild's root and panel, read and checked on the verifier, then frozen here for the contract's life.
    function _freezePanel(address g, address[] calldata members, bytes32[] calldata words, bytes32 word) internal {
        bytes memory ret = _verify(
            abi.encodeWithSelector(
                MiknahVerifier.panel.selector,
                g,
                [PROXY_CODEHASH, PANEL_INITCODE_HASH, PANEL_CODEHASH],
                members,
                words,
                word,
                servingKey,
                payingKey
            )
        );
        uint256[] memory eligible;
        (_root, panelIndex, panelHash, _router, _routerHash, panelSize, eligible) =
            abi.decode(ret, (address, uint256, bytes32, address, bytes32, uint256, uint256[]));
        for (uint256 i = 0; i < eligible.length; i++) {
            _eligible.push(eligible[i]);
            _drawn.push(0);
        }
        emit PanelFrozen(g, _root, panelIndex, panelHash, _router);
    }

    /// Anyone, with the frozen panel (s4): the draw of the next standing seat from the armed block's hash, from
    /// the block after the arming on. Where the chain no longer serves that hash nobody was drawn and the pool
    /// is unchanged: while activating the contract is void, after activation the draw is armed again. A draw
    /// that finds no member, by exhaustion or by the router's failure, voids an activating contract and leaves a
    /// live one with no judge (s6).
    function redraw(address[] calldata members, bytes32[] calldata amanahHashes) external nonReentrant {
        if (!pendingDraw) revert NotPendingDraw();
        bool activating = _phase == 1;
        // while activating, the block after the arming may always draw; past the deadline only `advance` acts
        if (activating && block.timestamp > drawDeadline && block.number > drawBlock + 1) revert NotPendingDraw();
        bytes32 seed = blockhash(drawBlock);
        // the verifier tests the panel against the frozen hash and the block (PanelMismatch, then DrawPending), and
        // answers the member the draw seats where no router is named, or the router's calldata where one is
        (address m, uint256 place, bytes memory data) = abi.decode(
            _verify(
                abi.encodeWithSelector(
                    MiknahVerifier.draw.selector,
                    [
                        uint256(caseId),
                        _seats.length,
                        uint256(_termsHash),
                        uint256(uint160(_token)),
                        deposit + bond,
                        uint256(seed),
                        uint256(panelHash),
                        block.number > drawBlock ? 1 : 0,
                        uint256(uint160(_router))
                    ],
                    _parties(),
                    members,
                    amanahHashes,
                    _router == address(0) ? new address[](0) : _seated(),
                    _eligible,
                    _drawn
                )
            ),
            (address, uint256, bytes)
        );
        if (seed == bytes32(0)) {
            // the seed is lost: nobody was drawn
            if (activating) {
                _void();
            } else {
                _armDraw();
            }
            return;
        }
        pendingDraw = false;
        if (data.length != 0) (m, place) = _route(members, data);
        if (m != address(0)) {
            _drawn[place >> 8] |= 1 << (place & 255);
            _openStanding(m);
        } else if (activating) {
            _void();
        } else {
            _lost();
        }
    }

    /// s4, venue/1 s4: the router's draw, by `staticcall` with exactly ROUTE_GAS; the whole call reverts where the
    /// gas left cannot give it that much; zero where the code hash differs from the frozen one, the call fails or
    /// answers other than one word, or the index lies outside `members` or names a place outside the pool or drawn already.
    function _route(address[] calldata members, bytes memory data) internal view returns (address, uint256) {
        address router = _router;
        if (router.codehash != _routerHash) return (address(0), 0);
        uint256 g = ROUTE_GAS;
        if (gasleft() <= g + g / 63 + 20_000) revert RouterGas();
        bool ok;
        uint256 size;
        uint256 index;
        assembly ("memory-safe") {
            ok := staticcall(g, router, add(data, 0x20), mload(data), 0, 0)
            size := returndatasize()
            if and(ok, eq(size, 32)) {
                returndatacopy(0, 0, 32)
                index := mload(0)
            }
        }
        if (!ok || size != 32 || index >= members.length) return (address(0), 0);
        // the member's first place in the panel carries its two bits: of the pool (nonzero, under no party's record), and
        // drawn already
        uint256 place = abi.decode(_verify(abi.encodeWithSelector(MiknahVerifier.placeOf.selector, members, index)), (uint256));
        uint256 bit = 1 << (place & 255);
        if (_eligible[place >> 8] & bit == 0 || _drawn[place >> 8] & bit != 0) return (address(0), 0);
        return (members[index], place);
    }

    function _parties() internal view returns (address[5] memory p) {
        (p[0], p[1], p[2], p[3], p[4]) = (servingKey, payingKey, servingPayout, servingFund, payingFund);
    }

    // ------------------------------------------------------------------
    // venue/1 case face
    // ------------------------------------------------------------------

    function seatOf(bytes32 id, uint64 seat) external view returns (Seat memory s) {
        SeatRec storage r = _seatChecked(id, seat);
        s.judge = r.judge;
        s.amanahHash = _amanahHash;
        s.quoteHash = _quoteHash;
        s.windowStart = r.windowStart;
        s.windowEnd = r.windowEnd;
        s.accepted = r.accepted;
        s.state = r.state;
        s.token = _token;
        s.standbyCredited = r.standbyCredited;
        s.rulingCredited = r.rulingCredited;
        if (r.claim == 0) {
            // a standing seat: the relationship's own document, no ladder yet (venue/1 s2.3)
            s.termsHash = _termsHash;
            s.amount = deposit + bond;
        } else {
            Claim storage c = _claims[r.claim - 1];
            TypeRec storage t = _types[c.ctype];
            s.termsHash = t.classHash;
            s.rungs = uint64(t.ladder.length);
            s.rungMax = c.rung;
            s.amount = c.demand;
        }
        address[5] memory p = _parties();
        s.parties = new address[](5);
        for (uint256 i = 0; i < 5; i++) {
            s.parties[i] = p[i];
        }
    }

    function quoteType() external pure returns (string memory) {
        return QUOTE_TYPE;
    }

    function extraType() external pure returns (string memory) {
        return "";
    }

    /// s9: the serving role is servingKey, servingPayout and servingFund; the paying role payingKey and payingFund.
    function partyRoles() external pure returns (string memory) {
        return "serving,paying";
    }

    function successionBook() external pure returns (address) {
        return SUCCESSION_BOOK;
    }

    function routeGas() external pure returns (uint64) {
        return ROUTE_GAS;
    }

    // rulings, resignations, the seats' clocks, the two outcome views and `sweep` run in the bench module (s1),
    // on this instance's storage; the six members below hand their calldata on unchanged

    function rule(bytes32, uint64, bytes32, uint64, bytes calldata, bytes calldata) external {
        _delegate(BENCH, BENCH_CODEHASH);
    }

    function resign(bytes32, uint64, bytes32, bytes calldata) external {
        _delegate(BENCH, BENCH_CODEHASH);
    }

    function advance(bytes32, uint64) external {
        _delegate(BENCH, BENCH_CODEHASH);
    }

    function sweep(address, address) external {
        _delegate(BENCH, BENCH_CODEHASH);
    }

    function outcomeOf(bytes32, uint64, uint64, bytes calldata) external view returns (Outcome memory) {
        _viewBench();
    }

    function advanceOf(bytes32, uint64) external view returns (Outcome memory) {
        _viewBench();
    }

    /// A view of the bench module: a static call to this instance carrying VIEW_TAG before the calldata, which
    /// the fallback hands to the module; the answer is returned as it came.
    function _viewBench() internal view {
        (bool ok, bytes memory ret) = address(this).staticcall(abi.encodePacked(VIEW_TAG, msg.data));
        assembly ("memory-safe") {
            if iszero(ok) { revert(add(ret, 32), mload(ret)) }
            return(add(ret, 32), mload(ret))
        }
    }

    /// venue/1 s2.7: the judge's word on an open offer of a standing seat, from the seated judge's current key.
    function accept(bytes32 id, uint64 seat) external nonReentrant {
        SeatRec storage s = _seatChecked(id, seat);
        _direct(s);
        if (s.state != 0 || s.accepted != 0) revert NotOpen();
        if (block.timestamp > s.windowEnd) revert WindowClosed();
        _beforeStanding();
        s.accepted = uint64(block.timestamp);
        (s.windowStart, s.windowEnd) = (0, 0);
        _standingAccepted();
    }

    /// venue/1 s2.8: any address, from the contract's activation until it ends.
    function commit(bytes32 id, bytes32 manifest) external {
        if (id != caseId || _phase == 0 || _phase == 3) revert NotOpen();
        emit Committed(id, msg.sender, manifest);
    }

    // ------------------------------------------------------------------
    // venue/1 economic face
    // ------------------------------------------------------------------

    /// venue/1 s3: from `judge`'s current key, once, any nonzero address.
    function setPayout(address judge, address payout) external {
        if (address(this) == LOGIC) revert NotInstance();
        if (msg.sender != _cur(judge)) revert NotCurrent();
        if (_payoutOf[judge] != address(0)) revert PayoutSet();
        if (payout == address(0)) revert ZeroPayout();
        _payoutOf[judge] = payout;
    }

    /// venue/1 s3: from `judge`'s current key; registers `payout` first where none is and it is nonzero.
    function withdraw(address token_, address judge, address payout) external nonReentrant {
        if (address(this) == LOGIC) revert NotInstance();
        if (msg.sender != _cur(judge)) revert NotCurrent();
        address p = _payoutOf[judge];
        if (p == address(0)) {
            p = payout;
            _payoutOf[judge] = payout;
        } else if (payout != address(0) && payout != p) {
            revert PayoutSet();
        }
        if (p == address(0)) revert NoPayout();
        uint256 c = _claimable[judge][token_];
        if (c != 0) {
            _claimable[judge][token_] = 0;
            uint256 sent = _transfer(token_, p, c, 0);
            uint256 d = sent < c ? sent : c;
            if (d == 0) revert TransferFailed();
            _claimable[judge][token_] = c - d;
            unpaid -= d;
            emit Swept(judge, token_, d);
        }
    }

    function accountOf(address who, address token_) external view returns (address payout, uint256 claimable) {
        return (_payoutOf[who], _claimable[who][token_]);
    }

    /// venue/1 s4: the panel face lives on the chain's panel book (s4).
    function engage(bytes32, address[] calldata, bytes32[] calldata, bytes32, uint64, address) external pure {
        revert NoPanelFace();
    }

    /// The chain's panel book (s4), and the term module (s1).
    function panelBook() external pure returns (address) {
        return _create2(keccak256("miknah/1/panel"), PANEL_INITCODE_HASH);
    }

    function modules() external view returns (address term, address bench) {
        return (TERM, BENCH);
    }

    // ------------------------------------------------------------------
    // the two modules (s1)
    // ------------------------------------------------------------------

    /// Runs this call's calldata, from `skip` on, in a module designated by code, by `delegatecall` on this
    /// instance's storage, and returns or reverts as the module does.
    function _delegate(address module, bytes32 codeHash) internal {
        _delegateFrom(module, codeHash, 0);
    }

    function _delegateFrom(address module, bytes32 codeHash, uint256 skip) internal {
        if (module.codehash != codeHash) revert ModuleMissing();
        assembly {
            let size := sub(calldatasize(), skip)
            calldatacopy(0, skip, size)
            let ok := delegatecall(gas(), module, 0, size, 0, 0)
            returndatacopy(0, 0, returndatasize())
            if iszero(ok) { revert(0, returndatasize()) }
            return(0, returndatasize())
        }
    }

    /// Every call that names no member of this contract: a view of the bench module by this contract's own
    /// static call (VIEW_TAG before its calldata); otherwise the term module, and, where the term module knows no
    /// such member and so reverts with nothing, the bench module, which holds the views (s12). A call neither
    /// knows reverts there.
    fallback() external {
        if (msg.data.length >= 4 && bytes4(msg.data[0:4]) == VIEW_TAG) _delegateFrom(BENCH, BENCH_CODEHASH, 4);
        address term_ = TERM;
        if (term_.codehash != TERM_CODEHASH) revert ModuleMissing();
        assembly {
            calldatacopy(0, 0, calldatasize())
            let ok := delegatecall(gas(), term_, 0, calldatasize(), 0, 0)
            if or(ok, returndatasize()) {
                returndatacopy(0, 0, returndatasize())
                if iszero(ok) { revert(0, returndatasize()) }
                return(0, returndatasize())
            }
        }
        _delegate(BENCH, BENCH_CODEHASH);
    }
}
