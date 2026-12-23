"""miknah.link/1 sections 2 through 7: the payload, the receipt and its
binding, the contract pack, the settlement and release offers and their
bindings, the files and the transport texts.  Built on the miknah.terms/1 core in
../terms-py; every predicate below is this law's own.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "terms-py"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Fault, Obj, accept, canon      # noqa: E402
from glcrypto import sha256, keccak256             # noqa: E402
import mktcrypto as C                              # noqa: E402
import mktlaw as T                                 # noqa: E402

DocFault = T.DocFault


def is_slot(v):
    return isinstance(v, str) and (v == "" or T.is_hex(v, 65))


def table(b, tag, required, allowed):
    """The common head of every table of this law: canonical, an object, the
    required members, no member beyond the list.  Returns the member dict."""
    try:
        v = accept(b)
    except Fault as f:
        raise T.lift(f)
    return members(v, tag, required, allowed)


def members(v, tag, required, allowed):
    if not isinstance(v, Obj):
        raise DocFault(tag)
    d = v.dict()
    for k in required:
        if k not in d:
            raise DocFault(tag + "_MISSING")
    for k in d:
        if k not in allowed:
            raise DocFault(tag + "_CLOSED")
    return d


def inline(v, tag_form, allowed_extra=()):
    """An object with exactly `hash` (hex32) and `inline_md` (a string), and
    optionally the keys of allowed_extra (each a string).  Returns the bytes
    of inline_md and the hash string, or raises `tag_form`."""
    if not isinstance(v, Obj):
        raise DocFault(tag_form)
    d = v.dict()
    if "hash" not in d or "inline_md" not in d:
        raise DocFault(tag_form)
    for k in d:
        if k not in ("hash", "inline_md") and k not in allowed_extra:
            raise DocFault(tag_form)
    if not T.is_hex(d["hash"], 32) or not isinstance(d["inline_md"], str):
        raise DocFault(tag_form)
    for k in allowed_extra:
        if k in d and not isinstance(d[k], str):
            raise DocFault(tag_form)
    return d["inline_md"].encode("utf-8"), d["hash"]


# ---- s1 a b64 -----------------------------------------------------------------

_ALPHA = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
_VAL = {c: i for i, c in enumerate(_ALPHA)}


def b64url(b):
    out = bytearray()
    for i in range(0, len(b), 3):
        chunk = b[i:i + 3]
        n = int.from_bytes(chunk + bytes(3 - len(chunk)), "big")
        chars = [_ALPHA[(n >> s) & 63] for s in (18, 12, 6, 0)]
        out += bytes(chars[:len(chunk) + 1])
    return bytes(out)


def unb64url(s):
    """The three tests of s1's b64 and of s7.2 over a run of characters, each
    under s7.2's token, then the bytes the characters spell."""
    for c in s:
        if c not in _VAL:
            raise DocFault("E_TEXT_ALPHABET")
    m = len(s)
    if m % 4 == 1:
        raise DocFault("E_TEXT_LENGTH")
    if m % 4 == 2 and _VAL[s[-1]] & 15:
        raise DocFault("E_TEXT_TAIL")
    if m % 4 == 3 and _VAL[s[-1]] & 3:
        raise DocFault("E_TEXT_TAIL")
    out = bytearray()
    whole = m - m % 4
    for i in range(0, whole, 4):
        n = (_VAL[s[i]] << 18) | (_VAL[s[i + 1]] << 12) | (_VAL[s[i + 2]] << 6) | _VAL[s[i + 3]]
        out += n.to_bytes(3, "big")
    if m % 4 == 2:
        out.append((_VAL[s[whole]] << 2) | (_VAL[s[whole + 1]] >> 4))
    if m % 4 == 3:
        n = (_VAL[s[whole]] << 10) | (_VAL[s[whole + 1]] << 4) | (_VAL[s[whole + 2]] >> 2)
        out += n.to_bytes(2, "big")
    return bytes(out)


def spelled(v):
    """s1: the bytes a b64 spells, or None where the value is no b64."""
    if not isinstance(v, str):
        return None
    try:
        return unb64url(v.encode("utf-8"))
    except DocFault:
        return None


# ---- s2 the payload -----------------------------------------------------------

class Payload:
    def __init__(self, value, d, doc, serving, enclosures):
        self.value = value
        self.d = d
        self.doc = doc
        self.serving = serving          # a consent form, or None on a draft
        self.enclosures = enclosures    # the byte strings, in the order of s2.1
        self.offer = not doc.draft


