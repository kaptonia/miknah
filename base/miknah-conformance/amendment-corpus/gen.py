#!/usr/bin/env python3
"""The miknah.amendment/1 corpus: every case with a hand-written prediction
and the boundary list (law s8.1) as manifest data.  `gen.py --seed N [--out
DIR]`; seed 1 is the committed corpus beside this file.  No prediction
passes through a criterion: values are computed by ../gencommon.py."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import gencommon as G  # noqa: E402
from gencommon import (ok, fault, inner, MISUSE, MAX, IMAX, IMIN, U32, cj, cjb, hx, Z20, Z32,  # noqa: E402
                       World, Deal, Links, mut, drop, item, amend, amend_raw, amend_digest,
                       envelope_of, chain_rows, canon_faults, AFENCE)

T = {"ok": True}


def main():
    seed, out = G.parse_args(sys.argv[1:])
    g = G.Gen("miknah.amendment/1", seed, out or HERE)
    W = World(g)
    B = W.base
    D = Deal(W)
    th = G.sha256(D.raw)

    # ------------------------------------------------------------------ s2 the document
    A = amend(D, 1, th, [item(250000, 1, title="raise — 加薪"), item(1000, 2, period=604800),
                         item(5000, 0, at=1900000000)],
              refsAdd=[dict(B["refs"][0], id="added")], refsRemove=[0], note="first amendment é")
    Araw = amend_raw(A)

    def check(slug, raw, predicted, note=""):
        g.case(slug, "check", [g.write("amendments/%s.md" % slug, raw)], predicted, note)
        return slug

    def cans(a, raw):
        return ok(amendDigest=hx(amend_digest(a, raw)), amendmentHash=hx(G.sha256(raw)), seq=a["seq"])

    def accept(slug, a, note="", **kw):
        raw = amend_raw(a, **kw)
        return check(slug, raw, cans(a, raw), note)

    def reject(slug, a, predicted, note=""):
        return check(slug, amend_raw(a), predicted, note)
    accept("ok_base", A)
    EMPTY = amend(D, 1, th)
    accept("ok_empty_link", EMPTY, "no items: the four escrow values restated")
    accept("ok_no_prose", A, pre="", post="")
    accept("ok_seq_max", mut(A, ["seq"], U32))
    accept("ok_negative_items", mut(A, ["items"], [item(-1, 1), item(-5, 0, at=0), item(IMIN, 0, at=G.INT_MAX),
                                                   item(IMAX, 1)]))
    accept("ok_other_instance", mut(mut(A, ["instance"], g.addr()), ["chainId"], 0),
           "a document is decided on its own; the chain binds it to a contract")
    raw = Araw
    check("utf8_bad", b"\xff" + raw, fault("E_AMEND_UTF8"))
    check("utf8_bad_no_fence", b"\xc0\xaf", fault("E_AMEND_UTF8"))
    check("block_none", b"# Amendment\n", fault("E_AMEND_BLOCK"))
    check("block_terms_fence", G.text(cj(A)), fault("E_AMEND_BLOCK"), "the terms law's fence opens nothing here")
    check("block_crlf", raw.replace(b"\n", b"\r\n"), fault("E_AMEND_BLOCK"))
    check("fences_two", raw + raw, fault("E_AMEND_FENCES"))
    check("fences_two_unclosed", (AFENCE + "\n" + AFENCE).encode(), fault("E_AMEND_FENCES"))
    check("unclosed", (AFENCE + "\n" + cj(A) + "\n").encode(), fault("E_AMEND_UNCLOSED"))
    check("unclosed_noncanonical", (AFENCE + "\n{ }").encode(), fault("E_AMEND_UNCLOSED"))
    g.boundary("2.4 valid UTF-8", [("ok_base", T)], [("utf8_bad", {"token": "E_AMEND_UTF8"})])
    g.boundary("2.4 UTF-8 before fences", [("block_none", {"token": "E_AMEND_BLOCK"})], [("utf8_bad_no_fence", {"token": "E_AMEND_UTF8"})])
    g.boundary("2.2 opening fence byte-equal", [("ok_base", T), ("ok_no_prose", T)],
               [(s, {"token": "E_AMEND_BLOCK"}) for s in ("block_none", "block_terms_fence", "block_crlf")])
    g.boundary("2.2 exactly one opening fence", [("ok_base", T)], [("fences_two", {"token": "E_AMEND_FENCES"})])
    g.boundary("2.4 fence count before closing fence", [("unclosed", {"token": "E_AMEND_UNCLOSED"})],
               [("fences_two_unclosed", {"token": "E_AMEND_FENCES"})])
    g.boundary("2.2 closing fence after the opening one", [("ok_base", T)], [("unclosed", {"token": "E_AMEND_UNCLOSED"})])
    g.boundary("2.4 fences before canonical", [("canon_e_not_canonical", {"token": "E_NOT_CANONICAL"})],
               [("unclosed_noncanonical", {"token": "E_AMEND_UNCLOSED"})])
    for tok, body in (("E_JSON", cj(A)[:-1]), ("E_DEPTH", "[" * 129 + "]" * 129), ("E_NUMBER", '{"seq":01}'),
                      ("E_DUP_KEY", '{"v":1,"v":1}'), ("E_KEY_CHARSET", '{"é":1}'), ("E_VALUE_CHARSET", '{"v":"é"}'),
                      ("E_NOT_CANONICAL", "{ }")):
        s = check("canon_" + tok.lower(), G.text(body, fence=AFENCE), fault(tok))
        g.boundary("galeed/1 3.5 %s in the block" % tok, [("ok_base", T)], [(s, {"token": tok})])
    g.unobservable("galeed/1 3.5 E_UTF8 in the block", "s2.4's first test decides UTF-8 over the whole document")
    g.unobservable("int at most 2^53 - 1", "galeed/1 s3.2 bounds every JSON integer; canonical(block) names E_NUMBER first")
    check("root_array", G.text("[]", fence=AFENCE), fault("E_AMEND"))
    check("root_null", G.text("null", fence=AFENCE), fault("E_AMEND"))
    check("canon_before_root", G.text("[1, 2]", fence=AFENCE), fault("E_NOT_CANONICAL"))
    g.boundary("2.4 root is an object", [("ok_base", T)], [("root_array", {"token": "E_AMEND"}), ("root_null", {"token": "E_AMEND"})])
    g.boundary("2.4 canonical before root shape", [("root_array", {"token": "E_AMEND"})], [("canon_before_root", {"token": "E_NOT_CANONICAL"})])
    req = ["v", "chainId", "instance", "prev", "seq", "items", "depositPeriods", "depositExtra", "bond", "notice",
           "refsAdd", "refsRemove"]
    miss = [(reject("missing_" + k, drop(A, [k]), fault("E_AMEND_MISSING")), {"token": "E_AMEND_MISSING"}) for k in req]
    reject("closed_extra", mut(A, ["candidates"], []), fault("E_AMEND_CLOSED"), "an amendment carries no candidates")
    reject("missing_and_extra", mut(drop(A, ["seq"]), ["extra"], 1), fault("E_AMEND_MISSING"))
    accept("ok_no_note", drop(A, ["note_md"]))
    g.boundary("2.3 twelve required members", [("ok_base", T), ("ok_no_note", T)], miss)
    g.boundary("2.3 no member beyond the thirteen", [("ok_base", T)], [("closed_extra", {"token": "E_AMEND_CLOSED"})])
    g.boundary("2.4 missing before closed", [("closed_extra", {"token": "E_AMEND_CLOSED"})], [("missing_and_extra", {"token": "E_AMEND_MISSING"})])
    h20 = [("upper", "0x" + "AB" * 20), ("short", "0x1234"), ("int", 7), ("zero", Z20)]
    h32 = [("upper", "0x" + "AB" * 32), ("short", "0x" + "ab" * 31), ("int", 7), ("zero", Z32)]
    u32 = [("over", U32 + 1), ("string", "1"), ("bool", True)]
    rows = [("E_AMEND_V", "v", [("other", "miknah.amendment/2"), ("int", 1), ("terms", "miknah.terms/1")], []),
            ("E_AMEND_CHAIN", "chainId", [("string", "1"), ("null", None)], [("zero", 0)]),
            ("E_AMEND_INSTANCE", "instance", h20, []), ("E_AMEND_PREV", "prev", h32, []),
            ("E_AMEND_SEQ", "seq", u32 + [("zero", 0)], [("one", 1)]),
            ("E_AMEND_ITEMS", "items", [("object", {}), ("null", None)], [("empty", [])]),
            ("E_AMEND_DEPOSIT_PERIODS", "depositPeriods", u32, [("zero", 0), ("max", U32)]),
            ("E_AMEND_DEPOSIT_EXTRA", "depositExtra", [("int", 0), ("negzero", "-0"), ("over", str(IMAX + 1)), ("under", str(IMIN - 1))],
             [("imax", str(IMAX)), ("imin", str(IMIN))]),
            ("E_AMEND_BOND", "bond", [("int", 0), ("neg", "-1"), ("over", str(MAX + 1))], [("max", str(MAX)), ("zero", "0")]),
            ("E_AMEND_NOTICE", "notice", u32 + [("zero", 0)], [("max", U32)]),
            ("E_AMEND_REFS_ADD", "refsAdd", [("object", {}), ("null", None)], [("empty", [])]),
            ("E_AMEND_REFS_REMOVE", "refsRemove",
             [("object", {}), ("string_element", ["0"]), ("equal", [1, 1]), ("decreasing", [2, 1]), ("bool_element", [0, True])],
             [("empty", []), ("increasing", [0, 1, 7]), ("large", [G.INT_MAX])]),
            ("E_AMEND_NOTE", "note_md", [("int", 1), ("null", None), ("array", [])], [("empty", "")])]
    for tok, key, bad, good in rows:
        fails = [(reject("row_%s_%s" % (key, label), mut(A, [key], v), fault(tok)), {"token": tok}) for label, v in bad]
        passes = [("ok_base", T)] + [(accept("ok_%s_%s" % (key, label), mut(A, [key], v)), T) for label, v in good]
        g.boundary("2.3 row %s" % key, passes, fails)
    order = [("E_AMEND_CLOSED", "extra", 1), ("E_AMEND_V", "v", 7), ("E_AMEND_CHAIN", "chainId", "x"),
             ("E_AMEND_INSTANCE", "instance", 7), ("E_AMEND_PREV", "prev", 7), ("E_AMEND_SEQ", "seq", 0),
             ("E_AMEND_ITEMS", "items", 7), ("E_AMEND_DEPOSIT_PERIODS", "depositPeriods", "x"),
             ("E_AMEND_DEPOSIT_EXTRA", "depositExtra", 7), ("E_AMEND_BOND", "bond", 7), ("E_AMEND_NOTICE", "notice", 0),
             ("E_AMEND_REFS_ADD", "refsAdd", 7), ("E_AMEND_REFS_REMOVE", "refsRemove", 7), ("E_AMEND_NOTE", "note_md", 7)]
    for a, b in zip(order, order[1:]):
        s = reject("order_%s_%s" % (a[1], b[1]), mut(mut(A, [b[1]], b[2]), [a[1]], a[2]), fault(a[0]))
        g.boundary("2.4 order: %s before %s" % (a[0], b[0]), [("ok_base", T)], [(s, {"token": a[0]})])
    # items
    I = ["items"]

    def it(i, key, value):
        return mut(A, I + [i, key], value)
    ib = [(reject("item_not_object", mut(A, I + [1], 7), fault("E_ITEM", index=1)), {"token": "E_ITEM", "index": 1}),
          (reject("item_missing_amount", drop(A, I + [0, "amount"]), fault("E_ITEM_MISSING", index=0)), {"token": "E_ITEM_MISSING"}),
          (reject("item_missing_form", drop(A, I + [2, "form"]), fault("E_ITEM_MISSING", index=2)), {"token": "E_ITEM_MISSING", "index": 2}),
          (reject("item_extra", it(0, "extra", 1), fault("E_ITEM_CLOSED", index=0)), {"token": "E_ITEM_CLOSED"}),
          (reject("item_title_int", it(0, "title_md", 7), fault("E_ITEM_TITLE", index=0)), {"token": "E_ITEM_TITLE"})]
    g.boundary("2.5 item object, members", [("ok_base", T)], ib)
    s = reject("item_missing_and_extra", mut(drop(A, I + [0, "form"]), I + [0, "extra"], 1), fault("E_ITEM_MISSING", index=0))
    g.boundary("2.5 item: missing before closed", [("item_extra", {"token": "E_ITEM_CLOSED"})], [(s, {"token": "E_ITEM_MISSING"})])
    am = [(reject("item_amount_" + label, it(0, "amount", v), fault("E_ITEM_AMOUNT", index=0)), {"token": "E_ITEM_AMOUNT"})
          for label, v in (("zero", "0"), ("int", 5), ("negzero", "-0"), ("plus", "+5"), ("over", str(IMAX + 1)), ("under", str(IMIN - 1)))]
    g.boundary("2.5 item amount a nonzero sdec256", [("ok_base", T), ("ok_negative_items", T)], am)
    fm = [(reject("item_form_" + label, it(0, "form", v), fault("E_ITEM_FORM", index=0)), {"token": "E_ITEM_FORM"})
          for label, v in (("three", 3), ("string", "1"), ("bool", True))]
    g.boundary("2.5 item form at most 2", [("ok_base", T)], fm)
    pm = [(reject("item_period_on_base", it(0, "period", 86400), fault("E_ITEM_PERIOD", index=0), "form 1 carries no period"), {"token": "E_ITEM_PERIOD", "index": 0}),
          (reject("item_period_on_once", it(2, "period", 86400), fault("E_ITEM_PERIOD", index=2)), {"token": "E_ITEM_PERIOD", "index": 2}),
          (reject("item_period_absent", drop(A, I + [1, "period"]), fault("E_ITEM_PERIOD", index=1)), {"token": "E_ITEM_PERIOD", "index": 1}),
          (reject("item_period_zero", it(1, "period", 0), fault("E_ITEM_PERIOD", index=1)), {"token": "E_ITEM_PERIOD"}),
          (reject("item_period_over", it(1, "period", U32 + 1), fault("E_ITEM_PERIOD", index=1)), {"token": "E_ITEM_PERIOD"}),
          (reject("item_period_string", it(1, "period", "1"), fault("E_ITEM_PERIOD", index=1)), {"token": "E_ITEM_PERIOD"})]
    pp = [("ok_base", T), (accept("ok_item_period_one", it(1, "period", 1)), T), (accept("ok_item_period_max", it(1, "period", U32)), T)]
    g.boundary("2.5 item period exactly on form 2, a u32 at least 1", pp, pm)
    atm = [(reject("item_at_on_base", it(0, "at", 0), fault("E_ITEM_AT", index=0)), {"token": "E_ITEM_AT", "index": 0}),
           (reject("item_at_on_own", it(1, "at", 5), fault("E_ITEM_AT", index=1)), {"token": "E_ITEM_AT", "index": 1}),
           (reject("item_at_absent", drop(A, I + [2, "at"]), fault("E_ITEM_AT", index=2)), {"token": "E_ITEM_AT", "index": 2}),
           (reject("item_at_string", it(2, "at", "0"), fault("E_ITEM_AT", index=2)), {"token": "E_ITEM_AT"})]
    ap = [("ok_base", T), (accept("ok_item_at_zero", it(2, "at", 0)), T), (accept("ok_item_at_max", it(2, "at", G.INT_MAX)), T)]
    g.boundary("2.5 item at exactly on form 0, an int", ap, atm)
    sg = [(reject("item_sign_negative_own", it(1, "amount", "-1000"), fault("E_ITEM_SIGN", index=1)), {"token": "E_ITEM_SIGN", "index": 1}),
          (reject("item_sign_imin_own", it(1, "amount", str(IMIN)), fault("E_ITEM_SIGN", index=1)), {"token": "E_ITEM_SIGN"})]
    g.boundary("2.5 an item on a period of its own is positive",
               [("ok_base", T), (accept("ok_item_own_one", it(1, "amount", "1")), T), (accept("ok_item_own_imax", it(1, "amount", str(IMAX))), T)], sg)
    iseq = [("E_ITEM_CLOSED", "extra", 1), ("E_ITEM_AMOUNT", "amount", "0"), ("E_ITEM_FORM", "form", 3)]
    for a, b in zip(iseq, iseq[1:]):
        s = reject("item_order_%s_%s" % (a[1], b[1]), mut(it(1, b[1], b[2]), I + [1, a[1]], a[2]), fault(a[0], index=1))
        g.boundary("2.5 item order: %s before %s" % (a[0], b[0]), [("ok_base", T)], [(s, {"token": a[0], "index": 1})])
    extra_orders = [("form_period", mut(it(0, "form", 3), I + [0, "period"], 5), "E_ITEM_FORM", 0),
                    ("period_at", mut(it(0, "period", 5), I + [0, "at"], 5), "E_ITEM_PERIOD", 0),
                    ("at_title", mut(it(0, "at", 5), I + [0, "title_md"], 7), "E_ITEM_AT", 0),
                    ("title_sign", mut(it(1, "amount", "-5"), I + [1, "title_md"], 7), "E_ITEM_TITLE", 1)]
    for label, v, tok, idx in extra_orders:
        s = reject("item_order_" + label, v, fault(tok, index=idx))
        g.boundary("2.5 item order (%s)" % label, [("ok_base", T)], [(s, {"token": tok, "index": idx})])
    s = reject("items_first_faulting", mut(it(0, "title_md", 7), I + [1, "amount"], "0"), fault("E_ITEM_TITLE", index=0))
    g.boundary("2.4 items in order", [("ok_base", T)], [(s, {"token": "E_ITEM_TITLE", "index": 0})])
    s = reject("items_before_deposit_periods", mut(it(2, "form", 3), ["depositPeriods"], "x"), fault("E_ITEM_FORM", index=2))
    g.boundary("2.4 every item before the next row", [("row_depositPeriods_string", {"token": "E_AMEND_DEPOSIT_PERIODS"})],
               [(s, {"token": "E_ITEM_FORM"})])
    # references added
    RA = ["refsAdd"]
    rf = [(reject("ref_not_object", mut(A, RA + [0], 7), fault("E_REF", index=0)), {"token": "E_REF", "index": 0}),
          (reject("ref_missing", drop(A, RA + [0, "id"]), fault("E_REF_MISSING", index=0)), {"token": "E_REF_MISSING"}),
          (reject("ref_extra", mut(A, RA + [0, "extra"], 1), fault("E_REF_CLOSED", index=0)), {"token": "E_REF_CLOSED"}),
          (reject("ref_kind", mut(A, RA + [0, "kind"], ""), fault("E_REF_KIND", index=0)), {"token": "E_REF_KIND"}),
          (reject("ref_chain", mut(A, RA + [0, "chainId"], "1"), fault("E_REF_CHAIN", index=0)), {"token": "E_REF_CHAIN"}),
          (reject("ref_address", mut(A, RA + [0, "address"], Z20), fault("E_REF_ADDRESS", index=0)), {"token": "E_REF_ADDRESS"}),
          (reject("ref_id", mut(A, RA + [0, "id"], 5), fault("E_REF_ID", index=0)), {"token": "E_REF_ID"}),
          (reject("ref_promise", mut(A, RA + [0, "promiseHash"], Z32), fault("E_REF_PROMISE", index=0)), {"token": "E_REF_PROMISE"}),
          (reject("ref_second", mut(mut(A, RA, [dict(A["refsAdd"][0]), dict(A["refsAdd"][0])]), RA + [1, "kind"], ""), fault("E_REF_KIND", index=1)),
           {"token": "E_REF_KIND", "index": 1})]
    g.boundary("2.3 refsAdd elements are references", [("ok_base", T)], rf)
    s = reject("refs_add_before_remove", mut(mut(A, RA + [0, "kind"], ""), ["refsRemove"], 7), fault("E_REF_KIND", index=0))
    g.boundary("2.4 every added reference before refsRemove", [("row_refsRemove_object", {"token": "E_AMEND_REFS_REMOVE"})],
               [(s, {"token": "E_REF_KIND"})])
    g.boundary("1 sdec256 ends", [("ok_depositExtra_imax", T), ("ok_depositExtra_imin", T)],
               [("row_depositExtra_over", {"token": "E_AMEND_DEPOSIT_EXTRA"}), ("row_depositExtra_under", {"token": "E_AMEND_DEPOSIT_EXTRA"})])

    # ------------------------------------------------------------------ s4 the envelope
    dig = amend_digest(A, Araw)
    E = envelope_of(A, Araw, G.sign(W.sk, dig), G.sign(W.pk, dig))

    def env(slug, value, predicted, note=""):
        raw_ = value if isinstance(value, bytes) else cjb(value)
        g.case(slug, "envelope", [g.write("envelopes/%s.json" % slug, raw_)], predicted, note)
        return slug

    def eans(a, raw_, e):
        return ok(amendDigest=hx(amend_digest(a, raw_)), amendmentHash=hx(G.sha256(raw_)), payingSig="payingSig" in e,
                  seq=a["seq"], servingSig="servingSig" in e)
    env("env_ok", E, eans(A, Araw, E))
    env("env_ok_no_sigs", drop(drop(E, ["servingSig"]), ["payingSig"]), eans(A, Araw, {}), "a proposal neither side has consented to")
    env("env_ok_serving_only", drop(E, ["payingSig"]), eans(A, Araw, {"servingSig": 1}))
    env("env_ok_paying_only", drop(E, ["servingSig"]), eans(A, Araw, {"payingSig": 1}))
    env("env_ok_by_call", mut(mut(E, ["servingSig"], ""), ["payingSig"], ""), eans(A, Araw, E))
    env("env_ok_foreign_sigs", mut(mut(E, ["servingSig"], E["payingSig"]), ["payingSig"], "0x" + "11" * 65), eans(A, Araw, E),
        "the envelope verifies no signature: the chain does")
    for tok, body in canon_faults(cjb(E)):
        s = env("env_canon_" + tok[2:].lower(), body, fault(tok))
        g.boundary("envelope: galeed/1 3.5 %s" % tok, [("env_ok", T)], [(s, {"token": tok})])
    er = [(env("env_root_" + label, v, fault("E_ENV")), {"token": "E_ENV"}) for label, v in (("array", []), ("string", "x"), ("null", None))]
    g.boundary("envelope: root is an object", [("env_ok", T)], er)
    em = [(env("env_missing_" + k, drop(E, [k]), fault("E_ENV_MISSING")), {"token": "E_ENV_MISSING"}) for k in ("v", "chainId", "instance", "amendment")]
    g.boundary("envelope: required members", [("env_ok", T), ("env_ok_no_sigs", T)], em)
    s1 = env("env_closed", mut(E, ["sig"], ""), fault("E_ENV_CLOSED"))
    s2 = env("env_missing_and_extra", mut(drop(E, ["v"]), ["sig"], ""), fault("E_ENV_MISSING"))
    g.boundary("envelope: no member beyond the six", [("env_ok", T)], [(s1, {"token": "E_ENV_CLOSED"})])
    g.boundary("envelope: missing before closed", [(s1, {"token": "E_ENV_CLOSED"})], [(s2, {"token": "E_ENV_MISSING"})])
    slots = [("empty_hex", "0x"), ("short", "0x" + "ab" * 64), ("upper", "0x" + "AB" * 65), ("int", 7), ("null", None)]
    erow = [("E_ENV_V", "v", [("other", "miknah.envelope/2"), ("int", 1), ("amendment", "miknah.amendment/1")]),
            ("E_ENV_CHAIN", "chainId", [("string", "1"), ("null", None)]),
            ("E_ENV_INSTANCE", "instance", [("upper", "0x" + "AB" * 20), ("short", "0x12"), ("int", 7)]),
            ("E_ENV_AMENDMENT", "amendment",
             [("int", 7), ("no_hash", {"inline_md": E["amendment"]["inline_md"]}), ("no_inline", {"hash": E["amendment"]["hash"]}),
              ("extra", dict(E["amendment"], uri="x")), ("hash_form", dict(E["amendment"], hash="0x12")),
              ("inline_int", dict(E["amendment"], inline_md=7))]),
            ("E_ENV_SERVING_SIG", "servingSig", slots), ("E_ENV_PAYING_SIG", "payingSig", slots)]
    for tok, key, bad in erow:
        fails = [(env("env_%s_%s" % (key, label), mut(E, [key], v), fault(tok)), {"token": tok}) for label, v in bad]
        g.boundary("envelope: row %s" % key, [("env_ok", T), ("env_ok_by_call", T)], fails)
    flipped = "0x" + ("0" if E["amendment"]["hash"][2] != "0" else "1") + E["amendment"]["hash"][3:]
    s = env("env_hash_flipped", mut(E, ["amendment", "hash"], flipped), fault("E_ENV_HASH"))
    g.boundary("envelope: sha256(inline_md) is hash", [("env_ok", T)], [(s, {"token": "E_ENV_HASH"})])

    def wrap(a_or_raw, **over):
        raw_ = a_or_raw if isinstance(a_or_raw, bytes) else amend_raw(a_or_raw)
        e = {"v": "miknah.envelope/1", "chainId": A["chainId"], "instance": A["instance"],
             "amendment": {"hash": hx(G.sha256(raw_)), "inline_md": raw_.decode("utf-8")}}
        e.update(over)
        return e
    df = []
    for label, a_, inn in (("seq", mut(A, ["seq"], 0), inner("E_AMEND_SEQ")), ("block", b"# no block\n", inner("E_AMEND_BLOCK")),
                           ("item", mut(A, I + [1, "amount"], "-5"), inner("E_ITEM_SIGN", index=1)),
                           ("ref", mut(A, RA + [0, "kind"], ""), inner("E_REF_KIND", index=0)),
                           ("canon", G.text("{ }", fence=AFENCE), inner("E_NOT_CANONICAL"))):
        df.append((env("env_doc_" + label, wrap(a_), fault("E_ENV_DOC", inner=inn)), {"token": "E_ENV_DOC", "inner": {"token": inn["token"]}}))
    g.boundary("envelope: the inline document is an amendment", [("env_ok", T)], df)
    g.unobservable("envelope: E_AMEND_UTF8 inside E_ENV_DOC", "the bytes of a string are valid UTF-8")
    mm = [(env("env_mismatch_chain", mut(E, ["chainId"], A["chainId"] + 1), fault("E_ENV_MISMATCH")), {"token": "E_ENV_MISMATCH"}),
          (env("env_mismatch_instance", mut(E, ["instance"], g.addr()), fault("E_ENV_MISMATCH")), {"token": "E_ENV_MISMATCH"})]
    g.boundary("envelope: the document's chainId and instance are the envelope's", [("env_ok", T)], mm)
    eo = [("closed_v", mut(mut(E, ["sig"], ""), ["v"], 7), fault("E_ENV_CLOSED")),
          ("v_chain", mut(mut(E, ["v"], 7), ["chainId"], "x"), fault("E_ENV_V")),
          ("chain_instance", mut(mut(E, ["chainId"], "x"), ["instance"], 7), fault("E_ENV_CHAIN")),
          ("instance_amendment", mut(mut(E, ["instance"], 7), ["amendment"], 7), fault("E_ENV_INSTANCE")),
          ("amendment_hash", mut(mut(E, ["amendment", "hash"], flipped), ["amendment", "extra"], 1), fault("E_ENV_AMENDMENT")),
          ("hash_doc", mut(wrap(mut(A, ["seq"], 0)), ["amendment", "hash"], flipped), fault("E_ENV_HASH")),
          ("doc_mismatch", wrap(mut(A, ["note_md"], 7), chainId=A["chainId"] + 1), fault("E_ENV_DOC", inner=inner("E_AMEND_NOTE"))),
          ("mismatch_serving", mut(mut(E, ["chainId"], A["chainId"] + 1), ["servingSig"], 7), fault("E_ENV_MISMATCH")),
          ("serving_paying", mut(mut(E, ["servingSig"], 7), ["payingSig"], 7), fault("E_ENV_SERVING_SIG"))]
    for label, v, pred in eo:
        s = env("env_order_" + label, v, pred)
        g.boundary("envelope: order (%s)" % label, [("env_ok", T)], [(s, {"ok": False})])

    # ------------------------------------------------------------------ s5 the chain
    n_chain = [0]

    def chain(slug, deal, envs, predicted=None, pack=None, note="", keys=None):
        # each link is its envelope with the two keys in office handed beside it: the keys the documents
        # record, unless a case says otherwise
        n_chain[0] += 1
        pk = g.write("packs/%s.json" % slug, cjb(pack if pack is not None else deal.pack) if not isinstance(pack, bytes) else pack)
        args = [pk]
        for j, e in enumerate(envs):
            args.append(g.write("chains/%s/%d.json" % (slug, j + 1), e if isinstance(e, bytes) else cjb(e)))
            sk_, pk_ = keys[j] if keys is not None else (deal.d["servingKey"], deal.pk)
            args += [sk_, pk_]
        g.case("chain_" + slug, "chain", args, predicted, note)
        return "chain_" + slug

    def bound(slug, links, note=""):
        return chain(slug, links.deal, links.envelopes(), ok(rows=chain_rows(links.deal, links.links), verdict="CHAIN_BOUND"),
                     note=note, keys=links.keys)

    def refuse(slug, links, token, index=None, note="", **kw):
        return chain(slug, links.deal, links.envelopes(), fault(token, index=index, **kw), note=note, keys=links.keys)
    CB = {"verdict": "CHAIN_BOUND"}
    L = Links(D)
    bound("head_only", L, "no link: the head's row alone")
    L = Links(D)
    L.add([item(250000, 1)])
    bound("one_link", L)
    L = Links(D)
    L.add([item(250000, 1)], serving="", paying="")
    bound("one_link_by_call", L)
    L = Links(D)
    L.add([item(250000, 1)], paying=None)
    bound("one_link_open", L, "the last link may lack a consent")
    L = Links(D)
    L.add([], serving=None, paying=None)
    bound("one_link_unsigned_empty", L)
    L = Links(D)
    L.add([item(250000, 1, title="raise"), item(9999, 2, period=604800)], refsAdd=[dict(B["refs"][0], id="x")])
    L.add([item(5000, 0, at=0), item(-3000, 0, at=1900000000), item(1, 2, period=1)], n=2, extra=77, bond=10 ** 6, notice=2, refsRemove=[0, 1])
    L.add([item(-W.fee - 250000, 1)], n=0, extra=10 ** 12, note="cut to zero dues")
    bound("three_links", L, "raise, custom items, one-time items both ways, deposit and bond restated, references, a cut to zero")
    D1 = Deal(W, pick=1)
    L = Links(D1)
    L.add([item(7, 2, period=3)])
    bound("guild_pick", L)
    D2 = Deal(W, pick=2)
    L = Links(D2)
    L.add([item(1000, 1), item(500, 0, at=0)])
    bound("by_reference", L, "by reference: lf and the two nets are null")
    DR = Deal(W, mut(B, ["servingRowBy"], 1))
    L = Links(DR)
    L.add([item(1000, 1)], bond=5 * 10 ** 6)
    bound("row_by_serving", L)
    Dcc = Deal(W, serving_sig="", paying_sig="")
    L = Links(Dcc)
    L.add([item(1, 1)], serving="", paying="sign")
    bound("pack_by_call", L, "the head's row carries the pack's consents")
    g.boundary("5.3 CHAIN_BOUND rows", [("chain_head_only", CB), ("chain_one_link", CB), ("chain_three_links", CB)],
               [("chain_pack_fault", {"token": "CHAIN_PACK"})])
    g.boundary("5.3 nets null by reference", [g.part("chain_one_link", "rows.lf", "rows.payingNet", "rows.servingNet")],
               [g.part("chain_by_reference", "rows.lf", "rows.payingNet", "rows.servingNet")])
    g.boundary("5.3 consent forms in a row", [g.part("chain_one_link", "rows.serving", "rows.paying"),
                                               g.part("chain_one_link_by_call", "rows.serving", "rows.paying")],
               [g.part("chain_one_link_open", "rows.serving", "rows.paying")])
    # CHAIN_PACK
    chain("pack_fault", D, [], fault("CHAIN_PACK", inner=inner("E_PACK_V")), pack=mut(D.pack, ["v"], "x"))
    chain("pack_fault_nested", D, [], fault("CHAIN_PACK", inner=inner("E_PACK_BIND", inner=inner("E_CONTRACT_PICK"))),
          pack=mut(D.pack, ["receipt", "pick"], 9))
    chain("pack_not_json", D, [], fault("CHAIN_PACK", inner=inner("E_JSON")), pack=b"{")
    chain("pack_enclosure_fault", D, [], fault("CHAIN_PACK", inner=inner("E_PACK_PAYLOAD", inner=inner("E_LINK_ENCLOSURE", index=2))),
          pack=mut(D.pack, ["payload", "enclosures", 2], G.b64u(b"another file\n").decode()),
          note="the pack's payload encloses another file in the first annex's place")
    F0 = 10 ** 6

    def one(q, **over):
        d = mut(B, ["candidates"], [W.cand("judge", W.judge, q)])
        for k, v in over.items():
            d = mut(d, [k], v)
        return Deal(W, d)
    qedge = W.quote(premiumBps=0, feeFixed=MAX, feeBps=10000, feeMax=1)
    chain("pack_head_overflow", one(qedge), [], fault("CHAIN_PACK", inner=inner("E_OVERFLOW")),
          note="the head's escrow overflows: the pack is whole, the chain is refused at its head")
    Lx = Links(one(qedge))
    Lx.add([])
    refuse("pack_head_overflow_with_link", Lx, "CHAIN_PACK", inner=inner("E_OVERFLOW"))
    g.boundary("5.2 the pack accepts", [("chain_head_only", CB)],
               [("chain_pack_fault", {"token": "CHAIN_PACK", "inner": {"token": "E_PACK_V"}}),
                ("chain_pack_fault_nested", {"token": "CHAIN_PACK", "inner": {"token": "E_PACK_BIND"}}),
                ("chain_pack_not_json", {"token": "CHAIN_PACK", "inner": {"token": "E_JSON"}}),
                ("chain_pack_enclosure_fault", {"token": "CHAIN_PACK", "inner": {"token": "E_PACK_PAYLOAD",
                                                                                  "inner": {"token": "E_LINK_ENCLOSURE", "index": 2}}})])
    g.boundary("5.2 the head's escrow yields", [("chain_head_only", CB)],
               [("chain_pack_head_overflow", {"token": "CHAIN_PACK", "inner": {"token": "E_OVERFLOW"}}),
                ("chain_pack_head_overflow_with_link", {"token": "CHAIN_PACK"})])
    # CHAIN_ENVELOPE, CHAIN_INSTANCE, CHAIN_SEQ, CHAIN_PREV
    L = Links(D)
    L.add([item(1, 1)])
    chain("envelope_fault", D, [mut(L.envelopes()[0], ["v"], "x")], fault("CHAIN_ENVELOPE", index=0, inner=inner("E_ENV_V")))
    chain("envelope_fault_nested", D, [wrap(mut(A, I + [1, "amount"], "-5"))],
          fault("CHAIN_ENVELOPE", index=0, inner=inner("E_ENV_DOC", inner=inner("E_ITEM_SIGN", index=1))))
    L2 = Links(D)
    L2.add([item(1, 1)])
    L2.add([item(1, 1)])
    chain("envelope_fault_second", D, [L2.envelopes()[0], b"not json"], fault("CHAIN_ENVELOPE", index=1, inner=inner("E_JSON")),
          note="the index of the faulting envelope")
    g.boundary("5.2 each envelope accepts", [("chain_one_link", CB)],
               [("chain_envelope_fault", {"token": "CHAIN_ENVELOPE", "index": 0, "inner": {"token": "E_ENV_V"}}),
                ("chain_envelope_fault_nested", {"token": "CHAIN_ENVELOPE", "inner": {"token": "E_ENV_DOC"}}),
                ("chain_envelope_fault_second", {"token": "CHAIN_ENVELOPE", "index": 1})])
    # s4.2: an envelope travels as a file and has no text
    tx = [(b"miknah-amend:", "short_prefix"), (b"miknah://amend?a=", "uri_prefix"), (b"", "no_prefix")]
    tf = [(env("env_text_" + label, pfx + G.b64u(cjb(E)), fault("E_JSON"), "base64url of an envelope is no envelope's file"),
           {"token": "E_JSON"}) for pfx, label in tx]
    for pfx, label in tx[:2]:
        s = chain("envelope_text_" + label, D, [pfx + G.b64u(cjb(L.envelopes()[0]))],
                  fault("CHAIN_ENVELOPE", index=0, inner=inner("E_JSON")), note="a link handed as text is no envelope")
        tf.append((s, {"token": "CHAIN_ENVELOPE", "index": 0, "inner": {"token": "E_JSON"}}))
    g.boundary("4.2 an envelope's file is its bytes", [("env_ok", T), ("chain_one_link", CB)], tf)
    Lo = Links(D1)
    Lo.add([item(1, 1)])
    chain("instance_other_contract", D, Lo.envelopes(), fault("CHAIN_INSTANCE", index=0), note="a link of another contract")
    La = Links(D)
    La.add([item(1, 1)], chainId=B["chainId"] + 1, env_over={"chainId": B["chainId"] + 1})
    refuse("instance_other_chain", La, "CHAIN_INSTANCE", 0)
    g.boundary("5.2 the envelope's chainId and instance are the pack's", [("chain_one_link", CB)],
               [("chain_instance_other_contract", {"token": "CHAIN_INSTANCE"}), ("chain_instance_other_chain", {"token": "CHAIN_INSTANCE"})])
    L = Links(D)
    L.add([item(1, 1)], seq=2)
    refuse("seq_two_first", L, "CHAIN_SEQ", 0)
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(1, 1)], seq=1)
    refuse("seq_repeated", L, "CHAIN_SEQ", 1)
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(1, 1)], seq=3)
    refuse("seq_skipped", L, "CHAIN_SEQ", 1)
    g.boundary("5.2 seq is the link's number", [("chain_three_links", CB)],
               [("chain_seq_two_first", {"token": "CHAIN_SEQ", "index": 0}), ("chain_seq_repeated", {"token": "CHAIN_SEQ", "index": 1}),
                ("chain_seq_skipped", {"token": "CHAIN_SEQ", "index": 1})])
    L = Links(D)
    L.add([item(1, 1)], prev=G.sha256(b"x"))
    refuse("prev_other", L, "CHAIN_PREV", 0)
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(1, 1)], prev=th)
    refuse("prev_terms_again", L, "CHAIN_PREV", 1, "the second link names the first link's hash, not the terms'")
    L = Links(D)
    L.add([item(1, 1)], prev=D.c["contractId"])
    refuse("prev_contract_id", L, "CHAIN_PREV", 0)
    g.boundary("5.2 prev is the hash before it", [("chain_three_links", CB)],
               [("chain_prev_other", {"token": "CHAIN_PREV", "index": 0}), ("chain_prev_terms_again", {"token": "CHAIN_PREV", "index": 1}),
                ("chain_prev_contract_id", {"token": "CHAIN_PREV"})])
    # CHAIN_REFS
    L = Links(D)
    L.add([], refsRemove=[0])
    bound("refs_remove_last", L, "the one reference of the terms removed")
    L = Links(D)
    L.add([], refsRemove=[1])
    refuse("refs_remove_at_count", L, "CHAIN_REFS", 0)
    L = Links(D)
    L.add([], refsAdd=[dict(B["refs"][0], id="a"), dict(B["refs"][0], id="b")])
    L.add([], refsRemove=[0, 2])
    bound("refs_remove_added", L)
    L = Links(D)
    L.add([], refsAdd=[dict(B["refs"][0], id="a"), dict(B["refs"][0], id="b")])
    L.add([], refsRemove=[3])
    refuse("refs_remove_past_added", L, "CHAIN_REFS", 1)
    L = Links(D)
    L.add([], refsRemove=[0], refsAdd=[dict(B["refs"][0], id="a")])
    L.add([], refsRemove=[0])
    bound("refs_remove_then_add", L)
    L = Links(D)
    L.add([], refsRemove=[1], refsAdd=[dict(B["refs"][0], id="a")])
    refuse("refs_remove_counts_before_adding", L, "CHAIN_REFS", 0, "an index is read against the list as it stood before this link")
    g.boundary("5.2 refsRemove below the count", [("chain_refs_remove_last", CB), ("chain_refs_remove_added", CB), ("chain_refs_remove_then_add", CB)],
               [("chain_refs_remove_at_count", {"token": "CHAIN_REFS"}), ("chain_refs_remove_past_added", {"token": "CHAIN_REFS", "index": 1}),
                ("chain_refs_remove_counts_before_adding", {"token": "CHAIN_REFS"})])
    # CHAIN_ITEMS
    L = Links(D)
    L.add([item(1, 2, period=86400 + j) for j in range(16)])
    bound("items_sixteen", L)
    L = Links(D)
    L.add([item(1, 2, period=86400 + j) for j in range(17)])
    refuse("items_seventeen", L, "CHAIN_ITEMS", 0)
    L = Links(D)
    L.add([item(1, 2, period=86400 + j) for j in range(16)])
    L.add([item(5, 1), item(5, 0, at=0)])
    L.add([item(1, 2, period=5)])
    refuse("items_seventeen_across_links", L, "CHAIN_ITEMS", 2, "items on periods of their own are counted over the whole chain")
    L = Links(D)
    L.add([item(1, 1) for _ in range(40)] + [item(1, 0, at=0) for _ in range(40)])
    bound("items_many_other_forms", L, "only items on a period of their own are counted")
    g.boundary("5.2 at most sixteen items on periods of their own", [("chain_items_sixteen", CB), ("chain_items_many_other_forms", CB)],
               [("chain_items_seventeen", {"token": "CHAIN_ITEMS", "index": 0}), ("chain_items_seventeen_across_links", {"token": "CHAIN_ITEMS", "index": 2})])
    # CHAIN_DUES
    L = Links(D)
    L.add([item(-W.fee, 1)], n=0, extra=0)
    bound("dues_zero", L, "a cut to exactly zero")
    L = Links(D)
    L.add([item(-W.fee - 1, 1)], n=0, extra=0)
    refuse("dues_negative", L, "CHAIN_DUES", 0)
    L = Links(D)
    L.add([item(-W.fee, 1)], n=0, extra=0)
    L.add([item(-1, 1)], n=0, extra=0)
    refuse("dues_negative_second", L, "CHAIN_DUES", 1)
    L = Links(D)
    L.add([item(-W.fee - 5, 1), item(5, 1)], n=0, extra=0)
    bound("dues_sum_of_items", L, "the items of a link are summed before the test")
    g.boundary("5.2 dues at least 0", [("chain_dues_zero", CB), ("chain_dues_sum_of_items", CB)],
               [("chain_dues_negative", {"token": "CHAIN_DUES", "index": 0}), ("chain_dues_negative_second", {"token": "CHAIN_DUES", "index": 1})])
    # CHAIN_DEPOSIT
    qr0 = W.quote(premiumBps=0, feeUnit=g.addr())
    qr1 = W.quote(premiumBps=1, feeUnit=g.addr())
    HALF = 2 ** 255
    DH = one(qr0, fee=str(HALF), depositPeriods=1, depositExtra="0")
    L = Links(DH)
    L.add([], n=1, extra=0)
    bound("deposit_equals_counted", L)
    L = Links(DH)
    L.add([], n=1, extra=-1)
    refuse("deposit_below_counted", L, "CHAIN_DEPOSIT", 0)
    L = Links(DH)
    L.add([], n=2, extra=0)
    refuse("deposit_product_over", L, "CHAIN_DEPOSIT", 0)
    L = Links(DH)
    L.add([], n=2, extra=IMIN)
    refuse("deposit_product_over_negative_extra", L, "CHAIN_DEPOSIT", 0, "the product is bounded on its own")
    L = Links(DH)
    L.add([item(MAX - 5 - HALF, 1)], n=1, extra=5)
    bound("deposit_at_max", L)
    L = Links(DH)
    L.add([item(MAX - 5 - HALF, 1)], n=1, extra=6)
    refuse("deposit_over_max", L, "CHAIN_DEPOSIT", 0)
    L = Links(DH)
    L.add([item(IMAX, 1), item(IMAX, 1)], n=1, extra=0)
    refuse("deposit_dues_over_max", L, "CHAIN_DEPOSIT", 0, "dues above 2^256 - 1: the product test refuses them")
    DZ = one(W.quote(), depositPeriods=0, depositExtra=str(W.fee))
    L = Links(DZ)
    L.add([], n=0, extra=W.fee)
    bound("deposit_zero_periods", L)
    L = Links(DZ)
    L.add([item(1, 2, period=2592000)], n=0, extra=W.fee)
    refuse("deposit_counted_includes_own", L, "CHAIN_DEPOSIT", 0, "an item on a period of its own raises counted above the deposit")
    L = Links(DZ)
    L.add([item(1, 2, period=2592000)], n=0, extra=W.fee + 1)
    bound("deposit_counted_includes_own_ok", L)
    L = Links(DZ)
    L.add([item(1, 2, period=2592000 * 2)], n=0, extra=W.fee + 1)
    bound("deposit_counted_ceiling", L, "half a unit per base period counts as one whole")
    L = Links(DZ)
    L.add([item(IMAX, 2, period=1)], n=0, extra=0)
    refuse("deposit_counted_huge", L, "CHAIN_DEPOSIT", 0, "counted far above 2^256 - 1 is an exact integer and fails the deposit test")
    L = Links(D)
    L.add([item(1, 2, period=B["period"])], n=1, extra=-1)
    refuse("deposit_at_dues_below_counted", L, "CHAIN_DEPOSIT", 0,
           "one period of counted less one unit: the deposit equals the dues and lies one unit under counted")
    g.boundary("5.2 deposit product at most 2^256 - 1", [("chain_deposit_equals_counted", CB)],
               [("chain_deposit_product_over", {"token": "CHAIN_DEPOSIT"}), ("chain_deposit_product_over_negative_extra", {"token": "CHAIN_DEPOSIT"}),
                ("chain_deposit_dues_over_max", {"token": "CHAIN_DEPOSIT"})])
    g.boundary("5.2 deposit at least counted", [("chain_deposit_equals_counted", CB), ("chain_deposit_zero_periods", CB), ("chain_deposit_counted_includes_own_ok", CB),
                                                ("chain_deposit_counted_ceiling", CB)],
               [("chain_deposit_below_counted", {"token": "CHAIN_DEPOSIT"}), ("chain_deposit_counted_includes_own", {"token": "CHAIN_DEPOSIT"}),
                ("chain_deposit_at_dues_below_counted", {"token": "CHAIN_DEPOSIT"}),
                ("chain_deposit_counted_huge", {"token": "CHAIN_DEPOSIT"})])
    g.boundary("5.2 deposit at most 2^256 - 1", [("chain_deposit_at_max", CB)], [("chain_deposit_over_max", {"token": "CHAIN_DEPOSIT"})])
    # CHAIN_BOND
    ADV = mut(mut(B, ["inAdvance"], True), ["bond"], "1")
    DA = Deal(W, ADV)
    L = Links(DA)
    L.add([], bond=1)
    bound("bond_kept_in_advance", L)
    L = Links(DA)
    L.add([], bond=0)
    refuse("bond_zero_in_advance", L, "CHAIN_BOND", 0)
    L = Links(D)
    L.add([], bond=0)
    bound("bond_zero_in_arrears", L)
    g.boundary("5.2 bond nonzero where inAdvance", [("chain_bond_kept_in_advance", CB), ("chain_bond_zero_in_arrears", CB)],
               [("chain_bond_zero_in_advance", {"token": "CHAIN_BOND"})])
    # CHAIN_CAP
    CAP = 5 * W.fee
    DC = one(W.quote(amountCap=CAP))
    L = Links(DC)
    L.add([item(CAP - W.fee, 1)])
    bound("cap_at", L)
    L = Links(DC)
    L.add([item(CAP - W.fee + 1, 1)])
    refuse("cap_over", L, "CHAIN_CAP", 0)
    L = Links(DC)
    L.add([item(CAP - W.fee, 1), item(10 * CAP, 2, period=2592000)])
    bound("cap_own_items_outside", L, "an item on a period of its own is outside the cap")
    DCR = one(W.quote(amountCap=1, feeUnit=g.addr()))
    L = Links(DCR)
    L.add([item(W.fee, 1)])
    bound("cap_by_reference", L, "by reference: the cap is not tested")
    L = Links(D)
    L.add([item(10 ** 30, 1)])
    bound("cap_zero", L, "a cap of zero bounds nothing")
    g.boundary("5.2 dues at most a direct quote's nonzero cap", [("chain_cap_at", CB), ("chain_cap_own_items_outside", CB), ("chain_cap_by_reference", CB), ("chain_cap_zero", CB)],
               [("chain_cap_over", {"token": "CHAIN_CAP"})])
    # CHAIN_OVERFLOW: seven quantities, each alone at its bound and past it
    q0F = W.quote(premiumBps=0, feeFixed=F0, feeBps=0)
    L = Links(one(qr0, fee=str(HALF), depositPeriods=1, depositExtra="0"))
    L.add([item(IMAX, 1)], n=1, extra=0)
    bound("overflow_dueof_at_max", L, "by reference, premium 0: dueOf is exactly 2^256 - 1")
    L = Links(one(qr1, fee=str(HALF), depositPeriods=1, depositExtra="0"))
    L.add([item(IMAX, 1)], n=1, extra=0)
    refuse("overflow_dueof", L, "CHAIN_OVERFLOW", 0)
    DRF = one(qr0)
    L = Links(DRF)
    L.add([item(IMAX, 0, at=0)])
    bound("overflow_once_at_imax", L)
    L = Links(DRF)
    L.add([item(IMAX, 0, at=0), item(1, 0, at=0)])
    refuse("overflow_once_over", L, "CHAIN_OVERFLOW", 0)
    L = Links(DRF)
    L.add([item(IMIN, 0, at=0)])
    bound("overflow_once_at_imin", L)
    L = Links(DRF)
    L.add([item(IMIN, 0, at=0), item(-1, 0, at=0)])
    refuse("overflow_once_under", L, "CHAIN_OVERFLOW", 0)
    L = Links(DRF)
    L.add([item(IMAX, 0, at=0), item(IMAX, 0, at=5), item(IMIN, 0, at=0), item(IMIN, 0, at=0), item(1, 0, at=0)])
    bound("overflow_once_sum_in_range", L, "the sum is tested, never a partial sum")
    X = 10 ** 12
    qraw = W.quote(premiumBps=0, feeFixed=MAX - X, feeBps=10000, feeMax=1)
    DRW = one(qraw, fee=str(10 ** 6), depositPeriods=1, depositExtra="0")
    L = Links(DRW)
    L.add([], n=1, extra=0, bond=X)
    bound("overflow_raw_at_max", L, "raw is exactly 2^256 - 1, then lowered to feeMax")
    L = Links(DRW)
    L.add([], n=1, extra=0, bond=X + 1)
    refuse("overflow_raw", L, "CHAIN_OVERFLOW", 0)
    DPT = one(q0F, fee=str(HALF), depositPeriods=1, depositExtra="0")
    L = Links(DPT)
    L.add([item(MAX - 2 * F0 - HALF, 1)], n=1, extra=0)
    bound("overflow_paying_total_at_max", L)
    L = Links(DPT)
    L.add([item(MAX - 2 * F0 - HALF + 1, 1)], n=1, extra=0)
    refuse("overflow_paying_total", L, "CHAIN_OVERFLOW", 0)
    DST = one(q0F, servingRowBy=1)
    L = Links(DST)
    L.add([], bond=MAX - F0)
    bound("overflow_serving_total_at_max", L)
    L = Links(DST)
    L.add([], bond=MAX - F0 + 1)
    refuse("overflow_serving_total", L, "CHAIN_OVERFLOW", 0)
    DPN = one(q0F, depositPeriods=1, depositExtra="0")
    pt0 = W.fee + 2 * F0
    L = Links(DPN)
    L.add([item(IMAX - W.fee, 1), item(pt0 + 5, 0, at=0)], n=1, extra=HALF - 5 - 2 * F0)
    bound("overflow_paying_net_at_max", L, "the paying side's net is exactly 2^256 - 1")
    L = Links(DPN)
    L.add([item(IMAX - W.fee, 1), item(pt0 + 6, 0, at=0)], n=1, extra=HALF - 5 - 2 * F0)
    refuse("overflow_paying_net", L, "CHAIN_OVERFLOW", 0, "both totals in range, the net above it")
    DSN = one(q0F, bond="1000")
    L = Links(DSN)
    L.add([item(-(1000 + 5), 0, at=0)], bond=MAX - 5)
    bound("overflow_serving_net_at_max", L, "the serving side's net is exactly 2^256 - 1")
    L = Links(DSN)
    L.add([item(-(1000 + 6), 0, at=0)], bond=MAX - 5)
    refuse("overflow_serving_net", L, "CHAIN_OVERFLOW", 0)
    for name, okc, bad in (("dueOf", "overflow_dueof_at_max", ["overflow_dueof"]),
                           ("once in [-2^255, 2^255 - 1]", "overflow_once_at_imax", ["overflow_once_over", "overflow_once_under"]),
                           ("raw", "overflow_raw_at_max", ["overflow_raw"]),
                           ("payingTotal", "overflow_paying_total_at_max", ["overflow_paying_total"]),
                           ("servingTotal", "overflow_serving_total_at_max", ["overflow_serving_total"]),
                           ("payingNet", "overflow_paying_net_at_max", ["overflow_paying_net"]),
                           ("servingNet", "overflow_serving_net_at_max", ["overflow_serving_net"])):
        passes = [("chain_" + okc, CB)]
        if name.startswith("once"):
            passes += [("chain_overflow_once_at_imin", CB), ("chain_overflow_once_sum_in_range", CB)]
        g.boundary("5.2 overflow: %s" % name, passes, [("chain_" + b_, {"token": "CHAIN_OVERFLOW", "index": 0}) for b_ in bad])
    g.unobservable("5.3 a net below -(2^256 - 1)", "each total lies in [0, 2^256 - 1] and the one-time part of a net is never negative")
    g.unobservable("E_SIG_FORM", "s4.1 decides each slot's form under its own token first (law s6)")

    # s5.1's branches as boundaries of their own: the clamp of a link's lf, the larger of deposit and bond,
    # and the ceiling taken item by item
    def link_row(slug, q, items_=None, note="", **kw):
        Lq = Links(one(q))
        Lq.add(items_ if items_ is not None else [item(1000, 1)], **kw)
        return bound(slug, Lq, note)
    a0 = link_row("lf_above_fee_min_stands", W.quote(feeMin=1))
    a1 = link_row("lf_raised_to_fee_min", W.quote(feeMin=10 ** 12), note="raw below a nonzero feeMin: the link's lf is feeMin")
    a2 = link_row("lf_raised_then_lowered", W.quote(feeMin=10 ** 12, feeMax=10 ** 6),
                  note="feeMin above feeMax: raised, then lowered to feeMax")
    a3 = link_row("lf_lowered_to_fee_max", W.quote(feeMax=5))
    a4 = link_row("lf_on_the_bond_where_it_is_larger", W.quote(feeMin=1), bond=10 ** 15,
                  note="raw is taken on max(deposit, bond): here the bond")
    # the clamp is taken on every row: a chain whose second link alone falls under feeMin
    qa = W.quote(feeFixed=F0, feeBps=100)

    def up_and_down(q):
        Lq = Links(one(q))
        Lq.add([item(50 * W.fee, 1)])
        Lq.add([item(-50 * W.fee, 1)])
        return Lq
    Lp = up_and_down(qa)
    raws = [int(r["lf"]) for r in chain_rows(Lp.deal, Lp.links)]
    assert raws[1] > raws[2] + 1
    a5 = bound("lf_raised_on_the_later_link_alone", up_and_down(dict(qa, feeMin=(raws[1] + raws[2]) // 2)),
               "feeMin lies between the two links' raw fees: the first link's stands and the second's is raised")
    Lq = Links(one(W.quote(feeMin=10 ** 9, feeMax=10 ** 3)))
    Lq.add([item(1000, 1)])
    Lq.add([item(2000, 1)])
    a6 = bound("lf_raised_then_lowered_on_two_links", Lq, "feeMin above feeMax: every row carries feeMax")
    LF = ("rows.lf",)
    g.boundary("5.1 a link's lf raised to a nonzero feeMin", [g.part(a0, *LF)], [g.part(a1, *LF), g.part(a5, *LF)])
    g.boundary("5.1 a link's lf raised before it is lowered", [g.part(a1, *LF)], [g.part(a2, *LF), g.part(a6, *LF)])
    g.boundary("5.1 a link's lf lowered to a nonzero feeMax", [g.part(a0, *LF)], [g.part(a3, *LF)])
    g.boundary("5.1 raw on the larger of deposit and bond", [g.part(a0, *LF)], [g.part(a4, *LF)])
    third = [item(1, 2, period=3 * B["period"] + B["period"] // 3)]
    c1 = link_row("counted_one_item_raised", W.qd, third, note="one item worth three tenths of a unit a period counts 1")
    c2 = link_row("counted_each_item_raised_alone", W.qd, third + third,
                  note="two such items count 2: each quotient is raised before the sum, never the sum once")
    c3 = link_row("counted_three_fifths_each_raised", W.qd, [item(1, 2, period=5 * B["period"]) for _ in range(3)],
                  note="three items of a fifth of a unit a period count 3")
    g.boundary("5.1 each own-period item raised alone", [g.part(c1, "rows.counted")],
               [g.part(c2, "rows.counted"), g.part(c3, "rows.counted")])
    # an unbounded quantity never answers before an earlier step
    Lq = Links(D)
    Lq.add([item(-(W.fee + 1), 1), item(G.IMAX, 2, period=1)])
    u1 = refuse("order_dues_before_a_huge_item", Lq, "CHAIN_DUES", 0, note="the dues are negative and one item's quotient is far above 2^256")
    Lq = Links(D)
    Lq.add([item(G.IMAX, 2, period=1) for _ in range(17)])
    u2 = refuse("order_items_before_huge_items", Lq, "CHAIN_ITEMS", 0, note="seventeen items, each quotient far above 2^256")
    Lq = Links(D)
    Lq.add([item(G.IMAX, 0, at=1), item(G.IMAX, 0, at=2), item(-(W.fee + 1), 1)])
    u3 = refuse("order_dues_before_once_out_of_range", Lq, "CHAIN_DUES", 0, note="the one-time sum leaves the signed range and the dues are negative")
    g.boundary("5.2 an unbounded quantity never answers before an earlier step", [("chain_deposit_counted_huge", {})],
               [(u1, {}), (u2, {}), (u3, {})])
    # an envelope's instance states a form and no nonzero rule; the document's own row refuses a zero
    A0 = dict(A, instance=G.Z20)
    raw0 = G.amend_raw(A0)
    z1 = env("env_instance_zero", G.envelope_of(A0, raw0), fault("E_ENV_DOC", inner=inner("E_AMEND_INSTANCE")),
             "a zero instance passes the envelope's row and is refused by the document inside it")
    z2 = env("env_instance_one_byte", mut(E, ["instance"], "0x12"), fault("E_ENV_INSTANCE"))
    g.boundary("envelope: instance a hex20, zero included", [(z1, {})], [(z2, {})])
    # CHAIN_SIG, CHAIN_OPEN
    Lg = Links(D)
    eg = Lg.add([item(250000, 1)])
    ag, rawg, _ = Lg.links[0]
    dg = amend_digest(ag, rawg)

    def sigvars(digest32, priv):
        good = G.sign(priv, digest32)
        r, s_, v = G.sig_parts(good)
        n = G.SECP_N
        x = 5
        while pow(x ** 3 + 7, (G.FIELD_P - 1) // 2, G.FIELD_P) == 1:
            x += 1
        return [("v", G.sig_join(r, s_, 26), "E_SIG_V"), ("range", G.sig_join(n, s_, v), "E_SIG_RANGE"),
                ("high_s", G.sig_join(r, n - s_, 55 - v), "E_SIG_HIGH_S"), ("recover", G.sig_join(x, s_, v), "E_SIG_RECOVER"),
                ("signer", G.sign(W.ok_, digest32), "E_SIG_SIGNER")]
    sv = []
    for side, key, priv in (("serving", "servingSig", W.sk), ("paying", "payingSig", W.pk)):
        for label, sig, tok in sigvars(dg, priv):
            sv.append((chain("sig_%s_%s" % (side, label), D, [mut(eg, [key], sig)],
                             fault("CHAIN_SIG", index=0, side=side, inner=inner(tok))),
                       {"token": "CHAIN_SIG", "side": side, "inner": {"token": tok}}))
    sv.append((chain("sig_swapped", D, [mut(mut(eg, ["servingSig"], eg["payingSig"]), ["payingSig"], eg["servingSig"])],
                     fault("CHAIN_SIG", index=0, side="serving", inner=inner("E_SIG_SIGNER")), note="each side's signature in the other's slot"),
               {"side": "serving"}))
    Lg2 = Links(D)
    Lg2.add([item(250000, 1)])
    e2 = Lg2.add([item(1, 1)])
    sv.append((chain("sig_of_other_link", D, [Lg2.envelopes()[0], mut(e2, ["payingSig"], Lg2.envelopes()[0]["payingSig"])],
                     fault("CHAIN_SIG", index=1, side="paying", inner=inner("E_SIG_SIGNER")), note="link 1's signature on link 2"),
               {"index": 1, "side": "paying"}))
    sv.append((chain("sig_serving_only_bad", D, [drop(mut(eg, ["servingSig"], sigvars(dg, W.sk)[4][1]), ["payingSig"])],
                     fault("CHAIN_SIG", index=0, side="serving", inner=inner("E_SIG_SIGNER")),
                     note="a slot present is verified even where the other is absent"), {"side": "serving"}))
    g.boundary("5.2 each present slot verifies", [("chain_one_link", CB), ("chain_one_link_by_call", CB), ("chain_one_link_open", CB)], sv)
    s = chain("sig_serving_before_paying", D, [mut(mut(eg, ["servingSig"], sigvars(dg, W.sk)[0][1]), ["payingSig"], sigvars(dg, W.pk)[4][1])],
              fault("CHAIN_SIG", index=0, side="serving", inner=inner("E_SIG_V")))
    g.boundary("5.2 serving slot before paying slot", [("chain_sig_paying_signer", {"side": "paying"})], [(s, {"side": "serving"})])
    # s5.2 step 13: each present slot is verified against the key handed with its link, the side's key in
    # office for that link, and against no other.  W.ok_ stands for the serving side's later key and W.pk2 for
    # the paying side's.
    SS = lambda i, side: {"token": "CHAIN_SIG", "index": i, "side": side, "inner": {"token": "E_SIG_SIGNER"}}  # noqa: E731
    mk_ok, mk_bad = [], []
    L = Links(D)
    L.add([item(1, 1)], office=(W.ok_, None))
    mk_ok.append((bound("key_in_office_signs_serving", L, "the serving side's record has moved: its key in office signs link 1 and is handed with it"), CB))
    L = Links(D)
    L.add([item(1, 1)], office=(W.ok_, None), handed=(W.serving, W.paying))
    mk_bad.append((refuse("key_in_office_signs_recorded_handed_serving", L, "CHAIN_SIG", 0, side="serving", inner=inner("E_SIG_SIGNER"),
                          note="the key in office signs and the recorded key is handed"), SS(0, "serving")))
    L = Links(D)
    L.add([item(1, 1)], handed=(W.other, W.paying))
    mk_bad.append((refuse("recorded_key_signs_after_move_serving", L, "CHAIN_SIG", 0, side="serving", inner=inner("E_SIG_SIGNER"),
                          note="the recorded key signs and another key is handed"), SS(0, "serving")))
    L = Links(D)
    L.add([item(1, 1)], office=(None, W.pk2))
    mk_ok.append((bound("key_in_office_signs_paying", L), CB))
    L = Links(D)
    L.add([item(1, 1)], office=(None, W.pk2), handed=(W.serving, W.paying))
    mk_bad.append((refuse("key_in_office_signs_recorded_handed_paying", L, "CHAIN_SIG", 0, side="paying", inner=inner("E_SIG_SIGNER")),
                   SS(0, "paying")))
    L = Links(D)
    L.add([item(1, 1)], handed=(W.serving, W.paying2))
    mk_bad.append((refuse("recorded_key_signs_after_move_paying", L, "CHAIN_SIG", 0, side="paying", inner=inner("E_SIG_SIGNER")),
                   SS(0, "paying")))
    # a move between two links: each link under the keys in office when it was made
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(2, 1)], office=(W.ok_, W.pk2))
    mk_ok.append((bound("two_links_each_under_its_own_keys", L, "link 1 under the recorded keys, link 2 under the keys both sides moved to"), CB))
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(2, 1)], office=(W.ok_, W.pk2), handed=(W.serving, W.paying2))
    mk_bad.append((refuse("later_link_handed_the_earlier_key", L, "CHAIN_SIG", 1, side="serving", inner=inner("E_SIG_SIGNER"),
                          note="link 2 was signed after the move and is handed the key of before it"), SS(1, "serving")))
    L = Links(D)
    L.add([item(1, 1)], handed=(W.other, W.paying2))
    L.add([item(2, 1)], office=(W.ok_, W.pk2))
    mk_bad.append((refuse("earlier_link_handed_the_later_key", L, "CHAIN_SIG", 0, side="serving", inner=inner("E_SIG_SIGNER"),
                          note="link 1 was signed before the move and is handed the key of after it"), SS(0, "serving")))
    L = Links(D)
    L.add([item(1, 1)], office=(W.ok_, None))
    L.add([item(2, 1)])
    mk_ok.append((bound("two_links_the_keys_handed_decide", L, "the law reads no order among the keys: each link is decided under the two it is handed"), CB))
    L = Links(D)
    L.add([item(1, 1)], serving="", paying="", handed=(W.other, W.paying2))
    nk = [(bound("by_call_under_other_keys", L, "an empty slot reads no key"), CB)]
    L = Links(D)
    L.add([item(1, 1)], serving="", paying="", handed=(G.Z20, G.Z20))
    nk.append((bound("by_call_under_the_zero_keys", L), CB))
    L = Links(D)
    L.add([item(1, 1)], paying=None, handed=(W.serving, G.Z20))
    nk.append((bound("open_link_reads_the_present_slot_alone", L, "an absent slot reads no key"), CB))
    # the zero address is a 20-byte address like another: it names no recorded key and no call
    zk = []
    for side, handed in (("serving", (G.Z20, W.paying)), ("paying", (W.serving, G.Z20))):
        L = Links(D)
        L.add([item(1, 1)], handed=handed)
        zk.append((refuse("signed_slot_handed_the_zero_key_" + side, L, "CHAIN_SIG", 0, side=side, inner=inner("E_SIG_SIGNER"),
                          note="a signed slot under the zero key is a signature by another key"), SS(0, side)))
    mk_bad += zk
    g.boundary("5.2 an empty or absent slot reads no key", nk, zk)
    # the law reads no tie between the two keys of a link, nor between a key handed in and a key recorded
    L = Links(D)
    L.add([item(1, 1)], office=(W.ok_, W.ok_))
    mk_ok.append((bound("both_slots_under_one_key_in_office", L, "one key signs both slots and is handed for both sides"), CB))
    L = Links(D)
    L.add([item(1, 1)], office=(W.pk, None), handed=(W.paying, W.paying))
    mk_ok.append((bound("serving_slot_under_the_paying_recorded_key", L,
                        "the key handed for the serving side is the key the receipt records for the paying side"), CB))
    L = Links(D)
    L.add([item(1, 1)], office=(None, W.sk), handed=(W.serving, W.serving))
    mk_ok.append((bound("paying_slot_under_the_serving_recorded_key", L,
                        "the key handed for the paying side is the key the document records for the serving side"), CB))
    g.boundary("5.2 each present slot is verified against the key handed with its link", mk_ok, mk_bad)
    L = Links(D)
    L.add([item(1, 1)], paying=None)
    L.add([item(1, 1)])
    refuse("open_then_link", L, "CHAIN_OPEN", 0)
    L = Links(D)
    L.add([item(1, 1)], serving=None, paying=None)
    L.add([item(1, 1)], serving=None, paying=None)
    refuse("open_unsigned_then_link", L, "CHAIN_OPEN", 0)
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(1, 1)], serving=None)
    L.add([item(1, 1)])
    refuse("open_middle", L, "CHAIN_OPEN", 1)
    L = Links(D)
    L.add([item(1, 1)])
    L.add([item(1, 1)], serving=None)
    bound("open_last_of_two", L)
    g.boundary("5.2 only the last link may be open", [("chain_one_link_open", CB), ("chain_open_last_of_two", CB), ("chain_one_link_unsigned_empty", CB)],
               [("chain_open_then_link", {"token": "CHAIN_OPEN", "index": 0}), ("chain_open_unsigned_then_link", {"token": "CHAIN_OPEN", "index": 0}),
                ("chain_open_middle", {"token": "CHAIN_OPEN", "index": 1})])
    # order of the chain's tests
    bad_sig = sigvars(dg, W.sk)[4][1]
    L = Links(D)
    L.add([item(1, 1)], env_over={"v": "x"})
    chain("order_pack_envelope", D, L.envelopes(), fault("CHAIN_PACK", inner=inner("E_PACK_V")), pack=mut(D.pack, ["v"], "x"))
    L = Links(D1)
    L.add([item(1, 1)], env_over={"payingSig": 7})
    chain("order_envelope_instance", D, L.envelopes(), fault("CHAIN_ENVELOPE", index=0, inner=inner("E_ENV_PAYING_SIG")))
    L = Links(D1)
    L.add([item(1, 1)], seq=2)
    chain("order_instance_seq", D, L.envelopes(), fault("CHAIN_INSTANCE", index=0))
    L = Links(D)
    L.add([item(1, 1)], seq=2, prev=G.sha256(b"x"))
    refuse("order_seq_prev", L, "CHAIN_SEQ", 0)
    L = Links(D)
    L.add([], prev=G.sha256(b"x"), refsRemove=[5])
    refuse("order_prev_refs", L, "CHAIN_PREV", 0)
    L = Links(D)
    L.add([item(1, 2, period=5)] * 17, refsRemove=[5])
    refuse("order_refs_items", L, "CHAIN_REFS", 0)
    L = Links(D)
    L.add([item(1, 2, period=5)] * 17 + [item(-W.fee - 1, 1)])
    refuse("order_items_dues", L, "CHAIN_ITEMS", 0)
    L = Links(D)
    L.add([item(-W.fee - 1, 1)], n=1, extra=-1)
    refuse("order_dues_deposit", L, "CHAIN_DUES", 0)
    L = Links(DA)
    L.add([], n=1, extra=-1, bond=0)
    refuse("order_deposit_bond", L, "CHAIN_DEPOSIT", 0)
    DAC = Deal(W, mut(ADV, ["candidates"], [W.cand("judge", W.judge, W.quote(amountCap=CAP))]))
    L = Links(DAC)
    L.add([item(CAP, 1)], bond=0)
    refuse("order_bond_cap", L, "CHAIN_BOND", 0)
    L = Links(DC)
    L.add([item(CAP, 1), item(IMAX, 0, at=0), item(IMAX, 0, at=0)])
    refuse("order_cap_overflow", L, "CHAIN_CAP", 0)
    L = Links(DRF)
    L.add([item(IMAX, 0, at=0), item(1, 0, at=0)], serving=bad_sig)
    refuse("order_overflow_sig", L, "CHAIN_OVERFLOW", 0)
    L = Links(D)
    L.add([item(250000, 1)], serving=bad_sig, paying=None)
    L.add([item(1, 1)])
    refuse("order_sig_open", L, "CHAIN_SIG", 0, side="serving", inner=inner("E_SIG_SIGNER"))
    L = Links(D)
    L.add([item(1, 1)], paying=None)
    chain("order_open_before_next_link", D, L.envelopes() + [b"not json"], fault("CHAIN_OPEN", index=0),
          note="link 1 is decided in full before link 2 is read")
    L = Links(D)
    L.add([item(-W.fee - 1, 1)])
    chain("order_link_before_next", D, L.envelopes() + [b"not json"], fault("CHAIN_DUES", index=0))
    orders = ["pack_envelope", "envelope_instance", "instance_seq", "seq_prev", "prev_refs", "refs_items", "items_dues", "dues_deposit",
              "deposit_bond", "bond_cap", "cap_overflow", "overflow_sig", "sig_open", "open_before_next_link", "link_before_next"]
    for o in orders:
        g.boundary("5.2 order (%s)" % o, [("chain_one_link", CB)], [("chain_order_" + o, {"ok": False})])

    # ------------------------------------------------------------------ misuse
    okp = "@packs/head_only.json"
    m = [("misuse_no_command", "", []), ("misuse_unknown", "bind", [okp]), ("misuse_check_no_arg", "check", []),
         ("misuse_check_unreadable", "check", ["@amendments/absent.md"]), ("misuse_envelope_two", "envelope", [okp, okp]),
         ("misuse_chain_no_pack", "chain", []), ("misuse_chain_unreadable_pack", "chain", ["@packs/absent.json"]),
         ("misuse_chain_unreadable_link", "chain", [okp, "@chains/absent.json", W.serving, W.paying]),
         ("misuse_chain_link_without_keys", "chain", [okp, "@chains/one_link/1.json"]),
         ("misuse_chain_link_one_key", "chain", [okp, "@chains/one_link/1.json", W.serving]),
         ("misuse_chain_key_short", "chain", [okp, "@chains/one_link/1.json", "0x1234", W.paying]),
         ("misuse_chain_key_upper", "chain", [okp, "@chains/one_link/1.json", W.serving, "0x" + "AB" * 20]),
         ("misuse_chain_key_before_file", "chain", [okp, "@chains/absent.json", W.serving, "paying"]),
         ("misuse_chain_key_short_refused_pack", "chain",
          [g.write("packs/misuse_refused.json", b"{}"), "@chains/one_link/1.json", "0x1234", W.paying]),
         ("misuse_chain_key_upper_refused_pack", "chain",
          ["@packs/misuse_refused.json", "@chains/one_link/1.json", W.serving, "0x" + "AB" * 20]),
         # a command the law has no more is witnessed under the arguments it took
         ("misuse_encode_is_no_command", "encode", ["miknah-amend:", "@envelopes/env_ok.json"]),
         ("misuse_encode_uri_is_no_command", "encode", ["miknah://amend?a=", "@envelopes/env_ok.json"]),
         ("misuse_decode_is_no_command", "decode", ["@envelopes/env_ok.json"]),
         ("misuse_decode_text_is_no_command", "decode", ["@envelopes/env_text_short_prefix.json"])]
    for slug, cmd, args in m:
        if cmd == "":
            g.cases.append({"slug": slug, "cmd": "", "args": [], "predicted": MISUSE, "note": "no command at all"})
            g.slugs.add(slug)
        else:
            g.case(slug, cmd, args, MISUSE)
    g.boundary("harness: misuse exits 2 with no output", [("ok_base", T)], [(slug, {"exit": 2}) for slug, _, _ in m])
    return g


if __name__ == "__main__":
    gen = main()
    man = gen.finish()
    print("miknah.amendment/1 seed %d: %d cases, %d boundaries, %d unobservable"
          % (gen.seed, man["counts"]["cases"], man["counts"]["boundaries"], man["counts"]["unobservable"]))
