// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Item, Amendment} from "../src/interfaces.sol";
import {MiknahBase} from "./MiknahBase.sol";

/// The verifier's `amend` against the miknah.amendment/1 criterion (standard s7: `register` refuses what `chain`
/// refuses): test/vectors/chains.json holds contracts and chains of amendments drawn at random around every
/// bound of amendment/1 s5.2, each decided by `mka chain`. Every chain is replayed here link by link: a bound
/// chain's figures are the criterion's rows, exact, and a refused chain is refused at the same link by the guard
/// that stands for the same verdict.
contract MiknahChains is MiknahBase {
    // the JSON objects, read under the type below (a typed read: the order is the one written here, whatever
    // other struct of the project carries the same member names)
    string internal constant CHAIN_TYPE =
        "ChainJ(string cap,string doc,string fee,uint256 feeBps,string feeFixed,string feeMax,string feeMin,bool inAdvance,uint256 index,LinkJ[] links,string payingTotal,uint256 period,uint256 premiumBps,RowJ[] rows,uint256 servingRowBy,string servingTotal,bytes32 termsHash,string verdict)"
        "ItemJ(string amount,string at,uint256 form,uint256 period)"
        "LinkJ(bytes32 amendmentHash,string bond,string depositExtra,uint256 depositPeriods,ItemJ[] items,string kind,uint256 notice,bytes32 prev,uint256 seq)"
        "RowJ(string counted,string deposit,string dueOf,string dues,string lf,string payingNet,string reserve,string servingNet)";

    struct ItemJ {
        string amount;
        string at;
        uint256 form;
        uint256 period;
    }

    struct LinkJ {
        bytes32 amendmentHash;
        string bond;
        string depositExtra;
        uint256 depositPeriods;
        ItemJ[] items;
        string kind;
        uint256 notice;
        bytes32 prev;
        uint256 seq;
    }

    struct RowJ {
        string counted;
        string deposit;
        string dueOf;
        string dues;
        string lf;
        string payingNet;
        string reserve;
        string servingNet;
    }

    struct ChainJ {
        string cap;
        string doc;
        string fee;
        uint256 feeBps;
        string feeFixed;
        string feeMax;
        string feeMin;
        bool inAdvance;
        uint256 index;
        LinkJ[] links;
        string payingTotal;
        uint256 period;
        uint256 premiumBps;
        RowJ[] rows;
        uint256 servingRowBy;
        string servingTotal;
        bytes32 termsHash;
        string verdict;
    }

    function setUp() public {
        setUpBase();
    }

    function _guard(string memory verdict) internal pure returns (uint8) {
        bytes32 v = keccak256(bytes(verdict));
        if (v == keccak256("CHAIN_SEQ")) return 1;
        if (v == keccak256("CHAIN_PREV")) return 2;
        if (v == keccak256("CHAIN_ITEMS")) return 4;
        if (v == keccak256("CHAIN_DUES")) return 5;
        if (v == keccak256("CHAIN_DEPOSIT")) return 6;
        if (v == keccak256("CHAIN_BOND")) return 7;
        if (v == keccak256("CHAIN_CAP")) return 8;
        if (v == keccak256("CHAIN_OVERFLOW")) return 9;
        return 0;
    }

    function _amendment(LinkJ memory l) internal pure returns (Amendment memory a, uint256 own) {
        a.prev = l.prev;
        a.seq = uint32(l.seq);
        a.items = new Item[](l.items.length);
        for (uint256 j = 0; j < l.items.length; j++) {
            ItemJ memory it = l.items[j];
            a.items[j] = Item(vm.parseInt(it.amount), uint8(it.form), uint32(it.period), uint64(vm.parseUint(it.at)));
            if (it.form == 2) own++;
        }
        a.depositPeriods = uint32(l.depositPeriods);
        a.depositExtra = vm.parseInt(l.depositExtra);
        a.bond = vm.parseUint(l.bond);
        a.notice = uint32(l.notice);
        a.amendmentHash = l.amendmentHash;
    }

    /// A net as the criterion writes it against what comes in and what goes out.
    function _net(string memory net, uint256 in_, uint256 out_, string memory what) internal pure {
        bytes memory b = bytes(net);
        if (b.length != 0 && b[0] == "-") {
            bytes memory m = new bytes(b.length - 1);
            for (uint256 i = 1; i < b.length; i++) m[i - 1] = b[i];
            assertEq(out_, vm.parseUint(string(m)), what);
            assertEq(in_, 0, what);
        } else {
            assertEq(in_, vm.parseUint(net), what);
            assertEq(out_, 0, what);
        }
    }

    function test_chains() public {
        ChainJ[] memory cs = abi.decode(vm.parseJsonTypeArray(vm.readFile("test/vectors/chains.json"), ".chains", CHAIN_TYPE), (ChainJ[]));
        uint256[10] memory seen;
        uint256 links;
        for (uint256 i = 0; i < cs.length; i++) {
            ChainJ memory c = cs[i];
            MiknahVerifier.Head memory h;
            h.hash = c.termsHash;
            h.dues = vm.parseUint(c.fee);
            h.payingTotal = vm.parseUint(c.payingTotal);
            h.servingTotal = vm.parseUint(c.servingTotal);
            h.period = uint32(c.period);
            h.inAdvance = c.inAdvance;
            h.servingRowBy = uint8(c.servingRowBy);
            h.premiumBps = c.premiumBps;
            h.feeBps = c.feeBps;
            h.feeFixed = vm.parseUint(c.feeFixed);
            h.feeMin = vm.parseUint(c.feeMin);
            h.feeMax = vm.parseUint(c.feeMax);
            h.cap = vm.parseUint(c.cap);
            uint8 g = _guard(c.verdict);
            bool bound = keccak256(bytes(c.verdict)) == keccak256("CHAIN_BOUND");
            assertTrue(bound || g != 0, string.concat("a verdict `amend` decides: ", c.doc));
            seen[g]++;
            if (bound) assertEq(c.rows.length, c.links.length + 1, "one row for the head and one for each link");
            for (uint256 j = 0; j < c.links.length; j++) {
                (Amendment memory a, uint256 own) = _amendment(c.links[j]);
                if (!bound && j == c.index) {
                    vm.expectRevert(abi.encodeWithSelector(MiknahVerifier.BadAmendment.selector, g));
                    verifier.amend(h, a);
                    break;
                }
                MiknahVerifier.Link memory k = verifier.amend(h, a);
                links++;
                if (bound) {
                    RowJ memory r = c.rows[j + 1];
                    string memory at = string.concat(c.doc, " link ", vm.toString(j));
                    assertEq(k.dues, vm.parseUint(r.dues), string.concat("dues: ", at));
                    assertEq(k.counted, vm.parseUint(r.counted), string.concat("counted: ", at));
                    assertEq(k.deposit, vm.parseUint(r.deposit), string.concat("deposit: ", at));
                    assertEq(k.reserve, vm.parseUint(r.reserve), string.concat("reserve: ", at));
                    assertEq(k.lf, vm.parseUint(r.lf), string.concat("lf: ", at));
                    // floor(dues * premiumBps / 10000) with no product above 2^256 - 1
                    uint256 prem = (k.dues / 10000) * h.premiumBps + ((k.dues % 10000) * h.premiumBps) / 10000;
                    assertEq(k.dues + prem, vm.parseUint(r.dueOf), string.concat("dueOf: ", at));
                    _net(r.payingNet, k.payingIn, k.payingOut, string.concat("payingNet: ", at));
                    _net(r.servingNet, k.servingIn, k.servingOut, string.concat("servingNet: ", at));
                }
                h.hash = a.amendmentHash;
                h.seq = a.seq;
                h.dues = k.dues;
                h.ownSum = k.ownSum;
                h.ownCount += own;
                h.payingTotal = k.payingTotal;
                h.servingTotal = k.servingTotal;
            }
        }
        assertTrue(cs.length >= 200 && links >= 200, "chain file read");
        assertTrue(seen[0] >= 40, "bound chains");
        for (uint256 g = 1; g < 10; g++) {
            if (g != 3) assertTrue(seen[g] != 0, string.concat("a chain refused by guard ", vm.toString(g)));
        }
    }
}
