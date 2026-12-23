#!/usr/bin/env python3
"""mkl: the miknah.link/1 criterion behind the command-line contract of
HARNESS-LINK.md.  One canonical JSON value on stdout and exit 0, or exit 2
with empty stdout on misuse."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "terms-py"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Obj, canon             # noqa: E402
from glcrypto import sha256                # noqa: E402
import mkllaw as L                         # noqa: E402

LIMIT = 16 * 1024 * 1024


class Misuse(Exception):
    pass


def read(path):
    try:
        with open(path, "rb") as f:
            b = f.read(LIMIT + 1)
    except (OSError, ValueError):
        raise Misuse()
    if len(b) > LIMIT:
        raise Misuse()
    return b


def hx(b):
    return "0x" + b.hex()


def ok(pairs):
    return Obj([("ok", True)] + pairs)


def pack_answer(pk):
    K = pk.K
    return ok([("contractDigest", hx(K.contractDigest)), ("contractId", hx(K.contractId)),
               ("instance", hx(K.instance)), ("paying", pk.bound.paying), ("pick", K.pick),
               ("serving", pk.bound.serving), ("termsHash", hx(pk.doc.termsHash))])


def run(argv):
    if not argv:
        raise Misuse()
    cmd, a = argv[0], argv[1:]
    one = ("payload", "receipt", "pack", "settle", "release", "decode")
    two = ("bind-receipt", "bind-settle", "bind-release")
    if cmd in one:
        if len(a) != 1:
            raise Misuse()
        b = read(a[0])
        if cmd == "payload":
            P = L.payload(b)
            pairs = [("candidates", len(P.doc.candidates)),
                     ("stage", "offer" if P.offer else "draft"),
                     ("termsHash", hx(P.doc.termsHash))]
            if P.offer:
                pairs += [("offerDigest", hx(L.T.offer_digest(P.doc))), ("serving", P.serving)]
            return ok(pairs)
        if cmd == "receipt":
            L.receipt(b)
            return ok([])
        if cmd == "pack":
            return pack_answer(L.pack(b))
        if cmd == "settle":
            L.settle(b)
            return ok([])
        if cmd == "release":
            L.release(b)
            return ok([])
        p, kind, raw = L.decode(b)
        return ok([("kind", kind), ("length", len(raw)), ("prefix", p.decode("ascii")),
                   ("sha256", hx(sha256(raw)))])
    if cmd in two:
        if len(a) != (2 if cmd == "bind-receipt" else 3):
            raise Misuse()
        key = None
        if cmd != "bind-receipt":
            if not L.T.is_hex(a[2], 20):
                raise Misuse()
            key = a[2]
        b1, b2 = read(a[0]), read(a[1])
        if cmd == "bind-receipt":
            P = L.payload(b1)
            R = L.receipt(b2)
            bd = L.bind_receipt(P, R)
            return ok([("answer", bd.answer), ("contractDigest", hx(bd.K.contractDigest)),
                       ("contractId", hx(bd.K.contractId)), ("instance", hx(bd.K.instance)),
                       ("serving", bd.serving)])
        pk = L.pack(b1)
        if cmd == "bind-settle":
            form, dig = L.bind_settle(pk, L.settle(b2), key)
            word = "SETTLE"
        else:
            form, dig = L.bind_release(pk, L.release(b2), key)
            word = "RELEASE"
        return ok([("answer", word + ("_BOUND" if form == "SIG_SIGNED" else "_BY_CALL")),
                   ("digest", hx(dig))])
    if cmd == "encode":
        if len(a) != 2:
            raise Misuse()
        prefix = None
        for p, _ in L.PREFIXES:
            if a[0].encode("utf-8", "surrogateescape") == p:
                prefix = p
        if prefix is None:
            raise Misuse()
        return ok([("text", L.encode(prefix, read(a[1])).decode("ascii"))])
    raise Misuse()


def main():
    try:
        try:
            out = run(sys.argv[1:])
        except L.DocFault as f:
            out = f.obj()
    except Misuse:
        sys.exit(2)
    sys.stdout.buffer.write(canon(out))
    sys.exit(0)


if __name__ == "__main__":
    main()
