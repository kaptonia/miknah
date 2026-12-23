#!/usr/bin/env python3
"""mka: the miknah.amendment/1 criterion behind the command-line contract of
HARNESS-AMENDMENT.md.  One canonical JSON value on stdout and exit 0, or exit
2 with empty stdout on misuse."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Obj, canon             # noqa: E402
import mkalaw as L                         # noqa: E402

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
    return None if b is None else "0x" + b.hex()


def num(x):
    return None if x is None else str(x)


def ok(pairs):
    return Obj([("ok", True)] + pairs)


def run(argv):
    if not argv:
        raise Misuse()
    cmd, a = argv[0], argv[1:]
    if cmd in ("check", "envelope"):
        if len(a) != 1:
            raise Misuse()
        b = read(a[0])
        if cmd == "check":
            A = L.amendment(b)
            return ok([("amendDigest", hx(A.digest())), ("amendmentHash", hx(A.hash)),
                       ("seq", A.d["seq"])])
        E = L.envelope(b)
        return ok([("amendDigest", hx(E.A.digest())), ("amendmentHash", hx(E.A.hash)),
                   ("payingSig", "payingSig" in E.d), ("seq", E.A.d["seq"]),
                   ("servingSig", "servingSig" in E.d)])
    if cmd == "chain":
        if len(a) < 1 or (len(a) - 1) % 3 != 0:
            raise Misuse()
        for j in range(1, len(a), 3):
            if not (L.T.is_hex(a[j + 1], 20) and L.T.is_hex(a[j + 2], 20)):
                raise Misuse()
        p = read(a[0])
        links = [(read(a[j]), a[j + 1], a[j + 2]) for j in range(1, len(a), 3)]
        _, rows = L.chain(p, links)
        out = []
        for r in rows:
            out.append(Obj([
                ("amendDigest", hx(r["amendDigest"])), ("amendmentHash", hx(r["amendmentHash"])),
                ("counted", num(r["counted"])), ("deposit", num(r["deposit"])),
                ("dueOf", num(r["dueOf"])), ("dues", num(r["dues"])), ("lf", num(r["lf"])),
                ("paying", r["paying"]), ("payingNet", num(r["payingNet"])),
                ("refs", r["refs"]), ("reserve", num(r["reserve"])), ("seq", r["seq"]),
                ("serving", r["serving"]), ("servingNet", num(r["servingNet"]))]))
        return ok([("rows", out), ("verdict", "CHAIN_BOUND")])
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
