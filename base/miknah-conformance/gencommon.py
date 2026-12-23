"""Shared helpers of the four MIKNAH corpus generators.

Nothing here passes through a criterion.  The typed data is a generic
EIP-712 encoder driven by the type table below; CREATE2, the escrow
arithmetic and base64url are written here a second time, in another shape
than the criteria use; canonical output is this file's own emitter.  The
primitives sha256 (hashlib), keccak256 and secp256k1 (the galeed/1 core's)
are shared, being no reading of any MIKNAH law.

A generator builds a corpus directory and a manifest:

    manifest.json = {"law", "seed", "cases": [...], "boundaries": [...],
                     "unobservable": [...], "links": [...], "counts": {...}}

A case is {"slug", "cmd", "args", "predicted", "note"}; an arg that
begins with "@" names a corpus file (relative to the corpus root) and every
other arg is literal.  `predicted` is {"exit": 0, "stdout": "<canonical
JSON>"} or {"exit": 2}.  A boundary is {"name", "pass": [...], "fail":
[...]} with each side a list of {"case", "expect"}; `expect` is a pattern
the comparator matches against the criterion's parsed answer (every member
of the pattern equal, nested; {"exit": 2} for misuse).
"""
import base64
import copy
import hashlib
import json
import os
import random
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "galeed-conformance", "impl-py"))

from glcrypto import N as SECP_N, keccak256, pubkey, address_of, sign_digest  # noqa: E402

MAX = 2 ** 256 - 1
IMAX = 2 ** 255 - 1
IMIN = -2 ** 255
U32 = 2 ** 32 - 1
INT_MAX = 2 ** 53 - 1
HALF_N = (SECP_N - 1) // 2


def sha256(b):
    return hashlib.sha256(b).digest()


def hx(b):
    return "0x" + b.hex()


def unhx(s):
    return bytes.fromhex(s[2:])


# ---- canonical output (galeed/1 s3.4), this file's own -------------------------

_ESC = {0x22: '\\"', 0x5C: "\\\\", 0x08: "\\b", 0x09: "\\t", 0x0A: "\\n", 0x0C: "\\f",
        0x0D: "\\r"}


def _cs(s):
    out = ['"']
    for ch in s:
        o = ord(ch)
        if o in _ESC:
            out.append(_ESC[o])
        elif o < 0x20:
            out.append("\\u%04x" % o)
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def cj(v):
    """Canonical text of a value built from dict, list, str, int, bool, None."""
    if v is None:
        return "null"
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return _cs(v)
    if isinstance(v, (list, tuple)):
        return "[" + ",".join(cj(x) for x in v) + "]"
    if isinstance(v, dict):
        keys = sorted(v.keys(), key=lambda k: k.encode("utf-8"))
        return "{" + ",".join(_cs(k) + ":" + cj(v[k]) for k in keys) + "}"
    raise TypeError(repr(v))


def cjb(v):
    return cj(v).encode("utf-8")


class Raw:
    """A pre-rendered JSON fragment placed verbatim by rj()."""

    def __init__(self, text):
        self.text = text


def rj(v):
    """Like cj but honours Raw fragments, keeps dict insertion order when the
    dict is an Ordered (a list of pairs), and so can spell non-canonical and
    malformed documents."""
    if isinstance(v, Raw):
        return v.text
    if isinstance(v, Pairs):
        return "{" + ",".join(_cs(k) + ":" + rj(x) for k, x in v.pairs) + "}"
    if isinstance(v, (list, tuple)):
        return "[" + ",".join(rj(x) for x in v) + "]"
    if isinstance(v, dict):
        keys = sorted(v.keys(), key=lambda k: k.encode("utf-8"))
        return "{" + ",".join(_cs(k) + ":" + rj(v[k]) for k in keys) + "}"
    return cj(v)


class Pairs:
    """An object written in the order given, duplicates and all."""

    def __init__(self, pairs):
        self.pairs = list(pairs)


# ---- words, CREATE2, the generic EIP-712 encoder -------------------------------

def word(x):
    if isinstance(x, bool):
        return (1 if x else 0).to_bytes(32, "big")
    if isinstance(x, int):
        return (x % (1 << 256)).to_bytes(32, "big")
    if isinstance(x, (bytes, bytearray)):
        return bytes(x).rjust(32, b"\x00")
    raise TypeError(repr(x))


DEPLOYER = unhx("0x4e59b44847b379578588920ca78fbf26c0b4956c")


def initcode(logic):
    return unhx("0x3d602d80600a3d3981f3363d3d373d3d3d363d73") + logic + \
        unhx("0x5af43d82803e903d91602b57fd5bf3")


def proxy_code_hash(logic):
    return keccak256(unhx("0x363d3d373d3d3d363d73") + logic
                     + unhx("0x5af43d82803e903d91602b57fd5bf3"))


def instance_of(logic, salt):
    return keccak256(b"\xff" + DEPLOYER + salt + keccak256(initcode(logic)))[-20:]


