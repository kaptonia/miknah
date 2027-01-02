// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Amendment, ClaimType, ContractTerms, Item, Rung} from "../src/interfaces.sol";
import {SECa6Kit} from "./SEC.a6.kit.sol";

/// An account that runs the logic's code on its own storage by `delegatecall`, whatever is written there.
contract Wearer {
    address internal immutable worn;

    constructor(address logic_) {
        worn = logic_;
    }

    function write(uint256[] calldata slots, bytes32[] calldata values) external {
        for (uint256 i = 0; i < slots.length; i++) {
            (uint256 s, bytes32 v) = (slots[i], values[i]);
            assembly ("memory-safe") {
                sstore(s, v)
            }
        }
    }

    fallback() external {
        address w = worn;
        assembly {
            calldatacopy(0, 0, calldatasize())
            let ok := delegatecall(gas(), w, 0, calldatasize(), 0, 0)
            returndatacopy(0, 0, returndatasize())
            if iszero(ok) { revert(0, returndatasize()) }
            return(0, returndatasize())
        }
    }
}

/// The three corrections of this pass once more, each against shapes it was not written for: the kept sums on a chain
/// that grows by everything but its dues, and on thousands of periods nobody paid; the settlement's bound where the
/// rung has come to more than the demand, and where the part of the escrow is what is left of it; the recorded
/// instance against an account that wears the logic itself.
contract SECa6Again is SECa6Kit {
    bytes32 internal prev;
    uint32 internal seq;

    function setUp() public {
        setUpBase();
        fundBoth();
    }

    function _open(bool adv, uint32 per, ClaimType[] memory cts) internal {
        bytes memory quote = encodeQuote(_q6(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        (t.offer.inAdvance, t.offer.period, t.offer.claimTypes) = (adv, per, cts);
        inst = deployProxy(t);
        (id,) = contractIdOf(t);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        inst.init(t, quote, servingSig(t), payingSig(t), new address[](0), new bytes32[](0));
        (prev, seq) = (t.offer.termsHash, 0);
    }

    function linkX(int256 v, uint8 form, uint64 at, uint32 notice) external {
        Amendment memory a;
        a.items = new Item[](1);
        a.items[0] = Item(v, form, 0, at);
        (a.prev, a.seq, a.notice, a.depositPeriods, a.bond) = (prev, ++seq, notice, 5, 200 ether);
        a.amendmentHash = keccak256(abi.encode("a6 again", seq));
        prev = a.amendmentHash;
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(a));
        tm.register(a, sign(SERVING_PK, d), sign(PAYING_PK, d));
    }

    /// The gas of an act, everything the access lists warmed put back to cold first.
    function _gasOf(address who, bytes memory data) internal returns (uint256 g) {
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.prank(who, who);
        g = gasleft();
        (bool ok,) = address(inst).call(data);
        g -= gasleft();
        require(ok, "the act");
    }

    function _claimCosts() internal returns (uint256 g) {
        g = _gasOf(SERVING, _fileData(0, 2));
        g += _gasOf(PAYING, abi.encodeCall(MiknahTerm.contest, (0, "")));
        g += _gasOf(SERVING, abi.encodeCall(MiknahTerm.followUp, (0, "")));
        g += _gasOf(JUDGE_A, _ruleData(1, 2));
    }

    /// Shape one: six hundred links that change no dues, each with a one-time sum held for a second far off and a
    /// notice of its own. Shape two: five thousand periods run by unpaid, the dues changed in one of them.
    function test_a6_again_theSums_aChainThatGrowsByAllElse() public {
        _open(false, P_, _twoTypes());
        this.linkX(1 ether, 0, uint64(vm.getBlockTimestamp() + 1000 days), 2);
        uint256 short_ = _claimCosts();
        uint256 demandShort = bn.claimOf(0).demand;
        _open(false, P_, _twoTypes());
        for (uint32 i = 0; i < 600; i++) {
            this.linkX(int256(uint256(i % 2 == 0 ? 1 ether : 2 ether)), 0, uint64(vm.getBlockTimestamp() + 1000 days), 2 + i % 3);
        }
        this.linkX(1 ether, 0, uint64(vm.getBlockTimestamp() + 1000 days), 2);
        assertLt(_claimCosts(), short_ + 30_000, "a claim to its ruling costs the same");
        assertEq(bn.claimOf(0).demand, demandShort);
        assertEq(bn.escrow().onceHeld, 901 ether, "every sum stands");
        assertLt(_gasOf(PAYING, abi.encodeCall(MiknahTerm.release, (_word(0, _releaseHash()), ""))), 600_000);
        _solvent("solvent");
    }

    function test_a6_again_theSums_periodsNobodyPaid() public {
        _open(false, 1 hours, _twoTypes());
        vm.warp(vm.getBlockTimestamp() + 1234 hours);
        this.linkX(-40 ether, 1, 0, 1); // 60 from period 1235 on
        vm.warp(vm.getBlockTimestamp() + 3766 hours);
        uint256 g = _claimCosts();
        assertLt(g, 1_600_000);
        // periods 0 through 5000 whole, by hand: 1,235 at 100, 3,766 at 60, and one period's notice at 60
        assertEq(bn.claimOf(0).demand, 1235 * 100 ether + 3766 * 60 ether + 60 ether);
        // the judge gone from such a contract: every period fallen due is paid in the next call, as far as the deposit goes
        _must(JUDGE_A, _resignData(0), "resign");
        assertEq(_st().settled, 5001, "the ruling settled them");
    }

    function test_a6_again_theSums_overdueRunOfThousands() public {
        _open(false, 1 hours, _twoTypes());
        vm.warp(vm.getBlockTimestamp() + 5000 hours);
        _must(JUDGE_A, _resignData(0), "resign");
        assertLt(_gasOf(STRANGER, abi.encodeCall(Miknah.sweep, (STRANGER, address(tok)))), 400_000);
        // the due second of a period is two days after its end: through period 4,950 every one has passed, and the
        // next one's is this second
        assertEq(_st().settled, 4951);
        assertEq(bn.escrow().deposit, 0);
        assertEq(_st().paidThrough, 0, "settled by a deposit that fell short, and paid by nobody");
    }

    // ------------------------------------------------------------------ the settlement's bound

    /// Shape one: the rung filed comes to more than the demand, the dues ahead having been paid after the filing.
    function test_a6_again_settle_aRungThatRoseIsBoundByTheDemand() public {
        ClaimType[] memory cts = _twoTypes();
        Rung[] memory l = new Rung[](2);
        l[1] = rung(0, 0, 0, 0, 10000, 30 ether, 1);
        cts[1] = ClaimType(1, 30 days, keccak256("a6 paid ahead"), 0, l);
        _open(true, P_, cts);
        _must(PAYING, _fileData(1, 1), "file");
        _must(PAYING, abi.encodeCall(MiknahTerm.pay, (0)), "pay"); // the rung comes to 130, the demand stays 30
        bytes memory w = _word(0, settleHash(0, 30 ether + 1, type(uint256).max));
        _refused(PAYING, abi.encodeCall(MiknahTerm.settle, (0, 30 ether + 1, type(uint256).max, w, "")), MiknahStore.BadClaim.selector, "past the demand");
        w = _word(0, settleHash(0, 30 ether, type(uint256).max));
        _must(PAYING, abi.encodeCall(MiknahTerm.settle, (0, 30 ether, type(uint256).max, w, "")), "settle");
        assertEq(bn.claimOf(0).executed, 30 ether);
        assertEq(bn.escrow().bond, 170 ether);
    }

    /// Shape two: two claims on one bond; the first takes most of it, the settlement of the second moves what is left.
    function test_a6_again_settle_whatIsLeftOfTheBond() public {
        ClaimType[] memory cts = _twoTypes();
        Rung[] memory l = new Rung[](2);
        l[1] = rung(0, 0, 0, 9000, 0, 0, 1);
        cts[0] = ClaimType(1, 30 days, keccak256("a6 other"), 1, l);
        _open(false, P_, cts);
        _must(PAYING, _fileData(1, 2), "the whole bond");
        _must(PAYING, _fileData(0, 1), "nine tenths");
        vm.warp(vm.getBlockTimestamp() + ANSWER);
        bytes memory w = _word(0, settleHash(0, 150 ether, type(uint256).max));
        vm.warp(vm.getBlockTimestamp() + 1);
        _must(STRANGER, abi.encodeCall(MiknahTerm.advanceClaim, (1)), "silence");
        assertEq(bn.escrow().bond, 20 ether);
        _must(PAYING, abi.encodeCall(MiknahTerm.settle, (0, 150 ether, type(uint256).max, w, "")), "settle");
        assertEq(bn.claimOf(0).executed, 20 ether);
        assertEq(bn.escrow().bond, 0);
        _solvent("solvent");
    }

    // ------------------------------------------------------------------ the recorded instance

    /// An account of its owner's own code that runs the logic's by `delegatecall`, over a copy of every plain word of a
    /// live contract whose paying fund is the victim: it moves nothing, answers no seat, and `init` under terms both
    /// sides signed finds another address.
    function test_a6_again_anAccountThatWearsTheLogic() public {
        _open(false, P_, _twoTypes());
        Wearer w = new Wearer(address(logic));
        uint256[] memory s = new uint256[](66);
        bytes32[] memory v = new bytes32[](66);
        for (uint256 i = 0; i < 66; i++) {
            (s[i], v[i]) = (i, vm.load(address(inst), bytes32(i)));
        }
        w.write(s, v);
        // the first step's dues, which the copy of the length alone does not carry
        (s, v) = (new uint256[](2), new bytes32[](2));
        for (uint256 slot = 0; slot < 66; slot++) {
            bytes32 at = keccak256(abi.encode(slot));
            for (uint256 k = 0; k < 2; k++) {
                (s[k], v[k]) = (uint256(at) + k, vm.load(address(inst), bytes32(uint256(at) + k)));
            }
            w.write(s, v);
        }
        uint256 p = tok.balanceOf(PAYING);
        assertEq(MiknahBench(address(w)).status().phase, 2, "it believes itself live");
        (uint256 d,,) = MiknahBench(address(w)).dueOf(0);
        assertEq(d, 100 ether);
        vm.prank(PAYING);
        vm.expectRevert(MiknahStore.NotInstance.selector);
        MiknahTerm(address(w)).pay(0);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(address(w)).seatOf(id, 0);
        bytes32 entry = sha256(RESIGNATION);
        vm.prank(JUDGE_A, JUDGE_A);
        vm.expectRevert(MiknahStore.UnknownSeat.selector);
        Miknah(address(w)).resign(id, 0, entry, RESIGNATION);
        assertEq(tok.balanceOf(PAYING), p);
        assertFalse(logic.opened(address(w)));
        // and one that wears it over nothing, handed true terms
        bytes memory quote = encodeQuote(_q6(true));
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        _shape(t);
        Wearer bare = new Wearer(address(logic));
        bytes[2] memory sg;
        (sg[0], sg[1]) = (servingSig(t), payingSig(t));
        vm.expectRevert(MiknahVerifier.WrongAddress.selector);
        Miknah(address(bare)).init(t, quote, sg[0], sg[1], new address[](0), new bytes32[](0));
    }
}
