"""miknah.amendment/1 sections 2 through 5: the amendment document, its typed
data, the envelope, the chain.  Built on the miknah.link/1
core in ../link-py; every predicate below is this law's own.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "link-py"))
sys.path.insert(0, os.path.join(HERE, "..", "terms-py"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Fault, Obj, accept             # noqa: E402
from glcrypto import sha256, keccak256             # noqa: E402
import mktcrypto as C                              # noqa: E402
import mktlaw as T                                 # noqa: E402
import mkllaw as K                                 # noqa: E402

DocFault = T.DocFault
MAX = T.MAX
OPEN_FENCE = b"```miknah.amendment/1"

S_ITEM = b"Item(int256 amount,uint8 form,uint32 period,uint64 at)"
S_AMENDMENT = (b"Amendment(bytes32 prev,uint32 seq,Item[] items,uint32 depositPeriods,"
               b"int256 depositExtra,uint256 bond,uint32 notice,bytes32 amendmentHash)")
TH_ITEM = keccak256(S_ITEM)
TH_AMENDMENT = keccak256(S_AMENDMENT + S_ITEM)

AMEND_REQ = ("v", "chainId", "instance", "prev", "seq", "items", "depositPeriods",
             "depositExtra", "bond", "notice", "refsAdd", "refsRemove")
AMEND_ALL = frozenset(AMEND_REQ + ("note_md",))
ITEM_ALL = frozenset(("amount", "form", "period", "at", "title_md"))


# ---- s2 the document ------------------------------------------------------------

def _item(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_ITEM", index=i)
    d = v.dict()
    if "amount" not in d or "form" not in d:
        raise DocFault("E_ITEM_MISSING", index=i)
    for k in d:
        if k not in ITEM_ALL:
            raise DocFault("E_ITEM_CLOSED", index=i)
    amount = T.sdec256(d["amount"])
    if amount is None or amount == 0:
        raise DocFault("E_ITEM_AMOUNT", index=i)
    if not (T.is_int(d["form"]) and d["form"] <= 2):
        raise DocFault("E_ITEM_FORM", index=i)
    form = d["form"]
    if ("period" in d) != (form == 2):
        raise DocFault("E_ITEM_PERIOD", index=i)
    if form == 2 and not (T.is_u32(d["period"]) and d["period"] >= 1):
        raise DocFault("E_ITEM_PERIOD", index=i)
    if ("at" in d) != (form == 0):
        raise DocFault("E_ITEM_AT", index=i)
    if form == 0 and not T.is_int(d["at"]):
        raise DocFault("E_ITEM_AT", index=i)
    if "title_md" in d and not isinstance(d["title_md"], str):
        raise DocFault("E_ITEM_TITLE", index=i)
    if form == 2 and amount <= 0:
        raise DocFault("E_ITEM_SIGN", index=i)
    return (amount, form, d.get("period", 0), d.get("at", 0))


class Amendment:
    def __init__(self, raw, d, items):
        self.raw = raw
        self.d = d
        self.items = items
        self.hash = sha256(raw)
        self.depositExtra = T.sdec256(d["depositExtra"])
        self.bond = T.dec256(d["bond"])

    def struct_hash(self):
        inner = keccak256(b"".join(
            keccak256(TH_ITEM + C.word(a) + C.word(f) + C.word(p) + C.word(t))
            for (a, f, p, t) in self.items))
        d = self.d
        return keccak256(TH_AMENDMENT + T.hexb(d["prev"]) + C.word(d["seq"]) + inner
                         + C.word(d["depositPeriods"]) + C.word(self.depositExtra)
                         + C.word(self.bond) + C.word(d["notice"]) + self.hash)

    def digest(self):
        return C.digest(self.d["chainId"], T.hexb(self.d["instance"]), self.struct_hash())


def amendment(b):
    """s2.4."""
    block = T.block_of(b, OPEN_FENCE, "E_AMEND")
    try:
        v = accept(block)
    except Fault as f:
        raise T.lift(f)
    if not isinstance(v, Obj):
        raise DocFault("E_AMEND")
    d = v.dict()
    for k in AMEND_REQ:
        if k not in d:
            raise DocFault("E_AMEND_MISSING")
    for k in d:
        if k not in AMEND_ALL:
            raise DocFault("E_AMEND_CLOSED")
    if not (isinstance(d["v"], str) and d["v"] == "miknah.amendment/1"):
        raise DocFault("E_AMEND_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_AMEND_CHAIN")
    if not (T.is_hex(d["instance"], 20) and T.nonzero(d["instance"])):
        raise DocFault("E_AMEND_INSTANCE")
    if not (T.is_hex(d["prev"], 32) and T.nonzero(d["prev"])):
        raise DocFault("E_AMEND_PREV")
    if not (T.is_u32(d["seq"]) and d["seq"] >= 1):
        raise DocFault("E_AMEND_SEQ")
    if not isinstance(d["items"], list):
        raise DocFault("E_AMEND_ITEMS")
    items = [_item(iv, i) for i, iv in enumerate(d["items"])]
    if not T.is_u32(d["depositPeriods"]):
        raise DocFault("E_AMEND_DEPOSIT_PERIODS")
    if T.sdec256(d["depositExtra"]) is None:
        raise DocFault("E_AMEND_DEPOSIT_EXTRA")
    if T.dec256(d["bond"]) is None:
        raise DocFault("E_AMEND_BOND")
    if not (T.is_u32(d["notice"]) and d["notice"] >= 1):
        raise DocFault("E_AMEND_NOTICE")
    if not isinstance(d["refsAdd"], list):
        raise DocFault("E_AMEND_REFS_ADD")
    for i, rv in enumerate(d["refsAdd"]):
        T._reference(rv, i)
    rr = d["refsRemove"]
    if not isinstance(rr, list):
        raise DocFault("E_AMEND_REFS_REMOVE")
    for i, x in enumerate(rr):
        if not T.is_int(x) or (i > 0 and not x > rr[i - 1]):
            raise DocFault("E_AMEND_REFS_REMOVE")
    if "note_md" in d and not isinstance(d["note_md"], str):
        raise DocFault("E_AMEND_NOTE")
    return Amendment(b, d, items)


# ---- s4 the envelope ---------------------------------------------------------------

class Envelope:
    def __init__(self, d, A):
        self.d = d
        self.A = A
        self.servingSig = d.get("servingSig")
        self.payingSig = d.get("payingSig")
        self.complete = "servingSig" in d and "payingSig" in d


def envelope(b):
    d = K.table(b, "E_ENV", ("v", "chainId", "instance", "amendment"),
                ("v", "chainId", "instance", "amendment", "servingSig", "payingSig"))
    if not (isinstance(d["v"], str) and d["v"] == "miknah.envelope/1"):
        raise DocFault("E_ENV_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_ENV_CHAIN")
    if not T.is_hex(d["instance"], 20):
        raise DocFault("E_ENV_INSTANCE")
    raw, h = K.inline(d["amendment"], "E_ENV_AMENDMENT")
    if "0x" + sha256(raw).hex() != h:
        raise DocFault("E_ENV_HASH")
    try:
        A = amendment(raw)
    except DocFault as f:
        raise DocFault("E_ENV_DOC", inner=f)
    if A.d["chainId"] != d["chainId"] or A.d["instance"] != d["instance"]:
        raise DocFault("E_ENV_MISMATCH")
    if "servingSig" in d and not K.is_slot(d["servingSig"]):
        raise DocFault("E_ENV_SERVING_SIG")
    if "payingSig" in d and not K.is_slot(d["payingSig"]):
        raise DocFault("E_ENV_PAYING_SIG")
    return Envelope(d, A)


# ---- s5 the chain --------------------------------------------------------------------

IMIN = T.I_MIN
IMAX = T.I_MAX


def _figures(q, dues, counted, deposit_periods, deposit_extra, bond, row_by):
    """s5.1's figures for one link as exact integers.  lf, the totals and
    raw are None where the quote is by reference."""
    part = deposit_periods * counted
    deposit = part + deposit_extra
    reserve = part * q["premiumBps"] // 10000
    due_of = dues + dues * q["premiumBps"] // 10000
    if T.direct(q):
        raw = q["feeFixed"] + max(deposit, bond) * q["feeBps"] // 10000
        lf = raw
        if q["feeMin"] != 0 and lf < q["feeMin"]:
            lf = q["feeMin"]
        if q["feeMax"] != 0 and lf > q["feeMax"]:
            lf = q["feeMax"]
        paying = deposit + reserve + (2 if row_by == 0 else 1) * lf
        serving = bond + (0 if row_by == 0 else 1) * lf
    else:
        raw = lf = paying = serving = None
    return {"part": part, "deposit": deposit, "reserve": reserve, "dueOf": due_of, "raw": raw,
            "lf": lf, "payingTotal": paying, "servingTotal": serving}


def chain(p, links):
    """s5.2 over a pack's bytes and a sequence of links, each a triple of an
    envelope's bytes and the two sides' keys in office for that link.  Returns
    the list of rows (dicts) or raises DocFault carrying a verdict of refusal."""
    try:
        pk = K.pack(p)
    except DocFault as f:
        raise DocFault("CHAIN_PACK", inner=f)
    doc = pk.doc
    q = pk.K.quote
    td = doc.d
    try:
        T.escrow(doc, pk.K.pick)
    except DocFault as f:
        raise DocFault("CHAIN_PACK", inner=f)
    dues = doc.fee
    own = []                      # (amount, period) of every item on a period of its own
    refs = len(td["refs"])
    prev = doc.termsHash
    fig = _figures(q, dues, dues, td["depositPeriods"], doc.depositExtra, doc.bond,
                   td["servingRowBy"])
    rows = [{"seq": 0, "amendmentHash": None, "amendDigest": None,
             "serving": pk.bound.serving, "paying": pk.bound.paying, "dues": dues,
             "counted": dues, "dueOf": fig["dueOf"], "deposit": fig["deposit"],
             "reserve": fig["reserve"], "lf": fig["lf"], "payingNet": fig["payingTotal"],
             "servingNet": fig["servingTotal"], "refs": refs}]
    last = fig
    n = len(links)
    for i, (eb, serving_key, paying_key) in enumerate(links):
        k = i + 1
        try:
            env = envelope(eb)
        except DocFault as f:
            raise DocFault("CHAIN_ENVELOPE", index=i, inner=f)
        A = env.A
        if env.d["chainId"] != pk.d["chainId"] or env.d["instance"] != pk.d["instance"]:
            raise DocFault("CHAIN_INSTANCE", index=i)
        if A.d["seq"] != k:
            raise DocFault("CHAIN_SEQ", index=i)
        if T.hexb(A.d["prev"]) != prev:
            raise DocFault("CHAIN_PREV", index=i)
        for x in A.d["refsRemove"]:
            if not x < refs:
                raise DocFault("CHAIN_REFS", index=i)
        once = 0
        for (amount, form, period, _at) in A.items:
            if form == 0:
                once += amount
            elif form == 1:
                dues += amount
            else:
                own.append((amount, period))
        if len(own) > 16:
            raise DocFault("CHAIN_ITEMS", index=i)
        if dues < 0:
            raise DocFault("CHAIN_DUES", index=i)
        counted = dues + sum(-((-a * td["period"]) // per) for (a, per) in own)
        fig = _figures(q, dues, counted, A.d["depositPeriods"], A.depositExtra, A.bond,
                       td["servingRowBy"])
        if fig["part"] > MAX or not (counted <= fig["deposit"] <= MAX):
            raise DocFault("CHAIN_DEPOSIT", index=i)
        if td["inAdvance"] is True and A.bond == 0:
            raise DocFault("CHAIN_BOND", index=i)
        if T.direct(q) and q["amountCap"] != 0 and dues > q["amountCap"]:
            raise DocFault("CHAIN_CAP", index=i)
        if T.direct(q):
            paying_net = fig["payingTotal"] - last["payingTotal"] + max(once, 0)
            serving_net = fig["servingTotal"] - last["servingTotal"] + max(-once, 0)
        else:
            paying_net = serving_net = None
        over = fig["dueOf"] > MAX or not (IMIN <= once <= IMAX)
        if T.direct(q):
            over = over or (fig["raw"] > MAX or fig["payingTotal"] > MAX
                            or fig["servingTotal"] > MAX or paying_net > MAX
                            or serving_net > MAX)
        if over:
            raise DocFault("CHAIN_OVERFLOW", index=i)
        dig = A.digest()
        forms = {}
        for side, slot, key in (("serving", env.servingSig, serving_key),
                                ("paying", env.payingSig, paying_key)):
            if slot is None:
                forms[side] = None
                continue
            try:
                forms[side] = T.verify(dig, slot, key)
            except DocFault as f:
                raise DocFault("CHAIN_SIG", index=i, side=side, inner=f)
        if not env.complete and k != n:
            raise DocFault("CHAIN_OPEN", index=i)
        refs = refs - len(A.d["refsRemove"]) + len(A.d["refsAdd"])
        prev = A.hash
        rows.append({"seq": k, "amendmentHash": A.hash, "amendDigest": dig,
                     "serving": forms["serving"], "paying": forms["paying"], "dues": dues,
                     "counted": counted, "dueOf": fig["dueOf"], "deposit": fig["deposit"],
                     "reserve": fig["reserve"], "lf": fig["lf"], "payingNet": paying_net,
                     "servingNet": serving_net, "refs": refs})
        last = fig
    return pk, rows
