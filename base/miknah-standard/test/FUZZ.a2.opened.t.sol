// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test, console2} from "forge-std/Test.sol";
import {MiknahBase} from "./MiknahBase.sol";
import {Miknah} from "../src/Miknah.sol";
import {MiknahTerm} from "../src/MiknahTerm.sol";
import {MiknahBench} from "../src/MiknahBench.sol";
import {MiknahStore} from "../src/MiknahStore.sol";
import {MiknahVerifier} from "../src/MiknahVerifier.sol";
import {Candidate, ContractTerms} from "../src/interfaces.sol";
import {FuzzToken, FuzzFeed} from "./Fuzz.Support.sol";
import {A2Pools, A2Writer, A2Slots, A2Calls} from "./FUZZ.a2.support.t.sol";

/// Calls for another and then undoes it, or lets it stand.
contract A2Undo {
    error Undone(bool ok);

    function run(address to, bytes calldata data, bool undo) external returns (bool ok) {
        (ok,) = to.call(data);
        if (undo) revert Undone(ok);
    }
}

/// Nine contracts under six offers, signed by both sides and opened in any order, well or badly: every way an `init`
/// is refused before the logic records it (address, expiry, quote, either consent, funds not bound, an offer used) and
/// after (a stale rate, a panel handed to a named judge, either side's allowance, balance, a token that takes a fee or
/// answers false, too little gas, a caller that undoes the call, a second `init` from inside the token's transfer).
/// After every act the logic's two records are read whole: `opened` is the accounts whose `init` landed and stood,
/// `taken` the offers they opened under, and no other key of either map is set.
contract A2OpenHandler is MiknahBase {
    uint256 internal constant NC = 9;
    uint256 internal constant NO = 6;

    struct K {
        uint256 expiry;
        bytes quote;
        bytes32 id;
        bytes32 oh;
        address at;
        uint8 offer;
        bool priced;
        uint256 payingPart;
        uint256 servingPart;
        address pf;
        address sf;
    }

    K[] internal ks;
    FuzzToken internal tk;
    FuzzFeed internal feed;
    A2Undo internal undo;
    A2Writer internal writer;
    A2Slots internal slots;
    address internal constant SF = address(0x5F01); // funds that are places, bound to the keys
    address internal constant PF = address(0xBF01);
    address internal constant UNBOUND = address(0xBF02);
    address internal constant ANYONE = address(0xA11);
    address internal constant BYSTANDER = address(0xB1577A);
    bool internal byEtch;
    uint256 internal start;

    // the model
    bool[NC] public stood; // this contract's init landed and stood
    bool[NO] public used;
    uint256 public opens;
    string internal broken;

    // the reach
    mapping(bytes32 => uint256) internal tally;
    string[] internal tallies;
    bytes4[] internal sels;
    mapping(bytes4 => uint256) internal selN;

    constructor(bool byEtch_) {
        byEtch = byEtch_;
        setUpBase();
        tk = new FuzzToken();
        tk.setLogic(address(logic));
        feed = new FuzzFeed();
        feed.set(1e8, 8, vm.getBlockTimestamp());
        undo = new A2Undo();
        writer = new A2Writer();
        slots = new A2Slots();
        address[5] memory fs = [SERVING, PAYING, SF, PF, UNBOUND];
        for (uint256 i = 0; i < 5; i++) {
            tk.mint(fs[i], 1e30);
            vm.prank(fs[i]);
            tk.approve(address(logic), type(uint256).max);
        }
        tk.mint(BYSTANDER, 1e30);
        vm.prank(BYSTANDER);
        tk.approve(address(logic), type(uint256).max);
        vm.prank(SF);
        logic.acceptFunding(SERVING);
        vm.prank(PF);
        logic.acceptFunding(PAYING);
        start = vm.getBlockTimestamp();
        for (uint256 q = 0; q < NC; q++) _add(q);
        require(ks.length == NC, "nine");
        _recordFrom();
    }

    function _quote(bool priced) internal view returns (bytes memory) {
        Q memory q = defaultQuote(true);
        q.token = address(tk);
        if (priced) (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) = (address(tok), address(feed), address(feed), 1 days);
        return encodeQuote(q);
    }

    /// Contract `j`'s terms, the same at every call. Offer 0, open, two candidates: three contracts of it. Offer 1,
    /// open, whose serving side brings nothing: two. The others one each: 2, a named offer on outside funds, each side
    /// paying its own row; 3, priced by a feed; 4, whose paying fund never bound itself; 5, that expires soon.
    function _termsOf(uint256 j) internal returns (ContractTerms memory t) {
        uint256 o = _offerOf(j);
        t = namedTerms(JUDGE_A, _quote(o == 3));
        t.offer.token = address(tk);
        t.offer.nonce = 1000 + o;
        t.offer.expiry = start + (o == 5 ? 2 days : 40 days);
        if (o == 0) {
            Candidate memory c = t.offer.candidates[0];
            t.offer.candidates = new Candidate[](2);
            t.offer.candidates[0] = c;
            t.offer.candidates[1] = Candidate(address(0x10D6E2), c.guild, c.amanahHash, c.quoteHash);
            if (j != 0) t.pick = 1;
        }
        if (o == 1) t.offer.bond = 0;
        if (j == 2 || j == 4) t.payingFund = PF;
        if (o == 2) {
            (t.offer.servingFund, t.payingFund, t.offer.payingKey, t.offer.payingFund) = (SF, PF, PAYING, PF);
            t.offer.servingRowBy = 1;
        }
        if (o == 4) t.payingFund = UNBOUND;
    }

    function _offerOf(uint256 j) internal pure returns (uint256) {
        return j < 3 ? 0 : (j < 5 ? 1 : j - 3);
    }

    /// The two parts are written out from standard s2 and s5: three periods of 100, their standby fee of one per
    /// cent, fees of ten per cent of the larger escrow (no less than 5, no more than 500), and the bond.
    function _add(uint256 j) internal {
        ContractTerms memory t = _termsOf(j);
        (uint8 offer, bool priced) = (uint8(_offerOf(j)), _offerOf(j) == 3);
        K storage k = ks.push();
        k.expiry = t.offer.expiry;
        k.quote = _quote(priced);
        (k.id, k.oh) = contractIdOf(t);
        k.at = instanceOf(t);
        (k.offer, k.priced) = (offer, priced);
        uint256 lf = 30 ether;
        k.payingPart = 300 ether + 3 ether + (t.offer.servingRowBy == 0 ? 2 : 1) * lf;
        k.servingPart = t.offer.bond + (t.offer.servingRowBy == 1 ? lf : 0);
        (k.pf, k.sf) = (t.payingFund, t.offer.servingFund);
        for (uint256 i = 0; i + 1 < ks.length; i++) {
            require(ks[i].at != k.at, "one address each");
            require((ks[i].oh == k.oh) == (ks[i].offer == offer), "offers as grouped");
        }
    }

    // ------------------------------------------------------------------ the two records, read whole

    function _recordFrom() internal {
        vm.stopMappingRecording();
        vm.startMappingRecording();
    }

    function _setIn(uint256 slot) internal view returns (uint256 n) {
        uint256 len = vm.getMappingLength(address(logic), bytes32(slot));
        for (uint256 i = 0; i < len; i++) if (vm.load(address(logic), vm.getMappingSlotAt(address(logic), bytes32(slot), i)) != bytes32(0)) n++;
    }

    function fault() external view returns (string memory) {
        return broken;
    }

    function _bad(string memory what) internal {
        if (bytes(broken).length == 0) broken = what;
    }

    /// The model against the logic. The offers used are counted once however many contracts stand under them, which is
    /// one: a second contract under an offer never stood.
    function check(string memory what) public {
        uint256 nUsed;
        for (uint256 j = 0; j < NC; j++) {
            if (logic.opened(ks[j].at) != stood[j]) _bad(string.concat("opened differs from the inits that landed, after ", what));
            uint8 phase = ks[j].at.code.length == 0 ? 0 : MiknahBench(ks[j].at).status().phase;
            if ((phase != 0) != stood[j]) _bad(string.concat("an instance's phase differs from its init, after ", what));
            if (logic.taken(ks[j].oh) != used[ks[j].offer]) _bad(string.concat("taken differs from the offers opened under, after ", what));
            if (logic.taken(ks[j].id)) _bad("a contract's id is marked as an offer");
            for (uint256 i = 0; i < j; i++) if (stood[i] && stood[j] && ks[i].offer == ks[j].offer) _bad("two contracts stand under one offer");
        }
        for (uint256 o = 0; o < NO; o++) if (used[o]) nUsed++;
        if (_setIn(slots.opened()) != opens || nUsed != opens) _bad(string.concat("the record of instances has another key set, after ", what));
        if (_setIn(slots.taken()) != opens) _bad(string.concat("the record of offers has another key set, after ", what));
        if (tk.realBalance(BYSTANDER) != 1e30) _bad(string.concat("a stranger's tokens moved, after ", what));
        if (tk.realBalance(address(logic)) != 0) _bad("the logic holds tokens");
    }

    function _count(string memory name) internal {
        bytes32 h = keccak256(bytes(name));
        if (tally[h] == 0) tallies.push(name);
        tally[h]++;
    }

    function report() external view {
        for (uint256 i = 0; i < tallies.length; i++) console2.log(tallies[i], tally[keccak256(bytes(tallies[i]))]);
        for (uint256 i = 0; i < sels.length; i++) {
            console2.logBytes4(sels[i]);
            console2.log("  refusals", selN[sels[i]]);
        }
    }

    function tallyOf(string memory name) external view returns (uint256) {
        return tally[keccak256(bytes(name))];
    }

    // ------------------------------------------------------------------ the acts

    function _r(uint256 s, uint256 i) internal pure returns (uint256) {
        return uint256(keccak256(abi.encode(s, i)));
    }

    function _deployed(uint256 j) internal {
        if (ks[j].at.code.length != 0) return;
        // a campaign's acts create no account (see A2Handler): the proxy's forty-five bytes over empty storage are what
        // the deployer would have left
        if (byEtch) vm.etch(ks[j].at, abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"));
        else assertEq(deployThrough(ks[j].id, proxyInitcode()), ks[j].at);
    }

    /// What `init` needs of the world, by the standard's own words: whether it lands.
    function _would(uint256 j) internal view returns (bool) {
        K storage k = ks[j];
        if (stood[j] || used[k.offer] || vm.getBlockTimestamp() > k.expiry || k.pf == UNBOUND) return false;
        if (k.priced && (feed.updatedAt() + 1 days < vm.getBlockTimestamp() || feed.answer() <= 0)) return false;
        if (tk.retMode() == 2 || tk.feeBps() != 0) return false;
        return _covers(k.pf, k.payingPart) && _covers(k.sf, k.servingPart);
    }

    function _covers(address f, uint256 v) internal view returns (bool) {
        return v == 0 || (tk.allowance(f, address(logic)) >= v && tk.realBalance(f) >= v);
    }

    /// An `init` of contract `j`, handed bad in the way `how` names: 0 as signed.
    function _init(uint256 j, uint256 how, uint256 r) internal returns (bytes memory) {
        K storage k = ks[j];
        ContractTerms memory t = _termsOf(j);
        bytes memory quote = k.quote;
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        address[] memory members;
        bytes32[] memory words;
        if (how == 1) ss[r % 64] ^= bytes1(0x01);
        else if (how == 2) ps[r % 64] ^= bytes1(0x01);
        else if (how == 3) (ss, ps) = (ps, ss);
        else if (how == 4) quote[32 * (r % 14) + 31] ^= bytes1(0x01);
        else if (how == 5) (members, words) = (new address[](1), new bytes32[](1)); // refused after the logic's record
        else if (how == 6) t = _termsOf((j + 1 + r % (NC - 1)) % NC); // another contract's terms, at this address
        else if (how == 7) t.offer.fee += 1;
        else if (how == 8) t.payingKey = address(0);
        return abi.encodeCall(Miknah.init, (t, quote, ss, ps, members, words));
    }

    function _landed(uint256 j) internal {
        if (stood[j] || used[ks[j].offer]) _bad("an init landed twice, or under a used offer");
        (stood[j], used[ks[j].offer]) = (true, true);
        opens++;
        _count("init landed");
    }

    function _refused(bytes memory ret) internal {
        bytes4 s = ret.length >= 4 ? bytes4(ret) : bytes4(0);
        if (selN[s] == 0) sels.push(s);
        selN[s]++;
        _count("init refused");
    }

    function step(uint256 r) external {
        uint256 j = (r >> 8) % NC;
        uint256 k = r % 32;
        uint256 x = uint256(keccak256(abi.encode(r)));
        string memory name;
        if (k < 9) {
            name = "init as signed";
            _deployed(j);
            bool would = _would(j);
            (bool ok, bytes memory ret) = ks[j].at.call(_init(j, 0, 0));
            if (ok != would) _bad(string.concat("init landed against the model, or was refused against it: ", vm.toString(ret)));
            if (ok) _landed(j);
            else _refused(ret);
        } else if (k < 14) {
            name = "init handed badly";
            _deployed(j);
            (bool ok, bytes memory ret) = ks[j].at.call(_init(j, 1 + x % 8, x >> 8));
            if (ok) _bad("a bad init landed");
            else _refused(ret);
        } else if (k == 14) {
            name = "init short of gas";
            _deployed(j);
            bool would = _would(j);
            (bool ok, bytes memory ret) = ks[j].at.call{gas: 100_000 + x % 1_600_000}(_init(j, 0, 0));
            if (ok && !would) _bad("a starved init landed against the model");
            if (ok) _landed(j);
            else _refused(ret);
        } else if (k == 15 || k == 16) {
            name = "init undone by its caller";
            _deployed(j);
            bool would = _would(j);
            (bool ok, bytes memory ret) = address(undo).call(abi.encodeCall(A2Undo.run, (ks[j].at, _init(j, 0, 0), true)));
            if (ok) _bad("the undoing did not revert");
            if (abi.decode(_tail(ret), (bool)) != would) _bad("the undone init against the model");
            if (would) _count("init landed and undone");
        } else if (k < 20) {
            name = "init from inside a transfer";
            _nested(j, x);
        } else if (k == 20) {
            name = "init of an account of the proxy's code elsewhere";
            _forgedInit(j, x);
        } else if (k == 21) {
            name = "take and pull straight";
            _straight(j, x);
        } else if (k < 24) {
            name = "allowance";
            address f = [SERVING, PAYING, SF, PF][x % 4];
            uint256 v = [uint256(0), 1, 29 ether, 49 ether, 332 ether, 362 ether, type(uint256).max, type(uint256).max][(x >> 8) % 8];
            vm.prank(f);
            tk.approve(address(logic), v);
        } else if (k == 24) {
            name = "the token's answers";
            uint256 m = x % 6;
            tk.setRet(m == 0 ? 2 : (m == 1 ? 1 : 0));
            tk.setFee(m == 2 ? 1 : 0);
        } else if (k == 25) {
            name = "balance";
            address f = [SERVING, PAYING, SF, PF][x % 4];
            if ((x >> 8) % 3 == 0) tk.shrink(f, type(uint256).max);
            else tk.mint(f, 1e30);
        } else if (k == 26) {
            name = "the feed";
            feed.set(x % 5 == 0 ? int256(0) : int256(1e8), 8, vm.getBlockTimestamp() - (x >> 8) % 3 days);
        } else if (k < 29) {
            name = "time";
            vm.warp(vm.getBlockTimestamp() + (k == 27 ? x % 6 hours : x % 9 days));
        } else {
            name = "an act that pulls";
            _pays(j);
        }
        _count(name);
        check(name);
    }

    function _tail(bytes memory ret) internal pure returns (bytes memory out) {
        out = new bytes(ret.length - 4);
        for (uint256 i = 0; i < out.length; i++) out[i] = ret[i + 4];
    }

    /// While contract `j` pulls its money in, the token calls `init` of another signed contract, or of `j` itself, or
    /// the logic: whatever comes of the call inside, it leaves no record, for the logic's `pull` is taken.
    function _nested(uint256 j, uint256 x) internal {
        _deployed(j);
        uint256 i = x % NC;
        _deployed(i);
        uint256 tried = tk.hookTried();
        uint256 landed0 = tk.hookLanded();
        bytes memory inner = (x >> 8) % 4 == 0 ? abi.encodeCall(Miknah.take, (ks[i].id, ks[i].oh)) : _init(i, 0, 0);
        tk.setHook((x >> 8) % 4 == 0 ? address(logic) : ks[i].at, inner, false);
        bool would = _would(j);
        (bool ok, bytes memory ret) = ks[j].at.call(_init(j, 0, 0));
        tk.setHook(address(0), "", false);
        if (tk.hookLanded() != landed0) _bad("a call from inside the transfer landed");
        if (ok != would) _bad("init with a hooked token against the model");
        if (ok) _landed(j);
        else _refused(ret);
        if (tk.hookTried() != tried) _count("a call from inside a pull");
    }

    /// The proxy's code over storage of anyone's writing, handed a contract both sides signed.
    function _forgedInit(uint256 j, uint256 x) internal {
        address f = address(uint160(uint256(keccak256(abi.encode("forged", x)))));
        A2Pools memory p;
        p.who = new address[](4);
        (p.who[0], p.who[1], p.who[2], p.who[3]) = (ANYONE, SERVING, PAYING, BYSTANDER);
        p.logics = new address[](1);
        p.logics[0] = address(logic);
        p.tokens = new address[](1);
        p.tokens[0] = address(tk);
        p.ids = new bytes32[](2);
        (p.ids[0], p.ids[1]) = (ks[j].id, ks[j].oh);
        p.big = 1000 ether;
        if (x % 3 != 0) {
            vm.etch(f, address(writer).code);
            A2Writer(f).write(x, p, ANYONE, BYSTANDER);
        }
        vm.etch(f, abi.encodePacked(hex"363d3d373d3d3d363d73", address(logic), hex"5af43d82803e903d91602b57fd5bf3"));
        (bool ok,) = f.call(_init(j, 0, 0));
        if (ok || logic.opened(f)) _bad("a forged account opened a contract");
        for (uint256 i = 0; i < 4; i++) {
            bytes memory data = A2Calls.make(f, _r(x, i), p.who, p.tokens, p.ids, "").data; // it reads, which would take the prank
            vm.prank(ANYONE, ANYONE);
            (ok,) = f.call{gas: 20_000_000}(data);
        }
        if (logic.opened(f)) _bad("a forged account is recorded");
    }

    function _straight(uint256 j, uint256 x) internal {
        address[6] memory w = [ANYONE, ks[j].at, PAYING, SF, address(undo), address(logic)];
        address caller = w[x % 6];
        // a proxy at a contract's own address calls `take` from its `init` alone, and `pull` once it is recorded
        bool own = caller == ks[j].at;
        bytes32 salt = own ? ks[(j + 1) % NC].id : ks[j].id;
        vm.prank(caller);
        (bool ok, bytes memory ret) = address(logic).call(abi.encodeCall(Miknah.take, (salt, ks[j].oh)));
        if (ok || bytes4(ret) != MiknahStore.NotInstance.selector) _bad("take from a caller that is no instance");
        if (own && stood[j]) return;
        vm.prank(caller);
        (ok, ret) = address(logic).call(abi.encodeCall(Miknah.pull, (BYSTANDER, BYSTANDER, address(tk), 1)));
        if (ok || bytes4(ret) != MiknahStore.NotInstance.selector) _bad("pull from a caller that is no instance");
    }

    /// `pull` serves the contracts that stand and no other: the first period of each, paid by its paying side.
    function _pays(uint256 j) internal {
        _deployed(j);
        uint64 n = stood[j] ? MiknahBench(ks[j].at).status().settled : 0;
        address pf = ks[j].pf;
        uint256 b = tk.realBalance(pf);
        vm.prank(PAYING);
        (bool ok,) = ks[j].at.call(abi.encodeCall(MiknahTerm.pay, (n)));
        if (ok && !stood[j]) _bad("a contract that never opened was paid into");
        if (b - tk.realBalance(pf) != (ok ? 101 ether : 0)) _bad("a period's dues and standby fee are 101");
        if (ok) _count("pay landed");
    }
}

contract FuzzA2Opened is Test {
    function _run(A2OpenHandler h, uint256 seed, uint256 depth) internal {
        for (uint256 d = 0; d < depth; d++) h.step(uint256(keccak256(abi.encode(seed, d))));
        assertEq(h.fault(), "");
    }

    /// `opened` is the inits that landed and stood, and `taken` the offers they opened under, after any acts.
    function testFuzz_a2_openedIsTheInitsThatStood(uint256 seed) public {
        _run(new A2OpenHandler(false), seed, 48);
    }

    /// The same as one campaign with its tallies.
    function test_a2_openedCampaign() public {
        uint256 seed = vm.envOr("A2_SEED", uint256(1));
        uint256 runs = vm.envOr("A2_RUNS", uint256(12));
        uint256 depth = vm.envOr("A2_DEPTH", uint256(64));
        string[7] memory names = ["init landed", "init refused", "init landed and undone", "init handed badly", "a call from inside a pull", "init short of gas", "pay landed"];
        uint256[7] memory n;
        for (uint256 q = 0; q < runs; q++) {
            uint256 snap = vm.snapshotState();
            A2OpenHandler h = new A2OpenHandler(false);
            _run(h, uint256(keccak256(abi.encode("opened", seed, q))), depth);
            for (uint256 i = 0; i < 7; i++) n[i] += h.tallyOf(names[i]);
            if (q == 0) h.report();
            vm.revertToStateAndDelete(snap);
        }
        console2.log("steps", runs * depth);
        for (uint256 i = 0; i < 7; i++) {
            console2.log(names[i], n[i]);
            assertGt(n[i], 0, names[i]);
        }
    }
}

/// The same handler under forge's own campaign; its acts create no account.
contract A2OpenedInv is Test {
    A2OpenHandler internal h;

    function setUp() public {
        h = new A2OpenHandler(true);
        targetContract(address(h));
        bytes4[] memory on = new bytes4[](1);
        on[0] = A2OpenHandler.step.selector;
        targetSelector(FuzzSelector(address(h), on));
    }

    function invariant_openedIsTheInitsThatStood() public {
        assertEq(h.fault(), "");
        h.check("the campaign");
        assertEq(h.fault(), "");
    }
}

/// Standard s5: a call that breaks several of `init`'s rules is refused under the earliest of them in the order the
/// document writes, but that a stale price goes before the funds' bindings; and whatever it breaks, the logic's two
/// records stand as they stood. A call that breaks none opens the contract.
contract FuzzA2Order is MiknahBase {
    FuzzFeed internal feed;
    Miknah internal old;
    address internal constant UNBOUND = address(0xBF02);

    function setUp() public {
        setUpBase();
        feed = new FuzzFeed();
        (old,,,) = openLive();
        tok.mint(UNBOUND, 1e30);
        vm.prank(UNBOUND);
        tok.approve(address(logic), type(uint256).max);
    }

    uint256 internal constant ALREADY = 1;
    uint256 internal constant ADDRESS = 2;
    uint256 internal constant EXPIRED = 4;
    uint256 internal constant TERMS = 8;
    uint256 internal constant PARTY = 16;
    uint256 internal constant QUOTE = 32;
    uint256 internal constant SERVES = 64;
    uint256 internal constant PAYS = 128;
    uint256 internal constant FUND = 256;
    uint256 internal constant TAKEN = 512;
    uint256 internal constant STALE = 1024;
    uint256 internal constant CAP = 2048;
    uint256 internal constant PANEL = 4096;
    uint256 internal constant MONEY = 8192;

    function _expected(uint256 m) internal pure returns (bytes memory) {
        if (m & ALREADY != 0) return abi.encodeWithSelector(MiknahStore.AlreadyInitialized.selector);
        if (m & ADDRESS != 0) return abi.encodeWithSelector(MiknahVerifier.WrongAddress.selector);
        if (m & EXPIRED != 0) return abi.encodeWithSelector(MiknahStore.Expired.selector);
        if (m & TERMS != 0) return abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(5));
        if (m & PARTY != 0) return abi.encodeWithSelector(MiknahStore.PartyJudge.selector);
        if (m & QUOTE != 0) return abi.encodeWithSelector(MiknahStore.BadQuote.selector);
        if (m & SERVES != 0) return abi.encodeWithSelector(MiknahVerifier.BadServingSig.selector);
        if (m & PAYS != 0) return abi.encodeWithSelector(MiknahVerifier.BadPayingSig.selector);
        if (m & FUND != 0 && m & STALE == 0) return abi.encodeWithSelector(MiknahStore.FundUnbound.selector);
        if (m & TAKEN != 0) return abi.encodeWithSelector(MiknahStore.OfferTaken.selector);
        if (m & STALE != 0) return abi.encodeWithSelector(MiknahStore.RateStale.selector);
        if (m & CAP != 0) return abi.encodeWithSelector(MiknahStore.OverCap.selector);
        if (m & PANEL != 0) return abi.encodeWithSelector(MiknahStore.BadTerms.selector, uint8(21));
        if (m & MONEY != 0) return abi.encodeWithSelector(MiknahStore.TransferFailed.selector);
        return "";
    }

    function testFuzz_a2_theEarliestRefusal(uint256 seed) public {
        // each rule broken with a chance of its own, so that few and many meet
        uint256 m;
        uint256 thin = 2 + uint256(keccak256(abi.encode(seed, "thin"))) % 6;
        for (uint256 i = 0; i < 14; i++) if (uint256(keccak256(abi.encode(seed, i))) % thin == 0) m |= 1 << i;
        _refusal(m, seed);
    }

    /// Every pair of rules, and every rule alone.
    function test_a2_everyPairOfRefusals() public {
        for (uint256 i = 0; i < 14; i++) {
            for (uint256 j = i; j < 14; j++) {
                uint256 snap = vm.snapshotState();
                _refusal((1 << i) | (1 << j), i);
                vm.revertToStateAndDelete(snap);
            }
        }
    }

    function _refusal(uint256 m, uint256 seed) internal {
        Q memory q = defaultQuote(true);
        if (m & STALE != 0 || seed % 3 == 0) {
            (q.feeUnit, q.feedToken, q.feedUnit, q.maxStale) = (address(tok), address(feed), address(feed), 1 days);
        }
        if (m & CAP != 0) q.amountCap = 1;
        bytes memory quote = encodeQuote(q);
        ContractTerms memory t = namedTerms(JUDGE_A, quote);
        if (m & TERMS != 0) t.offer.notice = 0;
        if (m & FUND != 0) t.payingFund = UNBOUND;
        (bytes32 id, bytes32 oh) = contractIdOf(t);
        address at = m & ALREADY != 0 ? address(old) : address(deployProxy(t));
        if (m & ADDRESS != 0 && m & ALREADY == 0) at = deployThrough(keccak256("elsewhere"), proxyInitcode());
        bytes memory ss = servingSig(t);
        bytes memory ps = payingSig(t);
        if (m & SERVES != 0) ss[seed % 64] ^= bytes1(0x01);
        if (m & PAYS != 0) ps[seed % 64] ^= bytes1(0x01);
        if (m & QUOTE != 0) quote[32 * (seed % 14) + 31] ^= bytes1(0x01);
        if (m & EXPIRED != 0) vm.warp(vm.getBlockTimestamp() + 31 days);
        feed.set(1e8, 8, vm.getBlockTimestamp() - (m & STALE != 0 ? 1 days + 1 : seed % 1 days));
        if (m & PARTY != 0) {
            // the judge's record is taken up by the paying side's key
            vm.prank(JUDGE_A);
            sbook.declare(PAYING);
            vm.prank(PAYING);
            sbook.accede(JUDGE_A);
        }
        if (m & TAKEN != 0) {
            address other = deployThrough(keccak256("the first under the offer"), proxyInitcode());
            vm.prank(other);
            logic.take(keccak256("the first under the offer"), oh);
        }
        if (m & MONEY != 0) {
            vm.prank(m & FUND != 0 ? UNBOUND : PAYING);
            tok.approve(address(logic), 1);
        }
        address[] memory members = new address[](m & PANEL != 0 ? 1 : 0);
        bytes32[] memory words = new bytes32[](members.length);
        bytes memory want = _expected(m);
        (bool ok, bytes memory ret) = at.call(abi.encodeCall(Miknah.init, (t, quote, ss, ps, members, words)));
        assertEq(ok, want.length == 0, "lands where nothing is broken");
        if (!ok) assertEq(ret, want, "the earliest rule broken");
        assertEq(logic.opened(at), ok || m & ALREADY != 0, "recorded where it landed");
        assertEq(logic.taken(oh), ok || m & TAKEN != 0, "marked where it landed");
        assertFalse(logic.taken(id));
    }
}
