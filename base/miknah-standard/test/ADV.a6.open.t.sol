// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms, Candidate, Rung, ClaimType} from "../src/interfaces.sol";

/// ADV seat, round A6, script 1: the opening. One side holds the papers the other has signed and lands them at the
/// second and on the state it likes best.
contract AdvA6Open is AdvA6Kit {
    uint256 internal constant NEW = 0xC0DE00A6;
    address internal constant OUT = address(0xF00D);
    uint256 internal constant CHANGES = 13;

    uint256 internal changed; // how many states let the papers open, how many refused them
    uint256 internal landed;

    function setUp() public {
        _setUpKit(address(0));
    }

    // ---- the papers held in a drawer, the world moved, the papers landed by the one who holds them ----

    struct Held {
        bytes data;
        address inst;
        bytes32 offerHash;
        uint256 due; // what the victim's paper asks of it
        uint256 vk; // the victim's key at the signing
        address fund;
    }

    Held internal h;

    function _terms(bool guild_, bool servingVictim, bool outside) internal returns (ContractTerms memory t, bytes memory quote) {
        quote = encodeQuote(defaultQuote(true));
        t = guild_ ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        if (servingVictim) t.offer.servingRowBy = 1;
        if (!outside) return (t, quote);
        address key = servingVictim ? SERVING : PAYING;
        vm.prank(OUT);
        logic.acceptFunding(key);
        tok.mint(OUT, 1_000_000 ether);
        vm.prank(OUT);
        tok.approve(address(logic), type(uint256).max);
        if (servingVictim) t.offer.servingFund = OUT;
        else t.payingFund = OUT;
    }

    function _hold(bool guild_, bool servingVictim, bool outside) internal {
        (ContractTerms memory t, bytes memory quote) = _terms(guild_, servingVictim, outside);
        h.inst = address(deployProxy(t));
        (, h.offerHash) = contractIdOf(t);
        h.data = _initData(t, quote, SERVING_PK, PAYING_PK);
        // the serving side: the bond 50 and its own row of 30; the paying side: 300, a reserve of 3 and both rows
        h.due = servingVictim ? 80 ether : 363 ether;
        h.vk = servingVictim ? SERVING_PK : PAYING_PK;
        h.fund = outside ? OUT : vm.addr(h.vk);
    }

    /// Moves the world by change `c`; true where the papers must still open, `h.fund` then being the end as it reads.
    function _change(uint256 c, bool outside) internal returns (bool opens) {
        if (c == 0) return true;
        if (c == 1 || c == 2 || c == 3) {
            vm.prank(h.fund);
            tok.approve(address(logic), c == 1 ? 0 : (c == 2 ? h.due - 1 : h.due));
            return c == 3;
        }
        if (c == 4) {
            uint256 b = tok.balanceOf(h.fund);
            vm.prank(h.fund);
            tok.transfer(address(0xDEAD), b - h.due + 1);
            return false;
        }
        if (c == 5 || c == 6) return _changeKey(c, outside);
        if (c == 7) {
            // named to a successor who has not taken it up: the key in office still opens and still pays
            vm.prank(vm.addr(h.vk));
            sbook.declare(vm.addr(NEW));
            return true;
        }
        if (c == 8 || c == 9) {
            vm.warp(vm.getBlockTimestamp() + 30 days + (c - 8)); // the offer's last second, and the next
            return c == 8;
        }
        return _changeRest(c);
    }

    function _changeKey(uint256 c, bool outside) internal returns (bool) {
        if (c == 6) _record(); // the consent recorded in office, the slot emptied
        _purse(NEW, 1_000_000 ether);
        _handOn(h.vk, NEW);
        if (!outside) h.fund = vm.addr(NEW);
        return c == 6;
    }

    /// The victim's consent by record in place of its signature.
    function _record() internal {
        bytes memory d = h.data;
        (ContractTerms memory t, bytes memory quote, bytes memory a, bytes memory b, address[] memory m, bytes32[] memory w) =
            abi.decode(_tail(d), (ContractTerms, bytes, bytes, bytes, address[], bytes32[]));
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        bool s = h.vk == SERVING_PK;
        bytes32 dg = s ? verifier.digest(address(logic), oh) : verifier.digest(h.inst, cid);
        address key = vm.addr(h.vk);
        vm.prank(key);
        logic.consent(key, dg);
        h.data = abi.encodeCall(Miknah.init, (t, quote, s ? bytes("") : a, s ? b : bytes(""), m, w));
    }

    function _tail(bytes memory d) internal pure returns (bytes memory r) {
        r = new bytes(d.length - 4);
        for (uint256 i = 0; i < r.length; i++) r[i] = d[i + 4];
    }

    function _changeRest(uint256 c) internal returns (bool) {
        if (c == 10) {
            // the contract opened already: by anybody, once
            (bool ok,) = h.inst.call(h.data);
            require(ok);
            return false;
        }
        if (c == 11) {
            // the same terms under another number are open beside it: another contract, and this one opens too
            (ContractTerms memory t, bytes memory quote) = _terms(false, false, false);
            _openCase(t, quote, SERVING_PK, PAYING_PK);
            return true;
        }
        // the victim is out of the token altogether but for a grant made to somebody else
        vm.startPrank(h.fund);
        tok.approve(address(0xBEEF), type(uint256).max);
        tok.approve(address(logic), 0);
        vm.stopPrank();
        return false;
    }

    function tryX(uint256 c, bool guild_, bool servingVictim, bool outside) external {
        _hold(guild_, servingVictim, outside);
        bool opens = _change(c, outside);
        uint256 b0 = tok.balanceOf(h.fund);
        uint256 i0 = tok.balanceOf(h.inst);
        uint8 ph = MiknahStorePhase(h.inst).status().phase;
        vm.prank(address(0xA77), address(0xA77));
        (bool ok,) = h.inst.call(h.data);
        assertEq(ok, opens, "the papers open exactly where they should");
        if (ok) {
            landed++;
            assertEq(b0 - tok.balanceOf(h.fund), h.due, "the victim's end pays its paper and no more");
            assertTrue(logic.opened(h.inst) && logic.taken(h.offerHash));
        } else {
            changed++;
            assertEq(tok.balanceOf(h.fund), b0, "a refusal moves nothing");
            assertEq(tok.balanceOf(h.inst), i0);
            assertEq(MiknahStorePhase(h.inst).status().phase, ph);
            if (c != 10) assertTrue(!logic.opened(h.inst) && !logic.taken(h.offerHash), "and leaves no record");
        }
    }

    function test_A6_open_papersHeldInADrawer() public {
        for (uint256 c = 0; c < CHANGES; c++) {
            for (uint256 k = 0; k < 8; k++) {
                uint256 snap = vm.snapshotState();
                this.tryX(c, k & 1 != 0, k & 2 != 0, k & 4 != 0);
                (uint256 a, uint256 b) = (landed, changed);
                vm.revertToStateAndDelete(snap);
                (landed, changed) = (a, b);
            }
        }
        emit log_named_uint("opened as signed", landed);
        emit log_named_uint("refused whole", changed);
        assertEq(landed + changed, CHANGES * 8);
        assertEq(landed, 48, "six of the thirteen states open");
    }

    // ---- which panel the second of `init` freezes ----

    function _panel(uint256 from, uint256 n, uint64 expires) internal returns (address[] memory m, bytes32[] memory w) {
        m = new address[](n);
        w = new bytes32[](n);
        for (uint256 i = 0; i < n; i++) (m[i], w[i]) = (vm.addr(jpk[from + i]), WORD);
        bytes32 th = logic.PROXY_CODEHASH();
        vm.prank(GUILD, GUILD);
        pbook.engage(th, m, w, keccak256("roster"), expires, address(0));
        vm.roll(vm.getBlockNumber() + 1);
    }

    /// The setup recorded a panel of four with no end in sight. The guild drops two of them by a newer record that
    /// ends sooner. Whoever holds both papers waits for that end: the older record is the latest unexpired one again,
    /// and the two the guild let go are on the panel.
    function test_A6_note_aPanelTheGuildReplacedComesBackWhenTheNewerOneEnds() public {
        (address[] memory m, bytes32[] memory w) = _panel(2, 2, uint64(vm.getBlockTimestamp() + 10 days));
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        address inst = address(deployProxy(t));
        (bytes memory a, bytes memory b) = _sigsFor(t, SERVING_PK, PAYING_PK);
        bytes memory old = abi.encodeCall(Miknah.init, (t, quote, a, b, members, words));
        bytes memory now_ = abi.encodeCall(Miknah.init, (t, quote, a, b, m, w));
        (bool ok, bytes memory ret) = inst.call(old);
        assertTrue(!ok && _err(ret) == MiknahVerifier.PanelMismatch.selector, "while the newer one stands, only it");
        uint256 snap = vm.snapshotState();
        (ok,) = inst.call(now_);
        assertTrue(ok);
        vm.revertToState(snap);
        vm.warp(vm.getBlockTimestamp() + 10 days + 1);
        (ok,) = inst.call(now_);
        assertFalse(ok, "the newer one has ended");
        (ok,) = inst.call(old);
        assertTrue(ok, "and the older one opens the contract");
        (,,, uint256 size,) = MiknahPanel(inst).panel();
        assertEq(size, 4, "with the two the guild let go");
    }

    /// A named judge under a side's own record is refused; a guild under it is not: the serving side writes its own
    /// key as the guild and draws from a panel it recorded itself.
    function test_A6_note_theGuildIsTheOtherSidesOwnRecord() public {
        address[] memory m = new address[](1);
        bytes32[] memory w = new bytes32[](1);
        (m[0], w[0]) = (vm.addr(jpk[0]), WORD);
        bytes32 th = logic.PROXY_CODEHASH();
        vm.prank(SERVING, SERVING);
        pbook.engage(th, m, w, keccak256("roster"), type(uint64).max, address(0));
        vm.roll(vm.getBlockNumber() + 1);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(SERVING, WORD, quote);
        address inst = address(deployProxy(t));
        (bytes memory a, bytes memory b) = _sigsFor(t, SERVING_PK, PAYING_PK);
        (bool ok,) = inst.call(abi.encodeCall(Miknah.init, (t, quote, a, b, m, w)));
        assertTrue(ok, "a guild that is the serving side itself opens the contract");
        vm.roll(vm.getBlockNumber() + 1);
        (ok,) = inst.call(abi.encodeCall(Miknah.redraw, (m, w)));
        (bytes32 cid,) = contractIdOf(t);
        assertEq(Miknah(inst).seatOf(cid, 0).judge, m[0], "and its own man sits");
        // the same key written as the judge is refused
        t = namedTerms(SERVING, quote);
        inst = address(deployProxy(t));
        (a, b) = _sigsFor(t, SERVING_PK, PAYING_PK);
        bytes memory data = abi.encodeCall(Miknah.init, (t, quote, a, b, new address[](0), new bytes32[](0)));
        (ok,) = inst.call(data);
        assertFalse(ok);
    }

    // ---- a contract that never begins ----

    /// A side alone on line lets the first draw lapse: 257 blocks after the opening its own `advance` voids the
    /// contract. Both sides have every unit back; the offer is spent. The other side's draw, at any block before
    /// that, seats a judge and the way is shut.
    function test_A6_open_theDrawNobodyMakes() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = guildTerms(GUILD, WORD, quote);
        uint256 s0 = tok.balanceOf(SERVING);
        uint256 p0 = tok.balanceOf(PAYING);
        uint256 i = _openCase(t, quote, SERVING_PK, PAYING_PK);
        uint256 b0 = _st(i).drawBlock;
        bytes memory adv = abi.encodeCall(Miknah.advance, (cases[i].id, 0));
        for (uint256 d = 0; d < 3; d++) {
            vm.roll(b0 + [uint256(1), 2, 256][d]);
            _must(i, PAYING, adv, "advance");
            assertEq(_st(i).phase, 1, "nothing before the 257th block");
        }
        uint256 snap = vm.snapshotState();
        assertTrue(_draw(i));
        assertEq(_st(i).phase, 2, "the 256th block still draws");
        vm.roll(b0 + 1000);
        _must(i, PAYING, adv, "advance");
        assertEq(_st(i).phase, 2);
        vm.revertToState(snap);
        vm.roll(b0 + 257);
        _must(i, PAYING, adv, "advance");
        assertEq(_st(i).phase, 3);
        assertEq(tok.balanceOf(SERVING), s0);
        assertEq(tok.balanceOf(PAYING), p0);
        // nothing is left to draw, to pay or to claim
        bytes[5] memory acts = [
            abi.encodeCall(Miknah.redraw, (members, words)),
            abi.encodeCall(MiknahTerm.pay, (0)),
            _file(1, 1),
            abi.encodeCall(MiknahTerm.terminate, (1, "")),
            _releaseBoth(i)
        ];
        for (uint256 k = 0; k < 5; k++) {
            (bool ok,) = _as(i, PAYING, acts[k]);
            assertFalse(ok);
        }
    }

    /// The judge's word is taken in the offer's last second and not in the next, on either track; past it anybody ends
    /// the offer, the named judge's contract is void and the guild's draws again.
    function test_A6_open_theOffersLastSecond() public {
        for (uint256 k = 0; k < 4; k++) {
            uint256 snap = vm.snapshotState();
            this.lastX(k & 1 != 0, k >> 1);
            vm.revertToStateAndDelete(snap);
        }
    }

    function lastX(bool g, uint256 past) external {
        bytes memory quote = encodeQuote(defaultQuote(false));
        uint256 i = _openCase(g ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote), quote, SERVING_PK, PAYING_PK);
        if (g) assertTrue(_draw(i));
        vm.warp(cases[i].inst.seatOf(cases[i].id, 0).windowEnd + past);
        (bool ok,) = _as(i, _seatJudge(i, 0), abi.encodeCall(Miknah.accept, (cases[i].id, 0)));
        assertEq(ok, past == 0);
        _must(i, STRANGER, abi.encodeCall(Miknah.advance, (cases[i].id, 0)), "advance");
        assertEq(_st(i).phase, past == 0 ? 2 : (g ? 1 : 3));
        assertEq(_st(i).pendingDraw, past == 1 && g);
    }

    /// Everything a stranger or either side can call between the deployment and `init`, and once more in the same
    /// block after it: `init` pulls the same two sums, and a contract still waiting for its draw or its judge takes
    /// none of the acts of a live one.
    function test_A6_open_nothingButTheSeatMovesBeforeTheFirstPeriod() public {
        for (uint256 g = 0; g < 2; g++) {
            uint256 snap = vm.snapshotState();
            this.waitX(g == 1);
            vm.revertToStateAndDelete(snap);
        }
    }

    function waitX(bool g) external {
        bytes memory quote = encodeQuote(defaultQuote(false));
        ContractTerms memory t = g ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        uint256 i = _openCase(t, quote, SERVING_PK, PAYING_PK);
        if (g) assertTrue(_draw(i));
        address[4] memory who = [STRANGER, SERVING, PAYING, _seatJudge(i, 0)];
        bytes32 before = _hash(i);
        for (uint256 a = 0; a < 14; a++) {
            for (uint256 w = 0; w < 4; w++) {
                if (a == 12 && w == 3) continue; // the judge's own acceptance
                (bool ok,) = _as(i, who[w], _waitAct(i, a));
                assertTrue(!ok || a == 13, "no act of a live contract");
                assertEq(_hash(i), before, "nothing moved");
            }
        }
        _accept(i);
        assertEq(_st(i).phase, 2);
        assertEq(_st(i).t0, vm.getBlockTimestamp(), "the first period begins at the acceptance");
    }

    function _waitAct(uint256 i, uint256 a) internal view returns (bytes memory) {
        if (a == 0) return abi.encodeCall(MiknahTerm.pay, (0));
        if (a == 1) return abi.encodeCall(MiknahTerm.credit, (0));
        if (a == 2) return _file(0, 1);
        if (a == 3) return _file(1, 2);
        if (a == 4) return abi.encodeCall(MiknahTerm.terminate, (0, _word(i, SERVING_PK, H_TERMINATE)));
        if (a == 5) return abi.encodeCall(MiknahTerm.terminate, (1, _word(i, PAYING_PK, H_TERMINATE)));
        if (a == 6) return _releaseBoth(i);
        if (a == 7) return abi.encodeCall(MiknahTerm.release, ("", ""));
        if (a == 8) return abi.encodeCall(MiknahTerm.advanceClaim, (0));
        if (a == 9) return abi.encodeCall(MiknahTerm.claimOnce, (0));
        if (a == 10) return abi.encodeCall(Miknah.redraw, (members, words));
        if (a == 11) return abi.encodeCall(Miknah.rule, (cases[i].id, 0, sha256(ENTRY), 0, ENTRY, ""));
        if (a == 12) return abi.encodeCall(Miknah.accept, (cases[i].id, 0));
        return abi.encodeCall(Miknah.advance, (cases[i].id, 0));
    }

    function _hash(uint256 i) internal view returns (bytes32) {
        return keccak256(abi.encode(_st(i), _es(i), tok.balanceOf(address(cases[i].inst))));
    }
}

interface MiknahStorePhase {
    function status() external view returns (MiknahStore.Status memory);
}

interface MiknahPanel {
    function panel() external view returns (address root, uint256 index, bytes32 hash, uint256 size, address router);
}