def payload_value(v):
    """s2.1 from the parsed value on (the pack applies it to a member)."""
    d = members(v, "E_LINK", ("v", "chainId", "logic", "proxyCodeHash", "terms", "enclosures"),
                ("v", "chainId", "logic", "proxyCodeHash", "terms", "sig", "enclosures"))
    if not (isinstance(d["v"], str) and d["v"] == "miknah.link/1"):
        raise DocFault("E_LINK_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_LINK_CHAIN")
    if not (T.is_hex(d["logic"], 20) and T.nonzero(d["logic"])):
        raise DocFault("E_LINK_LOGIC")
    if not (T.is_hex(d["proxyCodeHash"], 32)
            and d["proxyCodeHash"] == "0x" + C.proxy_code_hash(T.hexb(d["logic"])).hex()):
        raise DocFault("E_LINK_CODEHASH")
    raw, h = inline(d["terms"], "E_LINK_TERMS", ("uri",))
    if "0x" + sha256(raw).hex() != h:
        raise DocFault("E_LINK_HASH")
    try:
        doc = T.terms(raw)
    except DocFault as f:
        raise DocFault("E_LINK_DOC", inner=f)
    if doc.d["chainId"] != d["chainId"] or doc.d["logic"] != d["logic"]:
        raise DocFault("E_LINK_MISMATCH")
    if ("sig" in d) == doc.draft:
        raise DocFault("E_LINK_STAGE")
    serving = None
    if "sig" in d:
        if not is_slot(d["sig"]):
            raise DocFault("E_LINK_SIG")
        serving = T.verify_offer(doc, d["sig"])
    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]
    es = d["enclosures"]
    if not isinstance(es, list):
        raise DocFault("E_LINK_ENCLOSURES")
    enclosures = []
    for e in es:
        b = spelled(e)
        if b is None:
            raise DocFault("E_LINK_ENCLOSURES")
        enclosures.append(b)
    if len(enclosures) != len(named):
        raise DocFault("E_LINK_ENCLOSURES")
    for i, b in enumerate(enclosures):
        if "0x" + sha256(b).hex() != named[i]:
            raise DocFault("E_LINK_ENCLOSURE", index=i)
    return Payload(v, d, doc, serving, enclosures)


def payload(b):
    try:
        v = accept(b)
    except Fault as f:
        raise T.lift(f)
    return payload_value(v)


# ---- s3 the receipt ------------------------------------------------------------

class Receipt:
    def __init__(self, value, d):
        self.value = value
        self.d = d


def receipt_value(v):
    keys = ("v", "termsHash", "pick", "payingKey", "payingFund", "sig")
    d = members(v, "E_RECEIPT", keys, keys)
    if not (isinstance(d["v"], str) and d["v"] == "miknah.receipt/1"):
        raise DocFault("E_RECEIPT_V")
    if not T.is_hex(d["termsHash"], 32):
        raise DocFault("E_RECEIPT_TERMS")
    if not T.is_int(d["pick"]):
        raise DocFault("E_RECEIPT_PICK")
    if not T.is_hex(d["payingKey"], 20):
        raise DocFault("E_RECEIPT_PAYING")
    if not T.is_hex(d["payingFund"], 20):
        raise DocFault("E_RECEIPT_FUND")
    if not is_slot(d["sig"]):
        raise DocFault("E_RECEIPT_SIG")
    return Receipt(v, d)


def receipt(b):
    try:
        v = accept(b)
    except Fault as f:
        raise T.lift(f)
    return receipt_value(v)


class Bound:
    def __init__(self, P, R, K, paying):
        self.P = P
        self.R = R
        self.K = K                      # mktlaw.Contract
        self.paying = paying            # a consent form
        self.serving = P.serving
        self.answer = "RECEIPT_BOUND" if paying == "SIG_SIGNED" else "RECEIPT_BY_CALL"


def bind_receipt(P, R):
    """s3.2."""
    if not P.offer:
        raise DocFault("E_BIND_DRAFT")
    if R.d["termsHash"] != "0x" + P.doc.termsHash.hex():
        raise DocFault("E_BIND_TERMS")
    K = T.contract(P.doc, R.d["payingKey"], R.d["payingFund"], R.d["pick"])
    paying = T.verify_contract(K, R.d["sig"])
    return Bound(P, R, K, paying)


