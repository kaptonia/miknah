// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {IGaleedVenue} from "../src/IGaleedVenue.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {ContractTerms, ClaimType, Rung, Item, Amendment} from "../src/interfaces.sol";

/// VULN seat, round A5: one contract at hand, both sides' words, and each act as one call.
abstract contract V5Kit is MiknahBase {
    uint256 internal constant MAX = type(uint256).max;
    address internal constant STRANGER = address(0x5000000000000000000000000000000000000005);

    Miknah internal inst;
    bytes32 internal id;
    bytes32 internal headH;
    uint32 internal seq;

    function _bn() internal view returns (MiknahBench) {
        return MiknahBench(address(inst));
    }

    function _send(address who, bytes memory data) internal returns (bool ok, bytes memory r) {
        vm.prank(who, who);
        (ok, r) = address(inst).call(data);
    }

    function _must(address who, bytes memory data, string memory why) internal {
        (bool ok, bytes memory r) = _send(who, data);
        if (!ok) emit log_named_bytes(why, r);
        assertTrue(ok, why);
    }

    function _not(address who, bytes memory data, bytes4 want, string memory why) internal {
        uint256 snap = vm.snapshotState();
        (bool ok, bytes memory r) = _send(who, data);
        vm.revertToStateAndDelete(snap);
        assertFalse(ok, why);
        assertEq(bytes4(r), want, why);
    }

    function _begin(ContractTerms memory t, bytes memory quote) internal {
        (inst, id) = open(t, quote);
        (headH, seq) = (t.offer.termsHash, 0);
    }

    // ---- the parties' words

    function _word(uint256 pk, bytes32 structHash) internal view returns (bytes memory) {
        return sign(pk, verifier.digest(address(inst), structHash));
    }

    function _one(string memory name, uint64 claim, uint256 pk) internal view returns (bytes memory) {
        return _word(pk, claimHash(name, claim));
    }

    /// A settlement both sides signed, for either to land.
    function _paper(uint64 claim, uint256 amount, uint256 exp) internal view returns (bytes memory) {
        bytes32 h = settleHash(claim, amount, exp);
        return abi.encodeCall(MiknahTerm.settle, (claim, amount, exp, _word(SERVING_PK, h), _word(PAYING_PK, h)));
    }

    function _file(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _rule(uint64 seat, uint64 r) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.rule, (id, seat, sha256(ENTRY), r, ENTRY, ""));
    }

    function _resign(uint64 seat) internal view returns (bytes memory) {
        return abi.encodeCall(IGaleedVenue.resign, (id, seat, sha256(RESIGNATION), RESIGNATION));
    }

    function _ladder(uint16 unpaid, uint16 noticeBps, uint16 prepaid, uint256 fixed_) internal pure returns (Rung[] memory l) {
        l = new Rung[](2);
        l[1] = rung(unpaid, noticeBps, 0, 0, prepaid, fixed_, 1);
    }

    function _pair(uint8 side, Rung[] memory a, Rung[] memory b) internal pure returns (ClaimType[] memory c) {
        c = new ClaimType[](2);
        c[0] = ClaimType(side, 30 days, keccak256("class: the first"), 1, a);
        c[1] = ClaimType(side, 30 days, keccak256("class: the second"), 1, b);
    }

    /// The next link of the chain: the base dues moved by `up`, the escrow's terms as given.
    function _link(int256 up, uint32 dp, uint256 bond, uint32 notice) internal view returns (Amendment memory a) {
        (a.prev, a.seq, a.depositPeriods, a.bond, a.notice) = (headH, seq + 1, dp, bond, notice);
        if (up != 0) {
            a.items = new Item[](1);
            a.items[0] = Item(up, 1, 0, 0);
        }
        a.amendmentHash = keccak256(abi.encode("a5 link", id, seq + 1));
    }

    function _linkData(Amendment memory a) internal view returns (bytes memory) {
        bytes32 h = verifier.hashAmendment(a);
        return abi.encodeCall(MiknahTerm.register, (a, _word(SERVING_PK, h), _word(PAYING_PK, h)));
    }
}
