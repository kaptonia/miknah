// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {ContractTerms} from "../src/interfaces.sol";

/// Writes an instance's storage under the layout's own names. It runs by
/// `delegatecall` from a constructor, so what it writes is the storage of the
/// account that constructor creates.
contract ForgeWriter is MiknahStore {
    /// A live contract nobody opened: `payer` its paying key, `fund` the fund it pulls from, `payout` where the
    /// dues it collects go, `sum` the dues of its first period.
    function live(address logic_, address token_, address payer, address fund, address payout, uint256 sum) external {
        _write(logic_, token_, payer, fund, payout, sum);
    }

    function _write(address logic_, address token_, address payer, address fund, address payout, uint256 sum) internal {
        _phase = 2;
        _logic = logic_;
        (servingKey, payingKey) = (address(0x5E), payer);
        (servingPayout, servingFund, payingFund) = (payout, address(0x5E), fund);
        _token = token_;
        period = 30 days;
        t0 = uint64(block.timestamp);
        _steps.push(Step({from: 0, dues: sum}));
    }

    /// The same, under the `caseId` of a contract of its choice.
    function liveAs(bytes32 id, address logic_, address token_, address payer, address fund, address payout, uint256 sum) external {
        caseId = id;
        _write(logic_, token_, payer, fund, payout, sum);
    }

    function nothing() external {}
}

/// An account that carries the standard's proxy runtime and was created by
/// no instance's initcode: its constructor writes storage first and returns
/// the forty-five bytes after.
contract Forged {
    constructor(address logic_, address writer, bytes memory data) {
        (bool ok,) = writer.delegatecall(data);
        require(ok, "write");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", logic_, hex"5af43d82803e903d91602b57fd5bf3");
        assembly {
            return(add(rt, 32), mload(rt))
        }
    }
}