# ---- s4 the contract pack --------------------------------------------------------

class Pack:
    def __init__(self, d, bound):
        self.d = d
        self.bound = bound
        self.K = bound.K
        self.doc = bound.P.doc


def pack(b):
    keys = ("v", "chainId", "instance", "contractId", "payload", "receipt")
    d = table(b, "E_PACK", keys, keys)
    if not (isinstance(d["v"], str) and d["v"] == "miknah.pack/1"):
        raise DocFault("E_PACK_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_PACK_CHAIN")
    if not T.is_hex(d["instance"], 20):
        raise DocFault("E_PACK_INSTANCE")
    if not T.is_hex(d["contractId"], 32):
        raise DocFault("E_PACK_ID")
    try:
        P = payload_value(d["payload"])
    except DocFault as f:
        raise DocFault("E_PACK_PAYLOAD", inner=f)
    try:
        R = receipt_value(d["receipt"])
    except DocFault as f:
        raise DocFault("E_PACK_RECEIPT", inner=f)
    try:
        bound = bind_receipt(P, R)
    except DocFault as f:
        raise DocFault("E_PACK_BIND", inner=f)
    if (d["chainId"] != P.d["chainId"] or d["instance"] != "0x" + bound.K.instance.hex()
            or d["contractId"] != "0x" + bound.K.contractId.hex()):
        raise DocFault("E_PACK_MISMATCH")
    return Pack(d, bound)


# ---- s5, s6 settlement and release offers ------------------------------------------

def settle(b):
    keys = ("v", "chainId", "instance", "by", "claim", "amount", "expiry", "sig")
    d = table(b, "E_SETTLE", keys, keys)
    if not (isinstance(d["v"], str) and d["v"] == "miknah.settle/1"):
        raise DocFault("E_SETTLE_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_SETTLE_CHAIN")
    if not T.is_hex(d["instance"], 20):
        raise DocFault("E_SETTLE_INSTANCE")
    if not (T.is_int(d["by"]) and d["by"] <= 1):
        raise DocFault("E_SETTLE_BY")
    if not T.is_int(d["claim"]):
        raise DocFault("E_SETTLE_CLAIM")
    if T.dec256(d["amount"]) is None:
        raise DocFault("E_SETTLE_AMOUNT")
    if not T.is_int(d["expiry"]):
        raise DocFault("E_SETTLE_EXPIRY")
    if not is_slot(d["sig"]):
        raise DocFault("E_SETTLE_SIG")
    return d


def release(b):
    keys = ("v", "chainId", "instance", "by", "sig")
    d = table(b, "E_RELEASE", keys, keys)
    if not (isinstance(d["v"], str) and d["v"] == "miknah.release/1"):
        raise DocFault("E_RELEASE_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_RELEASE_CHAIN")
    if not T.is_hex(d["instance"], 20):
        raise DocFault("E_RELEASE_INSTANCE")
    if not (T.is_int(d["by"]) and d["by"] <= 1):
        raise DocFault("E_RELEASE_BY")
    if not is_slot(d["sig"]):
        raise DocFault("E_RELEASE_SIG")
    return d


def _bind_action(pk, d, key, name, args):
    """s5.2 and s6.2: (consent form, digest), the slot verified against the key handed in."""
    if d["chainId"] != pk.d["chainId"] or d["instance"] != pk.d["instance"]:
        raise DocFault("E_BIND_INSTANCE")
    dig = T.action_digest(pk.K, name, args)
    return T.verify(dig, d["sig"], key), dig


def bind_settle(pk, d, key):
    return _bind_action(pk, d, key, "Settle", [d["claim"], T.dec256(d["amount"]), d["expiry"]])


def bind_release(pk, d, key):
    return _bind_action(pk, d, key, "Release", [])


# ---- s7 transport ------------------------------------------------------------------

PREFIXES = (
    (b"miknah-receipt:", "receipt"),
    (b"miknah-settle:", "settle"),
    (b"miknah://settle?s=", "settle"),
    (b"miknah-release:", "release"),
    (b"miknah://release?r=", "release"),
)


def decode(t):
    for p, kind in PREFIXES:
        if t[:len(p)] == p:
            return p, kind, unb64url(t[len(p):])
    raise DocFault("E_TEXT_PREFIX")


def encode(prefix, b):
    return prefix + b64url(b)
