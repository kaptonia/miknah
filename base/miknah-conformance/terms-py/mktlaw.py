"""miknah.terms/1 sections 1 through 6: the forms, the document, the quote,
the offer and the contract, the action messages, the slot, the escrow
arithmetic.  Every predicate below is the law's own; canonical form and
secp256k1 are the embedded galeed/1 core's.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Fault, Obj, accept                       # noqa: E402
from glcrypto import N, HALF_N, address_of, recover, sha256, keccak256  # noqa: E402
import mktcrypto as C                                        # noqa: E402

VERSION = "miknah.terms/1"
OPEN_FENCE = b"```miknah.terms/1"
CLOSE_FENCE = b"```"
U32 = (1 << 32) - 1
MAX = C.MAX
I_MIN = -(1 << 255)
I_MAX = (1 << 255) - 1
ZERO20 = "0x" + "00" * 20
ZERO32 = "0x" + "00" * 32
_HEX = frozenset("0123456789abcdef")
_DIG = frozenset("0123456789")


class DocFault(Exception):
    """One token of s7 with what it carries: an index, a quote word's field
    number, an inner fault.  `key` and `side` are carried by the laws built
    on this one."""

    def __init__(self, token, index=None, field=None, inner=None, key=None, side=None):
        Exception.__init__(self, token)
        self.token = token
        self.index = index
        self.field = field
        self.inner = inner
        self.key = key
        self.side = side

    def pairs(self):
        p = [("token", self.token)]
        if self.index is not None:
            p.append(("index", self.index))
        if self.field is not None:
            p.append(("field", self.field))
        if self.key is not None:
            p.append(("key", self.key))
        if self.side is not None:
            p.append(("side", self.side))
        if self.inner is not None:
            p.append(("inner", Obj(self.inner.pairs())))
        return p

    def obj(self):
        return Obj([("ok", False)] + self.pairs())


def lift(f):
    """A galeed/1 Fault as a DocFault."""
    return DocFault(f.token)


# ---- s1 forms ---------------------------------------------------------------

def is_int(v):
    return type(v) is int


def is_u32(v):
    return type(v) is int and v <= U32


def is_bool(v):
    return v is True or v is False


def is_hex(v, nbytes):
    if not isinstance(v, str) or len(v) != 2 + 2 * nbytes or v[:2] != "0x":
        return False
    for ch in v[2:]:
        if ch not in _HEX:
            return False
    return True


def is_hexbytes(v):
    if not isinstance(v, str) or len(v) < 2 or v[:2] != "0x" or len(v) % 2:
        return False
    for ch in v[2:]:
        if ch not in _HEX:
            return False
    return True


def hexb(v):
    return bytes.fromhex(v[2:])


def dec256(v):
    """The integer a dec256 spells, or None."""
    if not isinstance(v, str) or len(v) == 0:
        return None
    for ch in v:
        if ch not in _DIG:
            return None
    if len(v) > 1 and v[0] == "0":
        return None
    if len(v) > 78:
        return None
    x = int(v)
    return x if x <= MAX else None


def sdec256(v):
    """The integer an sdec256 spells, or None."""
    if not isinstance(v, str):
        return None
    if v[:1] == "-":
        x = dec256(v[1:])
        if x is None or x == 0 or -x < I_MIN:
            return None
        return -x
    x = dec256(v)
    if x is None or x > I_MAX:
        return None
    return x


def spell(x):
    return str(x)


def nonzero(v):
    """v a hex20 or hex32 string."""
    for ch in v[2:]:
        if ch != "0":
            return True
    return False


# ---- s3 the quote ------------------------------------------------------------

QUOTE_NAMES = ("token", "premiumBps", "feeUnit", "feedToken", "feedUnit", "maxStale",
               "feeFixed", "feeBps", "feeMin", "feeMax", "amountCap", "rulingWindow",
               "offerWindow", "autoAccept")
_Q_ADDR = (0, 2, 3, 4)
_Q_BPS = (1, 7)
_Q_U32 = (5, 11, 12)


def quote(q):
    """s3.2.  Returns a dict by field name (addresses as 20 bytes, autoAccept
    a bool, the rest integers), or raises DocFault."""
    if len(q) != 448:
        raise DocFault("E_QUOTE_LEN")
    w = [int.from_bytes(q[32 * i:32 * i + 32], "big") for i in range(14)]
    for i in range(14):
        ok = True
        if i in _Q_ADDR:
            ok = (w[i] >> 160) == 0
            if i == 0 and w[i] == 0:
                ok = False
        elif i in _Q_BPS:
            ok = w[i] <= 10000
        elif i in _Q_U32:
            ok = w[i] <= U32
        elif i == 13:
            ok = w[i] <= 1
        if not ok:
            raise DocFault("E_QUOTE_FIELD", field=i)
    if w[2] == 0 and (w[3] != 0 or w[4] != 0):
        raise DocFault("E_QUOTE_FEED")
    out = {}
    for i, name in enumerate(QUOTE_NAMES):
        if i in _Q_ADDR:
            out[name] = w[i].to_bytes(20, "big")
        elif i == 13:
            out[name] = (w[i] == 1)
        else:
            out[name] = w[i]
    return out


def direct(q):
    return q["feeUnit"] == bytes(20)


# ---- s2 the document ---------------------------------------------------------

RUNG_REQ = ("unpaidBps", "noticeBps", "periods", "escrowBps", "prepaidBps", "fixed", "feeBearer")
RUNG_ALL = frozenset(RUNG_REQ + ("note_md",))
CLAIM_REQ = ("claimant", "claimWindow", "classHash", "ladder", "noJudgeRung")
CLAIM_ALL = frozenset(CLAIM_REQ + ("title_md",))
REF_REQ = ("kind", "chainId", "address", "id", "promiseHash")
REF_ALL = frozenset(REF_REQ)
ANNEX_REQ = ("name_md", "sha256")
ANNEX_ALL = frozenset(ANNEX_REQ)
TERMS_REQ = ("v", "chainId", "logic", "token", "servingKey", "servingPayout", "servingFund",
             "payingKey", "payingFund", "fee", "period", "inAdvance", "dueOffset",
             "depositPeriods", "depositExtra", "bond", "notice", "servingRowBy",
             "responseWindow", "followUpWindow", "claimTypes", "candidates", "annexes",
             "refs", "nonce", "expiry")
TERMS_ALL = frozenset(TERMS_REQ + ("compliance_md",))


def _rung(v, claimant, in_advance):
    """The rung table.  Raises DocFault without an index; the caller adds it."""
    if not isinstance(v, Obj):
        raise DocFault("E_RUNG")
    d = v.dict()
    for k in RUNG_REQ:
        if k not in d:
            raise DocFault("E_RUNG_MISSING")
    for k in d:
        if k not in RUNG_ALL:
            raise DocFault("E_RUNG_CLOSED")
    if not (is_int(d["unpaidBps"]) and d["unpaidBps"] <= 10000):
        raise DocFault("E_RUNG_UNPAID")
    if not (is_int(d["noticeBps"]) and d["noticeBps"] <= 10000):
        raise DocFault("E_RUNG_NOTICE")
    if not is_u32(d["periods"]):
        raise DocFault("E_RUNG_PERIODS")
    if not (is_int(d["escrowBps"]) and d["escrowBps"] <= 10000):
        raise DocFault("E_RUNG_ESCROW")
    if not (is_int(d["prepaidBps"]) and d["prepaidBps"] <= 10000):
        raise DocFault("E_RUNG_PREPAID")
    fixed = dec256(d["fixed"])
    if fixed is None:
        raise DocFault("E_RUNG_FIXED")
    if not (is_int(d["feeBearer"]) and d["feeBearer"] <= 1):
        raise DocFault("E_RUNG_BEARER")
    if "note_md" in d and not isinstance(d["note_md"], str):
        raise DocFault("E_RUNG_NOTE")
    if claimant != 0 and (d["unpaidBps"] != 0 or d["noticeBps"] != 0):
        raise DocFault("E_RUNG_SIDE")
    if d["prepaidBps"] != 0 and not (claimant == 1 and in_advance is True):
        raise DocFault("E_RUNG_SIDE")
    return (d["unpaidBps"], d["noticeBps"], d["periods"], d["escrowBps"], d["prepaidBps"],
            fixed, d["feeBearer"])


def _empty(r):
    return r[0] == 0 and r[1] == 0 and r[2] == 0 and r[3] == 0 and r[4] == 0 and r[5] == 0


def _claim_type(v, i, in_advance):
    if not isinstance(v, Obj):
        raise DocFault("E_CLAIM", index=i)
    d = v.dict()
    for k in CLAIM_REQ:
        if k not in d:
            raise DocFault("E_CLAIM_MISSING", index=i)
    for k in d:
        if k not in CLAIM_ALL:
            raise DocFault("E_CLAIM_CLOSED", index=i)
    if not (is_int(d["claimant"]) and d["claimant"] <= 1):
        raise DocFault("E_CLAIM_CLAIMANT", index=i)
    if not is_u32(d["claimWindow"]):
        raise DocFault("E_CLAIM_WINDOW", index=i)
    if not (is_hex(d["classHash"], 32) and nonzero(d["classHash"])):
        raise DocFault("E_CLAIM_CLASS", index=i)
    lad = d["ladder"]
    if not (isinstance(lad, list) and 2 <= len(lad) <= 16):
        raise DocFault("E_CLAIM_LADDER", index=i)
    rungs = []
    for j, rv in enumerate(lad):
        try:
            rungs.append(_rung(rv, d["claimant"], in_advance))
        except DocFault as f:
            f.index = j
            raise DocFault("E_CLAIM_RUNG", index=i, inner=f)
    if not _empty(rungs[0]):
        raise DocFault("E_CLAIM_RUNG", index=i, inner=DocFault("E_LADDER_FIRST"))
    for j in range(1, len(rungs)):
        if _empty(rungs[j]):
            raise DocFault("E_CLAIM_RUNG", index=i, inner=DocFault("E_LADDER_EMPTY", index=j))
    if not (is_int(d["noJudgeRung"]) and d["noJudgeRung"] < len(rungs)):
        raise DocFault("E_CLAIM_NOJUDGE", index=i)
    if "title_md" in d and not isinstance(d["title_md"], str):
        raise DocFault("E_CLAIM_TITLE", index=i)
    return {"claimant": d["claimant"], "claimWindow": d["claimWindow"],
            "classHash": d["classHash"], "noJudgeRung": d["noJudgeRung"], "ladder": rungs}


def _candidate(v, i, serving_key, paying_key, token):
    if not isinstance(v, Obj):
        raise DocFault("E_CANDIDATE", index=i)
    d = v.dict()
    if ("judge" in d) == ("guild" in d):
        raise DocFault("E_CANDIDATE_FORM", index=i)
    which = "judge" if "judge" in d else "guild"
    if "amanahHash" not in d or "quote" not in d:
        raise DocFault("E_CANDIDATE_MISSING", index=i)
    for k in d:
        if k not in (which, "amanahHash", "quote"):
            raise DocFault("E_CANDIDATE_CLOSED", index=i)
    a = d[which]
    if not (is_hex(a, 20) and nonzero(a)):
        raise DocFault("E_CANDIDATE_ADDRESS", index=i)
    if which == "judge" and (a == serving_key or a == paying_key):
        raise DocFault("E_CANDIDATE_ADDRESS", index=i)
    if not (is_hex(d["amanahHash"], 32) and nonzero(d["amanahHash"])):
        raise DocFault("E_CANDIDATE_AMANAH", index=i)
    if not is_hexbytes(d["quote"]):
        raise DocFault("E_CANDIDATE_QUOTE", index=i)
    raw = hexb(d["quote"])
    try:
        q = quote(raw)
    except DocFault as f:
        raise DocFault("E_CANDIDATE_QUOTE", index=i, inner=f)
    if "0x" + q["token"].hex() != token:
        raise DocFault("E_CANDIDATE_TOKEN", index=i)
    return {"form": which, "address": a, "amanahHash": d["amanahHash"],
            "quoteBytes": raw, "quote": q}


def _reference(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_REF", index=i)
    d = v.dict()
    for k in REF_REQ:
        if k not in d:
            raise DocFault("E_REF_MISSING", index=i)
    for k in d:
        if k not in REF_ALL:
            raise DocFault("E_REF_CLOSED", index=i)
    if not (isinstance(d["kind"], str) and len(d["kind"]) > 0):
        raise DocFault("E_REF_KIND", index=i)
    if not is_int(d["chainId"]):
        raise DocFault("E_REF_CHAIN", index=i)
    if not (is_hex(d["address"], 20) and nonzero(d["address"])):
        raise DocFault("E_REF_ADDRESS", index=i)
    if not isinstance(d["id"], str):
        raise DocFault("E_REF_ID", index=i)
    if not (is_hex(d["promiseHash"], 32) and nonzero(d["promiseHash"])):
        raise DocFault("E_REF_PROMISE", index=i)


def _annex(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_ANNEX", index=i)
    d = v.dict()
    for k in ANNEX_REQ:
        if k not in d:
            raise DocFault("E_ANNEX_MISSING", index=i)
    for k in d:
        if k not in ANNEX_ALL:
            raise DocFault("E_ANNEX_CLOSED", index=i)
    if not (isinstance(d["name_md"], str) and len(d["name_md"]) > 0):
        raise DocFault("E_ANNEX_NAME", index=i)
    if not (is_hex(d["sha256"], 32) and nonzero(d["sha256"])):
        raise DocFault("E_ANNEX_HASH", index=i)
    return {"name_md": d["name_md"], "sha256": d["sha256"]}


def block_of(b, open_fence, tag):
    """s2.2 with the tokens of s2.4's first four tests under the prefix
    `tag` (E_TERMS here; the amendment law's own prefix there)."""
    try:
        b.decode("utf-8")
    except UnicodeDecodeError:
        raise DocFault(tag + "_UTF8")
    lines = b.split(b"\n")
    opens = [k for k, ln in enumerate(lines) if ln == open_fence]
    if len(opens) == 0:
        raise DocFault(tag + "_BLOCK")
    if len(opens) > 1:
        raise DocFault(tag + "_FENCES")
    close = None
    for k in range(opens[0] + 1, len(lines)):
        if lines[k] == CLOSE_FENCE:
            close = k
            break
    if close is None:
        raise DocFault(tag + "_UNCLOSED")
    return b"\n".join(lines[opens[0] + 1:close])


class Terms:
    """A terms document: its bytes, its hash, and the values s4 and s6 read."""

    def __init__(self, raw, d, claim_types, candidates, annexes):
        self.raw = raw
        self.d = d
        self.termsHash = sha256(raw)
        self.claimTypes = claim_types
        self.candidates = candidates
        self.annexes = annexes
        self.fee = dec256(d["fee"])
        self.bond = dec256(d["bond"])
        self.depositExtra = sdec256(d["depositExtra"])
        self.draft = len(candidates) == 0


def terms(b):
    """s2.4.  Returns Terms or raises DocFault."""
    block = block_of(b, OPEN_FENCE, "E_TERMS")
    try:
        v = accept(block)
    except Fault as f:
        raise lift(f)
    if not isinstance(v, Obj):
        raise DocFault("E_TERMS")
    d = v.dict()
    for k in TERMS_REQ:
        if k not in d:
            raise DocFault("E_TERMS_MISSING")
    for k in d:
        if k not in TERMS_ALL:
            raise DocFault("E_TERMS_CLOSED")
    if not (isinstance(d["v"], str) and d["v"] == VERSION):
        raise DocFault("E_TERMS_V")
    if not is_int(d["chainId"]):
        raise DocFault("E_TERMS_CHAIN")
    if not (is_hex(d["logic"], 20) and nonzero(d["logic"])):
        raise DocFault("E_TERMS_LOGIC")
    if not (is_hex(d["token"], 20) and nonzero(d["token"])):
        raise DocFault("E_TERMS_TOKEN")
    if not (is_hex(d["servingKey"], 20) and nonzero(d["servingKey"])):
        raise DocFault("E_TERMS_SERVING")
    if not (is_hex(d["servingPayout"], 20) and nonzero(d["servingPayout"])):
        raise DocFault("E_TERMS_SERVING_PAYOUT")
    if not (is_hex(d["servingFund"], 20) and nonzero(d["servingFund"])):
        raise DocFault("E_TERMS_SERVING_FUND")
    if not is_hex(d["payingKey"], 20):
        raise DocFault("E_TERMS_PAYING")
    if nonzero(d["payingKey"]) and d["payingKey"] == d["servingKey"]:
        raise DocFault("E_TERMS_PAYING")
    if not is_hex(d["payingFund"], 20):
        raise DocFault("E_TERMS_PAYING_FUND")
    if nonzero(d["payingFund"]) != nonzero(d["payingKey"]):
        raise DocFault("E_TERMS_PAYING_FUND")
    fee = dec256(d["fee"])
    if fee is None or fee == 0:
        raise DocFault("E_TERMS_FEE")
    if not (is_u32(d["period"]) and d["period"] >= 1):
        raise DocFault("E_TERMS_PERIOD")
    if not is_bool(d["inAdvance"]):
        raise DocFault("E_TERMS_ADVANCE")
    if not is_u32(d["dueOffset"]):
        raise DocFault("E_TERMS_DUE")
    if not is_u32(d["depositPeriods"]):
        raise DocFault("E_TERMS_DEPOSIT_PERIODS")
    extra = sdec256(d["depositExtra"])
    if extra is None:
        raise DocFault("E_TERMS_DEPOSIT_EXTRA")
    part = d["depositPeriods"] * fee
    if part > MAX or not (fee <= part + extra <= MAX):
        raise DocFault("E_TERMS_DEPOSIT")
    bond = dec256(d["bond"])
    if bond is None or (d["inAdvance"] is True and bond == 0):
        raise DocFault("E_TERMS_BOND")
    if not (is_u32(d["notice"]) and d["notice"] >= 1):
        raise DocFault("E_TERMS_NOTICE")
    if not (is_int(d["servingRowBy"]) and d["servingRowBy"] <= 1):
        raise DocFault("E_TERMS_ROW")
    if not is_u32(d["responseWindow"]):
        raise DocFault("E_TERMS_RESPONSE")
    if not is_u32(d["followUpWindow"]):
        raise DocFault("E_TERMS_FOLLOWUP")
    cts = d["claimTypes"]
    if not (isinstance(cts, list) and 1 <= len(cts) <= 16):
        raise DocFault("E_TERMS_CLAIMS")
    claim_types = [_claim_type(cv, i, d["inAdvance"]) for i, cv in enumerate(cts)]
    seen = set()
    for i, ct in enumerate(claim_types):
        if ct["classHash"] in seen:
            raise DocFault("E_TERMS_DUP_CLASS", index=i)
        seen.add(ct["classHash"])
    cs = d["candidates"]
    if not (isinstance(cs, list) and len(cs) <= 32):
        raise DocFault("E_TERMS_CANDIDATES")
    candidates = [_candidate(cv, i, d["servingKey"], d["payingKey"], d["token"])
                  for i, cv in enumerate(cs)]
    seen = set()
    for i, c in enumerate(candidates):
        if c["form"] == "judge":
            if c["address"] in seen:
                raise DocFault("E_TERMS_DUP_JUDGE", index=i)
            seen.add(c["address"])
    seen = set()
    for i, c in enumerate(candidates):
        if c["form"] == "guild":
            if c["address"] in seen:
                raise DocFault("E_TERMS_DUP_GUILD", index=i)
            seen.add(c["address"])
    axs = d["annexes"]
    if not (isinstance(axs, list) and len(axs) <= 32):
        raise DocFault("E_TERMS_ANNEXES")
    annexes = [_annex(av, i) for i, av in enumerate(axs)]
    seen = set(ct["classHash"] for ct in claim_types)
    for i, ax in enumerate(annexes):
        if ax["sha256"] in seen:
            raise DocFault("E_TERMS_DUP_ANNEX", index=i)
        seen.add(ax["sha256"])
    if not isinstance(d["refs"], list):
        raise DocFault("E_TERMS_REFS")
    for i, rv in enumerate(d["refs"]):
        _reference(rv, i)
    if not is_int(d["nonce"]):
        raise DocFault("E_TERMS_NONCE")
    if not is_int(d["expiry"]):
        raise DocFault("E_TERMS_EXPIRY")
    if "compliance_md" in d and not isinstance(d["compliance_md"], Obj):
        raise DocFault("E_TERMS_COMPLIANCE")
    return Terms(b, d, claim_types, candidates, annexes)


# ---- s4 the offer, the contract, the actions ----------------------------------

def offer_hash(T):
    """s4.2: hashStruct(offer(T)), or E_OFFER_NO_CANDIDATE."""
    if T.draft:
        raise DocFault("E_OFFER_NO_CANDIDATE")
    d = T.d
    zero = bytes(20)
    o = {
        "servingKey": hexb(d["servingKey"]), "servingPayout": hexb(d["servingPayout"]),
        "servingFund": hexb(d["servingFund"]), "payingKey": hexb(d["payingKey"]),
        "payingFund": hexb(d["payingFund"]), "token": hexb(d["token"]), "fee": T.fee,
        "period": d["period"], "inAdvance": d["inAdvance"], "dueOffset": d["dueOffset"],
        "depositPeriods": d["depositPeriods"], "depositExtra": T.depositExtra,
        "bond": T.bond, "notice": d["notice"], "servingRowBy": d["servingRowBy"],
        "responseWindow": d["responseWindow"], "followUpWindow": d["followUpWindow"],
        "claimTypes": [(ct["claimant"], ct["claimWindow"], hexb(ct["classHash"]),
                        ct["noJudgeRung"], ct["ladder"]) for ct in T.claimTypes],
        "candidates": [((hexb(c["address"]) if c["form"] == "judge" else zero),
                        (hexb(c["address"]) if c["form"] == "guild" else zero),
                        hexb(c["amanahHash"]), keccak256(c["quoteBytes"]))
                       for c in T.candidates],
        "nonce": d["nonce"], "expiry": d["expiry"], "termsHash": T.termsHash,
    }
    return C.hash_offer(o)


def offer_digest(T):
    return C.digest(T.d["chainId"], hexb(T.d["logic"]), offer_hash(T))


class Contract:
    def __init__(self, T, paying_key, paying_fund, pick, contract_id, instance, dig):
        self.T = T
        self.payingKey = paying_key
        self.payingFund = paying_fund
        self.pick = pick
        self.contractId = contract_id
        self.instance = instance
        self.contractDigest = dig
        self.quote = T.candidates[pick]["quote"]


def contract(T, paying_key, paying_fund, pick):
    """s4.3 over an offer document, two hex20 strings and an int."""
    oh = offer_hash(T)
    d = T.d
    if not pick < len(T.candidates):
        raise DocFault("E_CONTRACT_PICK")
    if not nonzero(paying_key) or paying_key == d["servingKey"]:
        raise DocFault("E_CONTRACT_PAYING")
    for c in T.candidates:
        if c["form"] == "judge" and c["address"] == paying_key:
            raise DocFault("E_CONTRACT_PAYING")
    if not nonzero(paying_fund):
        raise DocFault("E_CONTRACT_FUND")
    if nonzero(d["payingKey"]) and (paying_key != d["payingKey"] or paying_fund != d["payingFund"]):
        raise DocFault("E_CONTRACT_NAMED")
    q = T.candidates[pick]["quote"]
    if direct(q) and q["amountCap"] != 0 and T.fee > q["amountCap"]:
        raise DocFault("E_CONTRACT_CAP")
    cid = C.hash_contract(oh, hexb(paying_key), hexb(paying_fund), pick)
    logic = hexb(d["logic"])
    instance = C.create2(C.DEPLOYER, cid, keccak256(C.initcode(logic)))
    return Contract(T, paying_key, paying_fund, pick, cid, instance,
                    C.digest(d["chainId"], instance, cid))


ACTION_ARGS = {"FileClaim": 2, "RespondPay": 1, "Contest": 1, "FollowUp": 1, "Settle": 3,
               "Terminate": 0, "Release": 0}


def action(T, name, args):
    """s4.4: the struct hash.  `args` are integers already in their types'
    ranges; FileClaim's two are tested here."""
    if name == "FileClaim":
        ct, rung = args
        if not ct < len(T.claimTypes):
            raise DocFault("E_ACTION_TYPE")
        if not 1 <= rung <= len(T.claimTypes[ct]["ladder"]) - 1:
            raise DocFault("E_ACTION_RUNG")
    return C.hash_action(name, args)


def admits(T, name, args, party):
    """s4.4's party rule, after action()'s tests."""
    if name == "FileClaim":
        return party == ("serving", "paying")[T.claimTypes[args[0]]["claimant"]]
    return True


# ---- s5 the slot ---------------------------------------------------------------

def verify(d32, slot, key):
    """s5.1.  Returns SIG_BY_CALL or SIG_SIGNED, or raises DocFault."""
    if isinstance(slot, str) and slot == "":
        return "SIG_BY_CALL"
    if not is_hex(slot, 65):
        raise DocFault("E_SIG_FORM")
    raw = hexb(slot)
    r = int.from_bytes(raw[0:32], "big")
    s = int.from_bytes(raw[32:64], "big")
    v = raw[64]
    if v != 27 and v != 28:
        raise DocFault("E_SIG_V")
    if not (1 <= r <= N - 1 and 1 <= s <= N - 1):
        raise DocFault("E_SIG_RANGE")
    if s > HALF_N:
        raise DocFault("E_SIG_HIGH_S")
    pt = recover(d32, r, s, v - 27)
    if pt is None:
        raise DocFault("E_SIG_RECOVER")
    if "0x" + address_of(pt).hex() != key:
        raise DocFault("E_SIG_SIGNER")
    return "SIG_SIGNED"


def verify_offer(T, slot):
    return verify(offer_digest(T), slot, T.d["servingKey"])


def verify_contract(K, slot):
    return verify(K.contractDigest, slot, K.payingKey)


def action_digest(K, name, args):
    return C.digest(K.T.d["chainId"], K.instance, action(K.T, name, args))


def verify_action(K, name, args, party, key, slot):
    dig = action_digest(K, name, args)
    if not admits(K.T, name, args, party):
        raise DocFault("E_ACTION_PARTY")
    return verify(dig, slot, key)


# ---- s6 escrow arithmetic --------------------------------------------------------

def fee(q, amount):
    """s6.1: (premium, lf) with lf None where the quote is by reference."""
    premium = amount * q["premiumBps"] // 10000
    if not direct(q):
        return premium, None
    raw = q["feeFixed"] + amount * q["feeBps"] // 10000
    if raw > MAX:
        raise DocFault("E_OVERFLOW")
    lf = raw
    if q["feeMin"] != 0 and lf < q["feeMin"]:
        lf = q["feeMin"]
    if q["feeMax"] != 0 and lf > q["feeMax"]:
        lf = q["feeMax"]
    return premium, lf


def candidate_quote(T, c):
    if not c < len(T.candidates):
        raise DocFault("E_ESCROW_CANDIDATE")
    return T.candidates[c]["quote"]


def escrow_of(q, fee_amount, deposit_periods, deposit_extra, bond, serving_row_by):
    """s6.2's values from a quote and the numbers; shared with the amendment
    law, which runs it on each link's numbers.  Returns a dict; lf and the
    two totals are None where the quote is by reference."""
    part = deposit_periods * fee_amount
    deposit = part + deposit_extra
    reserve = part * q["premiumBps"] // 10000
    _, lf = fee(q, max(deposit, bond))
    due_of = fee_amount + fee_amount * q["premiumBps"] // 10000
    if due_of > MAX:
        raise DocFault("E_OVERFLOW")
    if lf is None:
        paying = serving = None
    else:
        paying = deposit + reserve + (2 if serving_row_by == 0 else 1) * lf
        serving = bond + (0 if serving_row_by == 0 else 1) * lf
        if paying > MAX or serving > MAX:
            raise DocFault("E_OVERFLOW")
    return {"deposit": deposit, "reserve": reserve, "lf": lf, "dueOf": due_of,
            "payingTotal": paying, "servingTotal": serving}


def escrow(T, c):
    q = candidate_quote(T, c)
    d = T.d
    return escrow_of(q, T.fee, d["depositPeriods"], T.depositExtra, T.bond, d["servingRowBy"])


def periodic(amount, own, period):
    v = -((-amount * period) // own)
    if v > MAX:
        raise DocFault("E_OVERFLOW")
    return v