/// What makes an account an instance (standard s1, s2, s5): `init`. The
/// runtime code of an account says which code it runs and nothing of how it
/// came to be: an account created by other creation code carries the same
/// code hash over storage that `init` never wrote. Under a test of the code
/// hash alone such an account took any allowance left to the logic (the two
/// `pull` tests below passed with the tokens gone, Court `ab5ae2d11`). The
/// logic now records an instance where `init` passes its gate (`take`: the
/// proxy's code at the address of the contract's salt) and pulls for the
/// accounts it has recorded.
contract InstanceForgedTest is MiknahBase {
    address internal constant VICTIM = address(0xF00D);
    address internal constant THIEF = address(0xBAD);
    address internal constant LOOT = address(0x1007);
    ForgeWriter internal writer;

    function setUp() public {
        setUpBase();
        writer = new ForgeWriter();
    }

    function forge_(bytes memory data) internal returns (address f) {
        f = address(new Forged(address(logic), address(writer), data));
        assertEq(f.code, abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"), "runtime");
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "the forged account carries proxyCodeHash");
    }

    /// The same creation code through the public deployer, as an attacker would send it: the address is the
    /// deployer's, under a salt of the attacker's choice, and still not an instance's.
    function forgeThrough(bytes32 salt, bytes memory data) internal returns (address f) {
        f = deployThrough(salt, abi.encodePacked(vm.getCode("Instance.forged.t.sol:Forged"), abi.encode(address(logic), address(writer), data)));
        assertEq(f.codehash, logic.PROXY_CODEHASH(), "the forged account carries proxyCodeHash");
    }

    function instanceAt(bytes32 salt) internal view returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", DEPLOYER, salt, keccak256(proxyInitcode()))))));
    }

    /// `pull`: an account of the proxy's code hash whose storage its own constructor wrote reaches no allowance.
    /// The stranger signed nothing and is no party of any contract; it only left the logic an allowance, as
    /// every fund does between acts.
    function test_pull_forgedAccountTakesNoAllowance() public {
        tok.mint(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        address f = forge_(abi.encodeCall(ForgeWriter.live, (address(logic), address(tok), THIEF, VICTIM, LOOT, 1000 ether)));
        assertFalse(logic.opened(f));
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
        assertEq(tok.balanceOf(LOOT), 0);
    }

    /// The same against a fund that is a real contract's party, the forged account wearing that contract's
    /// `caseId`: the logic pulls for the accounts whose `init` it let through, and this is none.
    function test_pull_forgedAccountUnderARealContractsId() public {
        (Miknah inst, bytes32 id,,) = openLive();
        uint256 before = tok.balanceOf(PAYING);
        uint256 held = tok.balanceOf(address(inst));
        address f = forge_(abi.encodeCall(ForgeWriter.liveAs, (id, address(logic), address(tok), THIEF, PAYING, LOOT, before)));
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        assertEq(tok.balanceOf(PAYING), before);
        assertEq(tok.balanceOf(LOOT), 0);
        assertEq(tok.balanceOf(address(inst)), held);
    }

    /// Created through the public deployer itself, under any salt and wearing that salt.
    function testFuzz_pull_forgedThroughTheDeployer(bytes32 salt) public {
        tok.mint(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        address f = forgeThrough(salt, abi.encodeCall(ForgeWriter.liveAs, (salt, address(logic), address(tok), THIEF, VICTIM, LOOT, 1000 ether)));
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(f).pay(0);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
    }

    /// A proxy at an instance's own address under a salt no contract has: its storage is empty, and `init`
    /// proves the address against the terms it is handed. The logic has not recorded it.
    function test_pull_emptyProxyAtADeployerAddress() public {
        fundBoth();
        bytes32 salt = keccak256("no contract");
        Miknah p = Miknah(deployThrough(salt, proxyInitcode()));
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.WrongPhase.selector);
        term(p).pay(0);
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        p.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.opened(address(p)));
        assertEq(tok.balanceOf(address(p)), 0);
    }

    /// The real instance is recorded by its `init` and pulls as before; the logic pulls for no other caller.
    function test_pull_theInstanceItsInitOpened() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        fundBoth();
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        Miknah inst = deployProxy(t);
        assertFalse(logic.opened(address(inst)), "a proxy is no instance before its init");
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        assertTrue(logic.opened(address(inst)));
        assertGt(tok.balanceOf(address(inst)), 0, "init pulled both sides' escrow");
        vm.warp(vm.getBlockTimestamp() + 1);
        vm.prank(PAYING);
        term(inst).pay(0);
        assertEq(tok.balanceOf(SERVING_PAYOUT), 100 ether, "one period's dues, pulled and paid out");
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
    }

    /// An `init` that fails after `take` leaves no record: the mark and the instance's record go with it.
    function test_take_aFailedInitRecordsNothing() public {
        bytes memory quote = encodeQuote(defaultQuote(true));
        fundBoth();
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (, bytes32 offerHash) = contractIdOf(t);
        Miknah inst = deployProxy(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        vm.prank(SERVING);
        tok.approve(address(logic), 0);
        vm.expectRevert();
        inst.init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.taken(offerHash));
        assertFalse(logic.opened(address(inst)));
    }

    /// `take`: both tests of the caller, each alone. The proxy's code off the salt's address (a forged account);
    /// the salt's address under other code (taken as found: no creation code but the proxy's is known to land
    /// there, and the search for one is a collision of addresses).
    function test_take_theCodeAndTheAddressEachAlone() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (bytes32 id, bytes32 offerHash) = contractIdOf(t);
        address f = forge_(abi.encodeCall(ForgeWriter.nothing, ()));
        vm.prank(f);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, offerHash);
        address at = instanceAt(id);
        vm.etch(at, hex"00");
        vm.prank(at);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.take(id, offerHash);
        vm.prank(at);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        logic.pull(PAYING, PAYING, address(tok), 1 ether);
        assertFalse(logic.taken(offerHash));
        assertFalse(logic.opened(at));
        assertFalse(logic.opened(f));
    }

    /// `take` through `init`: a forged account handed a real offer, both signatures and funds ready stops at
    /// the verifier's address proof; forged live storage stops before it; the offer stays good for its own
    /// instance, once.
    function test_take_forgedAccountSpendsNoOffer() public {
        fundBoth();
        bytes memory quote = encodeQuote(defaultQuote(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        (, bytes32 offerHash) = contractIdOf(t);
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        address f = forge_(abi.encodeCall(ForgeWriter.nothing, ()));
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        Miknah(f).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.taken(offerHash));
        address g = forge_(abi.encodeCall(ForgeWriter.live, (address(logic), address(tok), THIEF, VICTIM, LOOT, 1)));
        vm.expectRevert(MiknahStore.AlreadyInitialized.selector);
        Miknah(g).init(t, quote, ss, ps, new address[](0), new bytes32[](0));
        assertFalse(logic.taken(offerHash));
        open(t, quote);
        assertTrue(logic.taken(offerHash));
    }

    /// A forged account at an instance's own address, the collision of addresses taken as found: with forged
    /// live storage it was never recorded and pulls nothing.
    function test_pull_forgedAccountAtAnInstancesAddress() public {
        tok.mint(VICTIM, 1000 ether);
        vm.prank(VICTIM);
        tok.approve(address(logic), type(uint256).max);
        bytes32 salt = keccak256("a salt no contract has");
        address f = forge_(abi.encodeCall(ForgeWriter.liveAs, (salt, address(logic), address(tok), THIEF, VICTIM, LOOT, 1000 ether)));
        address at = instanceAt(salt);
        vm.etch(at, f.code);
        vm.copyStorage(f, at);
        vm.prank(THIEF);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(at).pay(0);
        assertEq(tok.balanceOf(VICTIM), 1000 ether);
    }
}
