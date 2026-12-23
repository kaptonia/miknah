#!/usr/bin/env python3
"""mkt: the miknah.terms/1 criterion behind the command-line contract of
HARNESS-TERMS.md.  One canonical JSON value on stdout and exit 0, or exit 2
with empty stdout on misuse."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Obj, canon, int_literal                 # noqa: E402
from glcrypto import N, address_of, pubkey, sign_digest      # noqa: E402
import mktlaw as L                                           # noqa: E402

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


def a_int(s):
    v = int_literal(s.encode("utf-8", "surrogateescape"))
    if v is None:
        raise Misuse()
    return v


def a_u32pos(s):
    v = a_int(s)
    if not 1 <= v <= L.U32:
        raise Misuse()
    return v


def a_dec(s):
    v = L.dec256(s)
    if v is None:
        raise Misuse()
    return v


def a_hex(s, n):
    if not L.is_hex(s, n):
        raise Misuse()
    return s


def a_priv(s):
    if len(s) != 64 or any(ch not in "0123456789abcdef" for ch in s):
        raise Misuse()
    k = int(s, 16)
    if not 1 <= k <= N - 1:
        raise Misuse()
    return k


def a_party(s):
    if s not in ("serving", "paying"):
        raise Misuse()
    return s


def a_action(tokens):
    """<name> [<arg>...] -> (name, [integers])."""
    if not tokens or tokens[0] not in L.ACTION_ARGS:
        raise Misuse()
    name = tokens[0]
    rest = tokens[1:]
    if len(rest) != L.ACTION_ARGS[name]:
        raise Misuse()
    if name == "Settle":
        return name, [a_int(rest[0]), a_dec(rest[1]), a_int(rest[2])]
    return name, [a_int(x) for x in rest]


def hx(b):
    return "0x" + b.hex()


def num(x):
    return None if x is None else str(x)


def ok(pairs):
    return Obj([("ok", True)] + pairs)


def run(argv):
    if not argv:
        raise Misuse()
    cmd, a = argv[0], argv[1:]
    if cmd == "check":
        if len(a) != 1:
            raise Misuse()
        b = read(a[0])
        T = L.terms(b)
        return ok([("annexes", len(T.annexes)), ("candidates", len(T.candidates)),
                   ("stage", "draft" if T.draft else "offer"),
                   ("termsHash", hx(T.termsHash))])
    if cmd == "quote":
        if len(a) != 1 or not L.is_hexbytes(a[0]):
            raise Misuse()
        raw = L.hexb(a[0])
        q = L.quote(raw)
        pairs = []
        for name in L.QUOTE_NAMES:
            v = q[name]
            if isinstance(v, bytes):
                pairs.append((name, hx(v)))
            elif isinstance(v, bool):
                pairs.append((name, v))
            elif name in ("feeFixed", "feeMin", "feeMax", "amountCap"):
                pairs.append((name, str(v)))
            else:
                pairs.append((name, v))
        return ok([("quote", Obj(pairs)), ("quoteHash", hx(L.keccak256(raw)))])
    if cmd == "offer":
        if len(a) != 1:
            raise Misuse()
        T = L.terms(read(a[0]))
        return ok([("digest", hx(L.offer_digest(T))), ("structHash", hx(L.offer_hash(T)))])
    if cmd in ("contract", "verify-contract", "action", "verify-action"):
        need = {"contract": 4, "verify-contract": 5}.get(cmd)
        if need is not None and len(a) != need:
            raise Misuse()
        if len(a) < 4:
            raise Misuse()
        b = read(a[0])
        pk, pf, pick = a_hex(a[1], 20), a_hex(a[2], 20), a_int(a[3])
        if cmd == "action":
            name, args = a_action(a[4:])
        elif cmd == "verify-action":
            if len(a) < 8:
                raise Misuse()
            party, key, slot = a_party(a[4]), a_hex(a[5], 20), a[6]
            name, args = a_action(a[7:])
        T = L.terms(b)
        K = L.contract(T, pk, pf, pick)
        if cmd == "contract":
            return ok([("contractDigest", hx(K.contractDigest)), ("contractId", hx(K.contractId)),
                       ("instance", hx(K.instance)), ("offerDigest", hx(L.offer_digest(T)))])
        if cmd == "verify-contract":
            return ok([("answer", L.verify_contract(K, a[4]))])
        if cmd == "action":
            return ok([("digest", hx(L.action_digest(K, name, args))), ("instance", hx(K.instance)),
                       ("structHash", hx(L.action(T, name, args)))])
        return ok([("answer", L.verify_action(K, name, args, party, key, slot))])
    if cmd == "verify-offer":
        if len(a) != 2:
            raise Misuse()
        T = L.terms(read(a[0]))
        return ok([("answer", L.verify_offer(T, a[1]))])
    if cmd == "sign":
        if len(a) != 2:
            raise Misuse()
        k = a_priv(a[0])
        d = L.hexb(a_hex(a[1], 32))
        r, s, v = sign_digest(k, d)
        sig = r.to_bytes(32, "big") + s.to_bytes(32, "big") + bytes([v])
        return ok([("sig", hx(sig)), ("signer", hx(address_of(pubkey(k))))])
    if cmd == "fee":
        if len(a) != 3:
            raise Misuse()
        b = read(a[0])
        c, amount = a_int(a[1]), a_dec(a[2])
        T = L.terms(b)
        premium, lf = L.fee(L.candidate_quote(T, c), amount)
        return ok([("lf", num(lf)), ("premium", str(premium))])
    if cmd == "escrow":
        if len(a) != 2:
            raise Misuse()
        b = read(a[0])
        c = a_int(a[1])
        T = L.terms(b)
        e = L.escrow(T, c)
        return ok([(k, num(e[k])) for k in ("deposit", "dueOf", "lf", "payingTotal", "reserve",
                                           "servingTotal")])
    if cmd == "periodic":
        if len(a) != 3:
            raise Misuse()
        amount, own, period = a_dec(a[0]), a_u32pos(a[1]), a_u32pos(a[2])
        return ok([("perPeriod", str(L.periodic(amount, own, period)))])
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
