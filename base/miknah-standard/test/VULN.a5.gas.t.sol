// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {V5Kit} from "./VULN.a5.kit.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

// =====================================================================================================
// VULN seat, audit round A5, class 9: `settle` at each step of a claim, with a judge and without one, and the members
// round A4 did not measure, on a contract of sixteen types of sixteen rungs, all filed, sixteen items on periods of their
// own, and ends that burn whatever a push hands them; each cold, as one transaction.
// =====================================================================================================

contract V5Burner {
    uint8 public constant decimals = 18;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => bool) public burns;

    function setBurns(address who, bool on) external {
        burns[who] = on;
    }

    function mint(address to, uint256 v) external {
        balanceOf[to] += v;
    }

    function approve(address s, uint256 v) external returns (bool) {
        allowance[msg.sender][s] = v;
        return true;
    }

    function transfer(address to, uint256 v) external returns (bool) {
        balanceOf[msg.sender] -= v;
        balanceOf[to] += v;
        if (burns[to]) while (true) {}
        return true;
    }

    function transferFrom(address f, address to, uint256 v) external returns (bool) {
        allowance[f][msg.sender] -= v;
        balanceOf[f] -= v;
        balanceOf[to] += v;
        return true;
    }
}

contract VULNa5Gas is V5Kit {
    uint256 internal constant TX_CAP = 16_777_216; // EIP-7825
    V5Burner internal vt;
    uint256 internal most;

    function setUp() public {
        setUpBase();
        vt = new V5Burner();
        address[2] memory who = [SERVING, PAYING];
        for (uint256 i = 0; i < 2; i++) {
            vt.mint(who[i], 1e36);
            vm.prank(who[i]);
            vt.approve(address(logic), MAX);
        }
    }

    function _types16() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](16);
        for (uint256 i = 0; i < 16; i++) {
            Rung[] memory l = new Rung[](16);
            for (uint256 j = 1; j < 16; j++) {
                l[j] = i < 8 ? rung(10000, 10000, 2, 5000, 0, 0, 1) : rung(0, 0, 1, 10000, 10000, 0, 0);
            }
            cts[i] = ClaimType(i < 8 ? 0 : 1, 30 days, keccak256(abi.encode("class", i)), 15, l);
        }
    }

    function openExt() external {
        Q memory q = defaultQuote(true);
        q.token = address(vt);
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        t.offer.token = address(vt);
        (t.offer.inAdvance, t.offer.depositPeriods) = (true, 100);
        t.offer.claimTypes = _types16();
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        _cost("init, sixteen types of sixteen rungs", STRANGER, address(inst), abi.encodeCall(Miknah.init, (t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0))));
        (headH, seq) = (t.offer.termsHash, 0);
        Amendment memory a = _link(0, 100, 50 ether, 1);
        a.items = new Item[](17);
        for (uint256 i = 0; i < 16; i++) a.items[i] = Item(int256(1 + i), 2, uint32(1 days + i), 0);
        a.items[16] = Item(1 ether, 0, 0, uint64(vm.getBlockTimestamp() + 1 days));
        _must(STRANGER, _linkData(a), "sixteen items and a sum held");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay 0");
        vt.setBurns(SERVING_PAYOUT, true);
        vt.setBurns(SERVING, true);
        vt.setBurns(PAYING, true);
        vm.warp(vm.getBlockTimestamp() + 3 * uint256(PERIOD));
        _cost("claimOnce", STRANGER, address(inst), abi.encodeCall(MiknahTerm.claimOnce, (0)));
        for (uint8 side = 0; side < 2; side++) {
            uint8[] memory ty = new uint8[](8);
            uint8[] memory rg = new uint8[](8);
            for (uint8 i = 0; i < 8; i++) (ty[i], rg[i]) = (side * 8 + i, 15);
            _must(side == 0 ? SERVING : PAYING, abi.encodeCall(MiknahTerm.fileClaim, (ty, rg, new bytes[](8))), "file eight");
        }
    }

    function _cold() internal {
        address[7] memory a = [address(inst), address(logic), address(verifier), address(termModule), address(benchModule), address(vt), SUCCESSION];
        for (uint256 i = 0; i < 7; i++) vm.cool(a[i]);
        vm.cool(address(pbook));
    }

    function _cost(string memory name, address who, address to, bytes memory data) internal {
        _cold();
        uint256 g = 21_000;
        for (uint256 i = 0; i < data.length; i++) g += data[i] == 0 ? 4 : 16;
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (bool ok, bytes memory r) = to.call{gas: TX_CAP - g}(data);
        g += g0 - gasleft();
        if (!ok) emit log_named_bytes(name, r);
        assertTrue(ok, name);
        assertLt(g, TX_CAP, name);
        emit log_named_uint(name, g);
        if (g > most) most = g;
    }

    function _try(string memory name, address who, bytes memory data) internal {
        uint256 snap = vm.snapshotState();
        _cost(name, who, address(inst), data);
        vm.revertToStateAndDelete(snap);
    }

    function _settling(string memory at) internal {
        _try(string.concat("settle the serving side's claim, ", at), SERVING, _paper(0, 1 ether, MAX));
        _try(string.concat("settle the paying side's claim, ", at), PAYING, _paper(15, 1 ether, MAX));
    }

    function stepsExt() external {
        _settling("filed");
        uint256 snap = vm.snapshotState();
        vm.warp(uint256(_bn().claimOf(0).respondBy) + 1);
        _try("advance, a response window run out", STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, 1)));
        _try("advanceClaim, a response window run out", STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)));
        _try("advanceOf there", STRANGER, abi.encodeCall(IGaleedVenue.advanceOf, (id, 1)));
        vm.revertToState(snap);
        for (uint64 c = 0; c < 16; c++) _must(c < 8 ? PAYING : SERVING, abi.encodeCall(MiknahTerm.contest, (c, "")), "contest");
        _settling("contested");
        snap = vm.snapshotState();
        vm.warp(uint256(_bn().claimOf(0).followBy) + 1);
        _try("advance, a follow-up window run out", STRANGER, abi.encodeCall(IGaleedVenue.advance, (id, 1)));
        vm.revertToState(snap);
        for (uint64 c = 0; c < 16; c++) _must(c < 8 ? SERVING : PAYING, abi.encodeCall(MiknahTerm.followUp, (c, "")), "follow up");
        _settling("followed up");
        snap = vm.snapshotState();
        _must(JUDGE_A, _resign(0), "resign");
        vm.warp(vm.getBlockTimestamp() + PERIOD);
        _settling("no judge, dues overdue");
        vm.revertToState(snap);
        _must(JUDGE_A, _rule(1, 15), "rule");
    }

    function restExt() external {
        _try("seatOf, a claim's seat", STRANGER, abi.encodeCall(IGaleedVenue.seatOf, (id, 2)));
        _try("seatOf, the standing seat", STRANGER, abi.encodeCall(IGaleedVenue.seatOf, (id, 0)));
        _try("outcomeOf, a ruled seat", STRANGER, abi.encodeCall(IGaleedVenue.outcomeOf, (id, 1, 15, "")));
        _try("status", STRANGER, abi.encodeCall(MiknahBench.status, ()));
        _try("escrow", STRANGER, abi.encodeCall(MiknahBench.escrow, ()));
        _try("head", STRANGER, abi.encodeCall(MiknahBench.head, ()));
        _try("claimOf", STRANGER, abi.encodeCall(MiknahBench.claimOf, (3)));
        _try("typeOf, sixteen rungs", STRANGER, abi.encodeCall(MiknahBench.typeOf, (3)));
        _try("dueOf", STRANGER, abi.encodeCall(MiknahBench.dueOf, (3)));
        _try("items", STRANGER, abi.encodeCall(MiknahBench.items, ()));
        _try("panel", STRANGER, abi.encodeCall(MiknahBench.panel, ()));
        _try("paidOut", STRANGER, abi.encodeCall(MiknahBench.paidOut, ()));
        _try("accountOf", STRANGER, abi.encodeCall(Miknah.accountOf, (JUDGE_A, address(vt))));
        _try("owed", STRANGER, abi.encodeCall(Miknah.owed, (SERVING_PAYOUT, address(vt))));
        _try("setPayout", JUDGE_A, abi.encodeCall(Miknah.setPayout, (JUDGE_A, address(0xCAFE))));
        _try("withdraw, registering", JUDGE_A, abi.encodeCall(Miknah.withdraw, (address(vt), JUDGE_A, address(0xCAFE))));
        _try("commit", STRANGER, abi.encodeCall(Miknah.commit, (id, keccak256("m"))));
        tok.mint(address(inst), 5);
        _try("sweep, a token that is not the contract's", STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok))));
        _cost("consent, on the logic", SERVING, address(logic), abi.encodeCall(Miknah.consent, (SERVING, keccak256("d"))));
        _cost("acceptFunding, on the logic", STRANGER, address(logic), abi.encodeCall(Miknah.acceptFunding, (SERVING)));
        address[] memory m = new address[](300);
        bytes32[] memory w = new bytes32[](300);
        for (uint160 i = 0; i < 300; i++) (m[i], w[i]) = (address(0x700000 + i), WORD);
        _cost("engage, three hundred members", STRANGER, address(pbook), abi.encodeWithSelector(pbook.engage.selector, logic.PROXY_CODEHASH(), m, w, bytes32(0), type(uint64).max, address(0)));
    }

    /// Nothing but `init` comes to a third of a transaction, and no figure here is another side's to raise past what this
    /// contract carries.
    function test_c9_safe_settleAndTheMembersNotMeasuredBefore() public {
        this.openExt();
        most = 0;
        this.stepsExt();
        this.restExt();
        assertLt(most, TX_CAP / 3);
    }
}