TYPES = {
    "Rung": [("uint16", "unpaidBps"), ("uint16", "noticeBps"), ("uint32", "periods"),
             ("uint16", "escrowBps"), ("uint16", "prepaidBps"), ("uint256", "fixed"),
             ("uint8", "feeBearer")],
    "ClaimType": [("uint8", "claimant"), ("uint32", "claimWindow"), ("bytes32", "classHash"),
                  ("uint8", "noJudgeRung"), ("Rung[]", "ladder")],
    "Candidate": [("address", "judge"), ("address", "guild"), ("bytes32", "amanahHash"),
                  ("bytes32", "quoteHash")],
    "Offer": [("address", "servingKey"), ("address", "servingPayout"), ("address", "servingFund"),
              ("address", "payingKey"), ("address", "payingFund"), ("address", "token"),
              ("uint256", "fee"), ("uint32", "period"), ("bool", "inAdvance"),
              ("uint32", "dueOffset"), ("uint32", "depositPeriods"), ("int256", "depositExtra"),
              ("uint256", "bond"), ("uint32", "notice"), ("uint8", "servingRowBy"),
              ("uint32", "responseWindow"), ("uint32", "followUpWindow"),
              ("ClaimType[]", "claimTypes"), ("Candidate[]", "candidates"),
              ("uint256", "nonce"), ("uint256", "expiry"), ("bytes32", "termsHash")],
    "ContractTerms": [("Offer", "offer"), ("address", "payingKey"), ("address", "payingFund"),
                      ("uint8", "pick")],
    "EIP712Domain": [("string", "name"), ("string", "version"), ("uint256", "chainId"),
                     ("address", "verifyingContract")],
    "FileClaim": [("uint8", "claimType"), ("uint8", "rung")],
    "RespondPay": [("uint64", "claim")],
    "Contest": [("uint64", "claim")],
    "FollowUp": [("uint64", "claim")],
    "Settle": [("uint64", "claim"), ("uint256", "amount"), ("uint256", "expiry")],
    "Terminate": [],
    "Release": [],
    "Item": [("int256", "amount"), ("uint8", "form"), ("uint32", "period"), ("uint64", "at")],
    "Amendment": [("bytes32", "prev"), ("uint32", "seq"), ("Item[]", "items"),
                  ("uint32", "depositPeriods"), ("int256", "depositExtra"), ("uint256", "bond"),
                  ("uint32", "notice"), ("bytes32", "amendmentHash")],
}


def _own(name):
    return name + "(" + ",".join(t + " " + f for t, f in TYPES[name]) + ")"


def _deps(name, acc):
    for t, _ in TYPES[name]:
        base = t[:-2] if t.endswith("[]") else t
        if base in TYPES and base not in acc:
            acc.add(base)
            _deps(base, acc)
    return acc


def encode_type(name):
    deps = sorted(_deps(name, set()) - {name})
    return (_own(name) + "".join(_own(d) for d in deps)).encode("ascii")


def type_hash(name):
    return keccak256(encode_type(name))


def _enc(t, v):
    if t.endswith("[]"):
        return keccak256(b"".join(_enc(t[:-2], x) for x in v))
    if t in TYPES:
        return hash_struct(t, v)
    if t == "string":
        return keccak256(v.encode("utf-8"))
    if t == "bytes32":
        assert len(v) == 32
        return bytes(v)
    if t == "address":
        assert len(v) == 20
        return word(v)
    return word(v)


def hash_struct(name, v):
    return keccak256(type_hash(name) + b"".join(_enc(t, v[f]) for t, f in TYPES[name]))


def domain_separator(chain_id, verifying):
    return hash_struct("EIP712Domain", {"name": "MIKNAH", "version": "1", "chainId": chain_id,
                                        "verifyingContract": verifying})


def typed_digest(chain_id, verifying, struct_hash):
    return keccak256(b"\x19\x01" + domain_separator(chain_id, verifying) + struct_hash)


# ---- signatures -----------------------------------------------------------------

def sign(priv, digest32):
    r, s, v = sign_digest(priv, digest32)
    return hx(r.to_bytes(32, "big") + s.to_bytes(32, "big") + bytes([v]))


def sig_parts(sig):
    raw = unhx(sig)
    return int.from_bytes(raw[:32], "big"), int.from_bytes(raw[32:64], "big"), raw[64]


def sig_join(r, s, v):
    return hx(r.to_bytes(32, "big") + s.to_bytes(32, "big") + bytes([v]))


def addr_of(priv):
    return hx(address_of(pubkey(priv)))


