// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {AdvA6Kit} from "./ADV.a6.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ContractTerms, Rung, ClaimType, Item} from "../src/interfaces.sol";

/// ADV seat, round A6, script 5: one life of a contract in eighteen steps, on both tracks, and the same life with the
/// record of either side, of the judge or of the guild handed on before any of the steps. At every step the key that
/// has left tries the act first, by its own call and by its own signature; then the key in office does it. The money
/// of every role comes out as if nobody had moved.
contract AdvA6Keys is AdvA6Kit {
    uint256 internal constant STEPS = 18;
    uint256 internal constant ROLES = 4; // 0 the serving side, 1 the paying side, 2 the judge, 3 the guild
    address internal constant JPAY = address(0x7D6E);

    uint256[4] internal at_; // the step before which each role moves; STEPS where it never does
    bool internal half; // the roles declare a successor and nobody takes the record up
    uint256[4] internal cur; // the private key in office
    uint256[4] internal old; // the one that left, zero where none did
    bool internal g_;
    uint256 internal i_;
    uint256[3] internal w0;
    uint256 internal tried; // acts the former keys tried
    uint256[2] internal left; // what each side's former key held when it left

    function setUp() public {
        _setUpKit(address(0));
        for (uint256 r = 0; r < 4; r++) _purse(0xC0DE0A60 + r, 1_000_000 ether);
    }

    /// The fourth type is never filed: while its window runs a release needs both words.
    function _claimTypes() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](4);
        for (uint256 k = 0; k < 4; k++) {
            Rung[] memory l = new Rung[](3);
            (l[1], l[2]) = (rung(0, 0, 0, 0, 0, 40 ether, 1), rung(0, 0, 0, 0, 0, 900 ether, 0));
            if (k == 0) (l[1], l[2]) = (rung(10000, 0, 0, 0, 0, 0, 1), rung(10000, 10000, 5, 0, 0, 0, 1));
            cts[k] = ClaimType(k == 1 ? 1 : 0, 30 days, keccak256(abi.encode("type", k)), 0, l);
        }
    }

    function _wealth() internal view returns (uint256[3] memory w) {
        w[0] = tok.balanceOf(SERVING) + tok.balanceOf(vm.addr(0xC0DE0A60)) + tok.balanceOf(SERVING_PAYOUT);
        w[1] = tok.balanceOf(PAYING) + tok.balanceOf(vm.addr(0xC0DE0A61));
        w[2] = tok.balanceOf(JPAY);
    }

    // ---- the moves ----

    function _movesBefore(uint256 n) internal {
        for (uint256 r = 0; r < ROLES; r++) {
            if (at_[r] != n) continue;
            if (r == 2 && g_ && n < 2) continue; // nobody knows the member before the draw
            uint256 to = 0xC0DE0A60 + r;
            if (r == 3) {
                vm.prank(GUILD);
                sbook.declare(vm.addr(to));
                if (half) continue;
                vm.prank(vm.addr(to));
                sbook.accede(GUILD);
            } else if (half) {
                vm.prank(vm.addr(cur[r]));
                sbook.declare(vm.addr(to));
                continue;
            } else {
                _handOn(cur[r], to);
            }
            if (r < 2) left[r] = tok.balanceOf(vm.addr(cur[r]));
            (old[r], cur[r]) = (r == 3 ? 1 : cur[r], to);
        }
    }

    // ---- one step ----

    /// `who` sends `data` built with the keys `s` and `p` as signers.
    function _try(uint256 n, uint256 role, uint256 s, uint256 p) internal returns (bool ok, bytes memory ret) {
        return _as(i_, vm.addr(role == 0 ? s : (role == 1 ? p : cur[2])), _data(n, s, p));
    }

    /// The step by the keys in office, the former ones having tried it first.
    function _do(uint256 n, uint256 role) internal {
        bytes32 h = keccak256(abi.encode(_st(i_), _es(i_)));
        for (uint256 r = 0; r < 2; r++) {
            if (old[r] == 0 || !_carries(n, r)) continue;
            (bool ok,) = _try(n, role, r == 0 ? old[0] : cur[0], r == 1 ? old[1] : cur[1]);
            assertFalse(ok, "a key that has left opens, pays and agrees nothing");
            tried++;
            if (n == 3 || n == 5) continue; // `pay` has no slot
            // the former key's signature, carried by a key in office
            (ok,) = _as(i_, vm.addr(cur[role]), _data(n, r == 0 ? old[0] : cur[0], r == 1 ? old[1] : cur[1]));
            assertFalse(ok, "nor does its signature");
            tried++;
        }
        if (role == 2 && old[2] != 0) {
            (bool ok,) = _as(i_, vm.addr(old[2]), _data(n, cur[0], cur[1]));
            assertFalse(ok, "a judge who has left the record sits no more");
            tried++;
        }
        assertEq(keccak256(abi.encode(_st(i_), _es(i_))), h, "and nothing moved");
        (bool done, bytes memory ret) = _try(n, role, cur[0], cur[1]);
        if (!done) emit log_named_bytes(string.concat("step ", vm.toString(n)), ret);
        require(done, "the key in office");
    }

    /// Whether step `n` needs the word of role `r`.
    function _carries(uint256 n, uint256 r) internal pure returns (bool) {
        if (n == 3 || n == 5 || n == 6 || n == 8 || n == 11 || n == 13 || n == 16) return r == 1;
        if (n == 7 || n == 9 || n == 12 || n == 15) return r == 0;
        return n == 4 || n == 14 || n == 17;
    }

    /// Slots are always signed, so that a former key's paper differs from the one in office wherever a word is asked.
    function _data(uint256 n, uint256 s, uint256 p) internal returns (bytes memory) {
        if (n == 2) return abi.encodeCall(Miknah.accept, (cases[i_].id, 0));
        if (n == 3 || n == 5) return abi.encodeCall(MiknahTerm.pay, (_st(i_).settled));
        if (n == 4) return _linkBy(s, p);
        if (n == 6) return abi.encodeCall(MiknahTerm.terminate, (1, _word(i_, p, H_TERMINATE)));
        if (n == 7) return _filed(0, 2, s);
        if (n == 11) return _filed(1, 2, p);
        if (n == 15) return _filed(2, 1, s);
        if (n == 8) return abi.encodeCall(MiknahTerm.contest, (0, _word(i_, p, claimHash("Contest", 0))));
        if (n == 9) return abi.encodeCall(MiknahTerm.followUp, (0, _word(i_, s, claimHash("FollowUp", 0))));
        if (n == 10) return abi.encodeCall(Miknah.rule, (cases[i_].id, 1, sha256(ENTRY), 1, ENTRY, ""));
        if (n == 12) return abi.encodeCall(MiknahTerm.contest, (1, _word(i_, s, claimHash("Contest", 1))));
        if (n == 13) return abi.encodeCall(MiknahTerm.followUp, (1, _word(i_, p, claimHash("FollowUp", 1))));
        if (n == 14) {
            bytes32 h = settleHash(1, 10 ether, type(uint256).max);
            return abi.encodeCall(MiknahTerm.settle, (1, 10 ether, type(uint256).max, _word(i_, s, h), _word(i_, p, h)));
        }
        if (n == 16) return abi.encodeCall(MiknahTerm.respondPay, (2, _word(i_, p, claimHash("RespondPay", 2))));
        return abi.encodeCall(MiknahTerm.release, (_word(i_, s, H_RELEASE), _word(i_, p, H_RELEASE)));
    }

    function _filed(uint8 ty, uint8 rg, uint256 k) internal view returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (a[0], b[0], sg[0]) = (ty, rg, _word(i_, k, fileHash(ty, rg)));
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, sg));
    }

    function _linkBy(uint256 s, uint256 p) internal returns (bytes memory) {
        _newLink(i_, 4, 0, 90 ether, 2);
        lk.items.push(Item(20 ether, 1, 0, 0));
        lk.items.push(Item(5 ether, 0, 0, 0));
        bytes32 d = verifier.digest(address(cases[i_].inst), verifier.hashAmendment(lk));
        return abi.encodeCall(MiknahTerm.register, (lk, sign(s, d), sign(p, d)));
    }

    /// Who sends step `n`: where a word is one side's, the other side carries it.
    function _role(uint256 n) internal pure returns (uint256) {
        if (n == 2 || n == 10) return 2;
        if (n == 3 || n == 5 || n == 9 || n == 12 || n == 14) return 1;
        return 0;
    }

    // ---- the opening, with papers that name the keys of the first day ----

    function _opening() internal {
        Q memory q = defaultQuote(false);
        bytes memory quote = encodeQuote(q);
        nonceCounter = 6060;
        ContractTerms memory t = g_ ? guildTerms(GUILD, WORD, quote) : namedTerms(JUDGE_A, quote);
        t.offer.claimTypes = _claimTypes();
        (bytes memory a, bytes memory b) = _sigsFor(t, SERVING_PK, PAYING_PK);
        address inst = address(deployProxy(t));
        (bytes32 cid, bytes32 oh) = contractIdOf(t);
        address[] memory m = g_ ? members : new address[](0);
        bytes32[] memory w = g_ ? words : new bytes32[](0);
        if (g_) _guildAgain();
        if (old[0] != 0) {
            _refused(inst, abi.encodeCall(Miknah.init, (t, quote, a, b, m, w)));
            bytes32 d = verifier.digest(address(logic), oh);
            vm.prank(vm.addr(cur[0]));
            logic.consent(SERVING, d);
            a = "";
        }
        if (old[1] != 0) {
            _refused(inst, abi.encodeCall(Miknah.init, (t, quote, a, b, m, w)));
            bytes32 d = verifier.digest(inst, cid);
            vm.prank(vm.addr(cur[1]));
            logic.consent(PAYING, d);
            b = "";
        }
        vm.prank(STRANGER, STRANGER);
        (bool ok, bytes memory ret) = inst.call(abi.encodeCall(Miknah.init, (t, quote, a, b, m, w)));
        if (!ok) emit log_named_bytes("init", ret);
        require(ok, "init");
        i_ = cases.length;
        cases.push(Case(Miknah(inst), cid, t.offer.termsHash, 0, 0, 0, g_));
    }

    function _refused(address inst, bytes memory data) internal {
        vm.prank(STRANGER, STRANGER);
        (bool ok,) = inst.call(data);
        assertFalse(ok, "a paper of a key that has left opens nothing");
        tried++;
    }

    /// The guild records its panel once more, by the key in office; a key that has left records none.
    function _guildAgain() internal {
        bytes32 th = logic.PROXY_CODEHASH();
        if (old[3] != 0) {
            vm.prank(GUILD);
            (bool ok,) = address(pbook).call(
                abi.encodeCall(pbook.engage, (th, members, words, keccak256("roster"), type(uint64).max, address(0)))
            );
            assertFalse(ok, "a guild's former key");
        }
        vm.prank(old[3] != 0 ? vm.addr(cur[3]) : GUILD);
        pbook.engage(th, members, words, keccak256("roster"), type(uint64).max, address(0));
        vm.roll(vm.getBlockNumber() + 1);
    }

    // ---- a life ----

    function lifeX(bool guild_, uint256[4] memory when, bool half_) external returns (int256[3] memory out, uint256 n) {
        (g_, at_, half) = (guild_, when, half_);
        (cur[0], cur[1], cur[2]) = (SERVING_PK, PAYING_PK, JUDGE_PK);
        w0 = _wealth();
        for (uint256 k = 0; k < STEPS; k++) {
            _movesBefore(k);
            this.stepX(k);
        }
        _drainAll();
        uint256[3] memory w = _wealth();
        for (uint256 r = 0; r < 3; r++) out[r] = int256(w[r]) - int256(w0[r]);
        assertEq(tok.balanceOf(address(cases[i_].inst)), 0, "nothing left");
        for (uint256 r = 0; r < 2; r++) {
            if (old[r] != 0) assertEq(tok.balanceOf(vm.addr(old[r])), left[r], "a key that has left neither pays nor is paid");
        }
        n = tried;
    }

    function stepX(uint256 k) external {
        if (k == 0) return _opening();
        if (k == 1) {
            if (!g_) return;
            assertTrue(_draw(i_));
            address j = _seatJudge(i_, 0);
            for (uint256 x = 0; x < 4; x++) if (vm.addr(jpk[x]) == j) cur[2] = jpk[x];
            return;
        }
        if (k == 5) vm.warp(uint256(_st(i_).t0) + PERIOD);
        _do(k, _role(k));
        if (k == 4) (cases[i_].headH, cases[i_].seq) = (lk.amendmentHash, lk.seq);
    }

    function _drainAll() internal {
        address[6] memory who = [SERVING, PAYING, SERVING_PAYOUT, vm.addr(0xC0DE0A60), vm.addr(0xC0DE0A61), STRANGER];
        for (uint256 k = 0; k < 6; k++) _must(i_, STRANGER, abi.encodeCall(Miknah.sweep, (who[k], address(tok))), "sweep");
        address j = _seatJudge(i_, 0);
        bytes memory d = abi.encodeCall(Miknah.withdraw, (address(tok), j, JPAY));
        if (old[2] != 0) {
            (bool ok,) = _as(i_, vm.addr(old[2]), d);
            assertFalse(ok, "nor draws the fees");
        }
        _must(i_, vm.addr(cur[2]), d, "the judge draws");
    }

    function _life(bool guild_, uint256[4] memory when, bool half_) internal returns (int256[3] memory out, uint256 n) {
        uint256 snap = vm.snapshotState();
        (out, n) = this.lifeX(guild_, when, half_);
        vm.revertToStateAndDelete(snap);
    }

    function _same(int256[3] memory a, int256[3] memory b) internal pure {
        for (uint256 r = 0; r < 3; r++) assertEq(a[r], b[r], "a role's money does not see the move");
    }

    /// Every role at every step, on both tracks: taken up, and declared alone.
    function test_A6_keys_everyRoleAtEveryStep() public {
        uint256 n;
        for (uint256 g = 0; g < 2; g++) {
            (int256[3] memory plain,) = _life(g == 1, [STEPS, STEPS, STEPS, STEPS], false);
            assertGt(plain[2], 0, "the judge earns in this life");
            for (uint256 x = 0; x < (STEPS + 1) * ROLES * 2; x++) {
                if ((x / 2) % ROLES == 3 && (g == 0 || x / 2 / ROLES > 1)) continue; // the guild acts before the opening alone
                uint256[4] memory when = [STEPS, STEPS, STEPS, STEPS];
                when[(x / 2) % ROLES] = x / 2 / ROLES;
                (int256[3] memory out, uint256 k) = _life(g == 1, when, x & 1 != 0);
                _same(out, plain);
                n += k;
            }
        }
        emit log_named_uint("acts the former keys tried", n);
        assertGt(n, 300);
    }

    /// All of them at once, each at a step of its own.
    /// forge-config: default.fuzz.runs = 48
    function testFuzz_A6_keys_allTogether(uint256 seed, bool guild_) public {
        uint256[4] memory when;
        for (uint256 r = 0; r < ROLES; r++) when[r] = uint256(keccak256(abi.encode(seed, r))) % (STEPS + 1);
        (int256[3] memory plain,) = _life(guild_, [STEPS, STEPS, STEPS, STEPS], false);
        (int256[3] memory out,) = _life(guild_, when, false);
        _same(out, plain);
    }
}
