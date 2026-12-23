#!/usr/bin/env python3
"""EIP-712 vectors for the contract from the miknah.terms/1 and miknah.amendment/1 criteria: terms documents
built with the corpus generators' helpers, then `mkt offer|contract|action` over each and `mka check` over an
amendment of each, the answers written beside this script as terms-eip712.json together with the values of
each document the contract's structs take. test/Miknah.vectors.t.sol asserts every value against the contract
and drives live contracts with signatures over the criteria's struct hashes. Tooling, run from anywhere:

    python3 miknah/standard/test/vectors/gen-vectors.py [<dir for the documents>]

The documents are written to the directory named (a fresh temporary one otherwise)."""
import json, os, random, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
C = next((c for c in (os.path.normpath(os.path.join(HERE, *([".."] * k), "miknah-conformance")) for k in range(2, 7))
          if os.path.isdir(c)), None)  # beside the standard's tree, in Court and in a package alike
if C is None:
    sys.exit("no miknah-conformance directory above " + HERE)
OUT = os.path.join(HERE, "terms-eip712.json")
DOCS = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="miknah-vectors-")
os.makedirs(DOCS, exist_ok=True)
sys.path.insert(0, C)
import gencommon as G
MKT = [sys.executable, os.path.join(C, "terms-py", "mkt.py")]
MKA = [sys.executable, os.path.join(C, "amendment-py", "mka.py")]


class Material:
    """The random material a World draws on, with no corpus directory behind it."""

    def __init__(self, seed):
        self.rnd = random.Random("vectors/%d" % seed)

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


W = G.World(Material(1))
EXPIRY = 1900000000
MAXU = 2 ** 256 - 1


def named(q, amanah=None):
    return W.cand("judge", W.judge, q, amanah)


def base(**over):
    d = json.loads(json.dumps(W.base))
    d["expiry"] = EXPIRY
    d["candidates"] = [named(W.qd)]
    d.update(over)
    return d


q_auto = W.quote(feeMin=5, feeMax=10 ** 12)
q_manual = W.quote(autoAccept=0, offerWindow=3600, rulingWindow=86400)
q_free = W.quote(premiumBps=0, feeFixed=0, feeBps=0)
q_ref = W.qref
ladder16 = [W.rung()] + [W.rung(unpaidBps=(i * 625) % 10001, noticeBps=i, periods=i, escrowBps=10000 - i,
                                fixed=str(i * 10 ** 18), feeBearer=i % 2) for i in range(1, 16)]
prepaid = [{"claimant": 1, "claimWindow": 86400, "classHash": W.g.h32(), "noJudgeRung": 1,
            "ladder": [W.rung(), W.rung(prepaidBps=10000, feeBearer=1), W.rung(prepaidBps=10000, escrowBps=10000)]}]
types16 = [{"claimant": i % 2, "claimWindow": i * 1000, "classHash": W.g.h32(), "noJudgeRung": i % 2,
            "ladder": [W.rung(), W.rung(fixed=str(i + 1), feeBearer=1)]} for i in range(16)]

docs = [
    ("v1_default", base(candidates=[named(q_auto)]), 0),
    ("v2_offer_with_bond", base(candidates=[named(q_manual)], bond="50000000", servingRowBy=1, nonce=1), 0),
    ("v3_in_advance", base(candidates=[named(q_auto)], inAdvance=True, bond="1", dueOffset=0, nonce=2,
                           claimTypes=W.base["claimTypes"][:1] + prepaid), 0),
    ("v4_three_candidates", base(candidates=[named(q_auto), W.cand("guild", W.guild, q_manual),
                                              W.cand("judge", W.judge2, q_ref)], nonce=3), 0),
    ("v4_three_candidates", None, 1),
    ("v4_three_candidates", None, 2),
    ("v5_sixteen_rungs", base(candidates=[named(q_auto)], nonce=2 ** 53 - 1,
                              claimTypes=[{"claimant": 0, "claimWindow": 2 ** 32 - 1, "classHash": W.g.h32(),
                                           "noJudgeRung": 15, "ladder": ladder16}]), 0),
    ("v6_sixteen_types", base(candidates=[named(q_auto)], claimTypes=types16, nonce=5), 0),
    ("v7_extra_negative", base(candidates=[named(q_free)], depositPeriods=5, nonce=6,
                               depositExtra=str(-2 * W.fee)), 0),
    ("v8_wide_values", base(candidates=[named(q_auto)], fee=str(2 ** 128), period=2 ** 32 - 1, dueOffset=2 ** 32 - 1,
                            depositPeriods=1, depositExtra=str(2 ** 200), bond=str(2 ** 250), notice=2 ** 32 - 1,
                            responseWindow=2 ** 32 - 1, followUpWindow=2 ** 32 - 1, nonce=7), 0),
    ("v9_funds_are_keys", base(candidates=[named(q_auto)], servingFund=W.serving, nonce=8), 0),
]


