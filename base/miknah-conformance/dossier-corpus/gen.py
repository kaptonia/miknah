#!/usr/bin/env python3
"""The miknah.dossier/1 corpus: every case with a hand-written prediction and
the boundary list (law s6.1) as manifest data.  `gen.py --seed N [--out
DIR]`; seed 1 is the committed corpus beside this file.  No prediction
passes through a criterion: values are computed by ../gencommon.py."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import gencommon as G  # noqa: E402
from gencommon import (ok, fault, inner, MISUSE, MAX, cj, cjb, hx, unhx, Z20, Z32, World, Deal,  # noqa: E402
                       Links, mut, drop, item, canon_faults)

T = {"ok": True}


def gl_entry(priv, judge, seq, prev, etype, body, **over):
    """A galeed/1 entry signed by `priv` (galeed/1 s5.1 to s5.3)."""
    e = {"spec": "galeed/1", "entryType": etype, "judge": judge, "seq": seq, "prev": prev, "body": body}
    e.update(over)
    b6 = cjb(e)
    m = b"galeed/1\n" + hx(G.sha256(b6)).encode()
    dg = G.keccak256(b"\x19Ethereum Signed Message:\n" + str(len(m)).encode() + m)
    e["sig"] = G.sign(priv, dg)
    return e


class Dossier:
    """A dossier under construction: its files by name and its index."""

    def __init__(self, W, deal, links=None, texts=()):
        self.W = W
        self.deal = deal
        self.files = {"payload.json": cjb(deal.payload), "receipt.json": cjb(deal.receipt)}
        self.dirs = []
        self.links = []
        self.specials = []
        am = []
        for j, e in enumerate(links.envelopes() if links else []):
            name = "amendment-%d.json" % (j + 1)
            self.files[name] = cjb(e)
            am.append(self.lref(name, links.keys[j]))
        tx = []
        for j, body in enumerate(texts):
            name = "text-%d.md" % j
            self.files[name] = body
            tx.append(self.ref(name))
        d = deal.d
        self.index = {"v": "miknah.dossier/1", "chainId": d["chainId"], "instance": hx(deal.c["instance"]),
                      "contractId": hx(deal.c["contractId"]), "logic": d["logic"],
                      "proxyCodeHash": hx(G.proxy_code_hash(unhx(d["logic"]))),
                      "files": {"payload": self.ref("payload.json"), "receipt": self.ref("receipt.json"),
                                "amendments": am, "entries": [], "texts": tx},
                      "claims": [], "seats": [], "transactions": []}
        cand = d["candidates"][deal.pick]
        self.amanah = cand["amanahHash"]
        self.quoteHash = hx(G.keccak256(unhx(cand["quote"])))

    def ref(self, name):
        return {"name": name, "sha256": hx(G.sha256(self.files[name]))}

    def lref(self, name, keys=None):
        """A link reference: the file reference with the two keys in office of
        the link the file carries, the keys the documents record by default."""
        sk_, pk_ = keys if keys is not None else (self.deal.d["servingKey"], self.deal.pk)
        return dict(self.ref(name), servingKey=sk_, payingKey=pk_)

    def seat(self, seat, judge=None, claim=None, entry=None, **over):
        row = {"seat": seat, "judge": judge or self.W.judge, "amanahHash": self.amanah, "quoteHash": self.quoteHash}
        if claim is not None:
            row["claim"] = claim
        if entry is not None:
            name = "entry-%d.json" % len(self.index["files"]["entries"])
            self.files[name] = entry if isinstance(entry, bytes) else cjb(entry)
            self.index["files"]["entries"].append(self.ref(name))
            row["entryId"] = hx(G.sha256(self.files[name]))
        row.update(over)
        self.index["seats"].append(row)
        return row

    def subject(self, seat=None, **over):
        s = {"kind": "evm", "chainId": self.index["chainId"], "contract": self.index["instance"],
             "codeHash": self.index["proxyCodeHash"], "id": self.index["contractId"]}
        if seat is not None:
            s["seat"] = seat
        s.update(over)
        return s

    def judgment(self, seat, subject=None, **over):
        W = self.W
        body = {"subjectRef": subject if subject is not None else self.subject(seat), "amanah": self.amanah,
                "verdict_md": "The claim is upheld at the rung ruled. 判决。",
                "decision": {"rung": 1}}
        return gl_entry(W.jk, W.judge, 7 + seat, W.g.h32(), "judgment", body, **over)

    def resignation(self, seat, subject=None):
        W = self.W
        body = {"subjectRef": subject if subject is not None else self.subject(seat), "amanah": self.amanah,
                "category": "other", "statement_md": "Unavailable."}
        return gl_entry(W.jk, W.judge, 9 + seat, W.g.h32(), "resignation", body)



def main():
    seed, out = G.parse_args(sys.argv[1:])
    g = G.Gen("miknah.dossier/1", seed, out or HERE)
    W = World(g)
    W.g = g
    text0 = ("# Class: unpaid dues\n\nRung 0 dismissal; rung 1 the dues unpaid; rung 2 those and notice. %d\n" % g.rint(1, 10 ** 9)).encode()
    text1 = ("# Class: refund\n\nRung 0 dismissal; rung 1 half the bond. 退款 %d\n" % g.rint(1, 10 ** 9)).encode()
    text2 = ("# Annex 1: response times\n\nRespond within one business day. %d\n" % g.rint(1, 10 ** 9)).encode()
    # the documents of this corpus name three texts, two class documents and an annex, and with them an annex
    # of no text encoding, which the dossiers below leave to the payload
    Bd = mut(mut(mut(W.base, ["claimTypes", 0, "classHash"], G.named(text0)), ["claimTypes", 1, "classHash"], G.named(text1)),
             ["annexes"], [{"name_md": "Annex 1: response times", "sha256": G.named(text2)}, W.base["annexes"][0]])
    D = Deal(W, Bd)                                   # pick 0: a named judge
    D1 = Deal(W, Bd, pick=1)                          # pick 1: a guild
    n_cases = [0]

    def full(deal=None):
        deal = deal or D
        L = Links(deal)
        # the guild's quote caps the base dues at the fee: its chain raises nothing on the base period
        first = item(250000, 1) if deal.pick != 1 else item(250000, 2, period=604800)
        L.add([first], refsAdd=[dict(Bd["refs"][0], id="added")])
        L.add([item(5000, 0, at=0)], refsRemove=[0])
        X = Dossier(W, deal, L, [text0, text1, text2])
        X.index["claims"] = [{"claim": 0, "claimType": 0, "rung": 2, "outcome": "ruled"},
                             {"claim": 1, "claimType": 1, "rung": 1, "outcome": "noJudge"}]
        X.seat(0)
        X.seat(1, claim=0, entry=X.judgment(1))
        X.seat(2, claim=1, entry=X.resignation(2))
        X.index["transactions"] = [
            {"kind": "init", "tx": g.h32(), "block": g.rint(1, 10 ** 7), "timestamp": g.rint(10 ** 9, 2 * 10 ** 9)},
            {"kind": "Seated", "tx": g.h32(), "block": g.rint(1, 10 ** 7), "timestamp": g.rint(10 ** 9, 2 * 10 ** 9),
             "note_md": "seat 0 — 常任"},
            {"kind": "venue.rule/1", "tx": g.h32(), "block": 0, "timestamp": 0}]
        X.index["terminal"] = {"name": "Released", "servingPaid": str(g.rint(0, 10 ** 12)), "payingPaid": "0",
                               "judgePaid": str(MAX)}
        X.index["compliance"] = {"serving_md": "Société Exemple 例", "paying_md": "Payer GmbH", "serial": "INV-0042",
                                 "conversions": [{"tx": g.h32(), "at": 1700000000, "unit": "EUR", "rate": "0.9213", "source": "ECB"}]}
        return X
    BASE = full()
    I = BASE.index

    # ------------------------------------------------------------------ s2 the index
    def ix(slug, value, predicted, note=""):
        raw = value if isinstance(value, bytes) else cjb(value)
        g.case("index_" + slug, "index", [g.write("indexes/%s.json" % slug, raw)], predicted, note)
        return "index_" + slug

    def ians(v):
        f = v["files"]
        return ok(claims=len(v["claims"]), files=2 + len(f["amendments"]) + len(f["entries"]) + len(f["texts"]), seats=len(v["seats"]))
    ix("ok", I, ians(I))
    MIN = drop(drop(mut(mut(mut(mut(I, ["claims"], []), ["seats"], []), ["transactions"], []),
                        ["files"], dict(I["files"], amendments=[], entries=[], texts=[])), ["terminal"]), ["compliance"])
    ix("ok_minimal", MIN, ians(MIN), "no rows, no arrays' elements, neither optional member")
    for tok, body in canon_faults(cjb(I)):
        s = ix("canon_" + tok[2:].lower(), body, fault(tok))
        g.boundary("index: galeed/1 3.5 %s" % tok, [("index_ok", T)], [(s, {"token": tok})])
    g.boundary("index: root is an object", [("index_ok", T)],
               [(ix("root_" + label, v, fault("E_DOSSIER")), {"token": "E_DOSSIER"}) for label, v in (("array", []), ("string", "x"), ("null", None))])
    s = ix("canon_before_root", b"[1, 2]", fault("E_NOT_CANONICAL"))
    g.boundary("index: canonical before root shape", [("index_root_array", {"token": "E_DOSSIER"})], [(s, {"token": "E_NOT_CANONICAL"})])
    req = ["v", "chainId", "instance", "contractId", "logic", "proxyCodeHash", "files", "claims", "seats", "transactions"]
    g.boundary("index: ten required members", [("index_ok", T), ("index_ok_minimal", T)],
               [(ix("missing_" + k, drop(I, [k]), fault("E_DOSSIER_MISSING")), {"token": "E_DOSSIER_MISSING"}) for k in req])
    s1 = ix("closed", mut(I, ["tenure"], 1), fault("E_DOSSIER_CLOSED"))
    s2 = ix("missing_and_extra", mut(drop(I, ["seats"]), ["tenure"], 1), fault("E_DOSSIER_MISSING"))
    g.boundary("index: no member beyond the twelve", [("index_ok", T)], [(s1, {"token": "E_DOSSIER_CLOSED"})])
    g.boundary("index: missing before closed", [(s1, {"token": "E_DOSSIER_CLOSED"})], [(s2, {"token": "E_DOSSIER_MISSING"})])
    h20 = [("upper", "0x" + "AB" * 20), ("short", "0x12"), ("int", 7)]
    h32 = [("upper", "0x" + "AB" * 32), ("short", "0x" + "ab" * 31), ("int", 7)]
    rows = [("E_DOSSIER_V", "v", [("other", "miknah.dossier/2"), ("int", 1)]),
            ("E_DOSSIER_CHAIN", "chainId", [("string", "1"), ("null", None)]),
            ("E_DOSSIER_INSTANCE", "instance", h20), ("E_DOSSIER_ID", "contractId", h32),
            ("E_DOSSIER_LOGIC", "logic", h20), ("E_DOSSIER_CODEHASH", "proxyCodeHash", h32),
            ("E_DOSSIER_FILES", "files",
             [("int", 7), ("missing_texts", {k: v for k, v in I["files"].items() if k != "texts"}),
              ("extra", dict(I["files"], attachments=[])), ("amendments_object", dict(I["files"], amendments={})),
              ("entries_null", dict(I["files"], entries=None)), ("texts_string", dict(I["files"], texts="x"))]),
            ("E_DOSSIER_CLAIMS", "claims", [("object", {}), ("null", None)]),
            ("E_DOSSIER_SEATS", "seats", [("object", {}), ("string", "x")]),
            ("E_DOSSIER_TRANSACTIONS", "transactions", [("object", {}), ("int", 0)]),
            ("E_DOSSIER_TERMINAL", "terminal",
             [("int", 7), ("name_other", dict(I["terminal"], name="Lapsed")), ("name_case", dict(I["terminal"], name="released")),
              ("missing", {k: v for k, v in I["terminal"].items() if k != "judgePaid"}), ("extra", dict(I["terminal"], extra=1)),
              ("paid_int", dict(I["terminal"], servingPaid=5)), ("paid_over", dict(I["terminal"], payingPaid=str(MAX + 1))),
              ("null", None)]),
            ("E_DOSSIER_COMPLIANCE", "compliance",
             [("int", 7), ("unknown_member", dict(I["compliance"], vat="x")), ("serial_int", dict(I["compliance"], serial=5)),
              ("serving_int", dict(I["compliance"], serving_md=5)), ("conversions_object", dict(I["compliance"], conversions={})),
              ("conversion_missing", dict(I["compliance"], conversions=[{"tx": Z32, "at": 1, "unit": "x", "rate": "1"}])),
              ("conversion_extra", dict(I["compliance"], conversions=[dict(I["compliance"]["conversions"][0], extra=1)])),
              ("conversion_tx", dict(I["compliance"], conversions=[dict(I["compliance"]["conversions"][0], tx="0x12")])),
              ("conversion_at", dict(I["compliance"], conversions=[dict(I["compliance"]["conversions"][0], at="1")])),
              ("conversion_rate_int", dict(I["compliance"], conversions=[dict(I["compliance"]["conversions"][0], rate=1)])),
              ("conversion_not_object", dict(I["compliance"], conversions=[7]))])]
    okx = [("index_ok", T), ("index_ok_minimal", T),
           (ix("ok_terminal_nojudge", mut(I, ["terminal", "name"], "NoJudge"), ians(I)), T),
           (ix("ok_terminal_voided", mut(I, ["terminal", "name"], "Voided"), ians(I)), T),
           (ix("ok_compliance_empty", mut(I, ["compliance"], {}), ians(I)), T),
           (ix("ok_zero_scalars", mut(mut(mut(mut(I, ["instance"], Z20), ["contractId"], Z32), ["logic"], Z20), ["proxyCodeHash"], Z32), ians(I),
               "the index's table tests forms; the files decide the values"), T)]
    for tok, key, bad in rows:
        g.boundary("index: row %s" % key, okx,
                   [(ix("%s_%s" % (key, label), mut(I, [key], v), fault(tok)), {"token": tok}) for label, v in bad])
    # file references
    FI = ["files"]
    fr = []
    for label, path, v, key in (("payload_int", ["payload"], 7, "payload"), ("receipt_missing_sha", ["receipt"], {"name": "receipt.json"}, "receipt"),
                                ("payload_extra", ["payload"], dict(I["files"]["payload"], size=1), "payload"),
                                ("payload_name_empty", ["payload", "name"], "", "payload"),
                                ("payload_name_slash", ["payload", "name"], "sub/payload.json", "payload"),
                                ("receipt_name_dot", ["receipt", "name"], ".", "receipt"),
                                ("receipt_name_dotdot", ["receipt", "name"], "..", "receipt"),
                                ("receipt_name_int", ["receipt", "name"], 7, "receipt"),
                                ("payload_sha_short", ["payload", "sha256"], "0x12", "payload"),
                                ("payload_sha_upper", ["payload", "sha256"], "0x" + "AB" * 32, "payload"),
                                ("amendment_second", ["amendments", 1], 7, "amendment:1"),
                                ("entry_first", ["entries", 0, "name"], "a/b", "entry:0"),
                                ("text_third", ["texts", 2, "sha256"], 7, "text:2")):
        fr.append((ix("fileref_" + label, mut(I, FI + path, v), fault("E_DOSSIER_FILE", key=key)), {"token": "E_DOSSIER_FILE", "key": key}))
    okn = [(ix("ok_name_dots", mut(I, FI + ["payload", "name"], "...json"), ians(I), "three dots are a file name"), T),
           (ix("ok_name_space", mut(I, FI + ["receipt", "name"], "my receipt (1).json"), ians(I)), T),
           (ix("ok_name_backslash", mut(I, FI + ["receipt", "name"], "a\\b"), ians(I), "a backslash is a byte of the name"), T)]
    g.boundary("index: file references", [("index_ok", T)] + okn, fr)
    # a link reference: the file reference's two members with the two keys in office (law s1)
    A0 = I["files"]["amendments"][0]
    lr = []
    for label, v, key in (("missing_serving_key", {k: x for k, x in A0.items() if k != "servingKey"}, "amendment:0"),
                          ("missing_paying_key", {k: x for k, x in A0.items() if k != "payingKey"}, "amendment:0"),
                          ("file_reference", {"name": A0["name"], "sha256": A0["sha256"]}, "amendment:0"),
                          ("extra_member", dict(A0, seq=1), "amendment:0"),
                          ("serving_key_short", dict(A0, servingKey="0x12"), "amendment:0"),
                          ("serving_key_upper", dict(A0, servingKey="0x" + "AB" * 20), "amendment:0"),
                          ("paying_key_int", dict(A0, payingKey=7), "amendment:0"),
                          ("paying_key_hex32", dict(A0, payingKey=Z32), "amendment:0")):
        lr.append((ix("linkref_" + label, mut(I, FI + ["amendments", 0], v), fault("E_DOSSIER_FILE", key=key)),
                   {"token": "E_DOSSIER_FILE", "key": key}))
    lr.append((ix("linkref_second", mut(I, FI + ["amendments", 1], {"name": A0["name"], "sha256": A0["sha256"]}),
                  fault("E_DOSSIER_FILE", key="amendment:1")), {"token": "E_DOSSIER_FILE", "key": "amendment:1"}))
    lok = [(ix("ok_linkref_zero_keys", mut(I, FI + ["amendments", 0], dict(A0, servingKey=Z20, payingKey=Z20)), ians(I),
               "the index tests the keys' form; the chain decides what they verify"), T)]
    g.boundary("index: a link reference in amendments", [("index_ok", T)] + lok, lr)
    le = [(ix("linkref_in_entries", mut(I, FI + ["entries", 0], dict(I["files"]["entries"][0], servingKey=Z20, payingKey=Z20)),
              fault("E_DOSSIER_FILE", key="entry:0"), "a link reference stands in amendments alone"),
           {"token": "E_DOSSIER_FILE", "key": "entry:0"}),
          (ix("linkref_as_payload", mut(I, FI + ["payload"], dict(I["files"]["payload"], servingKey=Z20, payingKey=Z20)),
              fault("E_DOSSIER_FILE", key="payload")), {"token": "E_DOSSIER_FILE", "key": "payload"})]
    g.boundary("index: a file reference outside amendments", [("index_ok", T)], le)
    s = ix("fileref_order", mut(mut(I, FI + ["receipt"], 7), FI + ["texts", 0], 7), fault("E_DOSSIER_FILE", key="receipt"))
    g.boundary("index: references in the order payload, receipt, amendments, entries, texts", [("index_fileref_text_third", {"key": "text:2"})],
               [(s, {"key": "receipt"})])
    s = ix("fileref_order_amendment_entry", mut(mut(I, FI + ["entries", 0], 7), FI + ["amendments", 1], 7), fault("E_DOSSIER_FILE", key="amendment:1"))
    g.boundary("index: amendments before entries", [("index_fileref_entry_first", {"key": "entry:0"})], [(s, {"key": "amendment:1"})])
    # claim rows
    CL = ["claims"]
    cr = [(ix("claim_not_object", mut(I, CL + [1], 7), fault("E_CLAIMROW", index=1)), {"token": "E_CLAIMROW", "index": 1})]
    for k in ("claim", "claimType", "rung"):
        cr.append((ix("claim_missing_" + k, drop(I, CL + [0, k]), fault("E_CLAIMROW_MISSING", index=0)), {"token": "E_CLAIMROW_MISSING"}))
    cr.append((ix("claim_extra", mut(I, CL + [0, "tenure"], 1), fault("E_CLAIMROW_CLOSED", index=0)), {"token": "E_CLAIMROW_CLOSED"}))
    for tok, k, bad in (("E_CLAIMROW_CLAIM", "claim", [("string", "0"), ("null", None)]), ("E_CLAIMROW_TYPE", "claimType", [("string", "0")]),
                        ("E_CLAIMROW_RUNG", "rung", [("bool", True)]),
                        ("E_CLAIMROW_OUTCOME", "outcome", [("other", "dismissed"), ("case", "Paid"), ("int", 1), ("null", None)])):
        for label, v in bad:
            cr.append((ix("claim_%s_%s" % (k, label), mut(I, CL + [0, k], v), fault(tok, index=0)), {"token": tok, "index": 0}))
    oks = [("index_ok", T)]
    for o in ("paid", "executed", "ruled", "settled", "lapsed", "noJudge"):
        oks.append((ix("ok_outcome_" + o, mut(I, CL + [0, "outcome"], o), ians(I)), T))
    oks.append((ix("ok_outcome_absent", drop(I, CL + [0, "outcome"]), ians(I), "a claim in flight carries no outcome"), T))
    oks.append((ix("ok_claim_values_unbounded", mut(mut(I, CL + [0, "claimType"], G.INT_MAX), CL + [0, "rung"], 0), ians(I),
                   "the index tests forms; the files stage tests the bounds against the terms"), T))
    g.boundary("index: claim rows", oks, cr)
    s = ix("claim_missing_and_extra", mut(drop(I, CL + [0, "rung"]), CL + [0, "x"], 1), fault("E_CLAIMROW_MISSING", index=0))
    g.boundary("index: claim row missing before closed", [("index_claim_extra", {"token": "E_CLAIMROW_CLOSED"})], [(s, {"token": "E_CLAIMROW_MISSING"})])
    cseq = [("E_CLAIMROW_CLOSED", "x", 1), ("E_CLAIMROW_CLAIM", "claim", "x"), ("E_CLAIMROW_TYPE", "claimType", "x"),
            ("E_CLAIMROW_RUNG", "rung", "x"), ("E_CLAIMROW_OUTCOME", "outcome", "x")]
    for a, b in zip(cseq, cseq[1:]):
        s = ix("claim_order_%s_%s" % (a[1], b[1]), mut(mut(I, CL + [0, b[1]], b[2]), CL + [0, a[1]], a[2]), fault(a[0], index=0))
        g.boundary("index: claim row order %s before %s" % (a[0], b[0]), [("index_ok", T)], [(s, {"token": a[0]})])
    dupc = mut(I, CL + [1, "claim"], 0)
    g.boundary("index: no claim number repeated", [("index_ok", T)],
               [(ix("dup_claim", dupc, fault("E_DOSSIER_DUP_CLAIM", index=1)), {"token": "E_DOSSIER_DUP_CLAIM", "index": 1})])
    dupt = mut(I, CL + [1, "claimType"], 0)
    g.boundary("index: no claim type repeated", [("index_ok", T)],
               [(ix("dup_type", dupt, fault("E_DOSSIER_DUP_TYPE", index=1), "each type is filed at most once"), {"token": "E_DOSSIER_DUP_TYPE", "index": 1})])
    s = ix("dup_claim_before_type", mut(dupc, CL + [1, "claimType"], 0), fault("E_DOSSIER_DUP_CLAIM", index=1))
    g.boundary("index: claim numbers before claim types", [("index_dup_type", {"token": "E_DOSSIER_DUP_TYPE"})], [(s, {"token": "E_DOSSIER_DUP_CLAIM"})])
    s = ix("claim_rows_before_dup", mut(dupc, CL + [1, "outcome"], "x"), fault("E_CLAIMROW_OUTCOME", index=1))
    g.boundary("index: every claim row before the repeat tests", [("index_dup_claim", {"token": "E_DOSSIER_DUP_CLAIM"})], [(s, {"token": "E_CLAIMROW_OUTCOME"})])
    s = ix("claims_before_seats", mut(dupt, ["seats"], 7), fault("E_DOSSIER_DUP_TYPE", index=1))
    g.boundary("index: claims before seats", [("index_seats_object", {"token": "E_DOSSIER_SEATS"})], [(s, {"token": "E_DOSSIER_DUP_TYPE"})])
    # seat rows
    SE = ["seats"]
    sr = [(ix("seat_not_object", mut(I, SE + [2], "x"), fault("E_SEAT", index=2)), {"token": "E_SEAT", "index": 2})]
    for k in ("seat", "judge", "amanahHash", "quoteHash"):
        sr.append((ix("seat_missing_" + k, drop(I, SE + [0, k]), fault("E_SEAT_MISSING", index=0)), {"token": "E_SEAT_MISSING"}))
    sr.append((ix("seat_extra", mut(I, SE + [0, "tenure"], 1), fault("E_SEAT_CLOSED", index=0)), {"token": "E_SEAT_CLOSED"}))
    for tok, k, bad in (("E_SEAT_SEAT", "seat", [("string", "0"), ("null", None)]), ("E_SEAT_JUDGE", "judge", h20 + [("zero", Z20)]),
                        ("E_SEAT_AMANAH", "amanahHash", h32 + [("zero", Z32)]), ("E_SEAT_QUOTE", "quoteHash", h32),
                        ("E_SEAT_CLAIM", "claim", [("string", "0"), ("null", None)]),
                        ("E_SEAT_ENTRY", "entryId", h32 + [("null", None)])):
        for label, v in bad:
            sr.append((ix("seat_%s_%s" % (k, label), mut(I, SE + [1, k], v), fault(tok, index=1)), {"token": tok, "index": 1}))
    g.boundary("index: seat rows", [("index_ok", T), (ix("ok_seat_quote_zero", mut(I, SE + [0, "quoteHash"], Z32), ians(I), "quoteHash may be zero as a form"), T)], sr)
    s = ix("seat_missing_and_extra", mut(drop(I, SE + [0, "judge"]), SE + [0, "x"], 1), fault("E_SEAT_MISSING", index=0))
    g.boundary("index: seat row missing before closed", [("index_seat_extra", {"token": "E_SEAT_CLOSED"})], [(s, {"token": "E_SEAT_MISSING"})])
    sseq = [("E_SEAT_CLOSED", "x", 1), ("E_SEAT_SEAT", "seat", "x"), ("E_SEAT_JUDGE", "judge", 7), ("E_SEAT_AMANAH", "amanahHash", 7),
            ("E_SEAT_QUOTE", "quoteHash", 7), ("E_SEAT_CLAIM", "claim", "x"), ("E_SEAT_ENTRY", "entryId", 7)]
    for a, b in zip(sseq, sseq[1:]):
        s = ix("seat_order_%s_%s" % (a[1], b[1]), mut(mut(I, SE + [1, b[1]], b[2]), SE + [1, a[1]], a[2]), fault(a[0], index=1))
        g.boundary("index: seat row order %s before %s" % (a[0], b[0]), [("index_ok", T)], [(s, {"token": a[0]})])
    dups = mut(I, SE + [2, "seat"], 0)
    g.boundary("index: no seat ordinal repeated", [("index_ok", T)],
               [(ix("dup_seat", dups, fault("E_DOSSIER_DUP_SEAT", index=2)), {"token": "E_DOSSIER_DUP_SEAT", "index": 2})])
    noc = mut(I, SE + [1, "claim"], 9)
    g.boundary("index: a seat row's claim is a claim row's", [("index_ok", T), (ix("ok_two_seats_one_claim", mut(I, SE + [2, "claim"], 0), ians(I),
                                                                                  "a claim may have several seat rows"), T),
                                                              (ix("ok_claim_without_seat", drop(drop(I, SE + [2, "claim"]), SE + [1, "claim"]), ians(I),
                                                                  "a claim may have no seat row"), T)],
               [(ix("seat_claim_unknown", noc, fault("E_DOSSIER_SEAT_CLAIM", index=1)), {"token": "E_DOSSIER_SEAT_CLAIM", "index": 1})])
    s = ix("dup_seat_before_claim_ref", mut(dups, SE + [1, "claim"], 9), fault("E_DOSSIER_DUP_SEAT", index=2))
    g.boundary("index: seat ordinals before claim references", [("index_seat_claim_unknown", {"token": "E_DOSSIER_SEAT_CLAIM"})], [(s, {"token": "E_DOSSIER_DUP_SEAT"})])
    s = ix("seat_rows_before_dup", mut(dups, SE + [2, "entryId"], 7), fault("E_SEAT_ENTRY", index=2))
    g.boundary("index: every seat row before the seat tests", [("index_dup_seat", {"token": "E_DOSSIER_DUP_SEAT"})], [(s, {"token": "E_SEAT_ENTRY"})])
    s = ix("seats_before_transactions", mut(noc, ["transactions"], 7), fault("E_DOSSIER_SEAT_CLAIM", index=1))
    g.boundary("index: seats before transactions", [("index_transactions_object", {"token": "E_DOSSIER_TRANSACTIONS"})], [(s, {"token": "E_DOSSIER_SEAT_CLAIM"})])
    # transaction rows
    TX = ["transactions"]
    tr = [(ix("tx_not_object", mut(I, TX + [0], 7), fault("E_TX", index=0)), {"token": "E_TX"})]
    for k in ("kind", "tx", "block", "timestamp"):
        tr.append((ix("tx_missing_" + k, drop(I, TX + [1, k]), fault("E_TX_MISSING", index=1)), {"token": "E_TX_MISSING", "index": 1}))
    tr.append((ix("tx_extra", mut(I, TX + [0, "gas"], 1), fault("E_TX_CLOSED", index=0)), {"token": "E_TX_CLOSED"}))
    for tok, k, bad in (("E_TX_KIND", "kind", [("empty", ""), ("space", "ruling entry"), ("int", 1), ("null", None)]),
                        ("E_TX_HASH", "tx", h32), ("E_TX_BLOCK", "block", [("string", "1")]), ("E_TX_TIME", "timestamp", [("string", "1")]),
                        ("E_TX_NOTE", "note_md", [("int", 1), ("null", None)])):
        for label, v in bad:
            tr.append((ix("tx_%s_%s" % (k, label), mut(I, TX + [1, k], v), fault(tok, index=1)), {"token": tok, "index": 1}))
    g.boundary("index: transaction rows", [("index_ok", T), (ix("ok_tx_kind_open", mut(I, TX + [0, "kind"], "Whatever.v2/anything"), ians(I),
                                                                 "kind is open: any token"), T)], tr)
    tseq = [("E_TX_CLOSED", "gas", 1), ("E_TX_KIND", "kind", ""), ("E_TX_HASH", "tx", 7), ("E_TX_BLOCK", "block", "x"),
            ("E_TX_TIME", "timestamp", "x"), ("E_TX_NOTE", "note_md", 7)]
    for a, b in zip(tseq, tseq[1:]):
        s = ix("tx_order_%s_%s" % (a[1], b[1]), mut(mut(I, TX + [1, b[1]], b[2]), TX + [1, a[1]], a[2]), fault(a[0], index=1))
        g.boundary("index: transaction row order %s before %s" % (a[0], b[0]), [("index_ok", T)], [(s, {"token": a[0]})])
    oseq = [("E_DOSSIER_CLOSED", "tenure", 1), ("E_DOSSIER_V", "v", 7), ("E_DOSSIER_CHAIN", "chainId", "x"), ("E_DOSSIER_INSTANCE", "instance", 7),
            ("E_DOSSIER_ID", "contractId", 7), ("E_DOSSIER_LOGIC", "logic", 7), ("E_DOSSIER_CODEHASH", "proxyCodeHash", 7),
            ("E_DOSSIER_FILES", "files", 7), ("E_DOSSIER_CLAIMS", "claims", 7), ("E_DOSSIER_SEATS", "seats", 7),
            ("E_DOSSIER_TRANSACTIONS", "transactions", 7), ("E_DOSSIER_TERMINAL", "terminal", 7), ("E_DOSSIER_COMPLIANCE", "compliance", 7)]
    for a, b in zip(oseq, oseq[1:]):
        s = ix("order_%s_%s" % (a[1], b[1]), mut(mut(I, [b[1]], b[2]), [a[1]], a[2]), fault(a[0]))
        g.boundary("index: order %s before %s" % (a[0], b[0]), [("index_ok", T)], [(s, {"token": a[0]})])
    s = ix("order_fileref_before_claims", mut(mut(I, FI + ["texts", 0], 7), ["claims"], 7), fault("E_DOSSIER_FILE", key="text:0"))
    g.boundary("index: every file reference before claims", [("index_claims_object", {"token": "E_DOSSIER_CLAIMS"})], [(s, {"token": "E_DOSSIER_FILE"})])

    # ------------------------------------------------------------------ s3 the files
    # the order of an array row with the later fault in an earlier place: every row before the tests over
    # the whole array, one whole-array test before the next, a member's shape before its parts
    r0, r1 = I["claims"]
    p1 = ix("order_dup_claim_alone", mut(I, CL, [r0, dict(r1, claim=0)]), fault("E_DOSSIER_DUP_CLAIM", index=1))
    p2 = ix("order_dup_type_alone", mut(I, CL, [r0, dict(r1, claimType=0)]), fault("E_DOSSIER_DUP_TYPE", index=1))
    s1 = ix("order_dup_claim_then_later_row", mut(I, CL, [r0, dict(r1, claim=0), dict(r0, claim=2, claimType=2, outcome="x")]),
            fault("E_CLAIMROW_OUTCOME", index=2), "row 1 repeats a claim number, row 2 breaks its table")
    s2 = ix("order_dup_type_then_later_row", mut(I, CL, [r0, dict(r1, claimType=0), dict(r0, claim=2, claimType=1, outcome="x")]),
            fault("E_CLAIMROW_OUTCOME", index=2))
    g.boundary("2.6 every claim row before the repeat tests, a later row", [(p1, {}), (p2, {})], [(s1, {}), (s2, {})])
    s3 = ix("order_dup_claim_pass_before_type_pass", mut(I, CL, [r0, dict(r1, claimType=0), dict(r1, claimType=1)]),
            fault("E_DOSSIER_DUP_CLAIM", index=2), "row 1 repeats a type and row 2 a claim number: every claim number is tested first")
    g.boundary("2.6 the claim numbers of every row before the types of any", [(p2, {})], [(s3, {})])
    t0 = I["seats"][0]
    p3 = ix("order_dup_seat_alone", mut(I, SE, [t0, dict(t0)]), fault("E_DOSSIER_DUP_SEAT", index=1))
    s4 = ix("order_dup_seat_then_later_row", mut(I, SE, [t0, dict(t0), dict(t0, seat=7, entryId=7)]), fault("E_SEAT_ENTRY", index=2))
    g.boundary("2.6 every seat row before the repeat test, a later row", [(p3, {})], [(s4, {})])
    p4 = ix("order_files_reference_alone", mut(I, ["files", "payload"], 7), fault("E_DOSSIER_FILE", key="payload"))
    s5 = ix("order_files_shape_before_references", mut(mut(I, ["files", "payload"], 7), ["files", "texts"], "x"), fault("E_DOSSIER_FILES"),
            "the three arrays are tested before any reference")
    g.boundary("2.6 the shape of files before its references", [(p4, {})], [(s5, {})])
    p5 = ix("order_terminal_alone", mut(I, ["terminal"], 7), fault("E_DOSSIER_TERMINAL"))
    s6 = ix("order_transaction_row_before_terminal", mut(mut(I, ["transactions", 0, "tx"], "0x12"), ["terminal"], 7),
            fault("E_TX_HASH", index=0))
    g.boundary("2.6 every transaction row before the terminal", [(p5, {})], [(s6, {})])

    def emit(slug, X, rename=None, omit=(), index_bytes=None, index_name="dossier.json"):
        base = "dossiers/%s/" % slug
        g.mkdir("dossiers/%s" % slug)
        for name, body in X.files.items():
            if name in omit:
                continue
            g.write(base + (rename or {}).get(name, name), body)
        if index_name is not None:
            g.write(base + index_name, index_bytes if index_bytes is not None else cjb(X.index))
        for name in X.dirs:
            g.mkdir(base + name, entry=True)
        for name, kind in X.specials:
            g.special(base + name, kind)
        for name, target in X.links:
            g.link(base + name, target)
        return "@dossiers/%s" % slug

    def dans(X):
        f = X.index["files"]
        d_ = X.deal
        return ok(amendments=len(f["amendments"]), claims=len(X.index["claims"]), contractId=hx(d_.c["contractId"]),
                  entries=len(f["entries"]), instance=hx(d_.c["instance"]), paying=d_.form(d_.psig), pick=d_.pick,
                  serving=d_.form(d_.ssig), termsHash=hx(G.sha256(d_.raw)), texts=len(f["texts"]))

    def dcase(slug, X, predicted=None, note="", **kw):
        g.case("dossier_" + slug, "check", [emit(slug, X, **kw)], predicted if predicted is not None else dans(X), note)
        return "dossier_" + slug

    def reref(X):
        """Recompute every reference's sha256 from the files (after a file's bytes changed)."""
        f = X.index["files"]
        for k in ("payload", "receipt"):
            f[k]["sha256"] = hx(G.sha256(X.files[f[k]["name"]]))
        for k in ("amendments", "entries", "texts"):
            for r in f[k]:
                r["sha256"] = hx(G.sha256(X.files[r["name"]]))
        return X
    dcase("ok", BASE)
    Xm = Dossier(W, D)
    dcase("ok_minimal", Xm, None, "the offer and the receipt alone")
    Xg = full(D1)
    Xg.index["seats"][1]["judge"] = g.addr()
    Xg.index["seats"][2]["judge"] = g.addr()
    dcase("ok_guild_pick", Xg, None, "a guild is picked: each seat row's judge is whoever was drawn")
    Xc = Dossier(W, Deal(W, Bd, serving_sig="", paying_sig=""))
    dcase("ok_by_call", Xc)
    Xo = Dossier(W, D)
    Lo = Links(D)
    Lo.add([item(1, 1)], paying=None)
    Xo = Dossier(W, D, Lo)
    dcase("ok_open_last_link", Xo, None, "the chain is CHAIN_BOUND with its last link open")
    Xe = full()
    Xe.files["notes.txt"] = b"a file the index does not name\n"
    dcase("ok_unlisted_file", Xe, None, "a file the index does not name is read by nothing")
    Xt = full()
    Xt.index["files"]["texts"] = Xt.index["files"]["texts"][2:]
    dcase("ok_texts_partial", Xt, None, "which texts a dossier carries is the exporter's choice")
    Xr = full()
    Xr.index["seats"] = Xr.index["seats"][:2]
    Xr.index["files"]["entries"] = Xr.index["files"]["entries"][:1]
    Xr.seat(5, claim=1, entry=Xr.resignation(5, subject=Xr.subject(None)))
    dcase("ok_resignation_without_seat", Xr, None, "a resignation's subjectRef may carry no seat")
    Xs = full()
    Xs.index["seats"][2]["claim"] = 0
    dcase("ok_two_seats_one_claim", Xs)
    Xn = full()
    Xn.index["terminal"]["name"] = "NoJudge"
    dcase("ok_terminal_nojudge", Xn)
    g.boundary("3.1 an accepted dossier", [("dossier_ok", T), ("dossier_ok_minimal", {"amendments": 0, "entries": 0, "texts": 0, "claims": 0}),
                                           ("dossier_ok_by_call", {"serving": "SIG_BY_CALL", "paying": "SIG_BY_CALL"}),
                                           ("dossier_ok_guild_pick", {"pick": 1})],
               [("dossier_index_absent", {"token": "E_FILE_UNREADABLE"})])
    # step 1: the index file
    X = full()
    dcase("index_absent", X, fault("E_FILE_UNREADABLE", key="index"), index_name=None)
    dcase("index_name_folded", X, fault("E_FILE_UNREADABLE", key="index"), "Dossier.json is another name: no host's folding decides", index_name="Dossier.json")
    X2 = full()
    X2.dirs.append("dossier.json")
    dcase("index_is_directory", X2, fault("E_FILE_UNREADABLE", key="index"), index_name=None)
    X3 = full()
    X3.links.append(("dossier.json", "nowhere.json"))
    dcase("index_dangling_link", X3, fault("E_FILE_UNREADABLE", key="index"), index_name=None)
    X4 = full()
    X4.specials.append(("dossier.json", "fifo"))
    dcase("index_is_named_pipe", X4, fault("E_FILE_UNREADABLE", key="index"),
          "an entry that is no regular file is decided by its kind and never opened", index_name=None)
    dcase("index_fault", X, fault("E_DOSSIER_V"), index_bytes=cjb(mut(X.index, ["v"], "x")))
    dcase("index_not_json", X, fault("E_JSON"), index_bytes=b"{")
    g.boundary("3.1 the index file is readable", [("dossier_ok", T)],
               [(s, {"token": "E_FILE_UNREADABLE", "key": "index"}) for s in
                ("dossier_index_absent", "dossier_index_name_folded", "dossier_index_is_directory", "dossier_index_dangling_link",
                 "dossier_index_is_named_pipe")])
    g.boundary("3.1 the index accepts", [("dossier_ok", T)], [("dossier_index_fault", {"token": "E_DOSSIER_V"}), ("dossier_index_not_json", {"token": "E_JSON"})])
    # step 2: every reference readable, then its hash
    un = []
    for key, name in (("payload", "payload.json"), ("receipt", "receipt.json"), ("amendment:1", "amendment-2.json"),
                      ("entry:0", "entry-0.json"), ("text:2", "text-2.md")):
        tag = key.replace(":", "")
        un.append((dcase("unreadable_absent_" + tag, full(), fault("E_FILE_UNREADABLE", key=key), omit=(name,)), {"token": "E_FILE_UNREADABLE", "key": key}))
    Xd = full()
    Xd.dirs.append("receipt.json")
    un.append((dcase("unreadable_directory", Xd, fault("E_FILE_UNREADABLE", key="receipt"), omit=("receipt.json",)), {"key": "receipt"}))
    Xd = full()
    Xd.links.append(("text-0.md", "gone.md"))
    un.append((dcase("unreadable_dangling_link", Xd, fault("E_FILE_UNREADABLE", key="text:0"), omit=("text-0.md",)), {"key": "text:0"}))
    Xd = full()
    Xd.links.append(("entry-1.json", "entry-1.json"))
    un.append((dcase("unreadable_link_loop", Xd, fault("E_FILE_UNREADABLE", key="entry:1"), omit=("entry-1.json",)), {"key": "entry:1"}))
    Xd = full()
    Xd.dirs.append("somedir")
    Xd.links.append(("amendment-1.json", "somedir"))
    un.append((dcase("unreadable_link_to_directory", Xd, fault("E_FILE_UNREADABLE", key="amendment:0"), omit=("amendment-1.json",)), {"key": "amendment:0"}))
    Xd = full()
    Xd.specials.append(("text-1.md", "fifo"))
    un.append((dcase("unreadable_named_pipe", Xd, fault("E_FILE_UNREADABLE", key="text:1"),
                     "a named pipe: a reader that opens it waits for a writer that never comes", omit=("text-1.md",)), {"key": "text:1"}))
    Xd = full()
    Xd.specials.append(("entry-0.json", "socket"))
    un.append((dcase("unreadable_socket", Xd, fault("E_FILE_UNREADABLE", key="entry:0"), omit=("entry-0.json",)), {"key": "entry:0"}))
    un.append((dcase("unreadable_name_folded", full(), fault("E_FILE_UNREADABLE", key="payload"), "Payload.json is another name",
                     rename={"payload.json": "Payload.json"}), {"key": "payload"}))
    # a symbolic link is no regular file, whatever it points to: the same answer on every host
    Xl = full()
    Xl.links.append(("link-to-payload.json", "payload.json"))
    Xl.index["files"]["payload"]["name"] = "link-to-payload.json"
    un.append((dcase("unreadable_link_to_file", Xl, fault("E_FILE_UNREADABLE", key="payload"),
                     "a link to a regular file of the same directory, whose bytes carry the digest the index names"), {"key": "payload"}))
    Xl = full()
    Xl.links.append(("payload.json", "../ok/payload.json"))
    un.append((dcase("unreadable_link_out_of_the_directory", Xl, fault("E_FILE_UNREADABLE", key="payload"),
                     "a link to the same bytes in another directory", omit=("payload.json",)), {"key": "payload"}))
    Xl = full()
    Xl.links.append(("p.json", "PAYLOAD.JSON"))
    Xl.index["files"]["payload"]["name"] = "p.json"
    un.append((dcase("unreadable_link_to_a_folded_name", Xl, fault("E_FILE_UNREADABLE", key="payload"),
                     "a link whose target differs from an entry's name by case alone: no host's folding is asked"), {"key": "payload"}))
    Xl = full()
    Xl.files["index-real.json"] = cjb(Xl.index)
    Xl.links.append(("dossier.json", "index-real.json"))
    un.append((dcase("unreadable_index_through_a_link", Xl, fault("E_FILE_UNREADABLE", key="index"), index_name=None), {"key": "index"}))
    g.boundary("3.1 each referenced file is readable", [("dossier_ok", T), ("dossier_ok_unlisted_file", T)], un)
    hs = []
    for key, name in (("payload", "payload.json"), ("receipt", "receipt.json"), ("amendment:0", "amendment-1.json"),
                      ("entry:1", "entry-1.json"), ("text:1", "text-1.md")):
        Xh = full()
        Xh.files[name] = Xh.files[name] + b"\n"
        hs.append((dcase("hash_" + key.replace(":", ""), Xh, fault("E_FILE_HASH", key=key)), {"token": "E_FILE_HASH", "key": key}))
    g.boundary("3.1 each referenced file has its sha256", [("dossier_ok", T)], hs)
    Xh = full()
    Xh.files["payload.json"] += b"\n"
    s = dcase("order_hash_before_next_unreadable", Xh, fault("E_FILE_HASH", key="payload"), omit=("receipt.json",))
    g.boundary("3.1 a reference is decided in full before the next", [("dossier_unreadable_absent_receipt", {"key": "receipt"})], [(s, {"token": "E_FILE_HASH", "key": "payload"})])
    Xh = full()
    Xh.files["payload.json"] = cjb(mut(D.payload, ["v"], "x"))
    reref(Xh)
    Xh.files["text-2.md"] += b"x"
    s = dcase("order_references_before_documents", Xh, fault("E_FILE_HASH", key="text:2"), "every reference before any document is checked")
    g.boundary("3.1 every reference before any document", [("dossier_payload_fault", {"token": "E_DOSSIER_PAYLOAD"})], [(s, {"token": "E_FILE_HASH"})])
    Xh = full()
    s = dcase("order_unreadable_first_reference", Xh, fault("E_FILE_UNREADABLE", key="payload"), omit=("payload.json", "text-0.md"))
    g.boundary("3.1 references in order", [("dossier_unreadable_absent_text2", {"key": "text:2"})], [(s, {"key": "payload"})])
    # steps 3 to 6: payload, receipt, binding, the five scalars
    pf = []
    for label, body, inn in (("fault", cjb(mut(D.payload, ["v"], "x")), inner("E_LINK_V")), ("not_json", b"{", inner("E_JSON")),
                             ("doc", cjb(mut(D.payload, ["terms", "hash"], Z32)), inner("E_LINK_HASH")),
                             ("sig", cjb(mut(D.payload, ["sig"], G.sign(W.ok_, D.c["offerDigest"]))), inner("E_SIG_SIGNER")),
                             ("enclosure", cjb(mut(D.payload, ["enclosures", 2], G.b64u(text2 + b"x").decode())),
                              inner("E_LINK_ENCLOSURE", index=2)),
                             ("no_enclosures", cjb(drop(D.payload, ["enclosures"])), inner("E_LINK_MISSING"))):
        Xf = full()
        Xf.files["payload.json"] = body
        reref(Xf)
        pf.append((dcase("payload_" + label, Xf, fault("E_DOSSIER_PAYLOAD", inner=inn)), {"token": "E_DOSSIER_PAYLOAD", "inner": {"token": inn["token"]}}))
    g.boundary("3.1 the payload file is a payload", [("dossier_ok", T)], pf)
    rf_ = []
    for label, body, inn in (("fault", cjb(mut(D.receipt, ["pick"], "0")), inner("E_RECEIPT_PICK")), ("is_payload", cjb(D.payload), inner("E_RECEIPT_MISSING"))):
        Xf = full()
        Xf.files["receipt.json"] = body
        reref(Xf)
        rf_.append((dcase("receipt_" + label, Xf, fault("E_DOSSIER_RECEIPT", inner=inn)), {"token": "E_DOSSIER_RECEIPT", "inner": {"token": inn["token"]}}))
    g.boundary("3.1 the receipt file is a receipt", [("dossier_ok", T)], rf_)
    DRAFT = mut(Bd, ["candidates"], [])
    draft_payload = G.payload_of(DRAFT, G.doc(DRAFT))
    bf = []
    for label, pbody, rbody, inn in (("draft", cjb(draft_payload), None, inner("E_BIND_DRAFT")),
                                     ("terms", None, cjb(mut(D.receipt, ["termsHash"], g.h32())), inner("E_BIND_TERMS")),
                                     ("pick", None, cjb(mut(D.receipt, ["pick"], 9)), inner("E_CONTRACT_PICK")),
                                     ("paying", None, cjb(mut(D.receipt, ["payingKey"], Z20)), inner("E_CONTRACT_PAYING")),
                                     ("signer", None, cjb(mut(D.receipt, ["sig"], D.ssig)), inner("E_SIG_SIGNER"))):
        Xf = full()
        if pbody is not None:
            Xf.files["payload.json"] = pbody
        if rbody is not None:
            Xf.files["receipt.json"] = rbody
        reref(Xf)
        bf.append((dcase("bind_" + label, Xf, fault("E_DOSSIER_BIND", inner=inn)), {"token": "E_DOSSIER_BIND", "inner": {"token": inn["token"]}}))
    g.boundary("3.1 the receipt binds to the payload", [("dossier_ok", T)], bf)
    mmx = []
    for label, key, v in (("chain", "chainId", I["chainId"] + 1), ("logic", "logic", g.addr()), ("codehash", "proxyCodeHash", g.h32()),
                          ("instance", "instance", g.addr()), ("id", "contractId", g.h32()),
                          ("other_pick", "contractId", hx(D1.c["contractId"]))):
        Xf = full()
        Xf.index[key] = v
        mmx.append((dcase("mismatch_" + label, Xf, fault("E_DOSSIER_MISMATCH")), {"token": "E_DOSSIER_MISMATCH"}))
    g.boundary("3.1 the index's five scalars are the payload's and the bound contract's", [("dossier_ok", T)], mmx)
    # step 7: the chain
    def chain_dossier(slug, links, inn, deal=None, note="", keys=None):
        Xf = Dossier(W, deal or D, None)
        f = Xf.index["files"]
        for j, e in enumerate(links):
            name = "amendment-%d.json" % (j + 1)
            Xf.files[name] = e if isinstance(e, bytes) else cjb(e)
            f["amendments"].append(Xf.lref(name, keys[j] if keys is not None else None))
        return dcase(slug, Xf, fault("E_DOSSIER_AMENDMENTS", inner=inn), note)
    cf = []
    L = Links(D)
    L.add([item(1, 1)], seq=2)
    cf.append((chain_dossier("chain_seq", L.envelopes(), inner("CHAIN_SEQ", index=0)), {"inner": {"token": "CHAIN_SEQ", "index": 0}}))
    L = Links(D)
    L.add([item(1, 1)])
    cf.append((chain_dossier("chain_envelope", L.envelopes() + [b"not json"], inner("CHAIN_ENVELOPE", index=1, inner=inner("E_JSON"))),
               {"inner": {"token": "CHAIN_ENVELOPE", "index": 1, "inner": {"token": "E_JSON"}}}))
    L = Links(D)
    L.add([item(1, 1)], paying=None)
    L.add([item(1, 1)])
    cf.append((chain_dossier("chain_open", L.envelopes(), inner("CHAIN_OPEN", index=0)), {"inner": {"token": "CHAIN_OPEN"}}))
    L = Links(D)
    L.add([item(1, 1)], serving=D.psig)
    cf.append((chain_dossier("chain_sig", L.envelopes(), inner("CHAIN_SIG", index=0, side="serving", inner=inner("E_SIG_SIGNER"))),
               {"inner": {"token": "CHAIN_SIG", "side": "serving"}}))
    L = Links(D1)
    L.add([item(1, 1)])
    cf.append((chain_dossier("chain_other_contract", L.envelopes(), inner("CHAIN_INSTANCE", index=0), note="an amendment of another contract"),
               {"inner": {"token": "CHAIN_INSTANCE"}}))
    # the two keys a link reference carries are the keys its link is verified against (step 7)
    SG = lambda i, side: {"inner": {"token": "CHAIN_SIG", "index": i, "side": side, "inner": {"token": "E_SIG_SIGNER"}}}  # noqa: E731
    kb = []
    L = Links(D)
    L.add([item(1, 1)])
    kb.append((chain_dossier("link_keys_serving_other", L.envelopes(), inner("CHAIN_SIG", index=0, side="serving", inner=inner("E_SIG_SIGNER")),
                             keys=[(W.other, W.paying)], note="the reference carries a key the serving slot was not signed by"), SG(0, "serving")))
    kb.append((chain_dossier("link_keys_paying_other", L.envelopes(), inner("CHAIN_SIG", index=0, side="paying", inner=inner("E_SIG_SIGNER")),
                             keys=[(W.serving, W.paying2)]), SG(0, "paying")))
    for side, keys in (("serving", (Z20, W.paying)), ("paying", (W.serving, Z20))):
        kb.append((chain_dossier("link_keys_zero_key_signed_slot_" + side, L.envelopes(),
                                 inner("CHAIN_SIG", index=0, side=side, inner=inner("E_SIG_SIGNER")), keys=[keys],
                                 note="the zero address names no recorded key and no call: the signed slot is refused"), SG(0, side)))
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(2, 1)], office=(W.ok_, W.pk2))
    kb.append((chain_dossier("link_keys_later_link_under_the_earlier_keys", L.envelopes(),
                             inner("CHAIN_SIG", index=1, side="serving", inner=inner("E_SIG_SIGNER")),
                             keys=[(W.serving, W.paying), (W.serving, W.paying)],
                             note="link 2 was signed after both sides moved and its reference carries the keys of before"), SG(1, "serving")))
    Xm = Dossier(W, D, L)
    km = dcase("ok_links_before_and_after_a_move", Xm, None,
               "link 1 under the recorded keys, link 2 under the keys both sides moved to, each reference carrying its own two")
    Lc = Links(D)
    Lc.add([item(1, 1)], serving="", paying="", handed=(Z20, Z20))
    kz = dcase("ok_link_by_call_under_zero_keys", Dossier(W, D, Lc), None, "empty slots read no key")
    L = Links(D)
    L.add([item(1, 1)], office=(W.ok_, W.ok_))
    k1 = dcase("ok_link_one_key_both_slots", Dossier(W, D, L), None,
               "one key signs both slots and stands in both members of the reference")
    L = Links(D)
    L.add([item(1, 1)], office=(W.pk, None), handed=(W.paying, W.paying))
    k2 = dcase("ok_link_serving_under_the_paying_recorded_key", Dossier(W, D, L), None,
               "the reference's servingKey is the key the receipt records for the paying side")
    L = Links(D)
    L.add([item(1, 1)], office=(None, W.sk), handed=(W.serving, W.serving))
    k4 = dcase("ok_link_paying_under_the_serving_recorded_key", Dossier(W, D, L), None,
               "the reference's payingKey is the key the document records for the serving side")
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(2, 1)], office=(W.ok_, None))
    L.add([item(3, 1)], office=(W.ok_, W.pk2))
    k3 = dcase("ok_three_links_two_moves", Dossier(W, D, L), None,
               "the serving side moves before link 2 and the paying side before link 3: each reference carries its own two keys")
    g.boundary("3.1 each link is verified under the two keys its reference carries",
               [(km, T), (kz, T), ("dossier_ok", T), (k1, T), (k2, T), (k3, T), (k4, T)], kb)
    qedge = W.quote(premiumBps=0, feeFixed=MAX, feeBps=10000, feeMax=1)
    DO = Deal(W, mut(Bd, ["candidates"], [W.cand("judge", W.judge, qedge)]))
    cf.append((chain_dossier("chain_head_overflow", [], inner("CHAIN_PACK", inner=inner("E_OVERFLOW")), deal=DO,
                             note="the head's escrow overflows: the one way CHAIN_PACK reaches a dossier"),
               {"inner": {"token": "CHAIN_PACK", "inner": {"token": "E_OVERFLOW"}}}))
    g.boundary("3.1 the chain is CHAIN_BOUND", [("dossier_ok", T), ("dossier_ok_open_last_link", T), ("dossier_ok_minimal", T)], cf)
    g.unobservable("3.1 CHAIN_PACK carrying a pack fault", "steps 3 to 6 decide the pack's parts before the chain is rebuilt (law s6.1)")
    g.unobservable("int at most 2^53 - 1", "galeed/1 s3.2 bounds every JSON integer; canonical form names E_NUMBER first")
    g.unobservable("2.4 the upper edge of kind's token charset", "U+007F and above fail canonical form with E_VALUE_CHARSET; only the space, at the lower edge, reaches E_TX_KIND (law s6.1)")
    # step 8: texts
    Xf = full()
    Xf.files["text-9.md"] = b"a text the terms do not name\n"
    Xf.index["files"]["texts"].append(Xf.ref("text-9.md"))
    t1 = dcase("text_unknown", Xf, fault("E_DOSSIER_TEXT", key="text:3"))
    Xf = full()
    Xf.files["text-0.md"] = b"changed class text\n"
    reref(Xf)
    t2 = dcase("text_changed", Xf, fault("E_DOSSIER_TEXT", key="text:0"), "a class text one byte off names no class")
    Xf = full()
    Xf.files["copy.md"] = text2
    Xf.index["files"]["texts"].append(Xf.ref("copy.md"))
    t3 = dcase("text_twice", Xf, fault("E_DOSSIER_DUP_TEXT", key="text:3"), "one text under two names")
    Xf = full()
    Xf.index["files"]["texts"] = [Xf.index["files"]["texts"][1], Xf.index["files"]["texts"][1]]
    t4 = dcase("text_same_reference_twice", Xf, fault("E_DOSSIER_DUP_TEXT", key="text:1"))
    Xf = full()
    Xf.files["text-2.md"] = text2 + b"x"
    reref(Xf)
    t5 = dcase("text_annex_changed", Xf, fault("E_DOSSIER_TEXT", key="text:2"), "an annex's text one byte off names no annex")
    Xf = full()
    Xf.files["schedule-a.pdf"] = G.FILES[Bd["annexes"][1]["sha256"]]
    Xf.index["files"]["texts"].append(Xf.ref("schedule-a.pdf"))
    dcase("ok_texts_every_file", Xf, None, "every class document and every annex, the one of no text encoding among them")
    step8 = [(t1, "text:3"), (t2, "text:0"), (t5, "text:2")]
    g.boundary("3.1 no text twice", [("dossier_ok", T)], [(t3, {"token": "E_DOSSIER_DUP_TEXT", "key": "text:3"}), (t4, {"token": "E_DOSSIER_DUP_TEXT", "key": "text:1"})])
    Xf = full()
    Xf.files["text-9.md"] = b"unknown\n"
    Xf.index["files"]["texts"] = [Xf.index["files"]["texts"][0], Xf.index["files"]["texts"][0], Xf.ref("text-9.md")]
    s = dcase("order_text_before_dup", Xf, fault("E_DOSSIER_TEXT", key="text:2"))
    g.boundary("3.1 every text is matched before repeats are tested", [(t4, {"token": "E_DOSSIER_DUP_TEXT"})], [(s, {"token": "E_DOSSIER_TEXT"})])
    # step 9: claim rows against the terms
    cb = []
    for label, row, tok in (("type_at_count", {"claim": 0, "claimType": 2, "rung": 1}, "E_DOSSIER_CLAIM_TYPE"),
                            ("rung_zero", {"claim": 0, "claimType": 0, "rung": 0}, "E_DOSSIER_CLAIM_RUNG"),
                            ("rung_at_length", {"claim": 0, "claimType": 0, "rung": 3}, "E_DOSSIER_CLAIM_RUNG"),
                            ("rung_at_length_short", {"claim": 0, "claimType": 1, "rung": 2}, "E_DOSSIER_CLAIM_RUNG")):
        Xf = full()
        Xf.index["claims"][0] = row
        Xf.index["claims"] = Xf.index["claims"][:1]
        Xf.index["seats"] = Xf.index["seats"][:2]
        Xf.index["files"]["entries"] = Xf.index["files"]["entries"][:1]
        cb.append((dcase("claim_" + label, Xf, fault(tok, index=0)), {"token": tok, "index": 0}))
    Xf = full()
    Xf.index["claims"][1] = {"claim": 1, "claimType": 1, "rung": 5}
    cb.append((dcase("claim_second_row", Xf, fault("E_DOSSIER_CLAIM_RUNG", index=1)), {"token": "E_DOSSIER_CLAIM_RUNG", "index": 1}))
    Xp = full()
    Xp.index["claims"][0]["rung"] = 1
    g.boundary("3.1 claim rows within the terms", [("dossier_ok", T), (dcase("ok_claim_rung_one", Xp), T)], cb)
    Xf = full()
    Xf.index["claims"] = [{"claim": 0, "claimType": 9, "rung": 0}]
    Xf.index["seats"] = Xf.index["seats"][:1]
    Xf.index["files"]["entries"] = []
    s = dcase("order_claim_type_before_rung", Xf, fault("E_DOSSIER_CLAIM_TYPE", index=0))
    g.boundary("3.1 claimType before rung", [("dossier_claim_rung_zero", {"token": "E_DOSSIER_CLAIM_RUNG"})], [(s, {"token": "E_DOSSIER_CLAIM_TYPE"})])
    # step 10: seat rows against the pick
    sb = []
    Xf = full()
    Xf.index["seats"][0]["amanahHash"] = g.h32()
    sb.append((dcase("seat_amanah_other", Xf, fault("E_DOSSIER_SEAT_PICK", index=0)), {"token": "E_DOSSIER_SEAT_PICK", "index": 0}))
    Xf = full()
    Xf.index["seats"][1]["quoteHash"] = g.h32()
    sb.append((dcase("seat_quote_other", Xf, fault("E_DOSSIER_SEAT_PICK", index=1)), {"token": "E_DOSSIER_SEAT_PICK", "index": 1}))
    Xf = full()
    Xf.index["seats"][2]["quoteHash"] = hx(G.keccak256(unhx(Bd["candidates"][1]["quote"])))
    Xf.index["seats"][2]["amanahHash"] = Bd["candidates"][1]["amanahHash"]
    sb.append((dcase("seat_of_other_candidate", Xf, fault("E_DOSSIER_SEAT_PICK", index=2), "the word and quote of a candidate that was not picked"),
               {"token": "E_DOSSIER_SEAT_PICK", "index": 2}))
    Xf = full(D1)
    Xf.index["seats"][0]["amanahHash"] = Bd["candidates"][0]["amanahHash"]
    sb.append((dcase("seat_guild_word_other", Xf, fault("E_DOSSIER_SEAT_PICK", index=0), "a guild is picked: every seat still carries its word"),
               {"token": "E_DOSSIER_SEAT_PICK"}))
    g.boundary("3.1 each seat row carries the picked candidate's word and quote", [("dossier_ok", T), ("dossier_ok_guild_pick", T)], sb)
    Xf = full()
    Xf.index["seats"][0]["judge"] = W.judge2
    j1 = dcase("seat_judge_other", Xf, fault("E_DOSSIER_SEAT_JUDGE", index=0), "a named judge is picked: nobody else sits")
    g.boundary("3.1 a named pick's seats are that judge's", [("dossier_ok", T), ("dossier_ok_guild_pick", T)], [(j1, {"token": "E_DOSSIER_SEAT_JUDGE", "index": 0})])
    Xf = full()
    Xf.index["seats"][0]["judge"] = W.judge2
    Xf.index["seats"][0]["amanahHash"] = g.h32()
    s = dcase("order_seat_pick_before_judge", Xf, fault("E_DOSSIER_SEAT_PICK", index=0))
    g.boundary("3.1 word and quote before judge", [(j1, {"token": "E_DOSSIER_SEAT_JUDGE"})], [(s, {"token": "E_DOSSIER_SEAT_PICK"})])
    Xf = full()
    Xf.index["seats"][0]["judge"] = W.judge2
    Xf.index["seats"][1]["amanahHash"] = g.h32()
    s = dcase("order_seat_rows_in_order", Xf, fault("E_DOSSIER_SEAT_JUDGE", index=0), "row 0 is decided in full before row 1")
    g.boundary("3.1 seat rows in order", [("dossier_seat_quote_other", {"index": 1})], [(s, {"index": 0})])
    # steps 9 and 12 decide one row, one file, in full before the next
    Xf = full()
    Xf.index["claims"][0]["rung"] = 1000
    Xf.index["claims"][1]["claimType"] = 9
    s = dcase("order_claim_rows_row_by_row", Xf, fault("E_DOSSIER_CLAIM_RUNG", index=0),
              "row 0 breaks the later test and row 1 the earlier one: row 0 is decided in full first")
    g.boundary("3.1 claim rows row by row", [("dossier_order_claim_type_before_rung", {})], [(s, {})])
    Xf = Dossier(W, D, None, [])
    Xf.index["claims"] = [{"claim": 0, "claimType": 0, "rung": 1}]
    Xf.seat(0)
    Xf.seat(1, claim=0, entry=Xf.judgment(1, subject=Xf.subject(1, chainId=Xf.index["chainId"] + 1)))
    Xf.seat(2, claim=0, entry=b"{")
    s = dcase("order_entries_file_by_file", Xf, fault("E_DOSSIER_ENTRY_SUBJECT", key="entry:0"),
              "entry 0 is a whole judgment on another chain and entry 1 is no entry: entry 0 is decided in full first")
    Xp = Dossier(W, D, None, [])
    Xp.index["claims"] = [{"claim": 0, "claimType": 0, "rung": 1}]
    Xp.seat(0)
    Xp.seat(1, claim=0, entry=Xp.judgment(1))
    Xp.seat(2, claim=0, entry=b"{")
    p = dcase("order_entries_second_file_alone", Xp, fault("E_DOSSIER_ENTRY", key="entry:1", inner=inner("E_JSON")))
    g.boundary("3.1 entries file by file", [(p, {})], [(s, {})])
    Xf = Dossier(W, D, None, [])
    Xf.index["claims"] = [{"claim": 0, "claimType": 0, "rung": 1}]
    Xf.seat(0)
    Xf.seat(5, claim=0, entry=Xf.resignation(5, subject=dict(Xf.subject(None), seat=None)))
    s = dcase("entry_seat_resignation_null", Xf, fault("E_DOSSIER_ENTRY_SEAT", key="entry:0"),
              "a seat written null is a member present, and null is no int")
    g.boundary("3.1 a resignation's seat written null is present", [("dossier_ok_resignation_without_seat", T)], [(s, {})])
    # step 11: entries and seat rows pair up
    eb = []
    Xf = full()
    del Xf.index["seats"][2]["entryId"]
    eb.append((dcase("entries_more_files", Xf, fault("E_DOSSIER_ENTRIES")), {"token": "E_DOSSIER_ENTRIES"}))
    Xf = full()
    Xf.index["files"]["entries"] = Xf.index["files"]["entries"][:1]
    eb.append((dcase("entries_fewer_files", Xf, fault("E_DOSSIER_ENTRIES")), {"token": "E_DOSSIER_ENTRIES"}))
    Xf = full()
    Xf.index["files"]["entries"] = Xf.index["files"]["entries"][::-1]
    eb.append((dcase("entries_swapped", Xf, fault("E_DOSSIER_ENTRIES"), "the j-th row with the j-th file"), {"token": "E_DOSSIER_ENTRIES"}))
    Xf = full()
    Xf.index["seats"][1]["entryId"] = g.h32()
    eb.append((dcase("entries_id_other", Xf, fault("E_DOSSIER_ENTRIES")), {"token": "E_DOSSIER_ENTRIES"}))
    Xf = full()
    Xf.index["seats"][0]["entryId"] = Xf.index["seats"][1]["entryId"]
    eb.append((dcase("entries_extra_row", Xf, fault("E_DOSSIER_ENTRIES")), {"token": "E_DOSSIER_ENTRIES"}))
    g.boundary("3.1 the rows that carry entryId pair with the entries files", [("dossier_ok", {"entries": 2}), ("dossier_ok_minimal", {"entries": 0})], eb)
    # step 12: each entry
    def with_entry(slug, entry, predicted, seat=1, note=""):
        Xf = Dossier(W, D, None, [])
        Xf.index["claims"] = [{"claim": 0, "claimType": 0, "rung": 1}]
        Xf.seat(0)
        Xf.seat(seat, claim=0, entry=entry)
        return dcase(slug, Xf, predicted, note)
    Xb = Dossier(W, D)

    def ef(tok):
        return fault("E_DOSSIER_ENTRY", key="entry:0", inner=inner(tok))
    J = Xb.judgment(1)
    good_b6 = {k: v for k, v in J.items() if k != "sig"}
    gt = []

    def gle(label, value, tok, note=""):
        gt.append((with_entry("entry_gl_" + label, value, ef(tok), note=note), {"token": "E_DOSSIER_ENTRY", "key": "entry:0", "inner": {"token": tok}}))
    for tok, body in canon_faults(cjb(J)):
        gle("canon_" + tok[2:].lower(), body, tok)
    gle("root_array", b"[]", "E_ENVELOPE")
    gle("missing_member", drop(J, ["prev"]), "E_ENVELOPE_MISSING")
    gle("extra_member", mut(J, ["extra"], 1), "E_ENVELOPE_CLOSED")
    gle("spec", mut(J, ["spec"], "galeed/2"), "E_SPEC")
    gle("entrytype", mut(J, ["entryType"], "judg ment"), "E_ENTRYTYPE")
    gle("judge", mut(J, ["judge"], "0x12"), "E_JUDGE")
    gle("seq", mut(J, ["seq"], "8"), "E_SEQ")
    gle("prev", mut(J, ["prev"], "0x12"), "E_PREV")
    gle("prev_seq", mut(J, ["prev"], None), "E_PREV_SEQ")
    gle("body", mut(J, ["body"], []), "E_BODY")
    gle("sig_form", mut(J, ["sig"], "0x"), "E_SIG_FORM")
    gle("genesis_place", mut(J, ["entryType"], "genesis"), "E_GENESIS_PLACE")
    gle("body_field", mut(J, ["body", "verdict_md"], 7), "E_BODY_FIELD")
    gle("body_field_subject", mut(J, ["body", "subjectRef"], {"kind": "evm"}), "E_BODY_FIELD", "a known kind forces its table")
    r_, s_, v_ = G.sig_parts(J["sig"])
    x = 5
    while pow(x ** 3 + 7, (G.FIELD_P - 1) // 2, G.FIELD_P) == 1:
        x += 1
    gle("sig_v", mut(J, ["sig"], G.sig_join(r_, s_, 29)), "E_SIG_V")
    gle("sig_range", mut(J, ["sig"], G.sig_join(0, s_, v_)), "E_SIG_RANGE")
    gle("sig_high_s", mut(J, ["sig"], G.sig_join(r_, G.SECP_N - s_, 55 - v_)), "E_SIG_HIGH_S")
    gle("sig_recover", mut(J, ["sig"], G.sig_join(x, s_, v_)), "E_SIG_RECOVER")
    gle("sig_signer", mut(J, ["body", "verdict_md"], "tampered"), "E_SIG_SIGNER", "a changed body under the old signature")
    g.boundary("3.1 each entries file is an entry of galeed/1", [("dossier_ok", T), ("dossier_entry_ok_alone", T)], gt)
    with_entry("entry_ok_alone", J, None)
    go = [("missing_spec", mut(drop(J, ["prev"]), ["spec"], "x"), "E_ENVELOPE_MISSING"), ("closed_spec", mut(mut(J, ["extra"], 1), ["spec"], "x"), "E_ENVELOPE_CLOSED"),
          ("spec_entrytype", mut(mut(J, ["spec"], "x"), ["entryType"], ""), "E_SPEC"), ("entrytype_judge", mut(mut(J, ["entryType"], ""), ["judge"], 7), "E_ENTRYTYPE"),
          ("judge_seq", mut(mut(J, ["judge"], 7), ["seq"], "x"), "E_JUDGE"), ("seq_prev", mut(mut(J, ["seq"], "x"), ["prev"], 7), "E_SEQ"),
          ("prev_body", mut(mut(J, ["prev"], 7), ["body"], 7), "E_PREV"), ("prevseq_body", mut(mut(J, ["prev"], None), ["body"], 7), "E_PREV_SEQ"),
          ("body_sigform", mut(mut(J, ["body"], 7), ["sig"], 7), "E_BODY"), ("sigform_genesis", mut(mut(J, ["sig"], 7), ["entryType"], "genesis"), "E_SIG_FORM"),
          ("genesis_bodyfield", mut(mut(J, ["entryType"], "genesis"), ["body"], {}), "E_GENESIS_PLACE"),
          ("bodyfield_sig", mut(mut(J, ["body", "amanah"], 7), ["sig"], G.sig_join(r_, s_, 29)), "E_BODY_FIELD")]
    for label, v, tok in go:
        s = with_entry("entry_gl_order_" + label, v, ef(tok))
        g.boundary("galeed/1 4.3 order (%s)" % label, [("dossier_entry_ok_alone", T)], [(s, {"inner": {"token": tok}})])

    def other_entry(etype, body, seq=3):
        return gl_entry(W.jk, W.judge, seq, g.h32(), etype, body)
    tb = []
    for label, e in (("annotation", other_entry("annotation", {"note_md": "x"})),
                     ("migration", other_entry("migration", {"spec": "galeed/2", "statement_md": "moved"})),
                     ("unknown", other_entry("miknah.custom", {"anything": 1})),
                     ("amanah", other_entry("amanah", {"version": 1, "text_md": "covenant"}))):
        tb.append((with_entry("entry_type_" + label, e, fault("E_DOSSIER_ENTRY_TYPE", key="entry:0")), {"token": "E_DOSSIER_ENTRY_TYPE", "key": "entry:0"}))
    R1 = Xb.resignation(1)
    g.boundary("3.1 an entry is a judgment or a resignation",
               [("dossier_entry_ok_alone", T), (with_entry("entry_ok_resignation", R1, None), T)], tb)
    sbj = []
    for label, sub in (("kind_hash", {"kind": "hash", "sha256": g.h32()}), ("kind_unknown", {"kind": "miknah", "chainId": I["chainId"]}),
                       ("chain", Xb.subject(1, chainId=I["chainId"] + 1)), ("contract", Xb.subject(1, contract=g.addr())),
                       ("codehash", Xb.subject(1, codeHash=g.h32())), ("id", Xb.subject(1, id=g.h32())),
                       ("id_other_contract", Xb.subject(1, id=hx(D1.c["contractId"]), contract=hx(D1.c["instance"])))):
        sbj.append((with_entry("entry_subject_" + label, Xb.judgment(1, subject=sub), fault("E_DOSSIER_ENTRY_SUBJECT", key="entry:0")),
                    {"token": "E_DOSSIER_ENTRY_SUBJECT"}))
    g.boundary("3.1 the entry's subjectRef names this contract", [("dossier_entry_ok_alone", T)], sbj)
    stb = []
    for label, e in (("judgment_absent", Xb.judgment(1, subject=Xb.subject(None))), ("judgment_other", Xb.judgment(1, subject=Xb.subject(2))),
                     ("judgment_string", Xb.judgment(1, subject=Xb.subject("1"))), ("judgment_null", Xb.judgment(1, subject=dict(Xb.subject(None), seat=None))),
                     ("resignation_other", Xb.resignation(1, subject=Xb.subject(0))), ("resignation_bool", Xb.resignation(1, subject=Xb.subject(True)))):
        stb.append((with_entry("entry_seat_" + label, e, fault("E_DOSSIER_ENTRY_SEAT", key="entry:0")), {"token": "E_DOSSIER_ENTRY_SEAT"}))
    g.boundary("3.1 the entry's seat is the row's",
               [("dossier_entry_ok_alone", T), ("dossier_entry_ok_resignation", T), ("dossier_ok_resignation_without_seat", T),
                (with_entry("entry_ok_seat_large", Xb.judgment(41), None, seat=41), T)],
               stb)
    eo = [("type_subject", other_entry("annotation", {"note_md": "x", "subjectRef": {"kind": "hash", "sha256": g.h32()}}), "E_DOSSIER_ENTRY_TYPE"),
          ("subject_seat", Xb.judgment(1, subject=Xb.subject(None, chainId=I["chainId"] + 1)), "E_DOSSIER_ENTRY_SUBJECT")]
    for label, e, tok in eo:
        s = with_entry("entry_order_" + label, e, fault(tok, key="entry:0"))
        g.boundary("3.1 entry order (%s)" % label, [("dossier_entry_ok_alone", T)], [(s, {"token": tok})])
    Xf = full()
    bad1 = Xf.judgment(2)
    Xf.files["entry-1.json"] = cjb(mut(bad1, ["body", "verdict_md"], "tampered"))
    reref(Xf)
    Xf.index["seats"][2]["entryId"] = Xf.index["files"]["entries"][1]["sha256"]
    s = dcase("entry_second_file_key", Xf, fault("E_DOSSIER_ENTRY", key="entry:1", inner=inner("E_SIG_SIGNER")), "the file key of the faulting entry")
    g.boundary("3.1 entries in order, each with its file key", [("dossier_ok", T)], [(s, {"key": "entry:1"})])
    # order of the stages
    so = []
    Xf = full()
    Xf.files["payload.json"] = cjb(mut(D.payload, ["v"], "x"))
    Xf.files["receipt.json"] = cjb(mut(D.receipt, ["v"], "x"))
    reref(Xf)
    so.append(("payload_receipt", Xf, fault("E_DOSSIER_PAYLOAD", inner=inner("E_LINK_V"))))
    Xf = full()
    Xf.files["payload.json"] = cjb(draft_payload)
    Xf.files["receipt.json"] = cjb(mut(D.receipt, ["v"], "x"))
    reref(Xf)
    so.append(("receipt_bind", Xf, fault("E_DOSSIER_RECEIPT", inner=inner("E_RECEIPT_V"))))
    Xf = full()
    Xf.files["receipt.json"] = cjb(mut(D.receipt, ["pick"], 9))
    reref(Xf)
    Xf.index["chainId"] += 1
    so.append(("bind_mismatch", Xf, fault("E_DOSSIER_BIND", inner=inner("E_CONTRACT_PICK"))))
    Xf = full()
    Xf.index["instance"] = g.addr()
    Xf.files["amendment-1.json"] = b"not json"
    reref(Xf)
    so.append(("mismatch_chain", Xf, fault("E_DOSSIER_MISMATCH")))
    Xf = full()
    Xf.files["amendment-2.json"] = b"not json"
    Xf.files["text-0.md"] = b"other\n"
    reref(Xf)
    so.append(("chain_text", Xf, fault("E_DOSSIER_AMENDMENTS", inner=inner("CHAIN_ENVELOPE", index=1, inner=inner("E_JSON")))))
    Xf = full()
    Xf.files["copy.md"] = text2
    Xf.index["files"]["texts"].append(Xf.ref("copy.md"))
    Xf.index["claims"][0]["rung"] = 0
    so.append(("duptext_claim", Xf, fault("E_DOSSIER_DUP_TEXT", key="text:3")))
    Xf = full()
    Xf.index["claims"][1]["rung"] = 9
    Xf.index["seats"][0]["amanahHash"] = g.h32()
    so.append(("claim_seat", Xf, fault("E_DOSSIER_CLAIM_RUNG", index=1)))
    Xf = full()
    Xf.index["seats"][2]["judge"] = W.judge2
    del Xf.index["seats"][1]["entryId"]
    so.append(("seat_entries", Xf, fault("E_DOSSIER_SEAT_JUDGE", index=2)))
    Xf = full()
    Xf.files["entry-0.json"] = b"not json"
    reref(Xf)
    so.append(("entries_entry", Xf, fault("E_DOSSIER_ENTRIES"), ))
    for label, Xf, pred in so:
        s = dcase("order_" + label, Xf, pred)
        g.boundary("3.1 order of the stages (%s)" % label, [("dossier_ok", T)], [(s, {"ok": False})])

    # ------------------------------------------------------------------ step 8, the edges of the set
    # (made last: each dossier draws random material, and the cases above keep theirs)
    Xf = full()
    Xf.files["schedule-a.pdf"] = G.FILES[Bd["annexes"][1]["sha256"]]
    tx = Xf.index["files"]["texts"]
    Xf.index["files"]["texts"] = [Xf.ref("schedule-a.pdf"), tx[2], tx[1], tx[0]]
    dcase("ok_texts_any_order", Xf, None, "the annexes before the class documents, each pair turned: texts keep no order of the enclosures")
    # the other digests an offer names stand outside the set: the terms document, a reference's promise, a candidate's covenant
    Xf = full()
    Xf.files["terms.md"] = D.raw
    Xf.index["files"]["texts"].append(Xf.ref("terms.md"))
    step8.append((dcase("text_terms_document", Xf, fault("E_DOSSIER_TEXT", key="text:3"), "the terms document, whose sha256 is termsHash"),
                  "text:3"))
    promise = b"# Promise\n\nThe record this reference names holds these words.\n"
    covenant = b"# Covenant\n\nThe judge decides by the terms and the class document.\n"
    Bp = mut(mut(Bd, ["refs", 0, "promiseHash"], hx(G.sha256(promise))), ["candidates", 0, "amanahHash"], hx(G.sha256(covenant)))
    Dp = Deal(W, Bp)
    dcase("ok_named_elsewhere", full(Dp), None, "a promise and a covenant whose files exist; the dossier lists neither")
    for label, body, note in (("promise", promise, "the file a reference's promiseHash names"),
                              ("covenant", covenant, "the file the picked candidate's amanahHash names")):
        Xf = full(Dp)
        Xf.files[label + ".md"] = body
        Xf.index["files"]["texts"].append(Xf.ref(label + ".md"))
        step8.append((dcase("text_" + label, Xf, fault("E_DOSSIER_TEXT", key="text:3"), note), "text:3"))
    g.boundary("3.1 each text is a class document or an annex",
               [("dossier_ok", {"texts": 3}), ("dossier_ok_texts_partial", {"texts": 1}), ("dossier_ok_texts_every_file", {"texts": 4}),
                ("dossier_ok_texts_any_order", {"texts": 4}), ("dossier_ok_named_elsewhere", {"texts": 3})],
               [(x, {"token": "E_DOSSIER_TEXT", "key": k}) for x, k in step8])

    # ------------------------------------------------------------------ misuse
    m = [("misuse_no_command", "", []), ("misuse_unknown", "verify", ["@dossiers/ok"]), ("misuse_check_no_arg", "check", []),
         ("misuse_check_two", "check", ["@dossiers/ok", "@dossiers/ok"]), ("misuse_check_absent_directory", "check", ["@dossiers/absent"]),
         ("misuse_check_file_not_directory", "check", ["@indexes/ok.json"]), ("misuse_index_unreadable", "index", ["@indexes/absent.json"]),
         ("misuse_index_no_arg", "index", [])]
    for slug, cmd, args in m:
        if cmd == "":
            g.cases.append({"slug": slug, "cmd": "", "args": [], "predicted": MISUSE, "note": "no command at all"})
            g.slugs.add(slug)
        else:
            g.case(slug, cmd, args, MISUSE)
    g.boundary("harness: misuse exits 2 with no output", [("dossier_ok", T)], [(slug, {"exit": 2}) for slug, _, _ in m])
    return g


if __name__ == "__main__":
    gen = main()
    man = gen.finish()
    print("miknah.dossier/1 seed %d: %d cases, %d boundaries, %d unobservable"
          % (gen.seed, man["counts"]["cases"], man["counts"]["boundaries"], man["counts"]["unobservable"]))
