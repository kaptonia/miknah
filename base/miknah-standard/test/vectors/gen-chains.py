#!/usr/bin/env python3
"""Amendment chains for the contract from the miknah.amendment/1 criterion: contracts and chains of signed
amendments drawn at random around every bound of amendment/1 s5.2 steps 4, 5 and 7 to 12, each decided by
`mka chain`; the verdict, and for a bound chain every row's figures, are written beside this script as
chains.json together with the values the contract's structs take. test/Miknah.chains.t.sol replays each chain
through the verifier's `amend` and asserts the same figures link by link and the same refusal at the same link.
Tooling, run from anywhere:

    python3 miknah/standard/test/vectors/gen-chains.py [<count> [<seed> [<dir for the documents>]]]
"""
import json, os, random, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
C = next((c for c in (os.path.normpath(os.path.join(HERE, *([".."] * k), "miknah-conformance")) for k in range(2, 7))
          if os.path.isdir(c)), None)  # beside the standard's tree, in Court and in a package alike
if C is None:
    sys.exit("no miknah-conformance directory above " + HERE)
OUT = os.path.join(HERE, "chains.json")
COUNT = int(sys.argv[1]) if len(sys.argv) > 1 else 240
SEED = int(sys.argv[2]) if len(sys.argv) > 2 else 1
DOCS = sys.argv[3] if len(sys.argv) > 3 else tempfile.mkdtemp(prefix="miknah-chains-")
os.makedirs(DOCS, exist_ok=True)
sys.path.insert(0, C)
import gencommon as G
MKT = [sys.executable, os.path.join(C, "terms-py", "mkt.py")]
MKA = [sys.executable, os.path.join(C, "amendment-py", "mka.py")]
MAX = 2 ** 256 - 1
IMAX = 2 ** 255 - 1


class Material:
    def __init__(self, seed):
        self.rnd = random.Random("chains/%d" % seed)

    rbytes = G.Gen.rbytes
    addr = G.Gen.addr
    h32 = G.Gen.h32
    classdoc = G.Gen.classdoc
    key = G.Gen.key
    rint = G.Gen.rint


def run(tool, *args):
    r = subprocess.run(tool + list(args), capture_output=True, cwd=DOCS)
    assert r.returncode == 0, (args, r.stderr)
    return json.loads(r.stdout)


M = Material(SEED)
R = M.rnd
W = G.World(M)