def offer_json(d, raw):
    o = G.offer_struct(d, raw)

    def a(b):
        return G.hx(b)
    return {
        "servingKey": a(o["servingKey"]), "servingPayout": a(o["servingPayout"]), "servingFund": a(o["servingFund"]),
        "payingKey": a(o["payingKey"]), "payingFund": a(o["payingFund"]), "token": a(o["token"]),
        "fee": str(o["fee"]), "period": o["period"], "inAdvance": bool(o["inAdvance"]),
        "dueOffset": o["dueOffset"], "depositPeriods": o["depositPeriods"], "depositExtra": str(o["depositExtra"]),
        "bond": str(o["bond"]), "notice": o["notice"], "servingRowBy": o["servingRowBy"],
        "responseWindow": o["responseWindow"], "followUpWindow": o["followUpWindow"],
        "claimTypes": [{"claimant": c["claimant"], "claimWindow": c["claimWindow"], "classHash": a(c["classHash"]),
                        "noJudgeRung": c["noJudgeRung"],
                        "ladder": [{"unpaidBps": r["unpaidBps"], "noticeBps": r["noticeBps"], "periods": r["periods"],
                                    "escrowBps": r["escrowBps"], "prepaidBps": r["prepaidBps"],
                                    "fixed": str(r["fixed"]), "feeBearer": r["feeBearer"]} for r in c["ladder"]]}
                       for c in o["claimTypes"]],
        "candidates": [{"judge": a(c["judge"]), "guild": a(c["guild"]), "amanahHash": a(c["amanahHash"]),
                        "quoteHash": a(c["quoteHash"])} for c in o["candidates"]],
        "nonce": str(o["nonce"]), "expiry": str(o["expiry"]), "termsHash": a(o["termsHash"])}


ACTIONS = (("FileClaim", ["0", "1"]), ("RespondPay", ["0"]), ("Contest", ["0"]), ("FollowUp", ["0"]),
           ("Settle", ["0", "5000", "1860000000"]), ("Terminate", []), ("Release", []))

out = {"_": "EIP-712 vectors from the miknah.terms/1 and miknah.amendment/1 criteria: mkt offer|contract|action "
            "over the terms documents named, and mka check over one amendment of each contract; every value the "
            "criteria answered, beside the values of each document that the contract's structs take. The two "
            "private keys are this generator's test keys. test/Miknah.vectors.t.sol asserts every value against "
            "the contract.",
       "servingPriv": "0x%064x" % W.sk, "payingPriv": "0x%064x" % W.pk, "vectors": []}
kept = {}
for name, d, pick in docs:
    if d is None:
        d, raw = kept[name]
    else:
        raw = G.doc(d)
        kept[name] = (d, raw)
        open(os.path.join(DOCS, name + ".md"), "wb").write(raw)
    f = name + ".md"
    chk = run(MKT, "check", f)
    assert chk.get("ok") and chk["stage"] == "offer", (name, chk)
    o = run(MKT, "offer", f)
    assert o.get("ok"), (name, o)
    c = run(MKT, "contract", f, W.paying, W.pfund, str(pick))
    assert c.get("ok"), (name, c)
    acts = {}
    for an, args in ACTIONS:
        a = run(MKT, "action", f, W.paying, W.pfund, str(pick), an, *args)
        assert a.get("ok"), (name, an, a)
        acts[an] = {"structHash": a["structHash"], "digest": a["digest"]}
    # one amendment of the contract: a recurring raise, an own-period item, a one-time sum back, and new escrow
    # terms; the criterion's amendDigest over it
    deal = G.Deal(W, d, pick=pick)
    assert G.hx(deal.c["contractId"]) == c["contractId"]
    items = [G.item(7, 1), G.item(12 * 10 ** 6, 2, period=min(d["period"] * 3, 2 ** 32 - 1)), G.item(-5, 0, at=1850000000)]
    am = G.amend(deal, 1, G.sha256(raw), items, n=d["depositPeriods"] + 1, extra=3, bond=int(d["bond"]) + 9,
                 notice=d["notice"])
    araw = G.amend_raw(am)
    af = "%s.%d.amendment.md" % (name, pick)
    open(os.path.join(DOCS, af), "wb").write(araw)
    ac = run(MKA, "check", af)
    assert ac.get("ok"), (name, ac)
    out["vectors"].append({
        "doc": name, "chainId": d["chainId"], "logic": d["logic"], "offer": offer_json(d, raw),
        "quote": d["candidates"][pick]["quote"], "payingKey": W.paying, "payingFund": W.pfund, "pick": pick,
        "offerStructHash": o["structHash"], "offerDigest": o["digest"], "contractId": c["contractId"],
        "instance": c["instance"], "contractDigest": c["contractDigest"], "actions": acts,
        "named": "judge" in d["candidates"][pick],
        "amendment": {"prev": am["prev"], "seq": am["seq"],
                      "items": [{"amount": i["amount"], "form": i["form"], "period": i.get("period", 0),
                                 "at": str(i.get("at", 0))} for i in am["items"]],
                      "depositPeriods": am["depositPeriods"], "depositExtra": am["depositExtra"], "bond": am["bond"],
                      "notice": am["notice"], "amendmentHash": ac["amendmentHash"], "amendDigest": ac["amendDigest"]}})
json.dump(out, open(OUT, "w"), indent=1, sort_keys=True)
print("vectors:", len(out["vectors"]), "named:", sum(1 for v in out["vectors"] if v["named"]))
