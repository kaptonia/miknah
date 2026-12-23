#!/usr/bin/env python3
"""Terms against the contract's guards, from the miknah.terms/1 criterion: terms documents whose values are
drawn at random around every rule of terms/1 s2.3 to s2.5, s3.2, s4.3 and s6.2 that a value of the typed data
can break, each decided by `mkt contract` and `mkt escrow`; the answers are written beside this script as
terms-guards.json together with the values the contract's structs take. test/Miknah.guards.t.sol hands every
one to the verifier's `check` and asserts that the contract takes exactly the documents the law takes, with the
law's escrow figures. Tooling, run from anywhere:

    python3 miknah/standard/test/vectors/gen-terms.py [<count> [<seed> [<dir for the documents>]]]

Only values are varied, each inside the form its JSON row and its Solidity type both admit, and only the picked
candidate's quote: a rule no value of the typed data reaches is the document law's alone."""
import copy, json, os, random, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
C = next((c for c in (os.path.normpath(os.path.join(HERE, *([".."] * k), "miknah-conformance")) for k in range(2, 7))
          if os.path.isdir(c)), None)  # beside the standard's tree, in Court and in a package alike
if C is None:
    sys.exit("no miknah-conformance directory above " + HERE)
OUT = os.path.join(HERE, "terms-guards.json")
COUNT = int(sys.argv[1]) if len(sys.argv) > 1 else 400
SEED = int(sys.argv[2]) if len(sys.argv) > 2 else 1
DOCS = sys.argv[3] if len(sys.argv) > 3 else tempfile.mkdtemp(prefix="miknah-guards-")
os.makedirs(DOCS, exist_ok=True)
sys.path.insert(0, C)
import gencommon as G
MKT = [sys.executable, os.path.join(C, "terms-py", "mkt.py")]
MAX = 2 ** 256 - 1
IMAX = 2 ** 255 - 1
U32 = 2 ** 32 - 1
Z20, Z32 = G.Z20, G.Z32


class Material:
    def __init__(self, seed):
        self.rnd = random.Random("guards/%d" % seed)

    rbytes = G.Gen.rbytes
    addr = G.Gen.addr
    h32 = G.Gen.h32
    classdoc = G.Gen.classdoc
    key = G.Gen.key
    rint = G.Gen.rint


M = Material(SEED)
R = M.rnd
W = G.World(M)


def run(*args):
    r = subprocess.run(MKT + list(args), capture_output=True, cwd=DOCS)
    assert r.returncode == 0, (args, r.stderr)
    return json.loads(r.stdout)


def quote(**over):
    q = W.quote(feeMin=R.choice([0, 0, 7]), feeMax=R.choice([0, 0, 10 ** 12]), amountCap=0)
    q.update(over)
    return q


