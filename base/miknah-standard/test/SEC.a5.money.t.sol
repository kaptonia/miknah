// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {SECa5Kit} from "./SEC.a5.kit.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MockERC20} from "./replay/MockERC20.sol";
import {ClaimType, Rung} from "../src/interfaces.sol";

/// A plain token that refuses to pay chosen addresses, by reverting, by answering false, or by burning its gas.
contract GateToken {
    uint8 public constant decimals = 18;
    uint256 public totalSupply;
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;
    mapping(address => uint8) public shut;

    function setShut(address who, uint8 how) external {
        shut[who] = how;
    }

    function mint(address to, uint256 value) external {
        totalSupply += value;
        balanceOf[to] += value;
    }

    function approve(address spender, uint256 value) external returns (bool) {
        allowance[msg.sender][spender] = value;
        return true;
    }

    function transfer(address to, uint256 value) external returns (bool) {
        uint8 h = shut[to];
        if (h == 1) revert("shut");
        if (h == 2) return false;
        if (h == 3) while (true) {}
        balanceOf[msg.sender] -= value;
        balanceOf[to] += value;
        return true;
    }

    function transferFrom(address from, address to, uint256 value) external returns (bool) {
        allowance[from][msg.sender] -= value;
        balanceOf[from] -= value;
        balanceOf[to] += value;
        return true;
    }
}

