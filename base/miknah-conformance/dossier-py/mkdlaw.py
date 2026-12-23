"""miknah.dossier/1 sections 2 and 3: the index and the offline check of the
files it names.  Built on the miknah.amendment/1 core in ../amendment-py and
on the galeed/1 core's entry test; every predicate below is this law's own.
"""
import os
import stat
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "amendment-py"))
sys.path.insert(0, os.path.join(HERE, "..", "link-py"))
sys.path.insert(0, os.path.join(HERE, "..", "terms-py"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Fault, Obj, accept, canon      # noqa: E402
from glcrypto import sha256, keccak256             # noqa: E402
from glentry import validate as gl_entry           # noqa: E402
import mktlaw as T                                 # noqa: E402
import mkllaw as K                                 # noqa: E402
import mkalaw as A                                 # noqa: E402

DocFault = T.DocFault
INDEX_NAME = "dossier.json"
OUTCOMES = frozenset(("paid", "executed", "ruled", "settled", "lapsed", "noJudge"))
TERMINALS = frozenset(("Released", "NoJudge", "Voided"))
INDEX_REQ = ("v", "chainId", "instance", "contractId", "logic", "proxyCodeHash", "files",
             "claims", "seats", "transactions")
INDEX_ALL = frozenset(INDEX_REQ + ("terminal", "compliance"))


# ---- s1 reading a file ------------------------------------------------------------

class Unreadable(Exception):
    pass


class HostRefused(Exception):
    """A regular file of the directory that the host will not hand over: the
    reader's own trouble and no property of the dossier (the harness contract
    makes it misuse)."""


def read_named(dirpath, name, limit=None):
    """The bytes of the directory entry whose name is byte-equal to `name`
    where that entry is itself a regular file; Unreadable where no entry
    carries the name or the entry is of any other kind, a symbolic link
    included, whatever it points to."""
    bname = name.encode("utf-8")
    bdir = os.fsencode(dirpath)
    try:
        entries = os.listdir(bdir)
    except OSError:
        raise HostRefused()
    if bname not in entries:
        raise Unreadable()
    path = bdir + (b"" if bdir.endswith(b"/") else b"/") + bname
    try:
        st = os.lstat(path)
    except (OSError, ValueError):
        raise HostRefused()
    if not stat.S_ISREG(st.st_mode):
        raise Unreadable()
    try:
        with open(path, "rb") as f:
            return f.read()
    except (OSError, ValueError):
        raise HostRefused()


def is_file_name(v):
    return (isinstance(v, str) and len(v) > 0 and "/" not in v and v != "." and v != "..")


def is_file_ref(v):
    if not isinstance(v, Obj):
        return False
    d = v.dict()
    if len(d) != 2 or "name" not in d or "sha256" not in d:
        return False
    return is_file_name(d["name"]) and T.is_hex(d["sha256"], 32)


def is_link_ref(v):
    """s1: a file reference's two members with the two keys in office of the
    link the file carries."""
    if not isinstance(v, Obj):
        return False
    d = v.dict()
    if len(d) != 4 or set(d) != {"name", "sha256", "servingKey", "payingKey"}:
        return False
    return (is_file_name(d["name"]) and T.is_hex(d["sha256"], 32)
            and T.is_hex(d["servingKey"], 20) and T.is_hex(d["payingKey"], 20))


# ---- s2 the index -------------------------------------------------------------------

def _claim_row(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_CLAIMROW", index=i)
    d = v.dict()
    for k in ("claim", "claimType", "rung"):
        if k not in d:
            raise DocFault("E_CLAIMROW_MISSING", index=i)
    for k in d:
        if k not in ("claim", "claimType", "rung", "outcome"):
            raise DocFault("E_CLAIMROW_CLOSED", index=i)
    if not T.is_int(d["claim"]):
        raise DocFault("E_CLAIMROW_CLAIM", index=i)
    if not T.is_int(d["claimType"]):
        raise DocFault("E_CLAIMROW_TYPE", index=i)
    if not T.is_int(d["rung"]):
        raise DocFault("E_CLAIMROW_RUNG", index=i)
    if "outcome" in d and not (isinstance(d["outcome"], str) and d["outcome"] in OUTCOMES):
        raise DocFault("E_CLAIMROW_OUTCOME", index=i)
    return d


def _seat_row(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_SEAT", index=i)
    d = v.dict()
    for k in ("seat", "judge", "amanahHash", "quoteHash"):
        if k not in d:
            raise DocFault("E_SEAT_MISSING", index=i)
    for k in d:
        if k not in ("seat", "judge", "amanahHash", "quoteHash", "claim", "entryId"):
            raise DocFault("E_SEAT_CLOSED", index=i)
    if not T.is_int(d["seat"]):
        raise DocFault("E_SEAT_SEAT", index=i)
    if not (T.is_hex(d["judge"], 20) and T.nonzero(d["judge"])):
        raise DocFault("E_SEAT_JUDGE", index=i)
    if not (T.is_hex(d["amanahHash"], 32) and T.nonzero(d["amanahHash"])):
        raise DocFault("E_SEAT_AMANAH", index=i)
    if not T.is_hex(d["quoteHash"], 32):
        raise DocFault("E_SEAT_QUOTE", index=i)
    if "claim" in d and not T.is_int(d["claim"]):
        raise DocFault("E_SEAT_CLAIM", index=i)
    if "entryId" in d and not T.is_hex(d["entryId"], 32):
        raise DocFault("E_SEAT_ENTRY", index=i)
    return d


def _is_token(v):
    if not isinstance(v, str) or len(v) == 0:
        return False
    for ch in v:
        if ch == " ":
            return False
    return True


def _tx_row(v, i):
    if not isinstance(v, Obj):
        raise DocFault("E_TX", index=i)
    d = v.dict()
    for k in ("kind", "tx", "block", "timestamp"):
        if k not in d:
            raise DocFault("E_TX_MISSING", index=i)
    for k in d:
        if k not in ("kind", "tx", "block", "timestamp", "note_md"):
            raise DocFault("E_TX_CLOSED", index=i)
    if not _is_token(d["kind"]):
        raise DocFault("E_TX_KIND", index=i)
    if not T.is_hex(d["tx"], 32):
        raise DocFault("E_TX_HASH", index=i)
    if not T.is_int(d["block"]):
        raise DocFault("E_TX_BLOCK", index=i)
    if not T.is_int(d["timestamp"]):
        raise DocFault("E_TX_TIME", index=i)
    if "note_md" in d and not isinstance(d["note_md"], str):
        raise DocFault("E_TX_NOTE", index=i)


def _terminal_ok(v):
    if not isinstance(v, Obj):
        return False
    d = v.dict()
    if set(d) != {"name", "servingPaid", "payingPaid", "judgePaid"}:
        return False
    if not (isinstance(d["name"], str) and d["name"] in TERMINALS):
        return False
    return all(T.dec256(d[k]) is not None for k in ("servingPaid", "payingPaid", "judgePaid"))


def _compliance_ok(v):
    if not isinstance(v, Obj):
        return False
    d = v.dict()
    for k in d:
        if k not in ("serving_md", "paying_md", "serial", "conversions"):
            return False
    for k in ("serving_md", "paying_md", "serial"):
        if k in d and not isinstance(d[k], str):
            return False
    if "conversions" in d:
        if not isinstance(d["conversions"], list):
            return False
        for e in d["conversions"]:
            if not isinstance(e, Obj):
                return False
            ed = e.dict()
            if set(ed) != {"tx", "at", "unit", "rate", "source"}:
                return False
            if not (T.is_hex(ed["tx"], 32) and T.is_int(ed["at"])):
                return False
            if not all(isinstance(ed[k], str) for k in ("unit", "rate", "source")):
                return False
    return True


class Index:
    def __init__(self, d, refs, claims, seats, link_keys):
        self.d = d
        self.refs = refs        # [(file key, name, sha256 string)] in s2.6's order
        self.link_keys = link_keys  # [(servingKey, payingKey)] of the amendments references, in order
        self.claims = claims
        self.seats = seats


def index(b):
    """s2.6."""
    try:
        v = accept(b)
    except Fault as f:
        raise T.lift(f)
    if not isinstance(v, Obj):
        raise DocFault("E_DOSSIER")
    d = v.dict()
    for k in INDEX_REQ:
        if k not in d:
            raise DocFault("E_DOSSIER_MISSING")
    for k in d:
        if k not in INDEX_ALL:
            raise DocFault("E_DOSSIER_CLOSED")
    if not (isinstance(d["v"], str) and d["v"] == "miknah.dossier/1"):
        raise DocFault("E_DOSSIER_V")
    if not T.is_int(d["chainId"]):
        raise DocFault("E_DOSSIER_CHAIN")
    if not T.is_hex(d["instance"], 20):
        raise DocFault("E_DOSSIER_INSTANCE")
    if not T.is_hex(d["contractId"], 32):
        raise DocFault("E_DOSSIER_ID")
    if not T.is_hex(d["logic"], 20):
        raise DocFault("E_DOSSIER_LOGIC")
    if not T.is_hex(d["proxyCodeHash"], 32):
        raise DocFault("E_DOSSIER_CODEHASH")
    fv = d["files"]
    if not isinstance(fv, Obj):
        raise DocFault("E_DOSSIER_FILES")
    fd = fv.dict()
    if set(fd) != {"payload", "receipt", "amendments", "entries", "texts"}:
        raise DocFault("E_DOSSIER_FILES")
    for k in ("amendments", "entries", "texts"):
        if not isinstance(fd[k], list):
            raise DocFault("E_DOSSIER_FILES")
    refs = []
    listed = [("payload", fd["payload"]), ("receipt", fd["receipt"])]
    for word, k in (("amendment", "amendments"), ("entry", "entries"), ("text", "texts")):
        listed += [("%s:%d" % (word, j), rv) for j, rv in enumerate(fd[k])]
    link_keys = []
    for key, rv in listed:
        link = key.startswith("amendment:")
        if not (is_link_ref(rv) if link else is_file_ref(rv)):
            raise DocFault("E_DOSSIER_FILE", key=key)
        rd = rv.dict()
        refs.append((key, rd["name"], rd["sha256"]))
        if link:
            link_keys.append((rd["servingKey"], rd["payingKey"]))
    if not isinstance(d["claims"], list):
        raise DocFault("E_DOSSIER_CLAIMS")
    claims = [_claim_row(cv, i) for i, cv in enumerate(d["claims"])]
    seen = set()
    for i, c in enumerate(claims):
        if c["claim"] in seen:
            raise DocFault("E_DOSSIER_DUP_CLAIM", index=i)
        seen.add(c["claim"])
    numbers = seen
    seen = set()
    for i, c in enumerate(claims):
        if c["claimType"] in seen:
            raise DocFault("E_DOSSIER_DUP_TYPE", index=i)
        seen.add(c["claimType"])
    if not isinstance(d["seats"], list):
        raise DocFault("E_DOSSIER_SEATS")
    seats = [_seat_row(sv, i) for i, sv in enumerate(d["seats"])]
    seen = set()
    for i, s in enumerate(seats):
        if s["seat"] in seen:
            raise DocFault("E_DOSSIER_DUP_SEAT", index=i)
        seen.add(s["seat"])
    for i, s in enumerate(seats):
        if "claim" in s and s["claim"] not in numbers:
            raise DocFault("E_DOSSIER_SEAT_CLAIM", index=i)
    if not isinstance(d["transactions"], list):
        raise DocFault("E_DOSSIER_TRANSACTIONS")
    for i, tv in enumerate(d["transactions"]):
        _tx_row(tv, i)
    if "terminal" in d and not _terminal_ok(d["terminal"]):
        raise DocFault("E_DOSSIER_TERMINAL")
    if "compliance" in d and not _compliance_ok(d["compliance"]):
        raise DocFault("E_DOSSIER_COMPLIANCE")
    return Index(d, refs, claims, seats, link_keys)


# ---- s3 the files ---------------------------------------------------------------------

def dossier(dirpath):
    """s3.1.  Returns the answer as a list of pairs, or raises DocFault."""
    try:
        ib = read_named(dirpath, INDEX_NAME)
    except Unreadable:
        raise DocFault("E_FILE_UNREADABLE", key="index")
    ix = index(ib)
    d = ix.d
    files = {}
    for key, name, h in ix.refs:
        try:
            b = read_named(dirpath, name)
        except Unreadable:
            raise DocFault("E_FILE_UNREADABLE", key=key)
        if "0x" + sha256(b).hex() != h:
            raise DocFault("E_FILE_HASH", key=key)
        files[key] = b
    try:
        P = K.payload(files["payload"])
    except DocFault as f:
        raise DocFault("E_DOSSIER_PAYLOAD", inner=f)
    try:
        R = K.receipt(files["receipt"])
    except DocFault as f:
        raise DocFault("E_DOSSIER_RECEIPT", inner=f)
    try:
        bound = K.bind_receipt(P, R)
    except DocFault as f:
        raise DocFault("E_DOSSIER_BIND", inner=f)
    C = bound.K
    if (d["chainId"] != P.d["chainId"] or d["logic"] != P.d["logic"]
            or d["proxyCodeHash"] != P.d["proxyCodeHash"]
            or d["instance"] != "0x" + C.instance.hex()
            or d["contractId"] != "0x" + C.contractId.hex()):
        raise DocFault("E_DOSSIER_MISMATCH")
    pack_bytes = canon(Obj([("v", "miknah.pack/1"), ("chainId", d["chainId"]),
                            ("instance", d["instance"]), ("contractId", d["contractId"]),
                            ("payload", P.value), ("receipt", R.value)]))
    n_am = sum(1 for key, _, _ in ix.refs if key.startswith("amendment:"))
    n_en = sum(1 for key, _, _ in ix.refs if key.startswith("entry:"))
    n_tx = sum(1 for key, _, _ in ix.refs if key.startswith("text:"))
    try:
        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])
    except DocFault as f:
        raise DocFault("E_DOSSIER_AMENDMENTS", inner=f)
    doc = P.doc
    known = set(ct["classHash"] for ct in doc.claimTypes)
    known.update(ax["sha256"] for ax in doc.annexes)
    text_hashes = [h for key, _, h in ix.refs if key.startswith("text:")]
    for j, h in enumerate(text_hashes):
        if h not in known:
            raise DocFault("E_DOSSIER_TEXT", key="text:%d" % j)
    seen = set()
    for j, h in enumerate(text_hashes):
        if h in seen:
            raise DocFault("E_DOSSIER_DUP_TEXT", key="text:%d" % j)
        seen.add(h)
    for i, c in enumerate(ix.claims):
        if not c["claimType"] < len(doc.claimTypes):
            raise DocFault("E_DOSSIER_CLAIM_TYPE", index=i)
        if not 1 <= c["rung"] <= len(doc.claimTypes[c["claimType"]]["ladder"]) - 1:
            raise DocFault("E_DOSSIER_CLAIM_RUNG", index=i)
    cand = doc.candidates[C.pick]
    quote_hash = "0x" + keccak256(cand["quoteBytes"]).hex()
    for i, s in enumerate(ix.seats):
        if s["amanahHash"] != cand["amanahHash"] or s["quoteHash"] != quote_hash:
            raise DocFault("E_DOSSIER_SEAT_PICK", index=i)
        if cand["form"] == "judge" and s["judge"] != cand["address"]:
            raise DocFault("E_DOSSIER_SEAT_JUDGE", index=i)
    entry_hashes = [h for key, _, h in ix.refs if key.startswith("entry:")]
    with_entry = [s for s in ix.seats if "entryId" in s]
    if len(with_entry) != n_en or any(s["entryId"] != entry_hashes[j]
                                      for j, s in enumerate(with_entry)):
        raise DocFault("E_DOSSIER_ENTRIES")
    for j, s in enumerate(with_entry):
        key = "entry:%d" % j
        try:
            e = gl_entry(files[key])
        except Fault as f:
            raise DocFault("E_DOSSIER_ENTRY", key=key, inner=T.lift(f))
        if e.etype not in ("judgment", "resignation"):
            raise DocFault("E_DOSSIER_ENTRY_TYPE", key=key)
        sr = e.body.dict()["subjectRef"].dict()
        if not (sr["kind"] == "evm" and sr["chainId"] == d["chainId"]
                and sr["contract"] == d["instance"] and sr["codeHash"] == d["proxyCodeHash"]
                and sr["id"] == d["contractId"]):
            raise DocFault("E_DOSSIER_ENTRY_SUBJECT", key=key)
        if "seat" in sr:
            if not (T.is_int(sr["seat"]) and sr["seat"] == s["seat"]):
                raise DocFault("E_DOSSIER_ENTRY_SEAT", key=key)
        elif e.etype == "judgment":
            raise DocFault("E_DOSSIER_ENTRY_SEAT", key=key)
    return [("amendments", n_am), ("claims", len(ix.claims)),
            ("contractId", "0x" + C.contractId.hex()), ("entries", n_en),
            ("instance", "0x" + C.instance.hex()), ("paying", bound.paying),
            ("pick", C.pick), ("serving", bound.serving),
            ("termsHash", "0x" + doc.termsHash.hex()), ("texts", n_tx)]