def big():
    return R.choice([MAX, MAX - 1, MAX // 2, IMAX, IMAX + 1, 2 ** 200, 2 ** 128, MAX // 10000, MAX // 10000 + 1]) - R.randint(0, 2)


def fits(o):
    """Every value of the typed data inside its Solidity type."""
    def u(v, bits):
        return isinstance(v, int) and not isinstance(v, bool) and 0 <= v < 2 ** bits
    try:
        return (u(o["fee"], 256) and u(o["bond"], 256) and u(o["nonce"], 256) and u(o["expiry"], 256)
                and -(2 ** 255) <= o["depositExtra"] < 2 ** 255 and u(o["servingRowBy"], 8)
                and all(u(o[k], 32) for k in ("period", "dueOffset", "depositPeriods", "notice", "responseWindow",
                                              "followUpWindow"))
                and all(u(x["claimant"], 8) and u(x["claimWindow"], 32) and u(x["noJudgeRung"], 8)
                        and all(u(r[k], 16) for r in x["ladder"] for k in ("unpaidBps", "noticeBps", "escrowBps",
                                                                           "prepaidBps"))
                        and all(u(r["periods"], 32) and u(r["fixed"], 256) and u(r["feeBearer"], 8) for r in x["ladder"])
                        for x in o["claimTypes"]))
    except (KeyError, TypeError):
        return False


def mutate(d, q, args):
    """One or two changes, each at a value a rule reads; returns the picked quote's bytes as hex."""
    qhex = None
    for _ in range(R.choice([1, 1, 1, 2])):
        k = R.randrange(46)
        ct = d["claimTypes"]
        ca = d["candidates"]
        if k == 0: d["servingKey"] = Z20
        elif k == 1: args["payingKey"] = Z20
        elif k == 2: args["payingKey"] = d["servingKey"]
        elif k == 3: args["payingFund"] = Z20
        elif k == 4: d["servingPayout"] = Z20
        elif k == 5: d["servingFund"] = Z20
        elif k == 6: d["token"] = Z20
        elif k == 7: d["fee"] = "0"
        elif k == 8: d["period"] = 0
        elif k == 9: d["notice"] = 0
        elif k == 10: d["servingRowBy"] = R.choice([2, 255])
        elif k == 11: d["depositPeriods"] = 0
        elif k == 12: d["depositExtra"] = str(-int(d["fee"]) * d["depositPeriods"] + int(d["fee"]) - R.choice([0, 1]))
        elif k == 13: d["depositExtra"] = str(R.choice([IMAX, -IMAX - 1, -1, 1]))
        elif k == 14: d["fee"] = str(big()); d["depositPeriods"] = R.choice([1, 1, 2, U32])
        elif k == 15: d["inAdvance"] = True; d["bond"] = R.choice(["0", "0", "1"])
        elif k == 16: d["bond"] = str(big())
        elif k == 17: d["claimTypes"] = []
        elif k == 18: d["claimTypes"] = [dict(ct[0], classHash=M.h32()) for _ in range(R.choice([16, 17]))]
        elif k == 19: ct[R.randrange(len(ct))]["claimant"] = R.choice([2, 255])
        elif k == 20: ct[R.randrange(len(ct))]["classHash"] = Z32
        elif k == 21: ct[1]["classHash"] = ct[0]["classHash"]
        elif k == 22: ct[0]["ladder"] = ct[0]["ladder"][:1]
        elif k == 23: ct[0]["ladder"] = [W.rung()] + [W.rung(fixed=str(j)) for j in range(1, R.choice([16, 17]))]
        elif k == 24: ct[0]["noJudgeRung"] = len(ct[0]["ladder"]) - R.choice([0, 1])
        elif k == 25: ct[0]["ladder"][1][R.choice(["unpaidBps", "noticeBps", "escrowBps"])] = R.choice([10000, 10001, 65535])
        elif k == 26: ct[0]["ladder"][1]["feeBearer"] = R.choice([1, 2])
        elif k == 27: ct[1]["ladder"][1][R.choice(["unpaidBps", "noticeBps"])] = 1          # the side rule
        elif k == 28: ct[R.randrange(2)]["ladder"][1]["prepaidBps"] = R.choice([1, 10000, 10001]); d["inAdvance"] = R.choice([True, False]); d["bond"] = "5"
        elif k == 29: ct[0]["ladder"][0]["fixed"] = "1"                                       # rung 0 not empty
        elif k == 30: ct[0]["ladder"][R.choice([1, 2])] = W.rung(feeBearer=1)                 # a later rung empty
        elif k == 31: d["candidates"] = ca + [W.cand("guild", M.addr(), W.qd) for _ in range(R.choice([29, 30]))]
        elif k == 32: ca[0]["amanahHash"] = Z32
        elif k == 33: ca[0]["judge"] = R.choice([d["servingKey"], args["payingKey"], Z20])
        elif k == 34: ca[0]["guild"] = M.addr()                                               # judge and guild at once
        elif k == 35: del ca[0]["judge"]                                                      # neither
        elif k == 36: ca.append(dict(ca[0]))                                                  # a judge twice
        elif k == 37: ca.append(W.cand("guild", W.guild, W.qd)); ca.append(W.cand("guild", W.guild, W.qd))
        elif k == 38: args["pick"] = len(ca) + R.choice([0, 1])
        elif k == 39: d["payingKey"] = args["payingKey"]; d["payingFund"] = R.choice([args["payingFund"], M.addr()])
        elif k == 40: d["payingKey"] = M.addr(); d["payingFund"] = args["payingFund"]
        elif k == 41: q["amountCap"] = int(d["fee"]) - R.choice([0, 1, -1]) if d["fee"].isdigit() and int(d["fee"]) > 1 else 0
        elif k == 42:                                                                         # a quote word out of range
            raw = bytearray(G.quote_bytes(q))
            i = R.choice([0, 1, 2, 3, 4, 5, 7, 11, 12, 13])
            raw[32 * i:32 * i + 32] = R.choice([bytes(32), b"\xff" * 32, (10001).to_bytes(32, "big"), (2 ** 32).to_bytes(32, "big"),
                                                 (2).to_bytes(32, "big"), b"\x01" + bytes(31)])
            qhex = G.hx(bytes(raw))
        elif k == 43: qhex = G.hx(G.quote_bytes(q)[:R.choice([0, 416, 447])] + bytes(R.choice([0, 0, 33])))
        elif k == 44: q["token"] = M.addr()                                                   # another token
        elif k == 45: q["feedToken"] = M.addr()                                               # a feed with no unit
    return qhex


out = {"_": "Terms from the miknah.terms/1 criterion against the contract's guards: `mkt contract` and `mkt escrow` over "
            "documents whose values are drawn around every rule a value of the typed data can break. "
            "test/Miknah.guards.t.sol asserts the verifier's `check` takes exactly the documents the law takes.",
       "samples": []}
tally = {}
n = 0
while n < COUNT:
    q = quote()
    d = copy.deepcopy(W.base)
    d["candidates"] = [W.cand("judge", W.judge, q)]
    d["nonce"] = n
    d["expiry"] = 1900000000
    args = {"payingKey": W.paying, "payingFund": W.pfund, "pick": 0}
    try:
        qhex = mutate(d, q, args) if n % 8 else None
    except (IndexError, KeyError, ValueError):
        continue  # a second change reached for what the first took away: draw again
    pick = args["pick"]
    if qhex is None:
        qhex = G.hx(G.quote_bytes(q))
    if len(d["candidates"]) > 0 and pick < len(d["candidates"]) or len(d["candidates"]) > 0:
        d["candidates"][min(pick, len(d["candidates"]) - 1)]["quote"] = qhex
    try:
        raw = G.doc(d)
        o = G.offer_struct(d, raw)
    except Exception:
        continue
    if not fits(o):
        continue  # a value the document's row admits and the Solidity type does not: the document law's alone
    name = "g%04d.md" % n
    open(os.path.join(DOCS, name), "wb").write(raw)
    c = run("contract", name, args["payingKey"], args["payingFund"], str(pick))
    e = run("escrow", name, str(pick)) if c.get("ok") else {"ok": False}
    ok = bool(c.get("ok")) and bool(e.get("ok"))
    if ok and e["lf"] is None:
        # a quote by reference: the law leaves its fee to a price, which only a chain has
        continue
    token = "" if ok else (c.get("token") if not c.get("ok") else e.get("token"))
    if not c.get("ok") and token in ("E_OFFER_NO_CANDIDATE",):
        continue
    tally[token or "ok"] = tally.get(token or "ok", 0) + 1
    a = G.hx
    out["samples"].append({
        "bond": str(o["bond"]),
        "candidates": [{"amanahHash": a(x["amanahHash"]), "guild": a(x["guild"]), "judge": a(x["judge"]), "quoteHash": a(x["quoteHash"])}
                       for x in o["candidates"]],
        "claimTypes": [{"claimWindow": x["claimWindow"], "claimant": x["claimant"], "classHash": a(x["classHash"]),
                        "ladder": [{"escrowBps": r["escrowBps"], "feeBearer": r["feeBearer"], "fixedAmount": str(r["fixed"]),
                                    "noticeBps": r["noticeBps"], "periods": r["periods"], "prepaidBps": r["prepaidBps"],
                                    "unpaidBps": r["unpaidBps"]} for r in x["ladder"]],
                        "noJudgeRung": x["noJudgeRung"]} for x in o["claimTypes"]],
        "deposit": e["deposit"] if ok else "", "depositExtra": str(o["depositExtra"]), "depositPeriods": o["depositPeriods"],
        "doc": name, "dueOffset": o["dueOffset"], "expiry": str(o["expiry"]), "fee": str(o["fee"]),
        "followUpWindow": o["followUpWindow"], "inAdvance": bool(o["inAdvance"]), "lawOk": ok, "lawToken": token,
        "lf": e["lf"] if ok else "", "nonce": str(o["nonce"]), "notice": o["notice"],
        "offerPayingFund": a(o["payingFund"]), "offerPayingKey": a(o["payingKey"]), "payingFund": args["payingFund"],
        "payingKey": args["payingKey"], "period": o["period"], "pick": pick, "quote": qhex, "reserve": e["reserve"] if ok else "",
        "responseWindow": o["responseWindow"], "servingFund": a(o["servingFund"]), "servingKey": a(o["servingKey"]),
        "servingPayout": a(o["servingPayout"]), "servingRowBy": o["servingRowBy"], "termsHash": a(o["termsHash"]),
        "token": a(o["token"])})
    n += 1
json.dump(out, open(OUT, "w"), indent=0, sort_keys=True)
print("samples:", n, " ".join("%s=%d" % kv for kv in sorted(tally.items())))