/// SEC, round A5: every way money leaves an instance, with the address it is for shut at the moment of the push
/// and open later. The act goes through, the money is owed and not lost, it is paid once, and after the last act
/// the last unit is out.
contract SECa5Money is SECa5Kit {
    GateToken internal gate;
    address internal constant JUDGE_PAYOUT = address(0x10D6E1);

    function setUp() public {
        _kit();
        gate = new GateToken();
        tok = MockERC20(address(gate));
        cfg.depositExtra = 1000 ether;
    }

    function _types2() internal pure returns (ClaimType[] memory cts) {
        cts = new ClaimType[](3);
        cts[0] = _type(0, "the dues", 1, _two(rung(10000, 0, 0, 0, 0, 0, 1)));
        cts[1] = _type(1, "against the bond", 1, _two(rung(0, 0, 0, 5000, 0, 0, 1)));
        cts[2] = _type(0, "another matter", 0, _two(rung(0, 0, 0, 0, 0, 40 ether, 0)));
    }

    function _shut(address who, uint8 how) internal {
        gate.setShut(who, how);
    }

    function _owed(address who) internal view returns (uint256) {
        return inst.owed(who, address(tok));
    }

    function _sweep(address who) internal {
        _must(STRANGER, abi.encodeCall(Miknah.sweep, (who, address(tok))), "sweep");
    }

    /// `who` is owed `v` and got none of it; opened, one `sweep` pays it and the next pays nothing.
    function _waits(address who, uint256 v, string memory what) internal {
        _solvent();
        assertEq(_owed(who), v, what);
        uint256 b = tok.balanceOf(who);
        _sweep(who);
        assertEq(tok.balanceOf(who), b, "still shut");
        assertEq(_owed(who), v, "and still owed");
        _shut(who, 0);
        _sweep(who);
        assertEq(tok.balanceOf(who), b + v, "paid");
        _sweep(who);
        assertEq(tok.balanceOf(who), b + v, "once");
        assertEq(_owed(who), 0);
        _solvent();
    }

    /// Every push of a live contract, one after another, in the three ways a token can refuse one.
    function _walk(uint8 how) internal {
        _open(_types2());
        // the dues of a period
        _shut(SERVING_PAYOUT, how);
        _pay(0);
        _waits(SERVING_PAYOUT, 100 ether, "pay");
        // a link that gives both sides money back, and holds a one-time sum
        (cfg.depositExtra, cfg.bond) = (400 ether, 300 ether);
        _shut(PAYING, how);
        _shut(SERVING, how);
        _link(0, 0, 0, 0, 1);
        _waits(SERVING, 200 ether, "the bond's part");
        // the deposit's 600, and a tenth of it on each of the two rows the paying side funds
        _waits(PAYING, 720 ether, "the deposit's part, and the two rows'");
        _link(30 ether, 0, 0, uint64(vm.getBlockTimestamp() + 40 days), 1);
        assertEq(bn.escrow().onceHeld, 30 ether);
        // tokens already there
        _wait(uint256(PERIOD));
        tok.mint(address(inst), 151 ether);
        _shut(SERVING_PAYOUT, how);
        _must(STRANGER, abi.encodeCall(MiknahTerm.credit, (1)), "credit");
        assertEq(tok.balanceOf(address(inst)), _ledger() + 50 ether, "the rest is beyond the ledger");
        tok.mint(address(0xdead), 1);
        _shut(SERVING_PAYOUT, 0);
        _sweep(SERVING_PAYOUT);
        // the one-time sum, at its second
        _wait(10 days);
        _shut(SERVING_PAYOUT, how);
        _must(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), "once");
        _refused(STRANGER, abi.encodeCall(MiknahTerm.claimOnce, (0)), MiknahStore.NotYet.selector, "once, again");
        assertEq(_owed(SERVING_PAYOUT), 30 ether);
        _shut(SERVING_PAYOUT, 0);
        _sweep(SERVING_PAYOUT);
    }

    function _claims(uint8 how) internal {
        _wait(uint256(PERIOD));
        _file(0, 0, 1);
        _file(1, 1, 1);
        _file(0, 2, 1);
        assertEq(bn.claimOf(0).demand, 100 ether, "period 2");
        _joined(0, 0);
        _joined(1, 1);
        // a ruling with the winner's address shut, and with the judge's payout shut
        uint256 stray = 50 ether;
        _shut(SERVING_PAYOUT, how);
        _rule(1, 1);
        assertEq(_owed(SERVING_PAYOUT), 100 ether, "ruled, and owed");
        _shut(PAYING, how);
        _rule(2, 1);
        assertEq(_owed(PAYING), 150 ether, "half the bond's target");
        assertEq(tok.balanceOf(address(inst)), _ledger() + stray);
        vm.prank(JUDGE_A);
        inst.setPayout(JUDGE_A, JUDGE_PAYOUT);
        _shut(JUDGE_PAYOUT, how);
        uint256 c = _judgeHas();
        _sweep(JUDGE_A);
        assertEq(_judgeHas(), c, "still his");
        _shut(JUDGE_PAYOUT, 0);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, address(0));
        assertEq(tok.balanceOf(JUDGE_PAYOUT), c);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, address(0));
        _sweep(JUDGE_A);
        assertEq(tok.balanceOf(JUDGE_PAYOUT), c, "once");
        // the judge goes with one claim open: the default rung of it is nothing
        _resign(0);
        _must(PAYING, abi.encodeCall(MiknahTerm.contest, (2, "")), "contest");
        assertEq(bn.claimOf(2).outcome, 6);
    }

    /// The end: the escrow back with everybody shut, then everybody open; every unit goes to an address of a side
    /// or the judge, and none stays.
    function _finish(uint8 how) internal {
        _shut(SERVING, how);
        _shut(PAYING, how);
        _shut(SERVING_PAYOUT, how);
        bytes memory w = sign(PAYING_PK, actionDigest(address(inst), keccak256(abi.encode(keccak256("Release()")))));
        _must(SERVING, abi.encodeCall(MiknahTerm.release, ("", w)), "release");
        assertEq(bn.status().phase, 3);
        assertEq(tok.balanceOf(address(inst)), _ledger() + 50 ether, "all of it here, and the stray");
        _shut(SERVING, 0);
        _shut(PAYING, 0);
        _shut(SERVING_PAYOUT, 0);
        _sweep(SERVING);
        _sweep(SERVING_PAYOUT);
        _sweep(PAYING);
        assertEq(tok.balanceOf(address(inst)), 0, "the last unit");
        assertEq(_ledger(), 0);
        for (uint256 i = 0; i < 2; i++) _sweep(i == 0 ? PAYING : SERVING);
        // a sum that comes in after the end goes to the paying side's fund
        uint256 b = tok.balanceOf(PAYING);
        tok.mint(address(inst), 7);
        _sweep(PAYING);
        assertEq(tok.balanceOf(PAYING), b + 7);
        assertEq(tok.balanceOf(address(inst)), 0);
    }

    function _whole(uint8 how) internal {
        _walk(how);
        _claims(how);
        _finish(how);
    }

    function test_a5_money_aPushRefusedByRevert() public {
        _whole(1);
    }

    function test_a5_money_aPushRefusedByFalse() public {
        _whole(2);
    }

    function test_a5_money_aPushThatBurnsItsGas() public {
        _open(_types2());
        _shut(SERVING_PAYOUT, 3);
        _pay(0);
        assertEq(_owed(SERVING_PAYOUT), 100 ether);
        _wait(uint256(PERIOD));
        _file(0, 0, 1);
        _joined(0, 0);
        uint256 g = gasleft();
        _rule(1, 1);
        assertLt(g - gasleft(), 1_800_000, "the push is bounded, the ruling goes through");
        assertEq(_owed(SERVING_PAYOUT), 200 ether);
        _shut(SERVING_PAYOUT, 0);
        _sweep(SERVING_PAYOUT);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 200 ether);
        _solvent();
    }

    /// The conservation of the whole contract: what the two sides and strangers put in is what the two sides, the
    /// payout and the judge have at the end.
    function test_a5_money_nothingMadeNothingLost() public {
        _open(_types2());
        uint256 total = tok.totalSupply();
        _pay(0);
        _wait(uint256(PERIOD));
        _pay(1);
        _wait(uint256(PERIOD) + 6 days);
        _file(0, 0, 1);
        _file(1, 1, 1);
        _must(SERVING, abi.encodeCall(MiknahTerm.contest, (1, "")), "contest");
        _must(PAYING, abi.encodeCall(MiknahTerm.followUp, (1, "")), "follow up");
        _wait(7 days + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (0)), "silence");
        _rule(2, 1);
        vm.prank(JUDGE_A);
        inst.withdraw(address(tok), JUDGE_A, JUDGE_PAYOUT);
        _wait(61 days);
        _must(STRANGER, abi.encodeCall(MiknahTerm.release, ("", "")), "due");
        assertEq(tok.balanceOf(address(inst)), 0);
        uint256 out = tok.balanceOf(SERVING) + tok.balanceOf(PAYING) + tok.balanceOf(SERVING_PAYOUT) + tok.balanceOf(JUDGE_PAYOUT);
        assertEq(out, total);
        (uint256 s, uint256 p, uint256 j) = bn.paidOut();
        assertEq(j, tok.balanceOf(JUDGE_PAYOUT));
        assertEq(s + p + j, 1500 ether + 5 ether + 300 ether + 500 ether + 200 ether + 2 ether, "all credited: the escrow of both sides, two periods and their fees");
    }
}