def b64u(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=")


# ---- the quote and the arithmetic, second writing ----------------------------------

QUOTE_FIELDS = ("token", "premiumBps", "feeUnit", "feedToken", "feedUnit", "maxStale",
                "feeFixed", "feeBps", "feeMin", "feeMax", "amountCap", "rulingWindow",
                "offerWindow", "autoAccept")


def quote_bytes(q):
    """q: dict by QUOTE_FIELDS; addresses as hex strings; ints; autoAccept a
    bool or int."""
    out = b""
    for f in QUOTE_FIELDS:
        v = q[f]
        if isinstance(v, str):
            v = unhx(v)
        out += word(v)
    return out


def fee_of(q, amount):
    """(premium, lf or None)."""
    premium, _ = divmod(amount * q["premiumBps"], 10000)
    if int(unhx(q["feeUnit"]).hex(), 16) != 0:
        return premium, None
    lf = q["feeFixed"] + (amount * q["feeBps"]) // 10000
    if lf > MAX:
        return premium, "OVERFLOW"
    lo, hi = q["feeMin"], q["feeMax"]
    if lo and lf < lo:
        lf = lo
    if hi and lf > hi:
        lf = hi
    return premium, lf


def ceil_div(a, b):
    q, r = divmod(a, b)
    return q + (1 if r else 0)


# ---- the generator context ------------------------------------------------------------

CARRIED = ("index", "field", "key", "side")


def projection(v, top=True):
    """What a refusal says and no more: its token and what the token carries,
    through every inner fault.  The pattern a refusal's witness is held to."""
    m = {"ok": False, "token": v["token"]} if top else {"token": v["token"]}
    for k in CARRIED:
        if k in v:
            m[k] = v[k]
    if "inner" in v:
        m["inner"] = projection(v["inner"], False)
    return m


def matches(pattern, value):
    if isinstance(pattern, dict):
        return isinstance(value, dict) and all(k in value and matches(x, value[k]) for k, x in pattern.items())
    if isinstance(pattern, list):
        return (isinstance(value, list) and len(pattern) == len(value)
                and all(matches(a, b) for a, b in zip(pattern, value)))
    return type(pattern) is type(value) and pattern == value


class Gen:
    def __init__(self, law, seed, out):
        self.law = law
        self.seed = seed
        self.out = out
        self.rnd = random.Random("%s/%d" % (law, seed))
        # a second stream, for the files the documents name by digest: what it yields leaves the first
        # stream, and with it every other value of a seed, where it was
        self.rnd2 = random.Random("%s/%d/files" % (law, seed))
        self.cases = []
        self.slugs = set()
        self.files = {}
        self.links = []
        self.boundaries = []
        self.unobs = []
        self.dirs = []
        self.specials = []
        if os.path.isdir(out):
            names = [n for n in os.listdir(out) if n not in ("gen.py", "README.md")]
            if names:
                # only a corpus of this law is ever cleared, and of it only what its own manifest owns: the
                # files and directories its cases name, its links, its listed directories and the manifest
                try:
                    with open(os.path.join(out, "manifest.json"), encoding="utf-8") as f:
                        man = json.load(f)
                    mine = man["law"] == law
                    owned = set(["manifest.json"])
                    for c in man["cases"]:
                        for a in c["args"]:
                            if a[:1] == "@":
                                owned.add(os.path.normpath(a[1:]))
                    for x in man["links"]:
                        owned.add(os.path.normpath(x["path"]))
                    for x in man.get("dirs", []):
                        owned.add(os.path.normpath(x))
                    mine = mine and all(n in set(o.split(os.sep)[0] for o in owned) for n in names)
                    mine = mine and not any(o == os.pardir or o.startswith(os.pardir + os.sep) or os.path.isabs(o)
                                            for o in owned)
                except (OSError, ValueError, KeyError, TypeError, AttributeError):
                    mine = False
                if not mine:
                    raise SystemExit("gen: %s holds files that are no corpus of %s; name an empty directory"
                                     % (out, law))
                for o in sorted(owned, key=len, reverse=True):
                    p = os.path.join(out, o)
                    if os.path.islink(p) or os.path.isfile(p):
                        os.remove(p)
                    elif os.path.isdir(p):
                        shutil.rmtree(p)
                # the directories that held them go where nothing else is left in them
                for dp, dn, fn in os.walk(out, topdown=False):
                    if dp != out and not os.listdir(dp):
                        os.rmdir(dp)
        os.makedirs(out, exist_ok=True)

    # random material
    def rbytes(self, n):
        return bytes(self.rnd.getrandbits(8) for _ in range(n))

    def addr(self):
        while True:
            b = self.rbytes(20)
            if any(b):
                return hx(b)

    def h32(self):
        while True:
            b = self.rbytes(32)
            if any(b):
                return hx(b)

    def classdoc(self):
        """A classHash with its class document behind it: one draw of the
        stream, the one h32 makes."""
        return named(class_document(self.h32()))

    def filebytes(self, n):
        """n bytes of the second stream, no UTF-8: a file of no kind."""
        return b"\xff\xfe" + bytes(self.rnd2.getrandbits(8) for _ in range(n - 2))

    def key(self):
        k = self.rnd.randrange(1, SECP_N)
        return k, addr_of(k)

    def rint(self, lo, hi):
        return self.rnd.randint(lo, hi)

    # files
    def write(self, rel, data):
        if rel in self.files:
            if self.files[rel] != data:
                raise ValueError("file written twice with different bytes: " + rel)
            return "@" + rel
        self.files[rel] = data
        p = os.path.join(self.out, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f:
            f.write(data)
        return "@" + rel

    def link(self, rel, target):
        p = os.path.join(self.out, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        os.symlink(target, p)
        self.links.append({"path": rel, "target": target})

    def mkdir(self, rel, entry=False):
        """A directory.  `entry` marks one a case reads as a directory entry of
        its own: it is listed in the manifest and carries one file, so that a
        store that keeps no empty directory still keeps it."""
        os.makedirs(os.path.join(self.out, rel), exist_ok=True)
        if entry:
            with open(os.path.join(self.out, rel, "kept"), "wb"):
                pass
            self.dirs.append(rel)

    def special(self, rel, kind):
        """A named pipe or a socket inside a case's directory: listed in the
        manifest and made by the comparator in a copy at run time, a store
        of files keeping neither."""
        self.specials.append({"path": rel, "kind": kind})

    # cases
    def case(self, slug, cmd, args, predicted, note=""):
        if slug in self.slugs:
            raise ValueError("duplicate slug " + slug)
        self.slugs.add(slug)
        self.cases.append({"slug": slug, "cmd": cmd, "args": list(args),
                           "predicted": predicted, "note": note})
        return slug

    def boundary(self, name, passes, fails):
        self.boundaries.append({"name": name,
                                "pass": [{"case": c, "expect": e} for c, e in passes],
                                "fail": [{"case": c, "expect": e} for c, e in fails]})

    def part(self, slug, *keys):
        """The pattern of a value boundary: the named members of a case's
        predicted answer, a member of `rows` given as `rows.<name>` taken from
        every row."""
        for c in self.cases:
            if c["slug"] == slug:
                a = json.loads(c["predicted"]["stdout"])
                m = {}
                for k in keys:
                    if k.startswith("rows."):
                        rows = m.setdefault("rows", [{} for _ in a["rows"]])
                        for r, src in zip(rows, a["rows"]):
                            r[k[5:]] = src[k[5:]]
                    else:
                        m[k] = a[k]
                return (slug, m)
        raise ValueError("no case " + slug)

    def unobservable(self, name, reason, tokens=()):
        """A half with no reachable failing side.  `tokens` are the names of
        the law's vocabulary that only this half would answer, and that the
        comparator therefore asks no witness for."""
        self.unobs.append({"name": name, "reason": reason, "tokens": list(tokens)})

    def finish(self):
        by_cmd = {}
        for c in self.cases:
            by_cmd[c["cmd"]] = by_cmd.get(c["cmd"], 0) + 1
        for b in self.boundaries:
            for side in ("pass", "fail"):
                if not b[side]:
                    raise ValueError("boundary %r has an empty %s side" % (b["name"], side))
                for w in b[side]:
                    if w["case"] not in self.slugs:
                        raise ValueError("boundary %r names unknown case %r" % (b["name"], w["case"]))
        # every witness is held to a pattern that tells its side: a refusal to
        # its token and what the token carries (taken from the prediction,
        # once what the boundary states of the case has been held against
        # it), an acceptance to the members its boundary names; no pattern is
        # empty, and no case of one side matches a pattern of the other
        by_slug = dict((c["slug"], c) for c in self.cases)

        def answer(slug):
            p = by_slug[slug]["predicted"]
            return {"exit": 2} if p.get("exit") == 2 else json.loads(p["stdout"])
        for b in self.boundaries:
            for side in ("pass", "fail"):
                for w in b[side]:
                    a = answer(w["case"])
                    if isinstance(a, dict) and a.get("ok") is False:
                        # what the boundary states of the case holds before it is made whole
                        if w["expect"] and not matches(w["expect"], a):
                            raise ValueError("boundary %r: what it states of %r misses the prediction"
                                             % (b["name"], w["case"]))
                        w["expect"] = projection(a)
                    if w["expect"] == {} and isinstance(a, dict) and a.get("ok") is True:
                        w["expect"] = {"ok": True}
                    if not w["expect"] or not matches(w["expect"], a):
                        raise ValueError("boundary %r: the pattern of %r is empty or misses its prediction"
                                         % (b["name"], w["case"]))
            for side, other in (("pass", "fail"), ("fail", "pass")):
                for w in b[side]:
                    for x in b[other]:
                        # the members a boundary names are the ones that tell its sides apart
                        if matches(w["expect"], answer(x["case"])):
                            raise ValueError("boundary %r: %r of the %s side answers as %r does in the members named"
                                             % (b["name"], x["case"], other, w["case"]))
        man = {"law": self.law, "seed": self.seed, "cases": self.cases,
               "boundaries": self.boundaries, "unobservable": self.unobs,
               "links": self.links, "dirs": sorted(self.dirs), "specials": self.specials,
               "counts": {"cases": len(self.cases), "boundaries": len(self.boundaries),
                          "unobservable": len(self.unobs), "byCommand": by_cmd}}
        with open(os.path.join(self.out, "manifest.json"), "w", encoding="utf-8") as f:
            json.dump(man, f, ensure_ascii=False, indent=1, sort_keys=True)
            f.write("\n")
        return man


def ok(**members):
    m = {"ok": True}
    m.update(members)
    return {"exit": 0, "stdout": cj(m)}


def fault(token, index=None, field=None, key=None, side=None, inner=None):
    """The fault object.  `inner` is a dict built by inner()."""
    m = {"ok": False, "token": token}
    for k, v in (("index", index), ("field", field), ("key", key), ("side", side),
                 ("inner", inner)):
        if v is not None:
            m[k] = v
    return {"exit": 0, "stdout": cj(m)}


def inner(token, index=None, field=None, key=None, side=None, inner=None):
    m = {"token": token}
    for k, v in (("index", index), ("field", field), ("key", key), ("side", side),
                 ("inner", inner)):
        if v is not None:
            m[k] = v
    return m


MISUSE = {"exit": 2}


# ---- the files a terms document names by digest ---------------------------------------

FILES = {}      # hex32 -> the bytes whose sha256 it is


def named(b):
    """The digest a document names a file by.  The file is remembered, so
    that a payload around the document can enclose it."""
    h = hx(sha256(b))
    FILES[h] = b
    return h


def class_document(r):
    """A class document: Markdown a drafting client writes for one claim
    type.  `r` is a hex32 that makes it this claim type's own."""
    return ("# Claim class\n\nA claim of this class says that the service was not delivered as the terms "
            "describe it.\n\n- Evidence: the delivery record of the period claimed.\n- Class reference: %s\n"
            % r[2:]).encode("utf-8")


def annexes_of(r):
    """The base document's two annexes, made from one hex32: a file of no
    text encoding under an ASCII note, and a text under a note outside
    ASCII."""
    binary = b"%PDF-1.7\n" + unhx(r) + b"\xff\xd8\x00\x80\xc3\x28" + unhx(r)[::-1] + b"\n%%EOF\n"
    plain = ("# 验收清单\n\n一、交付物逐项验收。\n二、编号 %s。\n" % r[2:18]).encode("utf-8")
    return [{"name_md": "Schedule A: service levels (PDF)", "sha256": named(binary)},
            {"name_md": "附件二 验收清单.md", "sha256": named(plain)}]


def pat(p):
    """The expect pattern of a predicted answer: the parsed stdout, or the
    misuse marker."""
    if p.get("exit") == 2:
        return {"exit": 2}
    return json.loads(p["stdout"])


def parse_args(argv):
    seed = 1
    out = None
    i = 0
    while i < len(argv):
        if argv[i] == "--seed":
            seed = int(argv[i + 1])
            i += 2
        elif argv[i] == "--out":
            out = argv[i + 1]
            i += 2
        else:
            raise SystemExit("usage: gen.py [--seed N] [--out DIR]")
    if out is None and seed != 1:
        # the generator's own directory holds the committed seed and no other
        raise SystemExit("gen: a seed other than 1 is written to a directory --out names")
    return seed, out


# ---- the seed's world and the terms document, shared by the four generators ---------

Z20 = "0x" + "00" * 20
Z32 = "0x" + "00" * 32
FIELD_P = 2 ** 256 - 2 ** 32 - 977
FENCE = "```miknah.terms/1"


def mut(d, path, value):
    """A deep copy of d with the value at path replaced (or the key created)."""
    d = copy.deepcopy(d)
    x = d
    for p in path[:-1]:
        x = x[p]
    x[path[-1]] = value
    return d


def drop(d, path):
    d = copy.deepcopy(d)
    x = d
    for p in path[:-1]:
        x = x[p]
    del x[path[-1]]
    return d


def at(d, path):
    for p in path:
        d = d[p]
    return d


class World:
    """The seed's material: keys, addresses, quotes, the base document."""

    def __init__(self, g):
        self.g = g
        self.chainId = g.rint(1, 10 ** 6)
        self.logic = g.addr()
        self.token = g.addr()
        self.sk, self.serving = g.key()
        self.pk, self.paying = g.key()
        self.ok_, self.other = g.key()
        self.jk, self.judge = g.key()
        self.judge2 = g.addr()
        self.guild = g.addr()
        self.guild2 = g.addr()
        self.payout = g.addr()
        self.sfund = g.addr()
        self.pfund = g.addr()
        self.fee = g.rint(10 ** 6, 10 ** 9)
        self.qd = self.quote()                                  # direct, no cap
        self.qcap = self.quote(amountCap=self.fee, autoAccept=0)  # direct, cap == fee
        self.qref = self.quote(feeUnit=g.addr(), feedToken=g.addr(), feedUnit=g.addr(),
                               amountCap=1)                     # by reference
        self.base = self.document()
        # the paying side's later key, for the witnesses of a move: derived from the seed's own material, so
        # that it draws nothing from the seed's stream
        self.pk2 = int.from_bytes(sha256(b"miknah-conformance: the paying side's later key" + bytes.fromhex(self.paying[2:])),
                                  "big") % (SECP_N - 1) + 1
        self.paying2 = addr_of(self.pk2)

    def quote(self, **over):
        g = self.g
        q = {"token": self.token, "premiumBps": g.rint(1, 500), "feeUnit": Z20,
             "feedToken": Z20, "feedUnit": Z20, "maxStale": g.rint(0, 86400),
             "feeFixed": g.rint(1, 10 ** 6), "feeBps": g.rint(1, 300), "feeMin": 0,
             "feeMax": 0, "amountCap": 0, "rulingWindow": g.rint(3600, 10 ** 6),
             "offerWindow": g.rint(3600, 10 ** 5), "autoAccept": 1}
        q.update(over)
        return q

    def rung(self, **over):
        r = {"unpaidBps": 0, "noticeBps": 0, "periods": 0, "escrowBps": 0, "prepaidBps": 0,
             "fixed": "0", "feeBearer": 0}
        r.update(over)
        return r

    def cand(self, form, address, q, amanah=None):
        return {form: address, "amanahHash": amanah or self.g.h32(),
                "quote": hx(quote_bytes(q))}

    def document(self):
        g = self.g
        return {
            "v": "miknah.terms/1", "chainId": self.chainId, "logic": self.logic,
            "token": self.token, "servingKey": self.serving, "servingPayout": self.payout,
            "servingFund": self.sfund, "payingKey": Z20, "payingFund": Z20,
            "fee": str(self.fee), "period": 2592000, "inAdvance": False,
            "dueOffset": g.rint(0, 86400), "depositPeriods": 3, "depositExtra": "0",
            "bond": "0", "notice": g.rint(1, 3), "servingRowBy": 0,
            "responseWindow": g.rint(3600, 10 ** 6), "followUpWindow": g.rint(3600, 10 ** 6),
            "claimTypes": [
                {"claimant": 0, "claimWindow": g.rint(0, 10 ** 6), "classHash": g.classdoc(),
                 "noJudgeRung": 1,
                 "ladder": [self.rung(),
                            self.rung(unpaidBps=10000, feeBearer=1),
                            self.rung(unpaidBps=10000, noticeBps=10000, periods=2,
                                      escrowBps=2500, fixed=str(g.rint(1, 10 ** 6)),
                                      feeBearer=1)]},
                {"claimant": 1, "claimWindow": g.rint(0, 10 ** 6), "classHash": g.classdoc(),
                 "noJudgeRung": 0,
                 "ladder": [self.rung(feeBearer=1), self.rung(escrowBps=5000, periods=1)]}],
            "candidates": [self.cand("judge", self.judge, self.qd),
                           self.cand("guild", self.guild, self.qcap),
                           self.cand("judge", self.judge2, self.qref)],
            "annexes": annexes_of(g.h32()),
            "refs": [{"kind": "zikaron.record/2", "chainId": self.chainId,
                      "address": g.addr(), "id": "r-%d" % g.rint(1, 999),
                      "promiseHash": g.h32()}],
            "nonce": g.rint(0, 10 ** 9), "expiry": g.rint(2 * 10 ** 9, 3 * 10 ** 9)}


def text(block, pre="# Service terms\n\nThe parties agree as follows.\n\n",
         post="\nSigned by both sides.\n", fence=FENCE):
    return (pre + fence + "\n" + block + "\n```" + post).encode("utf-8")


def doc(d, **kw):
    return text(cj(d), **kw)


def offer_struct(d, raw):
    """The Offer value of a document dict, for the generic encoder."""
    def cand(c):
        z = bytes(20)
        return {"judge": unhx(c["judge"]) if "judge" in c else z,
                "guild": unhx(c["guild"]) if "guild" in c else z,
                "amanahHash": unhx(c["amanahHash"]),
                "quoteHash": keccak256(unhx(c["quote"]))}

    def rung(r):
        return {"unpaidBps": r["unpaidBps"], "noticeBps": r["noticeBps"],
                "periods": r["periods"], "escrowBps": r["escrowBps"],
                "prepaidBps": r["prepaidBps"], "fixed": int(r["fixed"]),
                "feeBearer": r["feeBearer"]}

    def claim(c):
        return {"claimant": c["claimant"], "claimWindow": c["claimWindow"],
                "classHash": unhx(c["classHash"]), "noJudgeRung": c["noJudgeRung"],
                "ladder": [rung(r) for r in c["ladder"]]}
    o = {k: unhx(d[k]) for k in ("servingKey", "servingPayout", "servingFund", "payingKey",
                                 "payingFund", "token")}
    for k in ("period", "inAdvance", "dueOffset", "depositPeriods", "notice", "servingRowBy",
              "responseWindow", "followUpWindow", "nonce", "expiry"):
        o[k] = d[k]
    o["fee"] = int(d["fee"])
    o["bond"] = int(d["bond"])
    o["depositExtra"] = int(d["depositExtra"])
    o["claimTypes"] = [claim(c) for c in d["claimTypes"]]
    o["candidates"] = [cand(c) for c in d["candidates"]]
    o["termsHash"] = sha256(raw)
    return o


def offer_values(d, raw):
    o = offer_struct(d, raw)
    sh = hash_struct("Offer", o)
    return o, sh, typed_digest(d["chainId"], unhx(d["logic"]), sh)


def contract_values(d, raw, pk, pf, pick):
    o, sh, od = offer_values(d, raw)
    cid = hash_struct("ContractTerms", {"offer": o, "payingKey": unhx(pk),
                                          "payingFund": unhx(pf), "pick": pick})
    inst = instance_of(unhx(d["logic"]), cid)
    return {"contractId": cid, "instance": inst, "offerDigest": od,
            "contractDigest": typed_digest(d["chainId"], inst, cid)}


def action_values(d, raw, pk, pf, pick, name, args):
    c = contract_values(d, raw, pk, pf, pick)
    fields = [f for _, f in TYPES[name]]
    sh = hash_struct(name, dict(zip(fields, args)))
    return c, sh, typed_digest(d["chainId"], c["instance"], sh)


# ---- link documents, shared by the link, amendment and dossier generators -----------

def enclosures_of(d):
    """The enclosures of a payload around the document dict `d`: the class
    document of each claim type, then the file of each annex, each written
    as base64url.  A digest no file of the corpus stands behind (in a
    document the terms law refuses) gets the empty string, and a document
    with no such arrays gets none."""
    try:
        hs = [c["classHash"] for c in d["claimTypes"]] + [a["sha256"] for a in d["annexes"]]
    except (KeyError, TypeError):
        return []
    return [b64u(FILES[h]).decode("ascii") if isinstance(h, str) and h in FILES else "" for h in hs]


def payload_of(d, raw, sig=None, uri=None, enclosures=None):
    """The payload object around a terms document's bytes.  sig None leaves
    the member out (a draft); enclosures None encloses every file the
    document names."""
    t = {"hash": hx(sha256(raw)), "inline_md": raw.decode("utf-8")}
    if uri is not None:
        t["uri"] = uri
    p = {"v": "miknah.link/1", "chainId": d["chainId"], "logic": d["logic"],
         "proxyCodeHash": hx(proxy_code_hash(unhx(d["logic"]))), "terms": t,
         "enclosures": enclosures_of(d) if enclosures is None else enclosures}
    if sig is not None:
        p["sig"] = sig
    return p


def receipt_of(raw, pick, pk, pf, sig):
    return {"v": "miknah.receipt/1", "termsHash": hx(sha256(raw)), "pick": pick,
            "payingKey": pk, "payingFund": pf, "sig": sig}


class Deal:
    """One contract of the seed's world: a terms document signed by the
    serving key, a receipt signed by the paying key, and the pack."""

    def __init__(self, W, d=None, pick=0, pk=None, pf=None, serving_sig="sign",
                 paying_sig="sign", priv=None):
        self.W = W
        self.d = d if d is not None else W.base
        self.raw = doc(self.d)
        self.pick = pick
        self.pk = pk or W.paying
        self.pf = pf or W.pfund
        self.c = contract_values(self.d, self.raw, self.pk, self.pf, pick)
        self.ssig = sign(W.sk, self.c["offerDigest"]) if serving_sig == "sign" else serving_sig
        ppriv = priv if priv is not None else W.pk
        self.psig = sign(ppriv, self.c["contractDigest"]) if paying_sig == "sign" else paying_sig
        self.payload = payload_of(self.d, self.raw, self.ssig)
        self.receipt = receipt_of(self.raw, pick, self.pk, self.pf, self.psig)
        self.pack = {"v": "miknah.pack/1", "chainId": self.d["chainId"],
                     "instance": hx(self.c["instance"]), "contractId": hx(self.c["contractId"]),
                     "payload": self.payload, "receipt": self.receipt}

    def form(self, sig):
        return "SIG_BY_CALL" if sig == "" else "SIG_SIGNED"

    def action_digest(self, name, args):
        fields = [f for _, f in TYPES[name]]
        return typed_digest(self.d["chainId"], self.c["instance"],
                            hash_struct(name, dict(zip(fields, args))))


def canon_faults(good):
    """Eight byte strings, one for each token of galeed/1 s3.5, made from a
    good canonical document's bytes."""
    return [("E_UTF8", b"\xff" + good), ("E_JSON", good[:-1]), ("E_DEPTH", b"[" * 129 + b"]" * 129),
            ("E_NUMBER", b'{"v":01}'), ("E_DUP_KEY", b'{"v":1,"v":1}'),
            ("E_KEY_CHARSET", '{"é":1}'.encode("utf-8")),
            ("E_VALUE_CHARSET", '{"v":"é"}'.encode("utf-8")),
            ("E_NOT_CANONICAL", good + b"\n")]


# ---- amendments, shared by the amendment and dossier generators -----------------------

AFENCE = "```miknah.amendment/1"


def quote_read(hexstr):
    raw = unhx(hexstr)
    q = {f: int.from_bytes(raw[32 * i:32 * i + 32], "big") for i, f in enumerate(QUOTE_FIELDS)}
    for f in ("token", "feeUnit", "feedToken", "feedUnit"):
        q[f] = hx(q[f].to_bytes(20, "big"))
    return q


def item(amount, form, period=None, at=None, title=None):
    it = {"amount": str(amount), "form": form}
    if period is not None:
        it["period"] = period
    if at is not None:
        it["at"] = at
    if title is not None:
        it["title_md"] = title
    return it


def amend(deal, seq, prev, items=(), n=None, extra=None, bond=None, notice=None, refsAdd=(),
          refsRemove=(), note=None, **over):
    d = deal.d
    a = {"v": "miknah.amendment/1", "chainId": d["chainId"], "instance": hx(deal.c["instance"]),
         "prev": hx(prev), "seq": seq, "items": list(items),
         "depositPeriods": d["depositPeriods"] if n is None else n,
         "depositExtra": d["depositExtra"] if extra is None else str(extra),
         "bond": d["bond"] if bond is None else str(bond),
         "notice": d["notice"] if notice is None else notice,
         "refsAdd": list(refsAdd), "refsRemove": list(refsRemove)}
    if note is not None:
        a["note_md"] = note
    a.update(over)
    return a


def amend_raw(a, pre="# Amendment\n\nBoth sides agree to the change below.\n\n", post="\n"):
    return text(cj(a), pre=pre, post=post, fence=AFENCE)


def amend_digest(a, raw):
    """amendDigest of a well-formed amendment dict and its bytes."""
    items = [{"amount": int(i["amount"]), "form": i["form"], "period": i.get("period", 0),
              "at": i.get("at", 0)} for i in a["items"]]
    sh = hash_struct("Amendment", {"prev": unhx(a["prev"]), "seq": a["seq"], "items": items,
                                   "depositPeriods": a["depositPeriods"],
                                   "depositExtra": int(a["depositExtra"]), "bond": int(a["bond"]),
                                   "notice": a["notice"], "amendmentHash": sha256(raw)})
    return typed_digest(a["chainId"], unhx(a["instance"]), sh)


def envelope_of(a, raw, ssig=None, psig=None, **over):
    e = {"v": "miknah.envelope/1", "chainId": a["chainId"], "instance": a["instance"],
         "amendment": {"hash": hx(sha256(raw)), "inline_md": raw.decode("utf-8")}}
    if ssig is not None:
        e["servingSig"] = ssig
    if psig is not None:
        e["payingSig"] = psig
    e.update(over)
    return e


class Links:
    """A chain under construction over a Deal: each add() writes the next
    amendment with the right seq and prev and signs it as asked ("sign", "",
    None for an absent slot, or a given hex65)."""

    def __init__(self, deal):
        self.deal = deal
        self.prev = sha256(deal.raw)
        self.seq = 0
        self.links = []          # (amendment dict, raw, envelope dict)
        self.keys = []           # (servingKey, payingKey) handed with each link: the two keys in office

    def add(self, items=(), serving="sign", paying="sign", advance=True, env_over=None, office=None,
            handed=None, **kw):
        """`office` gives the private keys that sign this link where a slot is
        signed, (serving, paying), None for the keys the documents record;
        `handed` the two addresses handed with the link, None for the
        addresses of the keys in office."""
        W = self.deal.W
        a = amend(self.deal, kw.pop("seq", self.seq + 1), kw.pop("prev", self.prev), items, **kw)
        raw = amend_raw(a)
        dig = amend_digest(a, raw)
        spriv, ppriv = office if office is not None else (None, None)
        s = sign(spriv if spriv is not None else W.sk, dig) if serving == "sign" else serving
        p = sign(ppriv if ppriv is not None else W.pk, dig) if paying == "sign" else paying
        e = envelope_of(a, raw, s, p, **(env_over or {}))
        self.links.append((a, raw, e))
        if handed is None:
            handed = (addr_of(spriv) if spriv is not None else self.deal.d["servingKey"],
                      addr_of(ppriv) if ppriv is not None else self.deal.pk)
        self.keys.append(handed)
        if advance:
            self.prev = sha256(raw)
            self.seq += 1
        return e

    def envelopes(self):
        return [e for _, _, e in self.links]


def _form(sig):
    if sig is None:
        return None
    return "SIG_BY_CALL" if sig == "" else "SIG_SIGNED"


def chain_rows(deal, links):
    """The rows of CHAIN_BOUND for a deal and its links, every figure an exact
    integer: the second writing of the amendment law's s5.1, used for chains
    the generator predicts as bound."""
    d = deal.d
    q = quote_read(d["candidates"][deal.pick]["quote"])
    priced = int(q["feeUnit"], 16) == 0
    r = 2 if d["servingRowBy"] == 0 else 1
    s = 1 if d["servingRowBy"] == 1 else 0

    def figures(dues, counted, n, extra, bond):
        deposit = n * counted + extra
        reserve = (n * counted * q["premiumBps"]) // 10000
        due = dues + (dues * q["premiumBps"]) // 10000
        if not priced:
            return deposit, reserve, due, None, None, None
        _, lf = fee_of(q, deposit if deposit >= bond else bond)
        return deposit, reserve, due, lf, deposit + reserve + r * lf, bond + s * lf
    dues = int(d["fee"])
    own = []
    refs = len(d["refs"])
    dep, res, due, lf, pt, st = figures(dues, dues, d["depositPeriods"], int(d["depositExtra"]),
                                        int(d["bond"]))

    def nn(x):
        return None if x is None else str(x)
    rows = [{"seq": 0, "amendmentHash": None, "amendDigest": None,
             "serving": deal.form(deal.ssig), "paying": deal.form(deal.psig), "dues": str(dues),
             "counted": str(dues), "dueOf": str(due), "deposit": str(dep), "reserve": str(res),
             "lf": nn(lf), "payingNet": nn(pt), "servingNet": nn(st), "refs": refs}]
    for a, raw, e in links:
        once = 0
        for it in a["items"]:
            amt = int(it["amount"])
            if it["form"] == 0:
                once += amt
            elif it["form"] == 1:
                dues += amt
            else:
                own.append((amt, it["period"]))
        counted = dues + sum(ceil_div(amt * d["period"], per) for amt, per in own)
        dep, res, due, lf, pt2, st2 = figures(dues, counted, a["depositPeriods"],
                                              int(a["depositExtra"]), int(a["bond"]))
        if priced:
            pnet = pt2 - pt + (once if once > 0 else 0)
            snet = st2 - st + (-once if once < 0 else 0)
        else:
            pnet = snet = None
        pt, st = pt2, st2
        refs = refs - len(a["refsRemove"]) + len(a["refsAdd"])
        rows.append({"seq": a["seq"], "amendmentHash": hx(sha256(raw)),
                     "amendDigest": hx(amend_digest(a, raw)), "serving": _form(e.get("servingSig")),
                     "paying": _form(e.get("payingSig")), "dues": str(dues), "counted": str(counted),
                     "dueOf": str(due), "deposit": str(dep), "reserve": str(res), "lf": nn(lf),
                     "payingNet": nn(pnet), "servingNet": nn(snet), "refs": refs})
    return rows
