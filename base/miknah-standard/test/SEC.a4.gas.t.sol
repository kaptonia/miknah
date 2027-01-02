// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {console2} from "forge-std/Test.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {ClaimType, Rung, Amendment} from "../src/interfaces.sol";
import {SECa4Kit} from "./SEC.a4.kit.sol";

/// SEC, round A4: what each entry that reads a run of periods' dues costs on one contract as its chain grows to
/// ten, a thousand and five thousand steps, every period unpaid; and the dearest ruling two sides can lay before
/// their judge. Whole transactions: the contracts' accounts and slots cold, 21,000 and the calldata at 4 and 16 a
/// byte counted, the gas limit the most EIP-7825 lets a transaction carry.
contract SECa4Gas is SECa4Kit {
    uint256 internal constant TX_CAP = 16_777_216;
    uint256 internal constant ACTS = 13;

    string[ACTS] internal NAME = [
        "fileClaim",
        "respondPay",
        "settle",
        "advanceClaim",
        "advance",
        "rule 0",
        "rule 1",
        "pay",
        "credit",
        "sweep, no judge",
        "release, no judge",
        "fileClaim, no judge",
        "register"
    ];
    mapping(uint256 => uint256[ACTS]) internal gas_;
    bytes internal entry;
    bool internal wide;

    function setUp() public {
        _kit();
        for (uint256 i = 0; i < 2000; i++) entry.push(bytes1(uint8(33 + i % 90)));
    }

    function _types() internal view override returns (ClaimType[] memory c) {
        if (!wide) return super._types();
        // sixteen types, twelve of them the serving side's, each with every component its side may carry in arrears
        c = new ClaimType[](16);
        for (uint256 i = 0; i < 16; i++) {
            bool s = i < 12;
            Rung[] memory l = new Rung[](16);
            for (uint256 j = 1; j < 16; j++) {
                l[j] = s ? rung(10000, 10000, uint32(j), 10000, 0, 1 ether, 1) : rung(0, 0, uint32(j), 10000, 0, 1 ether, 1);
            }
            c[i] = ClaimType(s ? 0 : 1, 30 days, keccak256(abi.encode("wide", i)), 1, l);
        }
    }

    // ---- measuring ----

    function _cold() internal {
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(tok));
        vm.cool(SUCCESSION);
    }

    function _tx(address who, bytes memory data) internal returns (uint256 used) {
        uint256 base = 21_000;
        for (uint256 i = 0; i < data.length; i++) base += data[i] == 0 ? 4 : 16;
        _cold();
        address to = address(inst);
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (bool ok, bytes memory ret) = to.call{gas: TX_CAP - base}(data);
        used = g0 - gasleft() + base;
        if (!ok) {
            assembly {
                revert(add(ret, 32), mload(ret))
            }
        }
    }

    function _filing(uint8 ctype, uint8 r) internal pure returns (bytes memory) {
        uint8[] memory ty = new uint8[](1);
        uint8[] memory rg = new uint8[](1);
        bytes[] memory sg = new bytes[](1);
        (ty[0], rg[0]) = (ctype, r);
        return abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg));
    }

    /// Links, one a period, until the instance holds `n` steps; the dues go up one unit and down one.
    function growXt(uint256 n) external {
        uint256 have = _w(STEPS);
        for (; have < n; have++) {
            vm.warp(_now() + cfg.period);
            vm.roll(vm.getBlockNumber() + 1);
            Amendment memory a = _linkOf(have % 2 == 0 ? int256(1) : -int256(1), 0, 0, 0, 0);
            (bytes memory x, bytes memory y) = _slots(a);
            uint256 g = _tx(STRANGER, abi.encodeCall(MiknahTerm.register, (a, x, y)));
            gas_[n][12] = g;
            (headH, seq) = (a.amendmentHash, a.seq);
        }
        vm.warp(_now() + cfg.period);
        assertEq(_w(SUMS), n - 1);
    }

    /// Act `k` on the contract as it stands, from its own copy of the state.
    function actXt(uint256 n, uint256 k) external {
        uint256 snap = vm.snapshotState();
        uint256 g = this.runXt(k);
        vm.revertToStateAndDelete(snap);
        gas_[n][k] = g;
    }

    function runXt(uint256 k) external returns (uint256) {
        if (k == 0) return _tx(SERVING, _filing(0, 1));
        if (k == 7) return _tx(PAYING, abi.encodeCall(MiknahTerm.pay, (0)));
        if (k == 8) {
            tok.mint(address(inst), 1 ether);
            return _tx(STRANGER, abi.encodeCall(MiknahTerm.credit, (0)));
        }
        if (k >= 9) return this.goneXt(k);
        _file(0, 1);
        if (k == 1) return _tx(PAYING, abi.encodeCall(MiknahTerm.respondPay, (0, "")));
        if (k == 2) {
            bytes memory sig = sign(PAYING_PK, actionDigest(address(inst), settleHash(0, 1000, _now())));
            return _tx(SERVING, abi.encodeCall(MiknahTerm.settle, (0, 1000, _now(), "", sig)));
        }
        if (k < 5) {
            vm.warp(_now() + 8 days);
            return _tx(STRANGER, k == 3 ? abi.encodeCall(MiknahTerm.advanceClaim, (0)) : abi.encodeCall(Miknah.advance, (id, 1)));
        }
        vm.prank(PAYING);
        term(inst).contest(0, "");
        vm.prank(SERVING);
        term(inst).followUp(0, "");
        return _tx(JUDGE_A, abi.encodeCall(Miknah.rule, (id, 1, sha256(entry), uint64(k - 5), entry, "")));
    }

    /// The judge gone and every period past its due second: the act first pays the whole run out of the deposit.
    function goneXt(uint256 k) external returns (uint256) {
        judgeCall();
        inst.resign(id, 0, RH, RESIGNATION);
        vm.warp(_now() + (k == 10 ? 40 days : 1 days));
        if (k == 9) return _tx(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))));
        if (k == 10) return _tx(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")));
        return _tx(PAYING, _filing(1, 1));
    }

    /// Ten, a thousand and five thousand steps: every entry within one transaction, and none dearer by more than
    /// the few more reads of a longer search (thirteen halvings for five thousand steps where four do for ten).
    function test_a4_everyEntryAtFiveThousandSteps() public {
        (cfg.period, cfg.dueOffset, cfg.fee, cfg.depositPeriods, cfg.depositExtra) = (12, 0, 1000, 1, 300 ether);
        _open();
        uint256[3] memory ns = [uint256(10), 1000, 5000];
        for (uint256 i = 0; i < 3; i++) {
            this.growXt(ns[i]);
            for (uint256 k = 0; k < 12; k++) this.actXt(ns[i], k);
        }
        for (uint256 k = 0; k < ACTS; k++) {
            console2.log(NAME[k], gas_[10][k], gas_[1000][k], gas_[5000][k]);
            assertLt(gas_[5000][k], gas_[10][k] + 100_000, NAME[k]);
            assertLt(gas_[5000][k], 800_000, NAME[k]);
        }
        uint256 g0 = gasleft();
        MiknahBench(address(inst)).items();
        console2.log("items(), five thousand steps, a view", g0 - gasleft());
    }

    // ---- the dearest ruling ----

    /// The two sides together: sixteen types of sixteen rungs, sixteen items on periods of their own, five
    /// thousand steps, nothing paid, all sixteen claims filed in one call and followed up. The judge rules every
    /// one of them, each ruling inside one transaction with room for sixteen more of its size.
    function test_a4_theDearestRuling() public {
        wide = true;
        (cfg.period, cfg.dueOffset, cfg.fee, cfg.depositPeriods, cfg.depositExtra) = (12, 0, 1000, 1, 300 ether);
        _open();
        for (uint256 i = 0; i < 16; i++) _register(_linkOf(0, 1 + i, uint32(5 + i), 0, 0));
        this.growXt(5000);
        uint256 filed = this.fileAllXt();
        console2.log("the filing of sixteen claims", filed);
        assertLt(filed, TX_CAP);
        for (uint64 c = 0; c < 16; c++) this.followXt(c);
        uint256 worst = 0;
        uint256 long_ = this.longXt();
        for (uint64 c = 0; c < 16; c++) {
            uint256 snap = vm.snapshotState();
            uint256 g = this.ruleXt(c);
            vm.revertToState(snap);
            if (g > worst) worst = g;
            this.ruleXt(c);
        }
        console2.log("the dearest of sixteen rulings", worst);
        console2.log("the same with an entry of 120,000 bytes", long_);
        assertLt(worst, TX_CAP / 16);
        assertEq(_st().openClaims, 0);
        _solvent();
    }

    /// A ruling whose judgment entry is about as long as a node relays a transaction (128 KiB), every byte priced
    /// at the calldata floor of EIP-7623 (40 a nonzero byte) beside what the execution uses.
    function longXt() external returns (uint256 used) {
        uint256 snap = vm.snapshotState();
        bytes memory e = new bytes(120_000);
        for (uint256 i = 0; i < e.length; i++) e[i] = bytes1(uint8(33 + i % 90));
        bytes memory data = abi.encodeCall(Miknah.rule, (id, 1, sha256(e), 15, e, ""));
        _cold();
        vm.prank(JUDGE_A, JUDGE_A);
        uint256 g0 = gasleft();
        (bool ok,) = address(inst).call{gas: TX_CAP - 21_000 - 16 * data.length}(data);
        used = g0 - gasleft() + 21_000 + 40 * data.length;
        assertTrue(ok, "ruled");
        assertLt(used, TX_CAP, "inside one transaction");
        vm.revertToStateAndDelete(snap);
    }

    function fileAllXt() external returns (uint256) {
        uint8[] memory ty = new uint8[](16);
        uint8[] memory rg = new uint8[](16);
        bytes[] memory sg = new bytes[](16);
        for (uint256 i = 0; i < 16; i++) {
            (ty[i], rg[i]) = (uint8(i), 15);
            // the call is the serving side's; the paying side's own claims carry its signature
            if (i >= 12) sg[i] = sign(PAYING_PK, actionDigest(address(inst), fileHash(uint8(i), 15)));
        }
        return _tx(SERVING, abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, sg)));
    }

    function followXt(uint64 c) external {
        address claimant = c < 12 ? SERVING : PAYING;
        vm.prank(c < 12 ? PAYING : SERVING);
        term(inst).contest(c, "");
        vm.prank(claimant);
        term(inst).followUp(c, "");
    }

    function ruleXt(uint64 c) external returns (uint256) {
        return _tx(JUDGE_A, abi.encodeCall(Miknah.rule, (id, c + 1, sha256(entry), 15, entry, "")));
    }
}
