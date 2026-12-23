// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// `opens2` (standard s2a, s5) against two reference models, slot by slot: one composed from the verifier's own
/// `consents` and the in-office test (the revision's rule written as `consents` and one more bit), one written
/// from the rule alone (an empty slot opens by the current key's call or the registry; a signed slot only by the
/// recorded key, in office). Records moved or not, senders, registered digests, and signatures by the recorded
/// key, the key in office, a stranger, over the other digest, or none; the serving side's fault first.
contract FuzzOpens is MiknahBase {
    uint256 internal constant N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364140;

    function setUp() public {
        setUpBase();
    }

    struct Side {
        uint256 pk0; // the recorded key's
        uint256 pk1; // the key in office after a move
        address key; // recorded
        address cur;
        bytes32 d;
        bytes sig;
        bool registered;
        address signer;
    }

    function _pk(uint256 seed, uint256 i) internal pure returns (uint256) {
        return 1 + uint256(keccak256(abi.encode(seed, i))) % (N - 1);
    }

    function _side(uint256 seed, uint256 base) internal returns (Side memory s) {
        s.pk0 = _pk(seed, base);
        s.pk1 = _pk(seed, base + 1);
        s.key = vm.addr(s.pk0);
        s.d = keccak256(abi.encode("digest", seed, base));
        uint256 r = uint256(keccak256(abi.encode(seed, base, "bits")));
        if (r % 3 == 0) {
            // the record moved: declare and accede
            vm.prank(s.key);
            sbook.declare(vm.addr(s.pk1));
            vm.prank(vm.addr(s.pk1));
            sbook.accede(s.key);
        } else if (r % 3 == 1 && (r >> 4) % 2 == 0) {
            // declared and not yet taken up: the key is still in office
            vm.prank(s.key);
            sbook.declare(vm.addr(s.pk1));
        }
        s.cur = sbook.current(s.key);
        if ((r >> 8) % 3 == 0) {
            vm.prank(s.cur);
            logic.consent(s.key, s.d);
            s.registered = true;
        }
        uint256 f = (r >> 16) % 6;
        if (f == 1) s.sig = _signAs(s, s.pk0, s.d); // the recorded key
        else if (f == 2) s.sig = _signAs(s, s.pk1, s.d); // the key it moved to (or would)
        else if (f == 3) s.sig = _signAs(s, _pk(seed, base + 7), s.d); // a stranger
        else if (f == 4) s.sig = _signAs(s, s.pk0, keccak256("another digest")); // the recorded key, another digest
        else if (f == 5) s.sig = hex"1234"; // malformed
    }

    function _signAs(Side memory s, uint256 pk, bytes32 d) internal returns (bytes memory) {
        s.signer = vm.addr(pk);
        return sign(pk, d);
    }

    /// The rule alone (no call into the verifier): may this slot open?
    function _rule(Side memory s, address sender, bytes32 signedOver) internal pure returns (bool) {
        if (s.key == address(0)) return false;
        if (s.sig.length == 0) return sender == s.cur || s.registered;
        if (s.cur != s.key) return false;
        return s.sig.length == 65 && s.signer == s.cur && signedOver == s.d;
    }

    function testFuzz_opens2AgainstConsents(uint256 seed, uint8 senderPick) public {
        Side memory a = _side(seed, 0);
        Side memory b = _side(seed, 100);
        if (senderPick % 11 == 0) b = a; // one record on both sides
        address[6] memory senders = [a.key, a.cur, b.key, b.cur, address(0x5A5A), address(logic)];
        address sender = senders[senderPick % 6];
        // the digest each signature was made over
        bytes32 overA = (uint256(keccak256(abi.encode(seed, 0, "bits"))) >> 16) % 6 == 4 ? keccak256("another digest") : a.d;
        bytes32 overB = (uint256(keccak256(abi.encode(seed, 100, "bits"))) >> 16) % 6 == 4 ? keccak256("another digest") : b.d;
        if (senderPick % 11 == 0) overB = overA;
        // model 1: consents and the in-office bit
        bool c1 = (a.sig.length == 0 || sbook.current(a.key) == a.key) && verifier.consents(address(logic), sender, a.key, a.d, a.sig);
        bool c2 = (b.sig.length == 0 || sbook.current(b.key) == b.key) && verifier.consents(address(logic), sender, b.key, b.d, b.sig);
        // model 2: the rule alone
        bool r1 = _rule(a, sender, overA);
        bool r2 = _rule(b, sender, overB);
        assertEq(c1, r1, "the two models, serving slot");
        assertEq(c2, r2, "the two models, paying slot");
        bytes4 want = !c1 ? MiknahVerifier.BadServingSig.selector : (!c2 ? MiknahVerifier.BadPayingSig.selector : bytes4(0));
        try verifier.opens2(address(logic), sender, a.key, a.d, a.sig, b.key, b.d, b.sig) {
            assertEq(want, bytes4(0), "opens2 opened a slot the rule refuses");
        } catch (bytes memory why) {
            assertEq(bytes4(why), want, "opens2's refusal");
        }
        // and consents2, kept for register, settle and release, reads the key in office alone
        bool k1 = verifier.consents(address(logic), sender, a.key, a.d, a.sig);
        bool k2 = verifier.consents(address(logic), sender, b.key, b.d, b.sig);
        bytes4 want2 = !k1 ? MiknahVerifier.BadServingSig.selector : (!k2 ? MiknahVerifier.BadPayingSig.selector : bytes4(0));
        try verifier.consents2(address(logic), sender, a.key, a.d, a.sig, b.key, b.d, b.sig) {
            assertEq(want2, bytes4(0));
        } catch (bytes memory why) {
            assertEq(bytes4(why), want2);
        }
    }
}
