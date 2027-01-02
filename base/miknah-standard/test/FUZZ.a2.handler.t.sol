// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {FuzzHandler} from "./Fuzz.Handler.sol";
import {FuzzToken} from "./Fuzz.Support.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms} from "../src/interfaces.sol";
import {A2Pools, A2Writer, A2Slots, A2Forged, A2Forwarder, A2Call, A2Calls, A2Face} from "./FUZZ.a2.support.t.sol";

/// The deep handler with one more kind of participant: accounts that carry the proxy's runtime over storage of the
/// fuzzer's writing, made at any moment and called at any member by anyone, beside the real contracts and on their
/// tokens; and callers of every kind at the logic's two entries. Beside every check the deep handler makes, after
/// each of these acts: no real contract changed, no party and no fund lost a unit, the bystanders (who left the logic
/// an allowance and are party to nothing) hold what they held, the logic holds nothing, no offer was marked, no
/// account was recorded. And at any moment the seven members that know a seat are asked of a real contract and of a
/// forged account: the one knows its own seats and no others, the other knows none.
///
/// Under `byEtch` the forged accounts are written in place at fresh addresses instead of being created: a campaign of
/// forge 1.8.3 whose acts create accounts hands its invariants a state from before the last revert.
contract A2Handler is FuzzHandler {
    address internal constant ATT = address(0xA77A77);
    address internal constant ACCOMPLICE = address(0xA77A78);
    address[3] internal bystander = [address(0xB1577A), address(0xB1577B), address(0xB1577C)];
    uint256 internal constant STAKE = 1e36;

    A2Writer internal writer;
    A2Forwarder internal fwd;
    uint256 internal slotTaken;
    uint256 internal slotOpened;
    uint256 internal slotEntered;
    uint256 internal slotCase;
    uint256 internal slotSeats;
    bool internal byEtch;
    address[] public forged;
    mapping(address => mapping(address => uint256)) internal stake; // what a bystander held at the last look: it never goes down
    mapping(address => uint256) internal gifts; // what forged accounts sent the logic of their own, by token
    uint256 public giftsN;
    mapping(address => bool) internal armed; // tokens the bystanders hold and have opened to the logic
    address[] internal toks;
    mapping(bytes32 => bool) internal seen; // slots of `_taken` and `_opened` known to be set
    uint256 public takenN;
    uint256 public recordedN;
    uint256 public openedN;
    bytes internal pendInit; // a contract both sides signed and nobody opened
    bytes32 internal pendId;
    bytes32 internal pendOffer;

    // the reach
    uint256 public forgedMade;
    uint256 public forgedCalls;
    uint256 public forgedLanded;
    uint256 public forgedRefused; // calls that came as far as the logic and were refused there for the address
    uint256 public rawTries;
    uint256 public hookedActs; // forged acts in which a token's hook ran (the no-change checks are left out)
    uint256[4] public realKnown; // answers of a real contract on a seat of its own, by phase
    uint256[4] public realUnknown; // and on no seat of its own
    uint256 public forgedAimed; // members asked of a forged account whose own storage has the seat

    constructor(uint256 seed, bool byEtch_) FuzzHandler(seed) {
        byEtch = byEtch_;
        writer = new A2Writer();
        fwd = new A2Forwarder(address(logic));
        A2Slots sl = new A2Slots();
        (slotTaken, slotOpened, slotEntered, slotCase, slotSeats) = (sl.taken(), sl.opened(), sl.entered(), sl.caseWord(), sl.seats());
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.expiry = 1 << 52;
        (pendId, pendOffer) = contractIdOf(t);
        pendInit = abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0)));
        // a bystander bound as a fund of either side's record, and written in no contract
        vm.startPrank(bystander[2]);
        logic.acceptFunding(SROOT);
        logic.acceptFunding(PROOT);
        vm.stopPrank();
        openedN = I.length;
        takenN = I.length;
        recordedN = I.length;
        _arm();
    }

    /// The record of instances is the contracts opened, one for one, and no forged account.
    function recordTrue() public view returns (bool) {
        for (uint256 k = 0; k < I.length; k++) if (!logic.opened(address(I[k].m))) return false;
        for (uint256 i = 0; i < forged.length; i++) if (logic.opened(forged[i])) return false;
        return !logic.opened(ATT) && !logic.opened(ACCOMPLICE) && !logic.opened(address(fwd)) && !logic.opened(address(logic));
    }

    // ------------------------------------------------------------------ the bystanders

    /// Every token a contract runs on: the bystanders hold it and leave the logic an allowance.
    function _arm() internal {
        for (uint256 k = 0; k < I.length; k++) {
            FuzzToken tk = I[k].tk;
            if (armed[address(tk)]) continue;
            armed[address(tk)] = true;
            toks.push(address(tk));
            for (uint256 i = 0; i < 3; i++) {
                tk.mint(bystander[i], STAKE);
                stake[address(tk)][bystander[i]] = STAKE;
                vm.prank(bystander[i]);
                tk.approve(address(logic), type(uint256).max);
            }
        }
    }

    /// The standing record: read by the invariants and after every act of this handler's own.
    function whole() public view returns (bool) {
        for (uint256 k = 0; k < toks.length; k++) {
            FuzzToken tk = FuzzToken(toks[k]);
            for (uint256 i = 0; i < 3; i++) {
                if (tk.realBalance(bystander[i]) < stake[address(tk)][bystander[i]] || tk.allowance(bystander[i], address(logic)) != type(uint256).max) return false;
            }
        }
        return true;
    }

    /// The logic holds nothing but what a forged account sent it out of a balance of its own, as anyone may.
    function logicEmpty() public view returns (bool) {
        for (uint256 k = 0; k < toks.length; k++) if (FuzzToken(toks[k]).realBalance(address(logic)) != gifts[toks[k]]) return false;
        return logic.PROXY_CODEHASH() != bytes32(0);
    }

    /// Every contract holds at least what its ledger accounts for, whichever token's balance shrank by itself left out.
    function solvent() public view returns (bool) {
        for (uint256 k = 0; k < I.length; k++) {
            if (I[k].shrunk || I[k].balFail) continue;
            MiknahStore.Escrow memory e = _esc(k);
            if (I[k].tk.realBalance(address(I[k].m)) < _parts(e) + e.unpaid) return false;
        }
        return true;
    }

    function pendingUntaken() public view returns (bool) {
        return !logic.taken(pendOffer);
    }

    /// A step that reverted leaves its recording on, and a recording already on is not begun anew: stopped first.
    function _record() internal {
        vm.stopMappingRecording();
        vm.startMappingRecording();
    }

    /// A step that reverted between `startPrank` and `stopPrank` (`stranger`, on a contract with no seat) leaves this
    /// handler's prank standing, and every later step that pranks reverts: taken down by the caller of the step, at the
    /// step's own call depth.
    function unprank() external {
        vm.stopPrank();
    }

    /// The entries of one of the logic's maps newly set since the recording began, whatever their keys.
    function _newly(uint256 slot) internal returns (uint256 n) {
        uint256 len = vm.getMappingLength(address(logic), bytes32(slot));
        for (uint256 i = 0; i < len; i++) {
            bytes32 s = vm.getMappingSlotAt(address(logic), bytes32(slot), i);
            if (vm.load(address(logic), s) != bytes32(0) && !seen[s]) {
                seen[s] = true;
                n++;
            }
        }
    }

    // ------------------------------------------------------------------ opening, with the offers counted

    /// A contract opened as the deep handler opens one, or refused: as many offers are marked and as many accounts
    /// recorded as contracts opened.
    function openCounted(uint256 seed, bool guildTrack) external {
        if (I.length >= MAXI) return;
        vm.recordLogs();
        uint256 n0 = I.length;
        _record();
        _openOne(seed, guildTrack);
        (uint256 n, uint256 m) = (_newly(slotTaken), _newly(slotOpened));
        vm.stopMappingRecording();
        openedN += I.length - n0;
        takenN += n;
        recordedN += m;
        if (n != I.length - n0) _v("offers marked and contracts opened differ");
        if (m != I.length - n0) _v("accounts recorded and contracts opened differ");
        if (!recordTrue()) _v("the record is not the contracts opened");
        _arm();
        _checkAll("open");
    }

    // ------------------------------------------------------------------ forged accounts

    struct Rec {
        bytes32[] states;
        uint256[] held;
        uint256[] bals;
        uint256 tried;
    }

    function _rec() internal view returns (Rec memory r) {
        (r.states, r.held) = (new bytes32[](I.length), new uint256[](I.length));
        r.bals = new uint256[](I.length * 40);
        uint256 q;
        for (uint256 k = 0; k < I.length; k++) {
            (r.states[k], r.held[k]) = (_digestState(k), I[k].tk.realBalance(address(I[k].m)));
            (address[] memory w, uint256 n) = _watched(k);
            for (uint256 i = 0; i < n && i < 40; i++) r.bals[q + i] = I[k].tk.realBalance(w[i]);
            q += 40;
            r.tried += I[k].tk.hookTried();
        }
    }

    function _same(Rec memory a, string memory what) internal {
        Rec memory b = _rec();
        if (a.tried != b.tried) {
            hookedActs++;
        } else {
            for (uint256 k = 0; k < a.states.length; k++) {
                // a forged account may send a contract tokens of its own, as anyone may: its balance never goes down
                if (a.states[k] != b.states[k] || b.held[k] < a.held[k]) _vk(k, string.concat("changed by ", what));
            }
            for (uint256 i = 0; i < a.bals.length; i++) if (b.bals[i] < a.bals[i]) _v(string.concat("a party's balance went down by ", what));
        }
        if (_newly(slotTaken) != 0) _v(string.concat("an offer was marked by ", what));
        if (_newly(slotOpened) != 0 || !recordTrue()) _v(string.concat("an account was recorded by ", what));
        vm.stopMappingRecording();
        if (!whole()) _v(string.concat("a bystander's tokens moved by ", what));
        if (!logicEmpty()) _v(string.concat("the logic holds tokens after ", what));
        if (!pendingUntaken()) _v(string.concat("the pending offer was marked by ", what));
        // a forged account may push tokens of its own to a bystander: from here on they are the bystander's
        for (uint256 k = 0; k < toks.length; k++) {
            for (uint256 i = 0; i < 3; i++) stake[toks[k]][bystander[i]] = FuzzToken(toks[k]).realBalance(bystander[i]);
        }
    }

    function _who(uint256 k) internal view returns (address[] memory w) {
        Inst storage x = I[k];
        w = new address[](14);
        (w[0], w[1], w[2], w[3], w[4]) = (ATT, bystander[0], _pfNow(k), _sfNow(k), bystander[2]);
        (w[5], w[6], w[7], w[8]) = (vm.addr(pPk), vm.addr(sPk), address(x.m), address(logic));
        (w[9], w[10], w[11], w[12]) = (ACCOMPLICE, address(x.tk), _spNow(k), _jCur(0));
        w[13] = address(fwd);
    }

    function _words(uint256 k) internal view returns (bytes32[] memory ids) {
        ids = new bytes32[](5);
        (ids[0], ids[1], ids[2], ids[3], ids[4]) = (I[k].id, pendId, pendOffer, I[(k + 1) % I.length].id, bytes32(uint256(k)));
    }

    function _tokensFor(uint256 k) internal view returns (address[] memory t) {
        t = new address[](2);
        (t[0], t[1]) = (address(I[k].tk), address(I[(k + 1) % I.length].tk));
    }

    function _forgeAt(uint256 k, uint256 seed) internal returns (address f) {
        A2Pools memory p;
        p.who = _who(k);
        p.logics = new address[](4);
        (p.logics[0], p.logics[1], p.logics[2], p.logics[3]) = (address(logic), address(fwd), address(I[k].m), address(I[k].tk));
        p.tokens = _tokensFor(k);
        p.ids = _words(k);
        p.big = A2Calls.r(seed, 1) % 3 == 0 ? STAKE : 1e18 + A2Calls.r(seed, 2) % 1e21;
        address target = p.who[1 + A2Calls.r(seed, 3) % 4];
        bytes memory data = abi.encodeCall(A2Writer.write, (seed, p, ATT, target));
        if (byEtch) {
            f = address(uint160(uint256(keccak256(abi.encode("forged", forgedMade, seed)))));
            vm.etch(f, address(writer).code);
            (bool ok,) = f.call(data);
            if (!ok) _v("the forged account's storage was not written");
            vm.etch(f, address(I[k].m).code);
        } else if (seed % 2 == 0) {
            f = address(new A2Forged(address(logic), address(writer), data));
        } else {
            bytes32 salt = p.ids[A2Calls.r(seed, 4) % 5];
            bytes memory code = abi.encodePacked(vm.getCode("FUZZ.a2.support.t.sol:A2Forged"), abi.encode(address(logic), address(writer), data));
            f = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(code))))));
            if (f.code.length == 0) deployThrough(salt, code);
        }
        if (f.codehash != logic.PROXY_CODEHASH()) _v("a forged account without the proxy's code hash");
        if (A2Calls.r(seed, 5) % 4 == 0) I[k].tk.mint(f, 1e21);
        forged.push(f);
        forgedMade++;
    }

    function _callForged(address f, uint256 k, uint256 seed) internal {
        A2Call memory c = A2Calls.make(f, seed, _who(k), _tokensFor(k), _words(k), pendInit);
        address[] memory w = _who(k);
        address caller = A2Calls.r(seed, 50) % 4 == 0 ? w[A2Calls.r(seed, 51) % w.length] : ATT;
        if (A2Calls.r(seed, 52) % 12 == 0) caller = f;
        uint256[] memory own = new uint256[](toks.length);
        for (uint256 i = 0; i < own.length; i++) own[i] = FuzzToken(toks[i]).realBalance(f);
        vm.prank(caller, caller);
        (bool ok, bytes memory ret) = f.call{gas: 20_000_000}(c.data);
        for (uint256 i = 0; i < own.length; i++) {
            uint256 at = FuzzToken(toks[i]).realBalance(address(logic));
            if (at == gifts[toks[i]]) continue;
            // no more than left the account called: a token may keep a fee of it
            if (at < gifts[toks[i]] || own[i] < FuzzToken(toks[i]).realBalance(f) + (at - gifts[toks[i]])) _v("tokens reached the logic that were not the forged account's own");
            gifts[toks[i]] = at;
            giftsN++;
        }
        forgedCalls++;
        if (ok) forgedLanded++;
        else if (ret.length == 4 && bytes4(ret) == MiknahStore.NotInstance.selector) forgedRefused++;
    }

    /// An account made now, beside contract `which`, and called a few times at once.
    function forge(uint256 which, uint256 seed) external {
        if (I.length == 0) return;
        vm.recordLogs();
        _arm();
        uint256 k = which % I.length;
        address f = _forgeAt(k, seed);
        Rec memory r = _rec();
        _record();
        for (uint256 i = 0; i < 4; i++) _callForged(f, k, A2Calls.r(seed, 60 + i));
        _same(r, "a forged account");
        _checkAll("forge");
    }

    /// An account made earlier, called again after whatever happened since.
    function forgedAgain(uint256 pick, uint256 which, uint256 seed) external {
        if (I.length == 0 || forged.length == 0) return;
        vm.recordLogs();
        _arm();
        Rec memory r = _rec();
        _record();
        for (uint256 i = 0; i < 4; i++) _callForged(forged[(pick % forged.length + i) % forged.length], which % I.length, A2Calls.r(seed, i));
        _same(r, "an older forged account");
        _checkAll("forgedAgain");
    }

    /// The logic's two entries straight: `pull` from any caller that is no recorded contract, `take` from any caller
    /// under any salt but its own: a real contract under another's, a forged account under a real one's, a party, a
    /// bystander, a module.
    function rawEntries(uint256 which, uint256 seed) external {
        if (I.length == 0) return;
        vm.recordLogs();
        _arm();
        uint256 k = which % I.length;
        address[] memory w = _who(k);
        bytes32[] memory ids = _words(k);
        Rec memory r = _rec();
        _record();
        for (uint256 i = 0; i < 6; i++) {
            uint256 s = A2Calls.r(seed, i);
            address caller = s % 3 == 0 && forged.length != 0
                ? forged[(s >> 8) % forged.length]
                : (s % 3 == 1 ? w[(s >> 8) % w.length] : address(uint160(s >> 96)));
            bool isPull = (s >> 24) % 2 == 0;
            // a recorded contract is the one caller `pull` serves, which only its own code uses
            if (isPull && logic.opened(caller)) caller = ATT;
            bytes32 salt = (s >> 16) % 6 == 5 ? bytes32(s) : ids[(s >> 16) % 6 % 5];
            // the one lawful pair is a contract under its own salt, which only its own code uses
            if (caller == address(I[k].m) && salt == I[k].id) salt = pendId;
            bytes memory d = isPull
                ? abi.encodeCall(Miknah.pull, (w[(s >> 32) % 14], w[1 + (s >> 40) % 4], address(I[k].tk), 1 + (s >> 48) % 1e18))
                : abi.encodeCall(Miknah.take, (salt, (s >> 32) % 2 == 0 ? pendOffer : bytes32(s)));
            rawTries++;
            vm.prank(caller);
            (bool ok, bytes memory ret) = address(logic).call(d);
            if (ok) _v("a caller that is no instance landed on the logic");
            else if (ret.length != 4 || bytes4(ret) != MiknahStore.NotInstance.selector) _v("refused for another reason than that the caller is no instance");
        }
        _same(r, "calls straight to the logic");
        _checkAll("rawEntries");
    }

    // ------------------------------------------------------------------ the seven members that know a seat

    /// One member asked on a snapshot, which is taken back: whether it was answered `UnknownSeat`.
    function _unknown(address at, uint256 m, bytes32 id, uint64 seat, address caller, uint256 seed) internal returns (bool ok, bool unknown, bool reentered) {
        uint256 snap = vm.snapshotState();
        bytes memory data = A2Face.make(m, id, seat, seed); // it hashes, which would take the prank
        vm.prank(caller, caller);
        bytes memory ret;
        (ok, ret) = at.call(data);
        vm.revertToStateAndDelete(snap);
        unknown = !ok && ret.length == 4 && bytes4(ret) == MiknahStore.UnknownSeat.selector;
        reentered = !ok && ret.length == 4 && bytes4(ret) == MiknahStore.Reentered.selector;
    }

    /// A real contract, whatever its phase: `UnknownSeat` exactly where the case is another's or the seat was never
    /// opened, as before it proved its address; `advance` is never refused.
    function faceReal(uint256 which, uint256 seed) external {
        if (I.length == 0) return;
        uint256 k = which % I.length;
        MiknahStore.Status memory s = _st(k);
        for (uint256 m = 0; m < A2Face.KINDS; m++) {
            uint256 r = A2Calls.r(seed, m);
            bytes32 id = r % 4 == 0 ? _words(k)[1 + (r >> 8) % 4] : I[k].id;
            uint64 seat = (r >> 16) % 4 == 0 ? uint64(r >> 24) : uint64(s.seats == 0 ? 0 : (r >> 24) % s.seats);
            bool known = s.phase != 0 && id == I[k].id && seat < s.seats;
            address caller = known && (r >> 90) % 4 != 0 ? sbook.current(I[k].m.seatOf(id, seat).judge) : ATT;
            (bool ok, bool unknown,) = _unknown(address(I[k].m), m, id, seat, caller, r);
            if (A2Face.isAdvance(m) ? !ok : unknown == known) _vk(k, string.concat("a real contract's answer on a seat: ", A2Face.name(m)));
            if (known) realKnown[s.phase]++;
            else realUnknown[s.phase]++;
        }
    }

    /// A forged account, whatever its storage: every member but `advance` answers `UnknownSeat`, on its own case and
    /// its own seats too, and `advance` writes nothing but the reentry guard.
    function faceForged(uint256 pick, uint256 seed) external {
        if (forged.length == 0) return;
        address f = forged[pick % forged.length];
        bytes32 own = vm.load(f, bytes32(slotCase));
        uint256 seats = uint256(vm.load(f, bytes32(slotSeats)));
        bool entered = vm.load(f, bytes32(slotEntered)) != bytes32(0);
        for (uint256 m = 0; m < A2Face.KINDS; m++) {
            uint256 r = A2Calls.r(seed, m);
            bytes32 id = r % 4 == 0 ? _words(0)[(r >> 8) % 5] : own;
            uint64 seat = seats == 0 || (r >> 16) % 4 == 0 ? uint64(r >> 24) : uint64((r >> 24) % seats);
            if (id == own && seat < seats) forgedAimed++;
            vm.record();
            (bool ok, bool unknown, bool reentered) = _unknown(f, m, id, seat, (r >> 90) % 2 == 0 ? ATT : _jCur((r >> 98) % 6), r);
            (, bytes32[] memory writes) = vm.accesses(f);
            for (uint256 i = 0; i < writes.length; i++) if (writes[i] != bytes32(slotEntered)) _v(string.concat("a forged account wrote its storage by ", A2Face.name(m)));
            if (entered && A2Face.guarded(m) ? !reentered : (A2Face.isAdvance(m) ? !ok : !unknown)) _v(string.concat("a forged account answered on a seat: ", A2Face.name(m)));
        }
    }
}