def size():
    """A magnitude: mostly small, sometimes near a bound."""
    k = R.random()
    if k < 0.70:
        return R.randint(1, 10 ** 9)
    if k < 0.85:
        return R.randint(1, 10 ** 30)
    if k < 0.93:
        return R.choice([2 ** 128, 2 ** 200, 2 ** 250, 2 ** 254]) + R.randint(-5, 5)
    return R.choice([MAX, MAX - 1, MAX // 2, IMAX, IMAX + 1, MAX // 10000, MAX // 10000 + 1]) - R.randint(0, 3)


def quote():
    over = {"premiumBps": R.choice([0, 1, 100, 500, 9999, 10000]), "feeFixed": R.choice([0, 1, R.randint(1, 10 ** 6), size()]),
            "feeBps": R.choice([0, 1, 300, 10000]), "feeMin": R.choice([0, 0, 5, R.randint(1, 10 ** 7)]),
            "feeMax": 0, "amountCap": 0}
    if R.random() < 0.4:
        over["feeMax"] = over["feeMin"] + R.randint(0, 10 ** 8) if over["feeMin"] else R.randint(1, 10 ** 8)
    return W.quote(**over)


def contract():
    """A contract whose head binds, or None."""
    q = quote()
    fee = size() if R.random() < 0.25 else R.randint(1, 10 ** 9)
    if R.random() < 0.3:
        q["amountCap"] = min(MAX, fee + R.choice([0, 0, 1, 10 ** 6, 10 ** 9]))
    n = R.choice([1, 1, 2, 3, 5, 12])
    d = json.loads(json.dumps(W.base))
    d.update(candidates=[W.cand("judge", W.judge, q)], fee=str(fee), depositPeriods=n,
             depositExtra=str(R.choice([0, 0, 0, 7, -fee * (n - 1) if n > 1 else 0, R.randint(0, 10 ** 6)])),
             inAdvance=R.random() < 0.3, servingRowBy=R.choice([0, 1]), notice=R.randint(1, 4),
             period=R.choice([86400, 2592000, 2 ** 32 - 1, 7]), nonce=R.randint(0, 10 ** 9), expiry=1900000000)
    d["bond"] = str(R.choice([1, 10 ** 6, size()]) if d["inAdvance"] or R.random() < 0.5 else 0)
    if d["inAdvance"]:
        d["dueOffset"] = 0
    raw = G.doc(d)
    return d, raw, q


def items(state, kind):
    """The items of the next link and the escrow terms beside them, steered toward `kind`."""
    d, dues, counted, own = state["d"], state["dues"], state["counted"], state["own"]
    its = []
    for _ in range(R.choice([0, 1, 1, 2, 3])):
        f = R.choice([0, 1, 1, 2])
        if f == 0:
            its.append(G.item(R.choice([1, -1]) * R.randint(1, 10 ** 9), 0, at=R.randint(1, 2 ** 53 - 1)))
        elif f == 1:
            amt = R.randint(1, 10 ** 9) if R.random() < 0.6 else -R.randint(1, max(1, min(dues, 10 ** 9)))
            its.append(G.item(amt, 1))
        elif own < 16:
            its.append(G.item(R.randint(1, 10 ** 9), 2, period=R.choice([d["period"], d["period"] * 3 % (2 ** 32 - 1) + 1, 1, 7, 2 ** 32 - 1])))
    if kind == "dues":
        its.append(G.item(-(dues + R.randint(1, 5)), 1))
    elif kind == "dues_zero":
        its = [i for i in its if i["form"] != 1] + [G.item(-dues, 1)] if dues else its
    elif kind == "items":
        its += [G.item(R.randint(1, 9), 2, period=d["period"]) for _ in range(17 - own)]
    elif kind == "own_huge":
        its.append(G.item(R.choice([IMAX, IMAX - 1, 2 ** 250]), 2, period=R.choice([1, 2, d["period"]])))
    elif kind == "up_huge":
        its += [G.item(IMAX, 1), G.item(IMAX, 1), G.item(R.choice([1, 2, 3]), 1)]
    elif kind == "once_huge":
        s = R.choice([1, -1])
        its += [G.item(s * IMAX, 0, at=5), G.item(s * R.choice([1, 2, IMAX]), 0, at=9)]
    # what the items make of the dues, by the law's own arithmetic, to steer the escrow terms
    nd = dues + sum(int(i["amount"]) for i in its if i["form"] == 1)
    nown = sum(G.ceil_div(int(i["amount"]) * d["period"], i["period"]) for i in its if i["form"] == 2)
    nc = max(nd, 0) + (counted - dues) + nown
    n = R.choice([1, 1, 2, 3, d["depositPeriods"]])
    extra = R.choice([0, 0, 3, -(nc * (n - 1)) if n > 1 else 0, R.randint(0, 10 ** 6)])
    bond = R.choice([1, 10 ** 6, int(d["bond"])]) if d["inAdvance"] or R.random() < 0.5 else 0
    if kind == "deposit_low":
        extra = -(nc * (n - 1)) - R.randint(1, 3)
    elif kind == "deposit_edge":
        extra = -(nc * (n - 1))
    elif kind == "deposit_over":
        n, extra = R.choice([(2 ** 32 - 1, 0), (1, MAX - nc + R.choice([0, 1])), (2, IMAX)])
        extra = max(min(extra, IMAX), -IMAX - 1)
    elif kind == "bond" and d["inAdvance"]:
        bond = 0
    elif kind == "bond_huge":
        bond = R.choice([MAX, MAX - 1, MAX // 2])
    elif kind == "cap":
        cap = state["q"]["amountCap"]
        if cap and cap < IMAX:
            its = [i for i in its if i["form"] != 1] + [G.item((cap - dues + R.choice([0, 1, 1])) or 1, 1)]
    extra = max(min(extra, IMAX), -IMAX - 1)
    return its, n, extra, bond


KINDS = ["plain"] * 9 + ["dues", "dues_zero", "items", "own_huge", "up_huge", "once_huge", "deposit_low", "deposit_edge",
                         "deposit_over", "bond", "bond_huge", "cap", "seq", "prev"]
out = {"_": "Amendment chains from the miknah.amendment/1 criterion: `mka chain` over contracts and signed "
            "amendments drawn at random around every bound of amendment/1 s5.2; each chain's verdict, a bound "
            "chain's rows, and the values the contract's structs take. test/Miknah.chains.t.sol replays every "
            "chain through the verifier's `amend`.", "chains": []}
tally = {}
made = 0
skipped = 0
while made < COUNT:
    d, raw, q = contract()
    name = "c%04d" % made
    open(os.path.join(DOCS, name + ".md"), "wb").write(raw)
    esc = run(MKT, "escrow", name + ".md", "0")
    if not esc.get("ok"):
        continue
    deal = G.Deal(W, d)
    L = G.Links(deal)
    state = {"d": d, "q": q, "dues": int(d["fee"]), "counted": int(d["fee"]), "own": 0}
    links = []
    for j in range(R.choice([1, 1, 2, 3, 4])):
        kind = R.choice(KINDS)
        its, n, extra, bond = items(state, kind)
        kw = {}
        if kind == "seq":
            kw["seq"] = L.seq + 2 if L.seq == 0 else L.seq + R.choice([0, 2])
        if kind == "prev":
            kw["prev"] = G.sha256(b"another head %d" % made)
        L.add(its, n=n, extra=extra, bond=bond, notice=R.randint(1, 4), **kw)
        a, araw, e = L.links[-1]
        links.append({"prev": a["prev"], "seq": a["seq"],
                      "items": [{"amount": i["amount"], "form": i["form"], "period": i.get("period", 0),
                                 "at": str(i.get("at", 0))} for i in a["items"]],
                      "depositPeriods": a["depositPeriods"], "depositExtra": a["depositExtra"], "bond": a["bond"],
                      "notice": a["notice"], "amendmentHash": G.hx(G.sha256(araw)), "kind": kind})
        # the state the next link is steered from, exact where this link binds
        state["dues"] = max(state["dues"] + sum(int(i["amount"]) for i in its if i["form"] == 1), 0)
        state["own"] += sum(1 for i in its if i["form"] == 2)
        state["counted"] = state["dues"] + state["counted"] * 0 + sum(
            G.ceil_div(int(i["amount"]) * d["period"], i["period"]) for a_, _, _ in L.links for i in a_["items"] if i["form"] == 2)
    pk = name + ".pack.json"
    open(os.path.join(DOCS, pk), "wb").write(G.cjb(deal.pack))
    args = [pk]
    for j, (_, _, e) in enumerate(L.links):
        f = "%s.%d.json" % (name, j + 1)
        open(os.path.join(DOCS, f), "wb").write(G.cjb(e))
        # `mka chain` takes each link with the two keys handed for it
        args += [f, L.keys[j][0], L.keys[j][1]]
    v = run(MKA, "chain", *args)
    verdict = v["verdict"] if v.get("ok") else v["token"]
    if verdict in ("CHAIN_PACK", "CHAIN_ENVELOPE", "CHAIN_INSTANCE", "CHAIN_REFS", "CHAIN_SIG", "CHAIN_OPEN"):
        # a document the chain never reaches: outside what `amend` decides
        skipped += 1
        assert skipped <= COUNT // 10, (name, v)
        continue
    tally[verdict] = tally.get(verdict, 0) + 1
    out["chains"].append({
        "doc": name, "termsHash": G.hx(G.sha256(raw)), "fee": d["fee"], "period": d["period"],
        "inAdvance": d["inAdvance"], "servingRowBy": d["servingRowBy"],
        "premiumBps": q["premiumBps"], "feeBps": q["feeBps"], "feeFixed": str(q["feeFixed"]),
        "feeMin": str(q["feeMin"]), "feeMax": str(q["feeMax"]), "cap": str(q["amountCap"]),
        "payingTotal": esc["payingTotal"], "servingTotal": esc["servingTotal"], "links": links,
        "verdict": verdict, "index": v.get("index", 0),
        "rows": [{k: r[k] for k in ("dues", "counted", "dueOf", "deposit", "reserve", "lf", "payingNet", "servingNet")}
                 for r in v["rows"]] if v.get("ok") else []})
    made += 1
json.dump(out, open(OUT, "w"), indent=0, sort_keys=True)
print("chains:", made, "skipped:", skipped, " ".join("%s=%d" % kv for kv in sorted(tally.items())))
