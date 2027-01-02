// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {ContractTerms, Item, Amendment} from "../src/interfaces.sol";

/// ADV seat, round A4: one contract, both sides' keys at hand, links signed by both and sent by a stranger.
abstract contract AdvA4Kit is MiknahBase {
    uint256 internal constant TX_CAP = 16_777_216; // EIP-7825
    address internal constant STRANGER = address(0x57A6);

    Miknah internal inst;
    MiknahTerm internal tm;
    MiknahBench internal bn;
    bytes32 internal id;
    bytes32 internal headH;
    uint32 internal seq;
    uint256[2] internal pk; // each side's key in office
    Amendment internal lk; // the link under construction

    function _begin(ContractTerms memory t, bytes memory quote) internal {
        (inst, id) = open(t, quote);
        (tm, bn) = (term(inst), MiknahBench(address(inst)));
        (headH, seq) = (t.offer.termsHash, 0);
        (pk[0], pk[1]) = (SERVING_PK, PAYING_PK);
    }

    function _as(address who, bytes memory data) internal returns (bool ok, bytes memory ret) {
        vm.prank(who, who);
        (ok, ret) = address(inst).call(data);
    }

    function _must(address who, bytes memory data, string memory what) internal returns (bytes memory ret) {
        bool ok;
        (ok, ret) = _as(who, data);
        if (!ok) emit log_named_bytes(what, ret);
        require(ok, what);
    }

    function _s() internal view returns (address) {
        return vm.addr(pk[0]);
    }

    function _p() internal view returns (address) {
        return vm.addr(pk[1]);
    }

    /// An empty next link in `lk`.
    function _newLink(uint32 dp, int256 dx, uint256 bond, uint32 notice) internal {
        delete lk;
        lk.prev = headH;
        lk.seq = seq + 1;
        (lk.depositPeriods, lk.depositExtra, lk.bond, lk.notice) = (dp, dx, bond, notice);
        lk.amendmentHash = keccak256(abi.encode("link", seq + 1, id));
    }

    function _item(int256 amount, uint8 form, uint32 per, uint64 at) internal {
        lk.items.push(Item(amount, form, per, at));
    }

    /// The register calldata of `lk` under both sides' signatures.
    function _linkData() internal view returns (bytes memory) {
        bytes32 d = verifier.digest(address(inst), verifier.hashAmendment(lk));
        return abi.encodeCall(MiknahTerm.register, (lk, sign(pk[0], d), sign(pk[1], d)));
    }

    function _register() internal returns (bool ok, bytes memory ret) {
        (ok, ret) = _as(STRANGER, _linkData());
        if (ok) (headH, seq) = (lk.amendmentHash, lk.seq);
    }

    function _fileData(uint8 ty, uint8 rg) internal pure returns (bytes memory) {
        uint8[] memory a = new uint8[](1);
        uint8[] memory b = new uint8[](1);
        (a[0], b[0]) = (ty, rg);
        return abi.encodeCall(MiknahTerm.fileClaim, (a, b, new bytes[](1)));
    }

    function _resign(address j, uint64 seat) internal returns (bool ok, bytes memory ret) {
        (ok, ret) = _as(j, abi.encodeCall(Miknah.resign, (id, seat, sha256(RESIGNATION), RESIGNATION)));
    }

    function _coolAll() internal {
        vm.cool(address(inst));
        vm.cool(address(logic));
        vm.cool(address(verifier));
        vm.cool(address(termModule));
        vm.cool(address(benchModule));
        vm.cool(address(tok));
        vm.cool(SUCCESSION);
    }

    /// 21,000 and the calldata at 4 and 16 a byte.
    function _txGas(bytes memory data) internal pure returns (uint256 g) {
        g = 21_000;
        for (uint256 i = 0; i < data.length; i++) g += data[i] == 0 ? 4 : 16;
    }

    /// One call as a whole transaction, read cold.
    function _cold(address who, bytes memory data, uint256 cap) internal returns (bool ok, uint256 used, bytes memory ret) {
        _coolAll();
        uint256 g = _txGas(data);
        vm.prank(who, who);
        uint256 g0 = gasleft();
        (ok, ret) = address(inst).call{gas: cap - g}(data);
        used = g0 - gasleft() + g;
    }
}
