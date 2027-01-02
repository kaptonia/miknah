// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {A3World} from "./FUZZ.a3.world.t.sol";

/// Every member of the five contracts that writes nothing, asked by `staticcall` in any state a run reaches, at an
/// instance, at the logic, at the two modules, at the verifier and at the panel book: it answers, or refuses by a word of
/// its own; never by running into a write, which would answer nothing at all; and asked twice it says the same.
contract FuzzA3Views is Test {
    A3World internal w;

    function setUp() public {
        w = new A3World(4);
    }

    /// forge-config: default.fuzz.runs = 40
    function testFuzz_a3_viewsWriteNothing(uint256 seed) public {
        w.run(seed, 40);
    }

    function test_a3_viewsCampaign() public {
        w.campaign(vm.envOr("A3_SEED", uint256(1)), vm.envOr("A3_RUNS", uint256(10)), vm.envOr("A3_DEPTH", uint256(80)));
    }

    /// What `A3World` asks against the compiler's own list: every member of the five contracts is asked, or is one of the
    /// acts, which write.
    function test_a3_everyMemberIsAViewAskedOrAnAct() public view {
        string[5] memory cs = ["Miknah", "MiknahTerm", "MiknahBench", "MiknahVerifier", "MiknahPanelBook"];
        uint256 n;
        for (uint256 i = 0; i < 5; i++) {
            string memory json = vm.readFile(string.concat("out/", cs[i], ".sol/", cs[i], ".json"));
            string[] memory names_ = vm.parseJsonKeys(json, ".methodIdentifiers");
            for (uint256 j = 0; j < names_.length; j++) {
                bytes32 h = keccak256(bytes(_bare(names_[j])));
                assertTrue(_isAsked(h) != _isAct(h), string.concat(cs[i], ".", names_[j]));
                n++;
            }
        }
        assertGt(n, 60);
    }

    function _bare(string memory s) internal pure returns (string memory) {
        bytes memory b = bytes(s);
        uint256 n;
        while (b[n] != "(") n++;
        bytes memory c = new bytes(n);
        for (uint256 i = 0; i < n; i++) c[i] = b[i];
        return string(c);
    }

    function _isIn(bytes32 h, string[24] memory xs) internal pure returns (bool) {
        for (uint256 i = 0; i < 24; i++) if (bytes(xs[i]).length != 0 && keccak256(bytes(xs[i])) == h) return true;
        return false;
    }

    function _isAsked(bytes32 h) internal pure returns (bool) {
        string[24] memory a = [
            "seatOf", "outcomeOf", "advanceOf", "quoteType", "extraType", "partyRoles", "successionBook", "routeGas", "accountOf", "engage",
            "LOGIC", "PROXY_CODEHASH", "funds", "opened", "taken", "consented", "owed", "panelBook", "modules", "", "", "", "", ""
        ];
        string[24] memory b = [
            "dueOf", "status", "escrow", "head", "claimOf", "typeOf", "items", "panel", "paidOut", "hashAmendment", "amend", "digest",
            "fee", "consents", "consents2", "opens2", "placeOf", "draw", "count", "panelAt", "hashOffer", "contractId", "check", ""
        ];
        return _isIn(h, a) || _isIn(h, b);
    }

    function _isAct(bytes32 h) internal pure returns (bool) {
        string[24] memory a = [
            "init", "redraw", "pull", "acceptFunding", "take", "consent", "rule", "resign", "advance", "sweep", "accept", "commit",
            "setPayout", "withdraw", "pay", "credit", "register", "claimOnce", "fileClaim", "respondPay", "contest", "followUp", "settle", "advanceClaim"
        ];
        return _isIn(h, a) || h == keccak256("terminate") || h == keccak256("release");
    }
}
