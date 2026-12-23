#!/usr/bin/env python3
"""The miknah.terms/1 corpus: every case with a hand-written prediction and
the boundary list (law s10.1) as manifest data.  `gen.py --seed N [--out
DIR]`; seed 1 is the committed corpus beside this file.  No prediction
passes through the criterion: values are computed by ../gencommon.py."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import gencommon as G  # noqa: E402
from gencommon import ok, fault, inner, pat, MISUSE, MAX, IMAX, IMIN, U32, cj, hx, unhx  # noqa: E402
from glcrypto import recover  # noqa: E402

from gencommon import (Z20, Z32, FIELD_P, FENCE, World, mut, drop, text, doc, offer_struct,  # noqa: E402
                       offer_values, contract_values, action_values)


def main():
    seed, out = G.parse_args(sys.argv[1:])
    g = G.Gen("miknah.terms/1", seed, out or HERE)
    W = World(g)
    B = W.base
    saved = {}

    def put(slug, raw):
        saved[slug] = raw
        return g.write("docs/%s.md" % slug, raw)

    def check(slug, raw, predicted, note=""):
        g.case(slug, "check", [put(slug, raw)], predicted, note)
        return slug

    docs = {}

    def accept(slug, d, note="", **kw):
        raw = doc(d, **kw)
        docs[slug] = d
        return check(slug, raw, ok(annexes=len(d["annexes"]), candidates=len(d["candidates"]),
                                   stage="offer" if d["candidates"] else "draft",
                                   termsHash=hx(G.sha256(raw))), note)

    def reject(slug, d, predicted, note="", **kw):
        return check(slug, doc(d, **kw), predicted, note)

    bounds = {}
    T = {"ok": True}

    def bd(name, side, slug, predicted):
        bounds.setdefault(name, {"pass": [], "fail": []})[side].append((slug, pat(predicted)))

    def P(name, slug):
        """Record an accepted check case on a boundary's pass side."""
        bd(name, "pass", slug, {"exit": 0, "stdout": cj({"ok": True})})

    def F(name, slug, predicted):
        bd(name, "fail", slug, predicted)

    # ------------------------------------------------------------------ s2.2 fences
    accept("ok_base", B)
    accept("ok_draft", mut(B, ["candidates"], []), "a draft: no candidate")
    accept("ok_fence_first_line", B, pre="")
    accept("ok_no_trailing_newline", B, post="")
    accept("ok_second_closing_fence", B, post="\n```\ncode\n```\n")
    accept("ok_other_fences_before", B, pre="```json\n{}\n```\n\n")
    accept("ok_cr_in_prose", B, pre="line\r\nline\r\n\n")
    raw = doc(B)
    check("utf8_bad_in_prose", b"\xff" + raw, fault("E_TERMS_UTF8"))
    check("utf8_bad_in_block", text(cj(B)).replace(b'"v":', b'"\xc3v":', 1), fault("E_TERMS_UTF8"),
          "an invalid byte inside the block is E_TERMS_UTF8, never E_UTF8")
    check("utf8_bad_no_fence", b"no fence \xc0\xaf here", fault("E_TERMS_UTF8"),
          "UTF-8 before the fence test")
    check("utf8_surrogate", "prose \ud800".encode("utf-8", "surrogatepass") + raw,
          fault("E_TERMS_UTF8"))
    check("utf8_overlong", b"\xe0\x80\x80" + raw, fault("E_TERMS_UTF8"))
    check("block_none", b"# Terms\n\nno machine block\n", fault("E_TERMS_BLOCK"))
    check("block_empty_file", b"", fault("E_TERMS_BLOCK"))
    check("block_closing_only", b"prose\n```\n" + cj(B).encode() + b"\n```\n",
          fault("E_TERMS_BLOCK"), "a closing fence alone opens nothing")
    check("block_crlf", raw.replace(b"\n", b"\r\n"), fault("E_TERMS_BLOCK"),
          "CRLF: the carriage return is a byte of the fence line")
    check("block_fence_trailing_space", text(cj(B), fence=FENCE + " "), fault("E_TERMS_BLOCK"))
    check("block_fence_indented", text(cj(B), fence=" " + FENCE), fault("E_TERMS_BLOCK"))
    check("block_fence_other_version", text(cj(B), fence="```miknah.terms/2"),
          fault("E_TERMS_BLOCK"))
    check("block_fence_four_ticks", text(cj(B), fence="`" + FENCE), fault("E_TERMS_BLOCK"))
    check("fences_two", raw + raw, fault("E_TERMS_FENCES"))
    check("fences_two_unclosed", (FENCE + "\n" + FENCE + "\n").encode(), fault("E_TERMS_FENCES"),
          "two opening fences and no closing one: the count is decided first")
    check("fences_quoted_in_prose", text(cj(B), post="\nThe block opens with:\n" + FENCE + "\n"),
          fault("E_TERMS_FENCES"))
    check("unclosed", (FENCE + "\n" + cj(B) + "\n").encode(), fault("E_TERMS_UNCLOSED"))
    check("unclosed_fence_last_line", ("prose\n" + FENCE).encode(), fault("E_TERMS_UNCLOSED"))
    check("unclosed_closing_before", ("```\n" + FENCE + "\n" + cj(B)).encode(),
          fault("E_TERMS_UNCLOSED"), "a closing fence before the opening one closes nothing")
    check("unclosed_closing_indented", (FENCE + "\n" + cj(B) + "\n ```\n").encode(),
          fault("E_TERMS_UNCLOSED"))
    check("unclosed_noncanonical_block", (FENCE + "\n{ }\n").encode(), fault("E_TERMS_UNCLOSED"),
          "the fences are decided before canonical(block)")
    g.boundary("2.2 valid UTF-8", [("ok_base", {"ok": True})],
               [(s, {"token": "E_TERMS_UTF8"}) for s in
                ("utf8_bad_in_prose", "utf8_bad_in_block", "utf8_surrogate", "utf8_overlong")])
    g.boundary("2.4 UTF-8 before fences", [("block_none", {"token": "E_TERMS_BLOCK"})],
               [("utf8_bad_no_fence", {"token": "E_TERMS_UTF8"})])
    g.boundary("2.2 opening fence byte-equal", [("ok_base", {"ok": True}), ("ok_fence_first_line", {"ok": True})],
               [(s, {"token": "E_TERMS_BLOCK"}) for s in
                ("block_none", "block_crlf", "block_fence_trailing_space", "block_fence_indented",
                 "block_fence_other_version", "block_fence_four_ticks", "block_closing_only")])
    g.boundary("2.2 exactly one opening fence", [("ok_base", {"ok": True})],
               [("fences_two", {"token": "E_TERMS_FENCES"}),
                ("fences_quoted_in_prose", {"token": "E_TERMS_FENCES"})])
    g.boundary("2.4 fence count before closing fence", [("unclosed", {"token": "E_TERMS_UNCLOSED"})],
               [("fences_two_unclosed", {"token": "E_TERMS_FENCES"})])
    g.boundary("2.2 closing fence after the opening one",
               [("ok_base", {"ok": True}), ("ok_no_trailing_newline", {"ok": True}),
                ("ok_second_closing_fence", {"ok": True})],
               [(s, {"token": "E_TERMS_UNCLOSED"}) for s in
                ("unclosed", "unclosed_fence_last_line", "unclosed_closing_before",
                 "unclosed_closing_indented")])
    g.boundary("2.4 fences before canonical", [("canon_json_spaces", {"token": "E_NOT_CANONICAL"})],
               [("unclosed_noncanonical_block", {"token": "E_TERMS_UNCLOSED"})])

    # ------------------------------------------------------------------ canonical(block)
    check("canon_empty_block", (FENCE + "\n```\n").encode(), fault("E_JSON"),
          "a block of no lines is the empty byte string")
    check("canon_two_lines", text(cj(B)[:20] + "\n" + cj(B)[20:]), fault("E_JSON"),
          "a line feed inside the block is a raw control byte or whitespace")
    check("canon_json_spaces", text("{ }"), fault("E_NOT_CANONICAL"))
    check("canon_trailing_comma", text(cj(B)[:-1] + ",}"), fault("E_JSON"))
    check("canon_number", text(cj(mut(B, ["nonce"], 0)).replace('"nonce":0', '"nonce":01')),
          fault("E_NUMBER"))
    check("canon_number_2p53", text(cj(mut(B, ["nonce"], 0)).replace('"nonce":0', '"nonce":9007199254740992')),
          fault("E_NUMBER"), "an int above 2^53 - 1 is refused by canonical form")
    check("canon_depth", text("[" * 129 + "]" * 129), fault("E_DEPTH"))
    check("canon_dup_key", text(cj(B)[:-1] + ',"v":"miknah.terms/1"}'), fault("E_DUP_KEY"))
    check("canon_key_charset", text(cj(B)[:-1] + ',"é":1}'), fault("E_KEY_CHARSET"))
    check("canon_value_charset", doc(mut(B, ["refs", 0, "id"], "café")),
          fault("E_VALUE_CHARSET"), "a skeleton string outside every prose subtree")
    check("canon_member_order", text('{"v":"miknah.terms/1","chainId":1}'), fault("E_NOT_CANONICAL"))
    check("canon_root_array_spaced", text("[1, 2]"), fault("E_NOT_CANONICAL"),
          "canonical form is decided before the root's shape")
    for tok, slug in (("E_JSON", "canon_trailing_comma"), ("E_NUMBER", "canon_number"),
                      ("E_DEPTH", "canon_depth"), ("E_DUP_KEY", "canon_dup_key"),
                      ("E_KEY_CHARSET", "canon_key_charset"),
                      ("E_VALUE_CHARSET", "canon_value_charset"),
                      ("E_NOT_CANONICAL", "canon_json_spaces")):
        g.boundary("galeed/1 3.5 %s in the block" % tok, [("ok_base", {"ok": True})],
                   [(slug, {"token": tok})])
    g.unobservable("galeed/1 3.5 E_UTF8 in the block",
                   "s2.4's first test decides UTF-8 over the whole document before canonical(block) runs")
    g.unobservable("int at most 2^53 - 1",
                   "galeed/1 s3.2 bounds every JSON integer; canonical(block) names E_NUMBER first (canon_number_2p53)")

    # ------------------------------------------------------------------ root, members
    check("root_array", text("[]"), fault("E_TERMS"))
    check("root_string", text('"miknah.terms/1"'), fault("E_TERMS"))
    check("root_null", text("null"), fault("E_TERMS"))
    g.boundary("2.4 root is an object", [("ok_base", {"ok": True})],
               [("root_array", {"token": "E_TERMS"}), ("root_string", {"token": "E_TERMS"}),
                ("root_null", {"token": "E_TERMS"})])
    g.boundary("2.4 canonical before root shape", [("root_array", {"token": "E_TERMS"})],
               [("canon_root_array_spaced", {"token": "E_NOT_CANONICAL"})])
    req = ["v", "chainId", "logic", "token", "servingKey", "servingPayout", "servingFund",
           "payingKey", "payingFund", "fee", "period", "inAdvance", "dueOffset",
           "depositPeriods", "depositExtra", "bond", "notice", "servingRowBy",
           "responseWindow", "followUpWindow", "claimTypes", "candidates", "annexes",
           "refs", "nonce", "expiry"]
    miss = []
    for k in req:
        miss.append(reject("missing_" + k, drop(B, [k]), fault("E_TERMS_MISSING")))
    reject("missing_empty_object", {}, fault("E_TERMS_MISSING"))
    reject("missing_and_extra", mut(drop(B, ["nonce"]), ["extra"], 1), fault("E_TERMS_MISSING"),
           "a missing member is named before a member beyond the list")
    reject("closed_extra", mut(B, ["extra"], 1), fault("E_TERMS_CLOSED"))
    reject("closed_extra_md", mut(B, ["zz_md"], "prosé"), fault("E_TERMS_CLOSED"),
           "an extra _md member is prose and then a member beyond the list")
    reject("closed_and_bad_v", mut(mut(B, ["extra"], 1), ["v"], "x"), fault("E_TERMS_CLOSED"))
    accept("ok_compliance", mut(B, ["compliance_md"], {"serving": "Société 中文",
                                                       "tax": {"id": "Ü-1", "n": [1, "é"]}}),
           "compliance_md opens a prose subtree; its members are untested")
    accept("ok_compliance_empty", mut(B, ["compliance_md"], {}))
    reject("compliance_string", mut(B, ["compliance_md"], "text"), fault("E_TERMS_COMPLIANCE"))
    reject("compliance_array", mut(B, ["compliance_md"], []), fault("E_TERMS_COMPLIANCE"))
    reject("compliance_null", mut(B, ["compliance_md"], None), fault("E_TERMS_COMPLIANCE"))
    g.boundary("2.3 twenty-six required members", [("ok_base", {"ok": True})],
               [(s, {"token": "E_TERMS_MISSING"}) for s in miss + ["missing_empty_object"]])
    g.boundary("2.4 missing before closed", [("closed_extra", {"token": "E_TERMS_CLOSED"})],
               [("missing_and_extra", {"token": "E_TERMS_MISSING"})])
    g.boundary("2.3 no member beyond the twenty-seven",
               [("ok_base", {"ok": True}), ("ok_compliance", {"ok": True})],
               [("closed_extra", {"token": "E_TERMS_CLOSED"}), ("closed_extra_md", {"token": "E_TERMS_CLOSED"})])
    g.boundary("2.3 compliance_md an object where present",
               [("ok_compliance", {"ok": True}), ("ok_compliance_empty", {"ok": True}),
                ("ok_base", {"ok": True})],
               [(s, {"token": "E_TERMS_COMPLIANCE"}) for s in
                ("compliance_string", "compliance_array", "compliance_null")])

    # ------------------------------------------------------------------ the rows of s2.3
    up = W.logic[:2] + W.logic[2:].upper()
    hex20_bad = [("upper", up if up != W.logic else "0x" + "AB" * 20), ("short", W.logic[:-2]),
                 ("long", W.logic + "00"), ("noprefix", W.logic[2:] + "00"),
                 ("int", 7), ("null", None), ("zero", Z20)]
    u32_bad = [("over", U32 + 1), ("string", "5"), ("bool", True), ("null", None)]
    dec_bad = [("int", 5), ("leadzero", "01"), ("neg", "-1"), ("plus", "+1"), ("empty", ""),
               ("over", str(MAX + 1)), ("hex", "0x10"), ("space", "1 "), ("null", None)]
    rows = []   # (token, key, [(label, value)], extra mutations for the first break)

    def row(token, key, bad, good=()):
        rows.append((token, key, bad, good))

    row("E_TERMS_V", "v", [("other", "miknah.terms/2"), ("int", 1), ("case", "MIKNAH.terms/1"),
                           ("null", None)])
    row("E_TERMS_CHAIN", "chainId", [("string", "1"), ("bool", True), ("null", None)],
        [("zero", 0), ("max", G.INT_MAX)])
    row("E_TERMS_LOGIC", "logic", hex20_bad)
    row("E_TERMS_TOKEN", "token", [(a, b) for a, b in hex20_bad if a != "zero"] + [("zero", Z20)])
    row("E_TERMS_SERVING", "servingKey", hex20_bad)
    row("E_TERMS_SERVING_PAYOUT", "servingPayout", hex20_bad)
    row("E_TERMS_SERVING_FUND", "servingFund", hex20_bad)
    row("E_TERMS_PAYING", "payingKey", [(a, b) for a, b in hex20_bad if a != "zero"])
    row("E_TERMS_PAYING_FUND", "payingFund", [(a, b) for a, b in hex20_bad if a != "zero"])
    row("E_TERMS_FEE", "fee", dec_bad + [("zero", "0")], [("one", "1")])
    row("E_TERMS_PERIOD", "period", u32_bad + [("zero", 0)], [("one", 1), ("max", U32)])
    row("E_TERMS_ADVANCE", "inAdvance", [("int", 1), ("string", "true"), ("null", None)])
    row("E_TERMS_DUE", "dueOffset", u32_bad, [("zero", 0), ("max", U32)])
    row("E_TERMS_DEPOSIT_PERIODS", "depositPeriods", u32_bad)
    row("E_TERMS_DEPOSIT_EXTRA", "depositExtra",
        [("int", 5), ("negzero", "-0"), ("plus", "+1"), ("dash", "-"), ("leadzero", "-01"),
         ("empty", ""), ("over", str(IMAX + 1)), ("under", str(IMIN - 1)), ("null", None)])
    row("E_TERMS_BOND", "bond", dec_bad, [("one", "1"), ("max", str(MAX))])
    row("E_TERMS_NOTICE", "notice", u32_bad + [("zero", 0)], [("one", 1), ("max", U32)])
    row("E_TERMS_ROW", "servingRowBy", [("two", 2), ("string", "0"), ("bool", False)],
        [("one", 1)])
    row("E_TERMS_RESPONSE", "responseWindow", u32_bad, [("zero", 0), ("max", U32)])
    row("E_TERMS_FOLLOWUP", "followUpWindow", u32_bad, [("zero", 0), ("max", U32)])
    row("E_TERMS_ANNEXES", "annexes",
        [("object", {}), ("string", "0x" + "ab" * 32), ("int", 1), ("bool", False), ("null", None)],
        [("empty", [])])
    row("E_TERMS_NONCE", "nonce", [("string", "1"), ("bool", True), ("null", None)],
        [("zero", 0), ("max", G.INT_MAX)])
    row("E_TERMS_EXPIRY", "expiry", [("string", "1"), ("bool", False), ("null", None)],
        [("zero", 0), ("max", G.INT_MAX)])
    for token, key, bad, good in rows:
        fails, passes = [], [("ok_base", {"ok": True})]
        for label, value in bad:
            fails.append((reject("row_%s_%s" % (key, label), mut(B, [key], value), fault(token)),
                          {"token": token}))
        for label, value in good:
            passes.append((accept("ok_%s_%s" % (key, label), mut(B, [key], value)), {"ok": True}))
        g.boundary("2.3 row %s" % key, passes, fails)

    # payingKey and payingFund rules; a named offer
    NAMED = mut(mut(B, ["payingKey"], W.paying), ["payingFund"], W.pfund)
    accept("ok_named", NAMED, "the offer names its paying side")
    accept("ok_fund_is_key", mut(B, ["servingFund"], W.serving))
    accept("ok_paying_fund_is_key", mut(NAMED, ["payingFund"], W.paying))
    accept("ok_funds_equal", mut(NAMED, ["payingFund"], W.sfund),
           "nothing forbids one fund address on both sides")
    reject("paying_equals_serving", mut(NAMED, ["payingKey"], W.serving), fault("E_TERMS_PAYING"))
    reject("paying_fund_zero_with_key", mut(NAMED, ["payingFund"], Z20), fault("E_TERMS_PAYING_FUND"))
    reject("paying_fund_without_key", mut(B, ["payingFund"], W.pfund), fault("E_TERMS_PAYING_FUND"))
    g.boundary("2.3 payingKey differs from servingKey where nonzero",
               [("ok_named", {"ok": True}), ("ok_base", {"ok": True})],
               [("paying_equals_serving", {"token": "E_TERMS_PAYING"})])
    g.boundary("2.3 payingFund zero exactly where payingKey is zero",
               [("ok_named", {"ok": True}), ("ok_base", {"ok": True})],
               [("paying_fund_zero_with_key", {"token": "E_TERMS_PAYING_FUND"}),
                ("paying_fund_without_key", {"token": "E_TERMS_PAYING_FUND"})])

    # the deposit rule
    def dep(fee, periods, extra, **more):
        d = mut(mut(mut(B, ["fee"], str(fee)), ["depositPeriods"], periods), ["depositExtra"], str(extra))
        d = mut(d, ["candidates"], [W.cand("judge", W.judge, W.quote(premiumBps=0, feeFixed=0, feeBps=0))])
        for k, v in more.items():
            d = mut(d, [k], v)
        return d
    accept("ok_deposit_product_max", dep(MAX, 1, 0))
    reject("deposit_product_over", dep(2 ** 255, 2, 0), fault("E_TERMS_DEPOSIT"))
    reject("deposit_product_over_negative_extra", dep(2 ** 255, 2, IMIN), fault("E_TERMS_DEPOSIT"),
           "the product is bounded on its own: an extra that would bring the sum back in range does not save it")
    reject("deposit_product_just_over_negative_extra", dep(2 ** 255 + 1, 2, IMIN), fault("E_TERMS_DEPOSIT"),
           "the product is 2^256 + 2 while the sum, 2^255 + 2, lies in range")
    accept("ok_deposit_equals_fee", dep(W.fee, 1, 0))
    reject("deposit_below_fee", dep(W.fee, 1, -1), fault("E_TERMS_DEPOSIT"))
    accept("ok_deposit_zero_periods", dep(W.fee, 0, W.fee))
    reject("deposit_zero_periods_below", dep(W.fee, 0, W.fee - 1), fault("E_TERMS_DEPOSIT"))
    accept("ok_deposit_sum_max", dep(MAX - 5, 1, 5))
    reject("deposit_sum_over", dep(MAX - 5, 1, 6), fault("E_TERMS_DEPOSIT"))
    accept("ok_deposit_negative_extra", dep(W.fee, 3, -W.fee))
    accept("ok_deposit_extra_imax", dep(1, 0, IMAX), "depositExtra spelled at 2^255 - 1")
    accept("ok_deposit_extra_imin", dep(2 ** 254, 3, IMIN), "depositExtra spelled at -2^255: 3 * 2^254 - 2^255 is the fee")
    g.boundary("2.3 deposit rule: product at most 2^256 - 1",
               [("ok_deposit_product_max", {"ok": True})],
               [("deposit_product_over", {"token": "E_TERMS_DEPOSIT"}),
                ("deposit_product_over_negative_extra", {"token": "E_TERMS_DEPOSIT"}),
                ("deposit_product_just_over_negative_extra", {"token": "E_TERMS_DEPOSIT"})])
    g.boundary("2.3 deposit rule: sum at least fee",
               [("ok_deposit_equals_fee", {"ok": True}), ("ok_deposit_zero_periods", {"ok": True})],
               [("deposit_below_fee", {"token": "E_TERMS_DEPOSIT"}),
                ("deposit_zero_periods_below", {"token": "E_TERMS_DEPOSIT"})])
    g.boundary("2.3 deposit rule: sum at most 2^256 - 1", [("ok_deposit_sum_max", {"ok": True})],
               [("deposit_sum_over", {"token": "E_TERMS_DEPOSIT"})])
    g.boundary("1 sdec256 at most 2^255 - 1", [("ok_deposit_extra_imax", {"ok": True})],
               [("row_depositExtra_over", {"token": "E_TERMS_DEPOSIT_EXTRA"})])
    g.boundary("1 sdec256 at least -2^255", [("ok_deposit_extra_imin", {"ok": True})],
               [("row_depositExtra_under", {"token": "E_TERMS_DEPOSIT_EXTRA"})])
    g.boundary("1 sdec256 spelling", [("ok_deposit_negative_extra", {"ok": True})],
               [(s, {"token": "E_TERMS_DEPOSIT_EXTRA"}) for s in
                ("row_depositExtra_negzero", "row_depositExtra_plus", "row_depositExtra_dash",
                 "row_depositExtra_leadzero", "row_depositExtra_empty", "row_depositExtra_int")])
    g.boundary("1 dec256 at most 2^256 - 1", [("ok_bond_max", {"ok": True}), ("ok_deposit_product_max", {"ok": True})],
               [("row_bond_over", {"token": "E_TERMS_BOND"}), ("row_fee_over", {"token": "E_TERMS_FEE"})])
    g.boundary("1 dec256 spelling", [("ok_fee_one", {"ok": True})],
               [(s, {"token": "E_TERMS_FEE"}) for s in
                ("row_fee_int", "row_fee_leadzero", "row_fee_neg", "row_fee_plus", "row_fee_empty",
                 "row_fee_hex", "row_fee_space")])
    g.boundary("1 u32 at most 4294967295", [("ok_period_max", {"ok": True})],
               [("row_period_over", {"token": "E_TERMS_PERIOD"})])
    g.boundary("1 hex20 form", [("ok_base", {"ok": True})],
               [(s, {"token": "E_TERMS_LOGIC"}) for s in
                ("row_logic_upper", "row_logic_short", "row_logic_long", "row_logic_noprefix")])
    # bond rule
    ADV = mut(mut(B, ["inAdvance"], True), ["bond"], "1")
    ADV = mut(ADV, ["claimTypes", 1, "ladder", 1, "prepaidBps"], 10000)
    accept("ok_in_advance", ADV, "payment in advance with a bond and a prepaid rung")
    reject("bond_zero_in_advance", mut(ADV, ["bond"], "0"), fault("E_TERMS_BOND"))
    ADVN = mut(mut(ADV, ["payingKey"], W.paying), ["payingFund"], W.pfund)
    accept("ok_in_advance_named", ADVN)
    reject("bond_zero_in_advance_named", mut(ADVN, ["bond"], "0"), fault("E_TERMS_BOND"),
           "an offer that names its paying side")
    g.boundary("2.3 bond nonzero where inAdvance", [("ok_in_advance", {"ok": True}), ("ok_base", {"ok": True}),
                                                    ("ok_in_advance_named", {"ok": True})],
               [("bond_zero_in_advance", {"token": "E_TERMS_BOND"}), ("bond_zero_in_advance_named", {"token": "E_TERMS_BOND"})])

    # adjacent rows: the earlier row's token wins
    order = [("E_TERMS_V", ["v"], 7), ("E_TERMS_CHAIN", ["chainId"], "1"),
             ("E_TERMS_LOGIC", ["logic"], 7), ("E_TERMS_TOKEN", ["token"], 7),
             ("E_TERMS_SERVING", ["servingKey"], 7), ("E_TERMS_SERVING_PAYOUT", ["servingPayout"], 7),
             ("E_TERMS_SERVING_FUND", ["servingFund"], 7), ("E_TERMS_PAYING", ["payingKey"], 7),
             ("E_TERMS_PAYING_FUND", ["payingFund"], 7), ("E_TERMS_FEE", ["fee"], 7),
             ("E_TERMS_PERIOD", ["period"], "x"), ("E_TERMS_ADVANCE", ["inAdvance"], 1),
             ("E_TERMS_DUE", ["dueOffset"], "x"), ("E_TERMS_DEPOSIT_PERIODS", ["depositPeriods"], "x"),
             ("E_TERMS_DEPOSIT_EXTRA", ["depositExtra"], 7), ("E_TERMS_DEPOSIT", None, None),
             ("E_TERMS_BOND", ["bond"], 7), ("E_TERMS_NOTICE", ["notice"], "x"),
             ("E_TERMS_ROW", ["servingRowBy"], "x"), ("E_TERMS_RESPONSE", ["responseWindow"], "x"),
             ("E_TERMS_FOLLOWUP", ["followUpWindow"], "x"), ("E_TERMS_CLAIMS", ["claimTypes"], 7),
             ("E_TERMS_CANDIDATES", ["candidates"], 7), ("E_TERMS_ANNEXES", ["annexes"], 7),
             ("E_TERMS_REFS", ["refs"], 7), ("E_TERMS_NONCE", ["nonce"], "x"),
             ("E_TERMS_EXPIRY", ["expiry"], "x"), ("E_TERMS_COMPLIANCE", ["compliance_md"], 7)]

    def brk(d, item):
        token, path, value = item
        if token == "E_TERMS_DEPOSIT":
            return mut(mut(d, ["depositPeriods"], 1), ["depositExtra"], "-1")
        return mut(d, path, value)
    reject("order_closed_v", mut(mut(B, ["zz"], 1), ["v"], 7), fault("E_TERMS_CLOSED"))
    g.boundary("2.4 order: E_TERMS_CLOSED before E_TERMS_V", [("row_v_int", {"token": "E_TERMS_V"})],
               [("order_closed_v", {"token": "E_TERMS_CLOSED"})])
    for a, b in zip(order, order[1:]):
        if a[0] == "E_TERMS_DEPOSIT_EXTRA" and b[0] == "E_TERMS_DEPOSIT":
            d2 = mut(mut(mut(B, ["fee"], str(2 ** 255)), ["depositPeriods"], 2), ["depositExtra"], 7)
        elif a[0] == "E_TERMS_DEPOSIT_PERIODS" and b[0] == "E_TERMS_DEPOSIT_EXTRA":
            d2 = brk(brk(B, b), a)
        else:
            d2 = brk(brk(B, b), a)
        s = reject("order_%s_%s" % (a[0][8:].lower(), b[0][8:].lower()), d2, fault(a[0]))
        alone = reject("alone_%s_after_%s" % (b[0][8:].lower(), a[0][8:].lower()), brk(B, b), fault(b[0]))
        g.boundary("2.4 order: %s before %s" % (a[0], b[0]), [(alone, {"token": b[0]})],
                   [(s, {"token": a[0]})])

    # ------------------------------------------------------------------ claim types and rungs
    CT = ["claimTypes"]

    def ct(i, key, value):
        return mut(B, CT + [i, key], value)
    reject("claims_empty", mut(B, CT, []), fault("E_TERMS_CLAIMS"))
    reject("claims_object", mut(B, CT, {}), fault("E_TERMS_CLAIMS"))
    sixteen = [dict(B["claimTypes"][0], classHash=g.h32()) for _ in range(16)]
    accept("ok_claims_sixteen", mut(B, CT, sixteen))
    reject("claims_seventeen", mut(B, CT, sixteen + [dict(B["claimTypes"][0], classHash=g.h32())]),
           fault("E_TERMS_CLAIMS"))
    accept("ok_claims_one", mut(B, CT, B["claimTypes"][:1]))
    g.boundary("2.3 claimTypes one to sixteen",
               [("ok_claims_one", {"ok": True}), ("ok_claims_sixteen", {"ok": True})],
               [("claims_empty", {"token": "E_TERMS_CLAIMS"}), ("claims_seventeen", {"token": "E_TERMS_CLAIMS"}),
                ("claims_object", {"token": "E_TERMS_CLAIMS"})])
    crow = [("E_CLAIM", None), ("E_CLAIM_MISSING", None), ("E_CLAIM_CLOSED", None),
            ("E_CLAIM_CLAIMANT", "claimant"), ("E_CLAIM_WINDOW", "claimWindow"),
            ("E_CLAIM_CLASS", "classHash"), ("E_CLAIM_LADDER", "ladder"),
            ("E_CLAIM_NOJUDGE", "noJudgeRung"), ("E_CLAIM_TITLE", "title_md")]
    reject("claim_not_object", mut(B, CT + [1], 7), fault("E_CLAIM", index=1))
    reject("claim_array", mut(B, CT + [0], []), fault("E_CLAIM", index=0))
    cm = []
    for k in ("claimant", "claimWindow", "classHash", "ladder", "noJudgeRung"):
        cm.append(reject("claim_missing_" + k, drop(B, CT + [1, k]), fault("E_CLAIM_MISSING", index=1)))
    reject("claim_extra", ct(0, "extra", 1), fault("E_CLAIM_CLOSED", index=0))
    reject("claim_missing_and_extra", mut(drop(B, CT + [0, "ladder"]), CT + [0, "extra"], 1),
           fault("E_CLAIM_MISSING", index=0))
    accept("ok_claim_title", ct(0, "title_md", "Unpaid dues — 欠费"))
    reject("claim_title_int", ct(0, "title_md", 5), fault("E_CLAIM_TITLE", index=0))
    reject("claim_title_null", ct(1, "title_md", None), fault("E_CLAIM_TITLE", index=1))
    cbad = {"claimant": [("two", 2), ("string", "0"), ("bool", False)],
            "claimWindow": [("over", U32 + 1), ("string", "1")],
            "classHash": [("zero", Z32), ("short", "0x" + "cd" * 31), ("upper", "0x" + "CD" * 32), ("int", 1)],
            "ladder": [("one", [W.rung()]), ("object", {}),
                       ("seventeen", [W.rung()] + [W.rung(fixed="1")] * 16)],
            "noJudgeRung": [("at_length", 3), ("string", "0"), ("null", None)]}
    ctok = dict((k, t) for t, k in crow if k)
    for k, bad in cbad.items():
        fails = []
        for label, value in bad:
            fails.append((reject("claim_%s_%s" % (k, label), ct(0, k, value), fault(ctok[k], index=0)),
                          {"token": ctok[k], "index": 0}))
        g.boundary("2.5 claim type row %s" % k, [("ok_base", {"ok": True})], fails)
    accept("ok_claimwindow_max", ct(0, "claimWindow", U32))
    accept("ok_claimwindow_zero", ct(0, "claimWindow", 0))
    accept("ok_ladder_two", ct(0, "ladder", B["claimTypes"][0]["ladder"][:2]))
    accept("ok_ladder_sixteen", mut(ct(0, "ladder", [W.rung()] + [W.rung(fixed=str(i)) for i in range(1, 16)]),
                                    CT + [0, "noJudgeRung"], 15))
    accept("ok_nojudge_zero", ct(0, "noJudgeRung", 0))
    accept("ok_nojudge_last", ct(0, "noJudgeRung", 2))
    n1 = len(B["claimTypes"][1]["ladder"])
    accept("ok_nojudge_last_second_type", mut(B, CT + [1, "noJudgeRung"], n1 - 1))
    reject("claim_noJudgeRung_at_length_second_type", mut(B, CT + [1, "noJudgeRung"], n1), fault("E_CLAIM_NOJUDGE", index=1))
    g.boundary("2.5 ladder two to sixteen rungs", [("ok_ladder_two", {"ok": True}), ("ok_ladder_sixteen", {"ok": True})],
               [("claim_ladder_one", {"token": "E_CLAIM_LADDER"}), ("claim_ladder_seventeen", {"token": "E_CLAIM_LADDER"})])
    g.boundary("2.5 noJudgeRung below the ladder's length",
               [("ok_nojudge_zero", {"ok": True}), ("ok_nojudge_last", {"ok": True}), ("ok_nojudge_last_second_type", {"ok": True})],
               [("claim_noJudgeRung_at_length", {"token": "E_CLAIM_NOJUDGE", "index": 0}),
                ("claim_noJudgeRung_at_length_second_type", {"token": "E_CLAIM_NOJUDGE", "index": 1})])
    g.boundary("2.5 claim type object, members",
               [("ok_base", {"ok": True}), ("ok_claim_title", {"ok": True})],
               [("claim_not_object", {"token": "E_CLAIM", "index": 1}), ("claim_array", {"token": "E_CLAIM"}),
                ("claim_extra", {"token": "E_CLAIM_CLOSED"}), ("claim_title_int", {"token": "E_CLAIM_TITLE"}),
                ("claim_title_null", {"token": "E_CLAIM_TITLE"})]
               + [(s, {"token": "E_CLAIM_MISSING", "index": 1}) for s in cm])
    g.boundary("2.5 claim type: missing before closed", [("claim_extra", {"token": "E_CLAIM_CLOSED"})],
               [("claim_missing_and_extra", {"token": "E_CLAIM_MISSING"})])
    # claim-type row order
    cseq = [("E_CLAIM_CLOSED", ["extra"], 1), ("E_CLAIM_CLAIMANT", ["claimant"], 2),
            ("E_CLAIM_WINDOW", ["claimWindow"], "x"), ("E_CLAIM_CLASS", ["classHash"], 7),
            ("E_CLAIM_LADDER", ["ladder"], 7), ("E_CLAIM_NOJUDGE", ["noJudgeRung"], 99),
            ("E_CLAIM_TITLE", ["title_md"], 7)]
    for a, b in zip(cseq, cseq[1:]):
        d2 = mut(mut(B, CT + [0] + b[1], b[2]), CT + [0] + a[1], a[2])
        s = reject("claim_order_%s_%s" % (a[0][8:].lower(), b[0][8:].lower()), d2, fault(a[0], index=0))
        g.boundary("2.5 claim type order: %s before %s" % (a[0], b[0]),
                   [("ok_base", {"ok": True})], [(s, {"token": a[0], "index": 0})])
    # the rung table
    R = CT + [0, "ladder"]

    def rg(j, key, value, i=0):
        return mut(B, CT + [i, "ladder", j, key], value)

    def rf(token, j=None, i=0):
        return fault("E_CLAIM_RUNG", index=i, inner=inner(token, index=j))
    reject("rung_not_object", mut(B, R + [1], 7), rf("E_RUNG", 1))
    rm = []
    for k in ("unpaidBps", "noticeBps", "periods", "escrowBps", "prepaidBps", "fixed", "feeBearer"):
        rm.append(reject("rung_missing_" + k, drop(B, R + [2, k]), rf("E_RUNG_MISSING", 2)))
    reject("rung_extra", rg(1, "extra", 1), rf("E_RUNG_CLOSED", 1))
    reject("rung_missing_and_extra", mut(drop(B, R + [1, "fixed"]), R + [1, "extra"], 1), rf("E_RUNG_MISSING", 1))
    accept("ok_rung_note", rg(1, "note_md", "full dues — 全额"))
    reject("rung_note_int", rg(1, "note_md", 1), rf("E_RUNG_NOTE", 1))
    rtok = {"unpaidBps": "E_RUNG_UNPAID", "noticeBps": "E_RUNG_NOTICE", "periods": "E_RUNG_PERIODS",
            "escrowBps": "E_RUNG_ESCROW", "prepaidBps": "E_RUNG_PREPAID", "fixed": "E_RUNG_FIXED",
            "feeBearer": "E_RUNG_BEARER"}
    for k in ("unpaidBps", "noticeBps", "escrowBps"):
        okc = accept("ok_rung_%s_10000" % k, rg(2, k, 10000))
        f1 = reject("rung_%s_10001" % k, rg(2, k, 10001), rf(rtok[k], 2))
        f2 = reject("rung_%s_string" % k, rg(2, k, "1"), rf(rtok[k], 2))
        g.boundary("2.5 rung %s at most 10000" % k, [(okc, {"ok": True})],
                   [(f1, {"token": "E_CLAIM_RUNG", "inner": {"token": rtok[k], "index": 2}}),
                    (f2, {"token": "E_CLAIM_RUNG", "inner": {"token": rtok[k]}})])
    okc = accept("ok_rung_prepaid_10000", mut(ADV, CT + [1, "ladder", 1, "prepaidBps"], 10000))
    f1 = reject("rung_prepaid_10001", mut(ADV, CT + [1, "ladder", 1, "prepaidBps"], 10001), rf("E_RUNG_PREPAID", 1, 1))
    f2 = reject("rung_prepaid_bool", rg(1, "prepaidBps", True), rf("E_RUNG_PREPAID", 1))
    g.boundary("2.5 rung prepaidBps at most 10000", [(okc, {"ok": True})],
               [(f1, {"token": "E_CLAIM_RUNG", "index": 1, "inner": {"token": "E_RUNG_PREPAID", "index": 1}}),
                (f2, {"token": "E_CLAIM_RUNG", "inner": {"token": "E_RUNG_PREPAID"}})])
    okc = accept("ok_rung_periods_max", rg(2, "periods", U32))
    f1 = reject("rung_periods_over", rg(2, "periods", U32 + 1), rf("E_RUNG_PERIODS", 2))
    g.boundary("2.5 rung periods a u32", [(okc, {"ok": True})],
               [(f1, {"token": "E_CLAIM_RUNG", "inner": {"token": "E_RUNG_PERIODS", "index": 2}})])
    okc = accept("ok_rung_fixed_max", rg(2, "fixed", str(MAX)))
    f1 = reject("rung_fixed_over", rg(2, "fixed", str(MAX + 1)), rf("E_RUNG_FIXED", 2))
    f2 = reject("rung_fixed_int", rg(2, "fixed", 5), rf("E_RUNG_FIXED", 2))
    g.boundary("2.5 rung fixed a dec256", [(okc, {"ok": True})],
               [(f1, {"token": "E_CLAIM_RUNG", "inner": {"token": "E_RUNG_FIXED"}}),
                (f2, {"token": "E_CLAIM_RUNG", "inner": {"token": "E_RUNG_FIXED"}})])
    okc = accept("ok_rung_bearer_one", rg(0, "feeBearer", 1))
    f1 = reject("rung_bearer_two", rg(0, "feeBearer", 2), rf("E_RUNG_BEARER", 0))
    g.boundary("2.5 rung feeBearer at most 1", [(okc, {"ok": True})],
               [(f1, {"token": "E_CLAIM_RUNG", "inner": {"token": "E_RUNG_BEARER", "index": 0}})])
    g.boundary("2.5 rung object, members", [("ok_base", {"ok": True}), ("ok_rung_note", {"ok": True})],
               [("rung_not_object", {"inner": {"token": "E_RUNG", "index": 1}}),
                ("rung_extra", {"inner": {"token": "E_RUNG_CLOSED", "index": 1}}),
                ("rung_note_int", {"inner": {"token": "E_RUNG_NOTE", "index": 1}})]
               + [(s, {"inner": {"token": "E_RUNG_MISSING", "index": 2}}) for s in rm])
    g.boundary("2.5 rung: missing before closed", [("rung_extra", {"inner": {"token": "E_RUNG_CLOSED"}})],
               [("rung_missing_and_extra", {"inner": {"token": "E_RUNG_MISSING"}})])
    # rung row order
    rseq = [("E_RUNG_CLOSED", "extra", 1), ("E_RUNG_UNPAID", "unpaidBps", 10001),
            ("E_RUNG_NOTICE", "noticeBps", 10001), ("E_RUNG_PERIODS", "periods", "x"),
            ("E_RUNG_ESCROW", "escrowBps", 10001), ("E_RUNG_PREPAID", "prepaidBps", 10001),
            ("E_RUNG_FIXED", "fixed", 7), ("E_RUNG_BEARER", "feeBearer", 2),
            ("E_RUNG_NOTE", "note_md", 7)]
    for a, b in zip(rseq, rseq[1:]):
        d2 = mut(rg(2, b[1], b[2]), R + [2, a[1]], a[2])
        s = reject("rung_order_%s_%s" % (a[0][7:].lower(), b[0][7:].lower()), d2, rf(a[0], 2))
        g.boundary("2.5 rung order: %s before %s" % (a[0], b[0]), [("ok_base", {"ok": True})],
                   [(s, {"inner": {"token": a[0], "index": 2}})])
    # the side rule
    side_ok, side_bad = [("ok_base", {"ok": True}), ("ok_in_advance", {"ok": True})], []
    for k in ("unpaidBps", "noticeBps"):
        side_bad.append((reject("side_%s_paying" % k, rg(1, k, 1, i=1), rf("E_RUNG_SIDE", 1, 1)),
                         {"index": 1, "inner": {"token": "E_RUNG_SIDE", "index": 1}}))
        side_bad.append((reject("side_%s_paying_advance" % k, mut(ADV, CT + [1, "ladder", 1, k], 1),
                                rf("E_RUNG_SIDE", 1, 1)), {"inner": {"token": "E_RUNG_SIDE"}}))
    side_bad.append((reject("side_prepaid_serving", rg(1, "prepaidBps", 1), rf("E_RUNG_SIDE", 1)),
                     {"index": 0, "inner": {"token": "E_RUNG_SIDE", "index": 1}}))
    side_bad.append((reject("side_prepaid_serving_advance", mut(ADV, CT + [0, "ladder", 1, "prepaidBps"], 1),
                            rf("E_RUNG_SIDE", 1)), {"inner": {"token": "E_RUNG_SIDE"}}))
    side_bad.append((reject("side_prepaid_paying_arrears", rg(1, "prepaidBps", 1, i=1), rf("E_RUNG_SIDE", 1, 1)),
                     {"inner": {"token": "E_RUNG_SIDE"}}))
    side_ok.append((accept("ok_side_paying_periods_escrow_fixed",
                           mut(B, CT + [1, "ladder", 1], W.rung(periods=3, escrowBps=10000, fixed="9"))),
                    {"ok": True}))
    g.boundary("2.5 rung side rule", side_ok, side_bad)
    reject("rung_order_note_side", mut(rg(1, "prepaidBps", 1), R + [1, "note_md"], 7), rf("E_RUNG_NOTE", 1))
    g.boundary("2.5 rung order: E_RUNG_NOTE before E_RUNG_SIDE", [("side_prepaid_serving", {"inner": {"token": "E_RUNG_SIDE"}})],
               [("rung_order_note_side", {"inner": {"token": "E_RUNG_NOTE"}})])
    # the two ladder-wide rules
    first_bad = []
    for k, v in (("unpaidBps", 1), ("noticeBps", 1), ("periods", 1), ("escrowBps", 1), ("fixed", "1")):
        first_bad.append((reject("ladder_first_" + k, rg(0, k, v), rf("E_LADDER_FIRST")),
                          {"inner": {"token": "E_LADDER_FIRST"}}))
    first_bad.append((reject("ladder_first_prepaid", mut(ADV, CT + [1, "ladder", 0, "prepaidBps"], 1),
                             rf("E_LADDER_FIRST", None, 1)), {"index": 1, "inner": {"token": "E_LADDER_FIRST"}}))
    g.boundary("2.5 rung 0 is empty", [("ok_base", {"ok": True}), ("ok_rung_bearer_one", {"ok": True})], first_bad)
    e1 = reject("ladder_empty_second", mut(B, R + [1], W.rung(feeBearer=1)), rf("E_LADDER_EMPTY", 1))
    e2 = reject("ladder_empty_last", mut(B, R + [2], W.rung()), rf("E_LADDER_EMPTY", 2))
    e3 = reject("ladder_empty_two", mut(mut(B, R + [1], W.rung()), R + [2], W.rung()), rf("E_LADDER_EMPTY", 1),
                "the first empty later rung is named")
    accept("ok_rung_periods_alone", mut(B, R + [1], W.rung(periods=1)), "a count of periods is a component like the others")
    accept("ok_rung_periods_alone_paying", mut(B, CT + [1, "ladder", 1], W.rung(periods=1)))
    g.boundary("2.5 no later rung is empty", [("ok_base", {"ok": True}), ("ok_rung_periods_alone", {"ok": True}),
                                              ("ok_rung_periods_alone_paying", {"ok": True})],
               [(e1, {"inner": {"token": "E_LADDER_EMPTY", "index": 1}}),
                (e2, {"inner": {"token": "E_LADDER_EMPTY", "index": 2}}),
                (e3, {"inner": {"token": "E_LADDER_EMPTY", "index": 1}})])
    s = reject("ladder_rung_before_first", mut(rg(0, "fixed", "1"), R + [2, "feeBearer"], 2), rf("E_RUNG_BEARER", 2))
    g.boundary("2.5 every rung's table before the ladder rules", [("ladder_first_fixed", {"inner": {"token": "E_LADDER_FIRST"}})],
               [(s, {"inner": {"token": "E_RUNG_BEARER", "index": 2}})])
    s = reject("ladder_first_before_empty", mut(rg(0, "fixed", "1"), R + [1], W.rung()), rf("E_LADDER_FIRST"))
    g.boundary("2.5 E_LADDER_FIRST before E_LADDER_EMPTY", [("ladder_empty_second", {"inner": {"token": "E_LADDER_EMPTY"}})],
               [(s, {"inner": {"token": "E_LADDER_FIRST"}})])
    s = reject("ladder_rung_first_faulting", mut(rg(1, "feeBearer", 2), R + [2, "unpaidBps"], 10001), rf("E_RUNG_BEARER", 1),
               "the first faulting rung is named, whatever row it fails")
    g.boundary("2.5 rungs in order", [("ok_base", {"ok": True})], [(s, {"inner": {"token": "E_RUNG_BEARER", "index": 1}})])
    s = reject("ladder_empty_before_nojudge", mut(mut(B, R + [2], W.rung()), CT + [0, "noJudgeRung"], 9), rf("E_LADDER_EMPTY", 2))
    g.boundary("2.5 ladder rules before noJudgeRung", [("claim_noJudgeRung_at_length", {"token": "E_CLAIM_NOJUDGE"})],
               [(s, {"token": "E_CLAIM_RUNG"})])
    s = reject("claim_order_ladder_nojudge_form", mut(ct(0, "ladder", 7), CT + [0, "noJudgeRung"], "x"),
               fault("E_CLAIM_LADDER", index=0), "noJudgeRung's form is decided with its bound, after the ladder")
    s2 = reject("ladder_rule_before_nojudge_form", mut(mut(B, R + [2], W.rung()), CT + [0, "noJudgeRung"], "x"),
                rf("E_LADDER_EMPTY", 2))
    g.boundary("2.5 the ladder before noJudgeRung's form", [("claim_noJudgeRung_string", {"token": "E_CLAIM_NOJUDGE"})],
               [(s, {"token": "E_CLAIM_LADDER"}), (s2, {"token": "E_CLAIM_RUNG"})])
    # elements in order; duplicates after every element
    s = reject("claims_first_faulting_element", mut(ct(0, "title_md", 7), CT + [1, "claimant"], 2),
               fault("E_CLAIM_TITLE", index=0), "element 0's last row before element 1's first")
    g.boundary("2.4 claim types in order", [("ok_base", {"ok": True})], [(s, {"token": "E_CLAIM_TITLE", "index": 0})])
    dup = mut(B, CT + [1, "classHash"], B["claimTypes"][0]["classHash"])
    reject("dup_class", dup, fault("E_TERMS_DUP_CLASS", index=1))
    three = mut(B, CT, B["claimTypes"] + [dict(B["claimTypes"][1], classHash=B["claimTypes"][1]["classHash"])])
    reject("dup_class_third", three, fault("E_TERMS_DUP_CLASS", index=2))
    four = B["claimTypes"] + [dict(B["claimTypes"][0]), dict(B["claimTypes"][1])]
    reject("dup_class_first_repeat", mut(B, CT, four), fault("E_TERMS_DUP_CLASS", index=2),
           "the first element that repeats an earlier classHash")
    g.boundary("2.4 no classHash repeated", [("ok_base", {"ok": True}), ("ok_claims_sixteen", {"ok": True})],
               [("dup_class", {"token": "E_TERMS_DUP_CLASS", "index": 1}),
                ("dup_class_third", {"token": "E_TERMS_DUP_CLASS", "index": 2}),
                ("dup_class_first_repeat", {"token": "E_TERMS_DUP_CLASS", "index": 2})])
    s = reject("dup_class_after_elements", mut(dup, CT + [1, "title_md"], 7), fault("E_CLAIM_TITLE", index=1))
    g.boundary("2.4 every claim type before the classHash test", [("dup_class", {"token": "E_TERMS_DUP_CLASS"})],
               [(s, {"token": "E_CLAIM_TITLE"})])
    s = reject("dup_class_before_candidates", mut(dup, ["candidates"], 7), fault("E_TERMS_DUP_CLASS", index=1))
    g.boundary("2.4 classHash test before candidates", [("row_v_int", {"token": "E_TERMS_V"})],
               [(s, {"token": "E_TERMS_DUP_CLASS"})])

    # ------------------------------------------------------------------ candidates
    CA = ["candidates"]

    def ca(i, key, value):
        return mut(B, CA + [i, key], value)
    reject("candidates_object", mut(B, CA, {}), fault("E_TERMS_CANDIDATES"))
    thirty2 = [W.cand("judge", g.addr(), W.qd) for _ in range(16)] + [W.cand("guild", g.addr(), W.qd) for _ in range(16)]
    accept("ok_candidates_thirty_two", mut(B, CA, thirty2))
    reject("candidates_thirty_three", mut(B, CA, thirty2 + [W.cand("guild", g.addr(), W.qd)]),
           fault("E_TERMS_CANDIDATES"))
    g.boundary("2.3 candidates at most thirty-two", [("ok_draft", {"ok": True, "candidates": 0}), ("ok_candidates_thirty_two", {"ok": True})],
               [("candidates_thirty_three", {"token": "E_TERMS_CANDIDATES"}), ("candidates_object", {"token": "E_TERMS_CANDIDATES"})])
    reject("cand_not_object", mut(B, CA + [2], "x"), fault("E_CANDIDATE", index=2))
    reject("cand_both", ca(0, "guild", W.guild2), fault("E_CANDIDATE_FORM", index=0))
    reject("cand_neither", drop(B, CA + [1, "guild"]), fault("E_CANDIDATE_FORM", index=1))
    reject("cand_empty_object", mut(B, CA + [0], {}), fault("E_CANDIDATE_FORM", index=0))
    reject("cand_missing_amanah", drop(B, CA + [0, "amanahHash"]), fault("E_CANDIDATE_MISSING", index=0))
    reject("cand_missing_quote", drop(B, CA + [1, "quote"]), fault("E_CANDIDATE_MISSING", index=1))
    reject("cand_extra", ca(0, "source", "galeed:guild:1:" + W.guild), fault("E_CANDIDATE_CLOSED", index=0))
    reject("cand_form_before_missing", drop(drop(B, CA + [1, "guild"]), CA + [1, "quote"]), fault("E_CANDIDATE_FORM", index=1))
    reject("cand_missing_before_closed", mut(drop(B, CA + [0, "quote"]), CA + [0, "extra"], 1), fault("E_CANDIDATE_MISSING", index=0))
    g.boundary("2.5 candidate object and form",
               [("ok_base", {"ok": True})],
               [("cand_not_object", {"token": "E_CANDIDATE", "index": 2}), ("cand_both", {"token": "E_CANDIDATE_FORM"}),
                ("cand_neither", {"token": "E_CANDIDATE_FORM", "index": 1}), ("cand_empty_object", {"token": "E_CANDIDATE_FORM"})])
    g.boundary("2.5 candidate members", [("ok_base", {"ok": True})],
               [("cand_missing_amanah", {"token": "E_CANDIDATE_MISSING"}), ("cand_missing_quote", {"token": "E_CANDIDATE_MISSING"}),
                ("cand_extra", {"token": "E_CANDIDATE_CLOSED"})])
    g.boundary("2.5 candidate: form before missing before closed",
               [("cand_missing_quote", {"token": "E_CANDIDATE_MISSING"}), ("cand_extra", {"token": "E_CANDIDATE_CLOSED"})],
               [("cand_form_before_missing", {"token": "E_CANDIDATE_FORM"}), ("cand_missing_before_closed", {"token": "E_CANDIDATE_MISSING"})])
    ab = []
    for label, value in [(a, b) for a, b in hex20_bad]:
        ab.append((reject("cand_judge_" + label, ca(0, "judge", value), fault("E_CANDIDATE_ADDRESS", index=0)),
                   {"token": "E_CANDIDATE_ADDRESS", "index": 0}))
    ab.append((reject("cand_guild_zero", ca(1, "guild", Z20), fault("E_CANDIDATE_ADDRESS", index=1)),
               {"token": "E_CANDIDATE_ADDRESS", "index": 1}))
    ab.append((reject("cand_guild_upper", ca(1, "guild", "0x" + "EF" * 20), fault("E_CANDIDATE_ADDRESS", index=1)),
               {"token": "E_CANDIDATE_ADDRESS", "index": 1}))
    ab.append((reject("cand_judge_is_serving", ca(2, "judge", W.serving), fault("E_CANDIDATE_ADDRESS", index=2)),
               {"token": "E_CANDIDATE_ADDRESS", "index": 2}))
    ab.append((reject("cand_judge_is_paying", mut(NAMED, CA + [0, "judge"], W.paying), fault("E_CANDIDATE_ADDRESS", index=0)),
               {"token": "E_CANDIDATE_ADDRESS", "index": 0}))
    ab.append((reject("cand_judge_is_paying_later_candidate", mut(NAMED, CA + [2, "judge"], W.paying),
                      fault("E_CANDIDATE_ADDRESS", index=2)), {"token": "E_CANDIDATE_ADDRESS", "index": 2}))
    okg = [(accept("ok_guild_is_serving", ca(1, "guild", W.serving), "a guild's address is tested for form and zero alone"), {"ok": True}),
           (accept("ok_guild_is_paying", mut(NAMED, CA + [1, "guild"], W.paying)), {"ok": True}),
           (accept("ok_judge_and_guild_one_address", ca(1, "guild", W.judge),
                   "a named judge and a guild may carry one address"), {"ok": True})]
    g.boundary("2.5 candidate address", okg + [("ok_base", {"ok": True})], ab)
    am = []
    for label, value in (("zero", Z32), ("short", "0x" + "ab" * 31), ("int", 1)):
        am.append((reject("cand_amanah_" + label, ca(1, "amanahHash", value), fault("E_CANDIDATE_AMANAH", index=1)),
                   {"token": "E_CANDIDATE_AMANAH", "index": 1}))
    g.boundary("2.5 candidate amanahHash", [("ok_base", {"ok": True})], am)
    qb = []
    for label, value in (("odd", hx(G.quote_bytes(W.qd))[:-1]), ("upper", "0x" + G.quote_bytes(W.qd).hex().upper()),
                         ("noprefix", G.quote_bytes(W.qd).hex()), ("int", 7), ("null", None)):
        qb.append((reject("cand_quote_form_" + label, ca(0, "quote", value), fault("E_CANDIDATE_QUOTE", index=0)),
                   {"token": "E_CANDIDATE_QUOTE", "index": 0}))
    g.boundary("2.5 candidate quote a hexbytes", [("ok_base", {"ok": True})], qb)
    qi = []
    qi.append((reject("cand_quote_empty_bytes", ca(0, "quote", "0x"), fault("E_CANDIDATE_QUOTE", index=0, inner=inner("E_QUOTE_LEN")),
                      "0x spells zero bytes: a hexbytes, and then no quote"), {"inner": {"token": "E_QUOTE_LEN"}}))
    qi.append((reject("cand_quote_short", ca(1, "quote", hx(G.quote_bytes(W.qd)[:-32])),
                      fault("E_CANDIDATE_QUOTE", index=1, inner=inner("E_QUOTE_LEN"))), {"index": 1, "inner": {"token": "E_QUOTE_LEN"}}))
    qi.append((reject("cand_quote_field", ca(2, "quote", hx(G.quote_bytes(W.quote(premiumBps=10001)))),
                      fault("E_CANDIDATE_QUOTE", index=2, inner=inner("E_QUOTE_FIELD", field=1))),
               {"index": 2, "inner": {"token": "E_QUOTE_FIELD", "field": 1}}))
    qi.append((reject("cand_quote_feed", ca(0, "quote", hx(G.quote_bytes(W.quote(feedToken=g.addr())))),
                      fault("E_CANDIDATE_QUOTE", index=0, inner=inner("E_QUOTE_FEED"))), {"inner": {"token": "E_QUOTE_FEED"}}))
    g.boundary("2.5 candidate quote decodes", [("ok_base", {"ok": True})], qi)
    tk = [(reject("cand_token_other", ca(0, "quote", hx(G.quote_bytes(W.quote(token=g.addr())))),
                  fault("E_CANDIDATE_TOKEN", index=0)), {"token": "E_CANDIDATE_TOKEN", "index": 0}),
          (reject("cand_token_other_guild", ca(1, "quote", hx(G.quote_bytes(W.quote(token=W.logic)))),
                  fault("E_CANDIDATE_TOKEN", index=1)), {"token": "E_CANDIDATE_TOKEN", "index": 1})]
    g.boundary("2.5 candidate quote's token is the document's", [("ok_base", {"ok": True})], tk)
    aseq = [("E_CANDIDATE_CLOSED", "extra", 1), ("E_CANDIDATE_ADDRESS", "judge", Z20),
            ("E_CANDIDATE_AMANAH", "amanahHash", Z32), ("E_CANDIDATE_QUOTE", "quote", 7)]
    for a, b in zip(aseq, aseq[1:]):
        d2 = mut(ca(0, b[1], b[2]), CA + [0, a[1]], a[2])
        s = reject("cand_order_%s_%s" % (a[0][12:].lower(), b[0][12:].lower()), d2, fault(a[0], index=0))
        g.boundary("2.5 candidate order: %s before %s" % (a[0], b[0]), [("ok_base", {"ok": True})],
                   [(s, {"token": a[0], "index": 0})])
    s = reject("cand_order_quote_token", ca(0, "quote", hx(G.quote_bytes(W.quote(token=g.addr(), premiumBps=10001)))),
               fault("E_CANDIDATE_QUOTE", index=0, inner=inner("E_QUOTE_FIELD", field=1)))
    g.boundary("2.5 candidate order: E_CANDIDATE_QUOTE before E_CANDIDATE_TOKEN", [("cand_token_other", {"token": "E_CANDIDATE_TOKEN"})],
               [(s, {"token": "E_CANDIDATE_QUOTE"})])
    s = reject("cands_first_faulting_element", mut(ca(0, "quote", hx(G.quote_bytes(W.quote(token=g.addr())))), CA + [1], 7),
               fault("E_CANDIDATE_TOKEN", index=0))
    g.boundary("2.4 candidates in order", [("ok_base", {"ok": True})], [(s, {"token": "E_CANDIDATE_TOKEN", "index": 0})])
    dj = mut(B, CA + [2, "judge"], W.judge)
    reject("dup_judge", dj, fault("E_TERMS_DUP_JUDGE", index=2))
    dg = mut(B, CA, B["candidates"] + [W.cand("guild", W.guild, W.qd)])
    reject("dup_guild", dg, fault("E_TERMS_DUP_GUILD", index=3))
    both = mut(B, CA, [W.cand("guild", W.guild, W.qd), W.cand("guild", W.guild, W.qd),
                       W.cand("judge", W.judge, W.qd), W.cand("judge", W.judge, W.qd)])
    reject("dup_judge_before_guild", both, fault("E_TERMS_DUP_JUDGE", index=3),
           "the judges are tested over the whole list before the guilds")
    g.boundary("2.4 no named judge repeated", [("ok_base", {"ok": True}), ("ok_judge_and_guild_one_address", {"ok": True})],
               [("dup_judge", {"token": "E_TERMS_DUP_JUDGE", "index": 2})])
    g.boundary("2.4 no guild repeated", [("ok_candidates_thirty_two", {"ok": True})],
               [("dup_guild", {"token": "E_TERMS_DUP_GUILD", "index": 3})])
    g.boundary("2.4 judges before guilds", [("dup_guild", {"token": "E_TERMS_DUP_GUILD"})],
               [("dup_judge_before_guild", {"token": "E_TERMS_DUP_JUDGE", "index": 3})])
    s = reject("dup_judge_after_elements", mut(dj, CA + [2, "amanahHash"], Z32), fault("E_CANDIDATE_AMANAH", index=2))
    g.boundary("2.4 every candidate before the repeat tests", [("dup_judge", {"token": "E_TERMS_DUP_JUDGE"})],
               [(s, {"token": "E_CANDIDATE_AMANAH"})])
    s = reject("dup_guild_before_annexes", mut(dg, ["annexes"], 7), fault("E_TERMS_DUP_GUILD", index=3))
    g.boundary("2.4 repeat tests before annexes", [("row_annexes_int", {"token": "E_TERMS_ANNEXES"})],
               [(s, {"token": "E_TERMS_DUP_GUILD"})])

    # ------------------------------------------------------------------ the order of an array row:
    # its count, then every element, then the tests over the whole array; a
    # fault of each kind in one document, the later fault in an earlier place
    c0, c1 = B["claimTypes"][0], B["claimTypes"][1]
    s = reject("order_dup_class_then_later_element", mut(B, CT, [c0, dict(c1, classHash=c0["classHash"]),
                                                                  dict(c0, classHash=g.h32(), title_md=7)]),
               fault("E_CLAIM_TITLE", index=2), "element 1 repeats a classHash, element 2 breaks its table")
    g.boundary("2.4 every claim type before the classHash test, a later element", [("dup_class", {})], [(s, {})])
    jz = dict(W.cand("judge", W.judge2, W.qd), amanahHash=Z32)
    s1 = reject("order_dup_judge_then_later_element", mut(B, CA, [W.cand("judge", W.judge, W.qd), W.cand("judge", W.judge, W.qd), jz]),
                fault("E_CANDIDATE_AMANAH", index=2))
    gz = dict(W.cand("guild", W.guild2, W.qd), amanahHash=Z32)
    s2 = reject("order_dup_guild_then_later_element", mut(B, CA, [W.cand("guild", W.guild, W.qd), W.cand("guild", W.guild, W.qd), gz]),
                fault("E_CANDIDATE_AMANAH", index=2))
    g.boundary("2.4 every candidate before the repeat tests, a later element", [("dup_judge", {}), ("dup_guild", {})],
               [(s1, {}), (s2, {})])
    p1 = reject("order_claims_first_element", ct(0, "claimant", 2), fault("E_CLAIM_CLAIMANT", index=0))
    s = reject("order_claims_count_before_elements", mut(B, CT, [dict(c0, claimant=2)] + sixteen), fault("E_TERMS_CLAIMS"),
               "seventeen claim types, the first one faulty")
    g.boundary("2.4 the count of claimTypes before its elements", [(p1, {})], [(s, {})])
    p1 = reject("order_candidates_first_element", mut(B, CA, [7]), fault("E_CANDIDATE", index=0))
    s = reject("order_candidates_count_before_elements", mut(B, CA, [7] + thirty2), fault("E_TERMS_CANDIDATES"),
               "thirty-three candidates, the first one faulty")
    g.boundary("2.4 the count of candidates before its elements", [(p1, {})], [(s, {})])
    full = [W.rung()] + [W.rung(fixed=str(j)) for j in range(1, 17)]
    p1 = reject("order_ladder_rung_fault", rg(1, "feeBearer", 2), rf("E_RUNG_BEARER", 1))
    s1 = reject("order_ladder_length_before_rungs", mut(mut(B, R, full), R + [1, "feeBearer"], 2),
                fault("E_CLAIM_LADDER", index=0), "seventeen rungs, one of them faulty")
    s2 = reject("order_ladder_one_rung_not_empty", mut(B, R, [W.rung(fixed="1")]), fault("E_CLAIM_LADDER", index=0),
                "one rung, and that one not empty: the length is decided before the first-rung rule")
    g.boundary("2.5 the ladder's length before its rungs", [(p1, {}), ("ladder_first_fixed", {})], [(s1, {}), (s2, {})])
    s = reject("order_ladder_empty_then_later_rung", mut(mut(B, R + [1], W.rung(feeBearer=1)), R + [2, "unpaidBps"], 10001),
               rf("E_RUNG_UNPAID", 2), "rung 1 is empty, rung 2 breaks its table: every rung is decided first")
    g.boundary("2.5 every rung before the empty-rung rule", [("ladder_empty_second", {})], [(s, {})])
    # the side rule is the rung table's last row
    s1 = reject("order_side_unpaid_after_notice", mut(rg(1, "unpaidBps", 1, i=1), CT + [1, "ladder", 1, "noticeBps"], 10001),
                rf("E_RUNG_NOTICE", 1, i=1), "the paying side's rung carries unpaidBps, and noticeBps breaks its own row")
    s2 = reject("order_side_notice_after_periods", mut(rg(1, "noticeBps", 1, i=1), CT + [1, "ladder", 1, "periods"], "x"),
                rf("E_RUNG_PERIODS", 1, i=1))
    p1 = reject("order_side_unpaid_alone", rg(1, "unpaidBps", 1, i=1), rf("E_RUNG_SIDE", 1, i=1))
    p2 = reject("order_side_notice_alone", rg(1, "noticeBps", 1, i=1), rf("E_RUNG_SIDE", 1, i=1))
    g.boundary("2.5 the side rule after every row of the rung", [(p1, {}), (p2, {})], [(s1, {}), (s2, {})])
    # the u32 form's upper end on depositPeriods
    accept("ok_deposit_periods_max", mut(mut(mut(B, ["fee"], "1"), ["depositPeriods"], U32), ["depositExtra"], "0"))
    s = reject("deposit_periods_over_u32", mut(mut(mut(B, ["fee"], "1"), ["depositPeriods"], U32 + 1), ["depositExtra"], "0"),
               fault("E_TERMS_DEPOSIT_PERIODS"))
    g.boundary("2.3 depositPeriods a u32", [("ok_deposit_periods_max", T)], [(s, {})])

    # ------------------------------------------------------------------ annexes
    AX = ["annexes"]
    a0, a1 = B["annexes"][0], B["annexes"][1]
    h_first, h_last = B["claimTypes"][0]["classHash"], B["claimTypes"][-1]["classHash"]

    def axm(key, value, i=0):
        return mut(B, AX + [i, key], value)

    def ah(j):
        return hx(G.sha256(b"miknah-conformance: annex %d" % j))
    many = [{"name_md": "Annex %d" % j, "sha256": ah(j)} for j in range(33)]
    accept("ok_annexes_one", mut(B, AX, [a0]))
    accept("ok_annexes_thirty_two", mut(B, AX, many[:32]))
    reject("annexes_thirty_three", mut(B, AX, many), fault("E_TERMS_ANNEXES"))
    g.boundary("2.3 annexes an array of at most thirty-two elements",
               [("ok_base", T), ("ok_annexes_empty", T), ("ok_annexes_one", T), ("ok_annexes_thirty_two", T)],
               [("annexes_thirty_three", {"token": "E_TERMS_ANNEXES"}), ("row_annexes_object", {"token": "E_TERMS_ANNEXES"}),
                ("row_annexes_null", {"token": "E_TERMS_ANNEXES"})])
    anot = [(reject("annex_not_object_" + label, mut(B, AX + [0], v), fault("E_ANNEX", index=0)), {"token": "E_ANNEX", "index": 0})
            for label, v in (("int", 7), ("string", a0["sha256"]), ("array", [a0["name_md"], a0["sha256"]]), ("null", None))]
    amiss = [(reject("annex_missing_" + k, drop(B, AX + [0, k]), fault("E_ANNEX_MISSING", index=0)),
              {"token": "E_ANNEX_MISSING", "index": 0}) for k in ("name_md", "sha256")]
    amiss.append((reject("annex_missing_all", mut(B, AX + [0], {}), fault("E_ANNEX_MISSING", index=0)),
                  {"token": "E_ANNEX_MISSING", "index": 0}))
    aclosed = [(reject("annex_extra", axm("extra", 1), fault("E_ANNEX_CLOSED", index=0)), {"token": "E_ANNEX_CLOSED", "index": 0}),
               (reject("annex_extra_md", axm("kind_md", "texte"), fault("E_ANNEX_CLOSED", index=0),
                       "an extra _md member is prose and then a member beyond the two"), {"token": "E_ANNEX_CLOSED", "index": 0})]
    reject("annex_missing_and_extra", mut(drop(B, AX + [0, "sha256"]), AX + [0, "extra"], 1), fault("E_ANNEX_MISSING", index=0))
    g.boundary("2.5 annex object, members", [("ok_base", T), ("ok_annexes_one", T)], anot + amiss + aclosed)
    g.boundary("2.5 annex: missing before closed", [("annex_extra", {"token": "E_ANNEX_CLOSED"})],
               [("annex_missing_and_extra", {"token": "E_ANNEX_MISSING"})])
    accept("ok_annex_name_one_space", axm("name_md", " "), "a string of one character is non-empty")
    accept("ok_annex_name_non_ascii", axm("name_md", "合同附件 – Anhang №1 (é)"), "name_md opens a prose subtree")
    accept("ok_annex_name_two_lines", axm("name_md", "Schedule A\nrevised"))
    accept("ok_annex_name_white_space", axm("name_md", " \n\t "), "white space is characters")
    accept("ok_annex_hash_one", axm("sha256", "0x" + "00" * 31 + "01"))
    accept("ok_annexes_same_name", mut(B, AX, [a0, dict(a1, name_md=a0["name_md"])]),
           "two annexes under one note: the note names nothing")
    ab = [("E_ANNEX_NAME", "name_md", [("empty", ""), ("int", 1), ("null", None), ("bool", True),
                                       ("object", {"note": "é"}), ("array", ["Schedule A"])],
           ["ok_annex_name_one_space", "ok_annex_name_non_ascii", "ok_annex_name_two_lines", "ok_annex_name_white_space"]),
          ("E_ANNEX_HASH", "sha256", [("zero", Z32), ("short", "0x" + "ab" * 31), ("long", "0x" + "ab" * 33),
                                      ("upper", "0x" + "AB" * 32), ("noprefix", "ab" * 32), ("hex20", W.logic),
                                      ("int", 0), ("null", None)],
           ["ok_annex_hash_one"])]
    for tok, key, bad, good in ab:
        fails = [(reject("annex_%s_%s" % (key, label), axm(key, v), fault(tok, index=0)), {"token": tok, "index": 0})
                 for label, v in bad]
        g.boundary("2.5 annex row %s" % key, [("ok_base", T)] + [(x, T) for x in good], fails)
    fseq = [("E_ANNEX_CLOSED", "extra", 1), ("E_ANNEX_NAME", "name_md", ""), ("E_ANNEX_HASH", "sha256", 7)]
    for a, b in zip(fseq, fseq[1:]):
        s = reject("annex_order_%s_%s" % (a[0][8:].lower(), b[0][8:].lower()), mut(axm(b[1], b[2]), AX + [0, a[1]], a[2]),
                   fault(a[0], index=0))
        g.boundary("2.5 annex order: %s before %s" % (a[0], b[0]), [("ok_base", T)], [(s, {"token": a[0], "index": 0})])
    s1 = reject("annexes_second_faulting", axm("name_md", "", i=1), fault("E_ANNEX_NAME", index=1))
    s2 = reject("annexes_both_faulting", mut(axm("name_md", "", i=1), AX + [0, "sha256"], Z32), fault("E_ANNEX_HASH", index=0),
                "the first element's fault is named, whatever the row")
    g.boundary("2.4 annexes in order, each with its index", [("ok_base", T)],
               [(s1, {"token": "E_ANNEX_NAME", "index": 1}), (s2, {"token": "E_ANNEX_HASH", "index": 0})])
    p1 = reject("order_annexes_first_element", mut(B, AX, [7]), fault("E_ANNEX", index=0))
    s = reject("order_annexes_count_before_elements", mut(B, AX, [7] + many[:32]), fault("E_TERMS_ANNEXES"),
               "thirty-three annexes, the first one faulty")
    s2 = reject("order_annexes_count_before_last_element", mut(B, AX, many[:32] + [dict(many[32], name_md="")]),
                fault("E_TERMS_ANNEXES"), "thirty-three annexes, the last one faulty")
    g.boundary("2.4 the count of annexes before its elements", [(p1, {})], [(s, {}), (s2, {})])
    # no sha256 equal to an earlier annex's or to a classHash
    dup = [("dup_annex", [a0, dict(a1, sha256=a0["sha256"])], 1, "the later of two is named"),
           ("dup_annex_not_adjacent", [a0, a1, dict(a0, name_md="Schedule A again")], 2, "an earlier element, not the one before"),
           ("dup_annex_three_back", [a0, a1, many[0], dict(a0)], 3, "the first annex again, three places on"),
           ("dup_annex_first_class", [a0, dict(a1, sha256=h_first)], 1, "the first claim type's classHash"),
           ("dup_annex_last_class", [dict(a0, sha256=h_last), a1], 0, "the last claim type's classHash, in the first annex"),
           ("dup_annex_two_repeats", [a0, dict(a1, sha256=h_first), dict(a0)], 1, "the first element that repeats one"),
           ("dup_annex_all_one_file", [a0, dict(a0), dict(a0)], 1, "")]
    fails = [(reject(slug, mut(B, AX, v), fault("E_TERMS_DUP_ANNEX", index=k), note), {"token": "E_TERMS_DUP_ANNEX", "index": k})
             for slug, v, k, note in dup]
    s = reject("dup_annex_sixteenth_class", mut(mut(B, CT, sixteen), AX, [a0, a1, dict(a0, sha256=sixteen[15]["classHash"])]),
               fault("E_TERMS_DUP_ANNEX", index=2), "sixteen claim types, the last one's classHash")
    fails.append((s, {"token": "E_TERMS_DUP_ANNEX", "index": 2}))
    # one test over the annexes in order, an earlier annex and a classHash alike
    for slug, v, k, note in (("dup_annex_repeat_then_class", [a0, dict(a0, name_md="Schedule A again"), dict(a1, sha256=h_first)], 1,
                              "an annex repeated, then an annex that is a classHash: the repeated one is named"),
                             ("dup_annex_class_between_repeats", [a0, dict(a1, sha256=h_last), many[0], dict(a0)], 1,
                              "an annex that is a classHash stands before the annex that repeats the first"),
                             ("dup_annex_repeat_before_last_class", [a0, a1, dict(a1, name_md="Schedule B again"), dict(many[0], sha256=h_last)], 2,
                              "the second annex again, then the last claim type's classHash")):
        fails.append((reject(slug, mut(B, AX, v), fault("E_TERMS_DUP_ANNEX", index=k), note), {"token": "E_TERMS_DUP_ANNEX", "index": k}))
    # the other digests a document records are no part of the test
    oks = [accept("ok_annex_is_a_promise", mut(B, AX, [a0, dict(a1, sha256=B["refs"][0]["promiseHash"])]),
                  "an annex may be the file a reference's promiseHash names"),
           accept("ok_annex_is_a_promise_first", mut(B, AX, [dict(a0, sha256=B["refs"][0]["promiseHash"]), a1, many[0]]),
                  "the promiseHash in the first of three annexes"),
           accept("ok_annex_is_a_covenant", mut(B, AX, [a0, dict(a1, sha256=B["candidates"][0]["amanahHash"])]),
                  "an annex may be the file a candidate's amanahHash names"),
           accept("ok_annex_is_another_candidates_covenant", mut(B, AX, [dict(a0, sha256=B["candidates"][1]["amanahHash"]), a1]),
                  "the second candidate's amanahHash, in the first annex")]
    g.boundary("2.4 no annex sha256 equal to an earlier annex's or to a classHash",
               [("ok_base", T), ("ok_annexes_thirty_two", T), ("ok_annexes_same_name", T)] + [(x, T) for x in oks], fails)
    s = reject("dup_annex_after_elements", mut(B, AX, [a0, dict(a0), dict(a1, sha256=Z32)]), fault("E_ANNEX_HASH", index=2),
               "element 1 repeats a sha256, element 2 breaks its table")
    s2 = reject("dup_annex_class_then_later_element", mut(B, AX, [dict(a0, sha256=h_first), a1, 7]), fault("E_ANNEX", index=2),
                "element 0 repeats a classHash, element 2 is no object")
    g.boundary("2.4 every annex before the repeat test", [("dup_annex", {"token": "E_TERMS_DUP_ANNEX"})],
               [(s, {"token": "E_ANNEX_HASH", "index": 2}), (s2, {"token": "E_ANNEX", "index": 2})])
    s = reject("dup_class_before_dup_annex", mut(mut(B, CT, [B["claimTypes"][0], dict(B["claimTypes"][1], classHash=h_first)]),
                                                 AX, [a0, dict(a0)]),
               fault("E_TERMS_DUP_CLASS", index=1))
    g.boundary("2.4 classHash test before the annexes", [("dup_annex", {"token": "E_TERMS_DUP_ANNEX"})],
               [(s, {"token": "E_TERMS_DUP_CLASS"})])
    s1 = reject("dup_annex_before_refs", mut(mut(B, AX, [a0, dict(a0)]), ["refs"], 7), fault("E_TERMS_DUP_ANNEX", index=1))
    s2 = reject("annex_before_refs", mut(axm("name_md", ""), ["refs"], 7), fault("E_ANNEX_NAME", index=0))
    g.boundary("2.4 annexes before refs", [("alone_refs_after_annexes", {"token": "E_TERMS_REFS"})],
               [(s1, {"token": "E_TERMS_DUP_ANNEX"}), (s2, {"token": "E_ANNEX_NAME"})])

    # ------------------------------------------------------------------ references
    RF = ["refs"]

    def rfm(key, value):
        return mut(B, RF + [0, key], value)
    accept("ok_refs_empty", mut(B, RF, []))
    accept("ok_refs_two", mut(B, RF, B["refs"] + [dict(B["refs"][0], id="")]), "an empty id is a string")
    reject("refs_object", mut(B, RF, {}), fault("E_TERMS_REFS"))
    reject("ref_not_object", mut(B, RF + [0], 7), fault("E_REF", index=0))
    rmiss = []
    for k in ("kind", "chainId", "address", "id", "promiseHash"):
        rmiss.append((reject("ref_missing_" + k, drop(B, RF + [0, k]), fault("E_REF_MISSING", index=0)),
                      {"token": "E_REF_MISSING", "index": 0}))
    reject("ref_extra", rfm("extra", 1), fault("E_REF_CLOSED", index=0))
    reject("ref_missing_and_extra", mut(drop(B, RF + [0, "id"]), RF + [0, "extra"], 1), fault("E_REF_MISSING", index=0))
    rb = [("E_REF_KIND", "kind", [("empty", ""), ("int", 1)]), ("E_REF_CHAIN", "chainId", [("string", "1")]),
          ("E_REF_ADDRESS", "address", [("zero", Z20), ("short", "0x12")]), ("E_REF_ID", "id", [("int", 5), ("null", None)]),
          ("E_REF_PROMISE", "promiseHash", [("zero", Z32), ("int", 0)])]
    for tok, key, bad in rb:
        fails = [(reject("ref_%s_%s" % (key, label), rfm(key, v), fault(tok, index=0)), {"token": tok, "index": 0})
                 for label, v in bad]
        g.boundary("2.5 reference row %s" % key, [("ok_base", {"ok": True}), ("ok_refs_two", {"ok": True})], fails)
    g.boundary("2.5 reference object, members", [("ok_base", {"ok": True}), ("ok_refs_empty", {"ok": True})],
               [("ref_not_object", {"token": "E_REF"}), ("ref_extra", {"token": "E_REF_CLOSED"}),
                ("refs_object", {"token": "E_TERMS_REFS"})] + rmiss)
    g.boundary("2.5 reference: missing before closed", [("ref_extra", {"token": "E_REF_CLOSED"})],
               [("ref_missing_and_extra", {"token": "E_REF_MISSING"})])
    fseq = [("E_REF_CLOSED", "extra", 1), ("E_REF_KIND", "kind", ""), ("E_REF_CHAIN", "chainId", "x"),
            ("E_REF_ADDRESS", "address", 7), ("E_REF_ID", "id", 7), ("E_REF_PROMISE", "promiseHash", 7)]
    for a, b in zip(fseq, fseq[1:]):
        s = reject("ref_order_%s_%s" % (a[0][6:].lower(), b[0][6:].lower()), mut(rfm(b[1], b[2]), RF + [0, a[1]], a[2]),
                   fault(a[0], index=0))
        g.boundary("2.5 reference order: %s before %s" % (a[0], b[0]), [("ok_base", {"ok": True})],
                   [(s, {"token": a[0], "index": 0})])
    two = mut(B, RF, B["refs"] + [dict(B["refs"][0])])
    s = reject("refs_second_faulting", mut(two, RF + [1, "kind"], ""), fault("E_REF_KIND", index=1))
    g.boundary("2.4 references in order, each with its index", [("ok_refs_two", {"ok": True})],
               [(s, {"token": "E_REF_KIND", "index": 1})])

    # ------------------------------------------------------------------ s3 the quote
    def qcase(slug, raw, predicted, note=""):
        g.case(slug, "quote", [hx(raw)], predicted, note)
        return slug

    def qok(q):
        raw = G.quote_bytes(q)
        m = {}
        for f in G.QUOTE_FIELDS:
            v = q[f]
            if f in ("feeFixed", "feeMin", "feeMax", "amountCap"):
                m[f] = str(v)
            elif f == "autoAccept":
                m[f] = bool(v)
            else:
                m[f] = v
        return raw, ok(quote=m, quoteHash=hx(G.keccak256(raw)))
    for slug, q in (("quote_direct", W.qd), ("quote_capped", W.qcap), ("quote_by_reference", W.qref),
                    ("quote_feeunit_alone", W.quote(feeUnit=g.addr())),
                    ("quote_all_max", W.quote(premiumBps=10000, feeBps=10000, maxStale=U32, rulingWindow=U32,
                                              offerWindow=U32, feeFixed=MAX, feeMin=MAX, feeMax=MAX, amountCap=MAX)),
                    ("quote_all_min", W.quote(premiumBps=0, feeBps=0, maxStale=0, rulingWindow=0, offerWindow=0,
                                              feeFixed=0, feeMin=0, feeMax=0, amountCap=0, autoAccept=0))):
        raw, pred = qok(q)
        qcase(slug, raw, pred)
    rawd = G.quote_bytes(W.qd)
    qcase("quote_len_447", rawd[:-1], fault("E_QUOTE_LEN"))
    qcase("quote_len_449", rawd + b"\x00", fault("E_QUOTE_LEN"))
    qcase("quote_len_0", b"", fault("E_QUOTE_LEN"))
    qcase("quote_len_480", rawd + bytes(32), fault("E_QUOTE_LEN"))
    g.boundary("3.2 quote is 448 bytes", [("quote_direct", {"ok": True})],
               [(s, {"token": "E_QUOTE_LEN"}) for s in ("quote_len_447", "quote_len_449", "quote_len_0", "quote_len_480")])

    def setw(raw, i, value):
        return raw[:32 * i] + G.word(value) + raw[32 * i + 32:]
    fields_bad = {0: [("zero", 0), ("high", 1 << 160)], 2: [("high", (1 << 160) + 5)], 3: [("high", 1 << 255)],
                  4: [("high", 1 << 160)], 1: [("over", 10001)], 7: [("over", 10001)], 5: [("over", U32 + 1)],
                  11: [("over", U32 + 1)], 12: [("over", U32 + 1)], 13: [("two", 2), ("max", MAX)]}
    rawr = G.quote_bytes(W.qref)
    for i in sorted(fields_bad):
        fails = []
        for label, value in fields_bad[i]:
            fails.append((qcase("quote_field_%d_%s" % (i, label), setw(rawr, i, value), fault("E_QUOTE_FIELD", field=i)),
                          {"token": "E_QUOTE_FIELD", "field": i}))
        g.boundary("3.2 quote word %d" % i, [("quote_all_max", {"ok": True}), ("quote_by_reference", {"ok": True})], fails)
    for i in (6, 8, 9, 10):
        raw, pred = qok(dict(W.qd, **{G.QUOTE_FIELDS[i]: MAX}))
        qcase("quote_word_%d_any" % i, raw, pred, "words 6, 8, 9, 10 fault on no input")
    for a, b in ((0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 7), (7, 11), (11, 12), (12, 13)):
        raw = setw(setw(rawr, b, MAX), a, MAX)
        s = qcase("quote_order_%d_%d" % (a, b), raw, fault("E_QUOTE_FIELD", field=a))
        g.boundary("3.2 quote word order: %d before %d" % (a, b), [("quote_field_%d_%s" % (b, fields_bad[b][0][0]), {"field": b})],
                   [(s, {"token": "E_QUOTE_FIELD", "field": a})])
    feed_t = G.quote_bytes(W.quote(feedToken=g.addr()))
    feed_u = G.quote_bytes(W.quote(feedUnit=g.addr()))
    qcase("quote_feed_token_alone", feed_t, fault("E_QUOTE_FEED"))
    qcase("quote_feed_unit_alone", feed_u, fault("E_QUOTE_FEED"))
    qcase("quote_feed_both_no_unit", G.quote_bytes(W.quote(feedToken=g.addr(), feedUnit=g.addr())), fault("E_QUOTE_FEED"))
    g.boundary("3.2 feed rule", [("quote_direct", {"ok": True}), ("quote_by_reference", {"ok": True}),
                                 ("quote_feeunit_alone", {"ok": True})],
               [(s, {"token": "E_QUOTE_FEED"}) for s in ("quote_feed_token_alone", "quote_feed_unit_alone", "quote_feed_both_no_unit")])
    s = qcase("quote_order_field_feed", setw(feed_t, 13, 2), fault("E_QUOTE_FIELD", field=13))
    g.boundary("3.2 every word before the feed rule", [("quote_feed_token_alone", {"token": "E_QUOTE_FEED"})],
               [(s, {"token": "E_QUOTE_FIELD", "field": 13})])
    s = qcase("quote_order_len_field", setw(rawd, 0, 0)[:-1], fault("E_QUOTE_LEN"))
    g.boundary("3.2 length before the words", [("quote_field_0_zero", {"token": "E_QUOTE_FIELD"})], [(s, {"token": "E_QUOTE_LEN"})])

    # ------------------------------------------------------------------ s4 offer, contract, actions
    def with_doc(slug, d=None):
        if slug not in saved:
            docs[slug] = d
            put(slug, doc(d))
        return "@docs/%s.md" % slug, saved[slug]
    for slug in ("ok_base", "ok_named", "ok_in_advance", "ok_claims_sixteen", "ok_candidates_thirty_two",
                 "ok_deposit_negative_extra", "ok_fund_is_key", "ok_ladder_sixteen", "ok_compliance",
                 "ok_claim_title", "ok_rung_note"):
        arg, raw = with_doc(slug)
        _, sh, dg_ = offer_values(docs[slug], raw)
        g.case("offer_" + slug[3:], "offer", [arg], ok(digest=hx(dg_), structHash=hx(sh)))
    g.case("offer_draft", "offer", ["@docs/ok_draft.md"], fault("E_OFFER_NO_CANDIDATE"))
    g.case("offer_bad_document", "offer", ["@docs/row_fee_zero.md"], fault("E_TERMS_FEE"),
           "the document's own fault comes first")
    g.boundary("4.2 an offer needs a candidate", [("offer_base", {"ok": True})], [("offer_draft", {"token": "E_OFFER_NO_CANDIDATE"})])
    g.boundary("4.2 document before offer", [("offer_draft", {"token": "E_OFFER_NO_CANDIDATE"})],
               [("offer_bad_document", {"token": "E_TERMS_FEE"})])

    def con(slug, dslug, pk, pf, pick, predicted=None, note=""):
        arg, raw = with_doc(dslug)
        if predicted is None:
            c = contract_values(docs[dslug], raw, pk, pf, pick)
            predicted = ok(contractDigest=hx(c["contractDigest"]), contractId=hx(c["contractId"]),
                           instance=hx(c["instance"]), offerDigest=hx(c["offerDigest"]))
        g.case(slug, "contract", [arg, pk, pf, str(pick)], predicted, note)
        return slug
    con("contract_open_pick0", "ok_base", W.paying, W.pfund, 0)
    con("contract_open_pick1", "ok_base", W.paying, W.pfund, 1, None, "the capped guild quote: fee equals the cap")
    con("contract_open_pick2", "ok_base", W.paying, W.pfund, 2, None, "a quote by reference: its cap is not tested")
    con("contract_fund_is_key", "ok_base", W.paying, W.paying, 0)
    con("contract_named", "ok_named", W.paying, W.pfund, 0)
    con("contract_other_payer", "ok_base", W.other, W.pfund, 0, None, "another paying side gives another contractId")
    con("contract_payer_is_guild", "ok_base", W.guild, W.pfund, 0, None, "a guild's address is no named judge")
    con("contract_in_advance", "ok_in_advance", W.paying, W.pfund, 0)
    con("contract_thirty_two_last", "ok_candidates_thirty_two", W.paying, W.pfund, 31)
    con("contract_pick_at_count", "ok_base", W.paying, W.pfund, 3, fault("E_CONTRACT_PICK"))
    con("contract_pick_large", "ok_base", W.paying, W.pfund, G.INT_MAX, fault("E_CONTRACT_PICK"))
    con("contract_pick_32", "ok_candidates_thirty_two", W.paying, W.pfund, 32, fault("E_CONTRACT_PICK"))
    con("contract_paying_zero", "ok_base", Z20, W.pfund, 0, fault("E_CONTRACT_PAYING"))
    con("contract_paying_is_serving", "ok_base", W.serving, W.pfund, 0, fault("E_CONTRACT_PAYING"))
    con("contract_paying_is_picked_judge", "ok_base", W.judge, W.pfund, 0, fault("E_CONTRACT_PAYING"))
    con("contract_paying_is_other_judge", "ok_base", W.judge2, W.pfund, 0, fault("E_CONTRACT_PAYING"),
        "any named judge of the list, picked or not")
    con("contract_fund_zero", "ok_base", W.paying, Z20, 0, fault("E_CONTRACT_FUND"))
    con("contract_named_other_key", "ok_named", W.other, W.pfund, 0, fault("E_CONTRACT_NAMED"))
    con("contract_named_other_fund", "ok_named", W.paying, W.sfund, 0, fault("E_CONTRACT_NAMED"))
    CAPDOC = {}
    CAPDOC["cap_over"] = mut(B, ["fee"], str(W.fee + 1))
    CAPDOC["cap_ref"] = mut(B, CA, [W.cand("judge", W.judge, W.qref)])
    CAPDOC["cap_zero"] = mut(B, CA, [W.cand("judge", W.judge, W.quote(amountCap=0))])
    CAPDOC["cap_below"] = mut(B, CA, [W.cand("guild", W.guild, W.quote(amountCap=W.fee + 1))])
    for _k in ("cap_over", "cap_ref", "cap_zero", "cap_below"):
        with_doc(_k, CAPDOC[_k])
    con("contract_cap_over", "cap_over", W.paying, W.pfund, 1, fault("E_CONTRACT_CAP"))
    con("contract_cap_over_other_pick", "cap_over", W.paying, W.pfund, 0, None, "the cap is the picked quote's alone")
    con("contract_cap_by_reference", "cap_ref", W.paying, W.pfund, 0, None, "by reference: cap 1 against a larger fee, untested")
    con("contract_cap_zero", "cap_zero", W.paying, W.pfund, 0)
    con("contract_cap_above_fee", "cap_below", W.paying, W.pfund, 0)
    g.case("contract_draft", "contract", ["@docs/ok_draft.md", W.paying, W.pfund, "0"], fault("E_OFFER_NO_CANDIDATE"))
    g.boundary("4.3 pick below the candidates' count",
               [("contract_open_pick2", {"ok": True}), ("contract_thirty_two_last", {"ok": True})],
               [("contract_pick_at_count", {"token": "E_CONTRACT_PICK"}), ("contract_pick_32", {"token": "E_CONTRACT_PICK"}),
                ("contract_pick_large", {"token": "E_CONTRACT_PICK"})])
    g.boundary("4.3 payingKey nonzero, not the serving key, no named judge",
               [("contract_open_pick0", {"ok": True}), ("contract_payer_is_guild", {"ok": True})],
               [(s, {"token": "E_CONTRACT_PAYING"}) for s in
                ("contract_paying_zero", "contract_paying_is_serving", "contract_paying_is_picked_judge", "contract_paying_is_other_judge")])
    g.boundary("4.3 payingFund nonzero", [("contract_fund_is_key", {"ok": True})], [("contract_fund_zero", {"token": "E_CONTRACT_FUND"})])
    g.boundary("4.3 a named offer's paying side", [("contract_named", {"ok": True}), ("contract_other_payer", {"ok": True})],
               [("contract_named_other_key", {"token": "E_CONTRACT_NAMED"}), ("contract_named_other_fund", {"token": "E_CONTRACT_NAMED"})])
    g.boundary("4.3 fee at most a direct quote's nonzero cap",
               [("contract_open_pick1", {"ok": True}), ("contract_cap_by_reference", {"ok": True}),
                ("contract_cap_zero", {"ok": True}), ("contract_cap_above_fee", {"ok": True}),
                ("contract_cap_over_other_pick", {"ok": True})],
               [("contract_cap_over", {"token": "E_CONTRACT_CAP"})])
    CAPDOC["named_cap_over"] = mut(mut(NAMED, ["fee"], str(W.fee + 1)), CA, [W.cand("guild", W.guild, W.qcap)])
    with_doc("named_cap_over", CAPDOC["named_cap_over"])
    oc = [("pick_paying", "ok_base", Z20, W.pfund, 3, "E_CONTRACT_PICK", "contract_paying_zero", "E_CONTRACT_PAYING"),
          ("paying_fund", "ok_base", Z20, Z20, 0, "E_CONTRACT_PAYING", "contract_fund_zero", "E_CONTRACT_FUND"),
          ("fund_named", "ok_named", W.paying, Z20, 0, "E_CONTRACT_FUND", "contract_named_other_fund", "E_CONTRACT_NAMED"),
          ("named_cap", "named_cap_over", W.other, W.pfund, 0, "E_CONTRACT_NAMED", "contract_cap_over", "E_CONTRACT_CAP")]
    for label, dslug, pk_, pf_, pick, tok, later, ltok in oc:
        s = con("contract_order_" + label, dslug, pk_, pf_, pick, fault(tok))
        g.boundary("4.3 order: %s before %s" % (tok, ltok), [(later, {"token": ltok})], [(s, {"token": tok})])
    g.boundary("4.3 an offer document", [("contract_open_pick0", {"ok": True})], [("contract_draft", {"token": "E_OFFER_NO_CANDIDATE"})])

    # actions
    base_arg, base_raw = with_doc("ok_base")
    CTX = [base_arg, W.paying, W.pfund, "0"]

    def act(slug, name, args, predicted=None, note=""):
        if predicted is None:
            c, sh, dg_ = action_values(B, base_raw, W.paying, W.pfund, 0, name, args)
            predicted = ok(digest=hx(dg_), instance=hx(c["instance"]), structHash=hx(sh))
        g.case(slug, "action", CTX + [name] + [str(a) for a in args], predicted, note)
        return slug
    act("action_fileclaim_0_1", "FileClaim", [0, 1])
    act("action_fileclaim_0_2", "FileClaim", [0, 2], None, "the last rung of a three-rung ladder")
    act("action_fileclaim_1_1", "FileClaim", [1, 1])
    act("action_fileclaim_type_at_count", "FileClaim", [2, 1], fault("E_ACTION_TYPE"))
    act("action_fileclaim_rung_zero", "FileClaim", [0, 0], fault("E_ACTION_RUNG"), "rung 0 is the dismissal: nobody files it")
    act("action_fileclaim_rung_at_length", "FileClaim", [0, 3], fault("E_ACTION_RUNG"))
    act("action_fileclaim_rung_at_length_short", "FileClaim", [1, 2], fault("E_ACTION_RUNG"))
    act("action_fileclaim_type_before_rung", "FileClaim", [9, 0], fault("E_ACTION_TYPE"))
    for name in ("RespondPay", "Contest", "FollowUp"):
        act("action_%s_0" % name.lower(), name, [0])
        act("action_%s_max" % name.lower(), name, [G.INT_MAX])
    act("action_settle", "Settle", [1, 12345, 2 * 10 ** 9])
    act("action_settle_zero", "Settle", [0, 0, 0])
    act("action_settle_amount_max", "Settle", [G.INT_MAX, MAX, G.INT_MAX])
    act("action_terminate", "Terminate", [])
    act("action_release", "Release", [])
    g.boundary("4.4 FileClaim claimType below the count", [("action_fileclaim_1_1", {"ok": True})],
               [("action_fileclaim_type_at_count", {"token": "E_ACTION_TYPE"})])
    g.boundary("4.4 FileClaim rung from 1 to length - 1",
               [("action_fileclaim_0_1", {"ok": True}), ("action_fileclaim_0_2", {"ok": True})],
               [("action_fileclaim_rung_zero", {"token": "E_ACTION_RUNG"}), ("action_fileclaim_rung_at_length", {"token": "E_ACTION_RUNG"}),
                ("action_fileclaim_rung_at_length_short", {"token": "E_ACTION_RUNG"})])
    g.boundary("4.4 claimType before rung", [("action_fileclaim_rung_zero", {"token": "E_ACTION_RUNG"})],
               [("action_fileclaim_type_before_rung", {"token": "E_ACTION_TYPE"})])

    # ------------------------------------------------------------------ s5 signatures
    def bad_sigs(digest32, priv):
        """Variants of a good signature by `priv` over the digest, with the
        token each earns."""
        good = G.sign(priv, digest32)
        r, s, v = G.sig_parts(good)
        n = G.SECP_N
        x = 5
        while pow(x ** 3 + 7, (FIELD_P - 1) // 2, FIELD_P) == 1:
            x += 1
        out = [("v26", G.sig_join(r, s, 26), "E_SIG_V"), ("v29", G.sig_join(r, s, 29), "E_SIG_V"),
               ("v0", G.sig_join(r, s, v - 27), "E_SIG_V"),
               ("r_zero", G.sig_join(0, s, v), "E_SIG_RANGE"), ("r_n", G.sig_join(n, s, v), "E_SIG_RANGE"),
               ("s_zero", G.sig_join(r, 0, v), "E_SIG_RANGE"), ("s_n", G.sig_join(r, n, v), "E_SIG_RANGE"),
               ("high_s", G.sig_join(r, n - s, 55 - v), "E_SIG_HIGH_S"),
               ("s_half_plus_one", G.sig_join(r, G.HALF_N + 1, v), "E_SIG_HIGH_S"),
               ("r_off_curve", G.sig_join(x, s, v), "E_SIG_RECOVER"),
               ("v_flipped", G.sig_join(r, s, 55 - v), "E_SIG_SIGNER"),
               ("other_key", G.sign(W.ok_, digest32), "E_SIG_SIGNER"),
               ("other_digest", G.sign(priv, G.sha256(digest32)), "E_SIG_SIGNER"),
               ("s_at_half", G.sig_join(r, G.HALF_N, v), None), ("r_n_minus_1", G.sig_join(n - 1, s, v), None),
               ("order_v_range", G.sig_join(0, s, 29), "E_SIG_V"),
               ("order_range_high", G.sig_join(0, n - 1, v), "E_SIG_RANGE"),
               ("order_high_recover", G.sig_join(x, n - 1, v), "E_SIG_HIGH_S")]
        return good, out
    forms = [("empty_hex", "0x"), ("short", "0x" + "ab" * 64), ("long", "0x" + "ab" * 66),
             ("upper", "0x" + "AB" * 65), ("noprefix", "ab" * 65), ("space", " ")]
    _, _, odig = offer_values(B, base_raw)
    good, variants = bad_sigs(odig, W.sk)
    VO = [base_arg]
    g.case("verify_offer_signed", "verify-offer", VO + [good], ok(answer="SIG_SIGNED"))
    g.case("verify_offer_by_call", "verify-offer", VO + [""], ok(answer="SIG_BY_CALL"))
    g.case("verify_offer_draft", "verify-offer", ["@docs/ok_draft.md", good], fault("E_OFFER_NO_CANDIDATE"))
    g.case("verify_offer_draft_by_call", "verify-offer", ["@docs/ok_draft.md", ""], fault("E_OFFER_NO_CANDIDATE"),
           "offer(T)'s token before the empty slot")
    sig_tok = {}
    for label, sig, tok in variants:
        if tok is None:
            # this label's own test is passed; the later test that decides is
            # read from the recovery primitive (no reading of this law)
            r_, s_, v_ = G.sig_parts(sig)
            pt = recover(odig, r_, s_, v_ - 27)
            tok = "E_SIG_RECOVER" if pt is None else "E_SIG_SIGNER"
        slug = "verify_offer_sig_" + label
        g.case(slug, "verify-offer", VO + [sig], fault(tok))
        sig_tok[label] = slug
    for label, sig in forms:
        g.case("verify_offer_form_" + label, "verify-offer", VO + [sig], fault("E_SIG_FORM"))
    c0 = contract_values(B, base_raw, W.paying, W.pfund, 0)
    goodc = G.sign(W.pk, c0["contractDigest"])
    VC = [base_arg, W.paying, W.pfund, "0"]
    g.case("verify_contract_signed", "verify-contract", VC + [goodc], ok(answer="SIG_SIGNED"))
    g.case("verify_contract_by_call", "verify-contract", VC + [""], ok(answer="SIG_BY_CALL"))
    g.case("verify_contract_serving_key", "verify-contract", VC + [G.sign(W.sk, c0["contractDigest"])], fault("E_SIG_SIGNER"))
    g.case("verify_contract_offer_sig", "verify-contract", VC + [good], fault("E_SIG_SIGNER"),
           "the offer's signature is no signature over the contract digest")
    g.case("verify_contract_other_pick", "verify-contract", [base_arg, W.paying, W.pfund, "1", goodc], fault("E_SIG_SIGNER"))
    g.case("verify_contract_form", "verify-contract", VC + ["0x"], fault("E_SIG_FORM"))
    g.case("verify_contract_pick_first", "verify-contract", [base_arg, W.paying, W.pfund, "3", ""], fault("E_CONTRACT_PICK"),
           "contract's token before the empty slot")
    g.case("verify_contract_high_s", "verify-contract",
           VC + [G.sig_join(G.sig_parts(goodc)[0], G.SECP_N - G.sig_parts(goodc)[1], 55 - G.sig_parts(goodc)[2])],
           fault("E_SIG_HIGH_S"))
    names = [("FileClaim", [0, 1], "serving"), ("FileClaim", [1, 1], "paying"), ("RespondPay", [0], None),
             ("Contest", [1], None), ("FollowUp", [2], None), ("Settle", [0, 500, 2 * 10 ** 9], None),
             ("Terminate", [], None), ("Release", [], None)]

    def va(slug, party, sig, name, args, predicted, note="", key=None):
        # the key in office handed in: the key the documents record, unless a case says otherwise
        if key is None:
            key = W.serving if party == "serving" else W.paying
        g.case(slug, "verify-action", CTX + [party, key, sig, name] + [str(a) for a in args], predicted, note)
        return slug
    by_call, signed = [], []
    _, _, adig0 = action_values(B, base_raw, W.paying, W.pfund, 0, "FileClaim", [0, 1])
    for name, args, only in names:
        _, _, adig = action_values(B, base_raw, W.paying, W.pfund, 0, name, args)
        for party, priv in (("serving", W.sk), ("paying", W.pk)):
            tag = "%s_%s_%s" % (name.lower(), "_".join(str(a) for a in args[:2]) or "x", party)
            if only is not None and party != only:
                va("verify_action_party_" + tag, party, G.sign(priv, adig), name, args, fault("E_ACTION_PARTY"))
                va("verify_action_party_call_" + tag, party, "", name, args, fault("E_ACTION_PARTY"),
                   "the party rule before the empty slot")
                continue
            signed.append(va("verify_action_signed_" + tag, party, G.sign(priv, adig), name, args, ok(answer="SIG_SIGNED")))
            by_call.append(va("verify_action_call_" + tag, party, "", name, args, ok(answer="SIG_BY_CALL")))
    _, _, sdig = action_values(B, base_raw, W.paying, W.pfund, 0, "Settle", [0, 500, 2 * 10 ** 9])
    va("verify_action_other_side_key", "paying", G.sign(W.sk, sdig), "Settle", [0, 500, 2 * 10 ** 9], fault("E_SIG_SIGNER"),
       "the serving side's signature presented under the paying side")
    va("verify_action_other_args", "serving", G.sign(W.sk, sdig), "Settle", [0, 501, 2 * 10 ** 9], fault("E_SIG_SIGNER"))
    va("verify_action_form", "serving", "0x", "Terminate", [], fault("E_SIG_FORM"))
    va("verify_action_args_before_party", "paying", "", "FileClaim", [0, 0], fault("E_ACTION_RUNG"),
       "the argument tests before the party rule")
    va("verify_action_type_before_party", "serving", "junk", "FileClaim", [7, 1], fault("E_ACTION_TYPE"))
    va("verify_action_party_before_form", "paying", "junk", "FileClaim", [0, 1], fault("E_ACTION_PARTY"),
       "the party rule before the slot's form")
    # s5.2: an action message is verified against the key handed in, the key in office, and against no other
    RL = ("Release", [])
    _, _, rdig = action_values(B, base_raw, W.paying, W.pfund, 0, "Release", [])
    moved_ok, moved_bad = [], []
    for party, priv, recorded in (("serving", W.sk, W.serving), ("paying", W.pk, W.paying)):
        moved_ok.append(va("verify_action_key_in_office_signs_" + party, party, G.sign(W.ok_, rdig), RL[0], RL[1],
                           ok(answer="SIG_SIGNED"), "the party's record has moved: its key in office signs and is handed in",
                           key=W.other))
        moved_bad.append(va("verify_action_recorded_key_signs_after_move_" + party, party, G.sign(priv, rdig), RL[0], RL[1],
                            fault("E_SIG_SIGNER"), "the key the documents record signs and another key is handed in",
                            key=W.other))
        by_call.append(va("verify_action_call_under_another_key_" + party, party, "", RL[0], RL[1], ok(answer="SIG_BY_CALL"),
                          "an empty slot reads no key", key=W.other))
    moved_bad.append(va("verify_action_key_in_office_signs_recorded_handed", "serving", G.sign(W.ok_, rdig), RL[0], RL[1],
                        fault("E_SIG_SIGNER"), "the key in office signs and the recorded key is handed in"))
    moved_bad.append(va("verify_action_zero_key_handed", "paying", G.sign(W.pk, rdig), RL[0], RL[1], fault("E_SIG_SIGNER"),
                        "the zero address is a 20-byte address like another", key=Z20))
    by_call.append(va("verify_action_call_under_the_zero_key", "serving", "", RL[0], RL[1], ok(answer="SIG_BY_CALL"), key=Z20))
    moved_bad.append(va("verify_action_zero_key_handed_serving", "serving", G.sign(W.sk, rdig), RL[0], RL[1], fault("E_SIG_SIGNER"),
                        "the zero address names no recorded key and no call", key=Z20))
    # the law reads no tie between the key handed in and a key the documents record
    moved_ok.append(va("verify_action_handed_the_other_sides_recorded_key", "paying", G.sign(W.sk, rdig), RL[0], RL[1],
                       ok(answer="SIG_SIGNED"),
                       "the serving side's recorded key, handed in for the paying party, verifies its own signature", key=W.serving))
    moved_ok.append(va("verify_action_handed_the_other_sides_recorded_key_serving", "serving", G.sign(W.pk, rdig), RL[0], RL[1],
                       ok(answer="SIG_SIGNED"),
                       "the paying side's recorded key, handed in for the serving party, verifies its own signature", key=W.paying))
    # each of the seven action messages under the key in office, and under the key that handed on
    for j, (name, args, only) in enumerate(names[:-1]):
        party = only or ("serving", "paying")[j % 2]
        priv = W.sk if party == "serving" else W.pk
        _, _, xdig = action_values(B, base_raw, W.paying, W.pfund, 0, name, args)
        tag = "%s_%s_%s" % (name.lower(), "_".join(str(x) for x in args[:2]) or "x", party)
        moved_ok.append(va("verify_action_in_office_" + tag, party, G.sign(W.ok_, xdig), name, args, ok(answer="SIG_SIGNED"),
                           "signed by the key in office, which is handed in", key=W.other))
        moved_bad.append(va("verify_action_handed_on_" + tag, party, G.sign(priv, xdig), name, args, fault("E_SIG_SIGNER"),
                            "signed by the key that handed on, the key in office handed in", key=W.other))
    mp = va("verify_action_party_before_the_key", "paying", G.sign(W.ok_, adig0), "FileClaim", [0, 1], fault("E_ACTION_PARTY"),
            "the party rule before the slot, whatever key is handed in", key=W.other)
    g.boundary("5.2 an action message is verified against the key handed in",
               [(x, {"answer": "SIG_SIGNED"}) for x in moved_ok], [(x, {"token": "E_SIG_SIGNER"}) for x in moved_bad])
    g.boundary("5.2 the party rule before the key handed in", [(moved_ok[1], {"answer": "SIG_SIGNED"})],
               [(mp, {"token": "E_ACTION_PARTY"})])
    g.case("verify_action_contract_first", "verify-action", [base_arg, Z20, W.pfund, "0", "serving", W.serving, "", "Release"],
           fault("E_CONTRACT_PAYING"), "contract's token before everything of the action")
    g.boundary("5.1 the empty slot answers SIG_BY_CALL",
               [("verify_offer_by_call", {"answer": "SIG_BY_CALL"}), ("verify_contract_by_call", {"answer": "SIG_BY_CALL"})]
               + [(s, {"answer": "SIG_BY_CALL"}) for s in by_call],
               [("verify_offer_form_empty_hex", {"token": "E_SIG_FORM"}), ("verify_offer_form_space", {"token": "E_SIG_FORM"}),
                ("verify_contract_form", {"token": "E_SIG_FORM"}), ("verify_action_form", {"token": "E_SIG_FORM"})])
    g.boundary("5.1 slot a hex65", [("verify_offer_signed", {"answer": "SIG_SIGNED"})],
               [("verify_offer_form_" + label, {"token": "E_SIG_FORM"}) for label, _ in forms])
    g.boundary("galeed/1 5.4 v in {27, 28}", [("verify_offer_signed", {"answer": "SIG_SIGNED"})],
               [(sig_tok[x], {"token": "E_SIG_V"}) for x in ("v26", "v29", "v0")])
    g.boundary("galeed/1 5.4 r and s in [1, n - 1]", [(sig_tok["r_n_minus_1"], {"ok": False})],
               [(sig_tok[x], {"token": "E_SIG_RANGE"}) for x in ("r_zero", "r_n", "s_zero", "s_n")])
    g.boundary("galeed/1 5.4 low s", [(sig_tok["s_at_half"], {"ok": False})],
               [(sig_tok[x], {"token": "E_SIG_HIGH_S"}) for x in ("high_s", "s_half_plus_one")])
    g.boundary("galeed/1 5.4 recovery", [("verify_offer_signed", {"answer": "SIG_SIGNED"})],
               [(sig_tok["r_off_curve"], {"token": "E_SIG_RECOVER"})])
    g.boundary("galeed/1 5.5 the recovered address is the key",
               [("verify_offer_signed", {"answer": "SIG_SIGNED"}), ("verify_contract_signed", {"answer": "SIG_SIGNED"})]
               + [(s, {"answer": "SIG_SIGNED"}) for s in signed],
               [(sig_tok[x], {"token": "E_SIG_SIGNER"}) for x in ("v_flipped", "other_key", "other_digest")]
               + [(s, {"token": "E_SIG_SIGNER"}) for s in
                  ("verify_contract_serving_key", "verify_contract_offer_sig", "verify_contract_other_pick",
                   "verify_action_other_side_key", "verify_action_other_args")])
    # each adjacent pair of the signature tests: the later test's fault alone, against both faults at once
    g.boundary("galeed/1 5.4 order: v before the range", [(sig_tok["r_zero"], {})], [(sig_tok["order_v_range"], {})])
    g.boundary("galeed/1 5.4 order: the range before low s", [(sig_tok["high_s"], {})], [(sig_tok["order_range_high"], {})])
    g.boundary("galeed/1 5.4 order: low s before recovery", [(sig_tok["r_off_curve"], {})], [(sig_tok["order_high_recover"], {})])
    # a draft under every predicate that stands on `contract` (s4.3 step 0)
    DR = ["@docs/ok_draft.md", W.paying, W.pfund, "0"]
    d1 = g.case("verify_contract_draft", "verify-contract", DR + [""], fault("E_OFFER_NO_CANDIDATE"))
    d2 = g.case("action_draft", "action", DR + ["Terminate"], fault("E_OFFER_NO_CANDIDATE"))
    d3 = g.case("action_draft_before_its_arguments", "action", DR + ["FileClaim", "9", "0"], fault("E_OFFER_NO_CANDIDATE"))
    d4 = g.case("verify_action_draft", "verify-action", DR + ["paying", W.paying, "", "Terminate"], fault("E_OFFER_NO_CANDIDATE"))
    g.boundary("4.3 step 0 under every predicate built on the contract",
               [("contract_pick_at_count", {}), ("action_fileclaim_type_at_count", {})], [(d1, {}), (d2, {}), (d3, {}), (d4, {})])

    # galeed/1 s5.4's other failing branch: the recovered point is the point at infinity
    def at_infinity(digest32):
        """A low-s signature whose recovery is r^-1(sR - zG) = O: R = kG and s = z/k."""
        n = G.SECP_N
        z = int.from_bytes(digest32, "big") % n
        k = g.rint(2, n - 2)
        while True:
            x, y = G.pubkey(k)
            sv = z * pow(k, n - 2, n) % n
            if sv > G.HALF_N:
                # -k gives the same x, the other y, and n - s
                k = n - k
                continue
            if 0 < x < n and sv != 0:
                return G.sig_join(x, sv, 27 + (y & 1))
            k = g.rint(2, n - 2)
    i1 = g.case("verify_offer_sig_infinity", "verify-offer", VO + [at_infinity(odig)], fault("E_SIG_RECOVER"),
                "s = z/k and R = kG: the recovered point is the point at infinity")
    ghost = hx(G.keccak256(bytes(64))[-20:])
    garg, graw = with_doc("ok_ghost_serving", mut(B, ["servingKey"], ghost))
    _, _, gdig = offer_values(docs["ok_ghost_serving"], graw)
    i2 = g.case("verify_offer_ghost_infinity", "verify-offer", [garg, at_infinity(gdig)], fault("E_SIG_RECOVER"),
                "servingKey is the address a reader would compute from the affine point (0, 0): no key signs for it")
    g.boundary("galeed/1 5.4 recovery fails at the point at infinity", [("verify_offer_signed", {"answer": "SIG_SIGNED"})],
               [(i1, {}), (i2, {})])
    g.boundary("4.4 the party rule", [(s, {"ok": True}) for s in signed[:4]],
               [(c["slug"], {"token": "E_ACTION_PARTY"}) for c in g.cases if c["slug"].startswith("verify_action_party_")])
    g.boundary("4.4 argument tests before the party rule", [("verify_action_party_before_form", {"token": "E_ACTION_PARTY"})],
               [("verify_action_args_before_party", {"token": "E_ACTION_RUNG"}), ("verify_action_type_before_party", {"token": "E_ACTION_TYPE"})])
    g.boundary("5.2 the party rule before the slot", [("verify_action_form", {"token": "E_SIG_FORM"})],
               [("verify_action_party_before_form", {"token": "E_ACTION_PARTY"})])
    g.boundary("5.2 the derivation's token before the slot",
               [("verify_offer_by_call", {"answer": "SIG_BY_CALL"})],
               [("verify_offer_draft_by_call", {"token": "E_OFFER_NO_CANDIDATE"}), ("verify_contract_pick_first", {"token": "E_CONTRACT_PICK"}),
                ("verify_action_contract_first", {"token": "E_CONTRACT_PAYING"})])

    # producer command
    for i, (priv, dig) in enumerate([(W.sk, odig), (W.pk, c0["contractDigest"]), (1, bytes(32)),
                                     (G.SECP_N - 1, b"\xff" * 32), (W.ok_, G.sha256(b"miknah"))]):
        g.case("sign_%d" % i, "sign", ["%064x" % priv, hx(dig)], ok(sig=G.sign(priv, dig), signer=G.addr_of(priv)))

    # ------------------------------------------------------------------ s6 arithmetic
    def one(q, **over):
        d = mut(B, CA, [W.cand("judge", W.judge, q)])
        for k, v in over.items():
            d = mut(d, [k], v)
        return d

    def feecase(slug, dslug, d, c, amount, predicted=None, note=""):
        arg, _ = with_doc(dslug, d)
        d = docs[dslug]
        if predicted is None:
            q = None
            # the quote of candidate c, read back from the document's bytes
            qraw = unhx(d["candidates"][c]["quote"])
            q = {f: int.from_bytes(qraw[32 * i:32 * i + 32], "big") for i, f in enumerate(G.QUOTE_FIELDS)}
            for f in ("token", "feeUnit", "feedToken", "feedUnit"):
                q[f] = hx(q[f].to_bytes(20, "big"))
            premium, lf = G.fee_of(q, amount)
            predicted = ok(lf=None if lf is None else str(lf), premium=str(premium))
        g.case(slug, "fee", [arg, str(c), str(amount)], predicted, note)
        return slug
    F0 = 10 ** 6
    q_plain = W.quote(premiumBps=250, feeFixed=F0, feeBps=100)
    # the premium is the amount itself, so that two amounts never answer alike
    q_min = W.quote(premiumBps=10000, feeFixed=F0, feeBps=100, feeMin=2 * F0)
    q_max = W.quote(premiumBps=10000, feeFixed=F0, feeBps=100, feeMax=3 * F0)
    q_minmax = W.quote(premiumBps=10000, feeFixed=F0, feeBps=0, feeMin=5 * F0, feeMax=2 * F0)
    feecase("fee_plain", "arith_plain", one(q_plain), 0, 12345678)
    feecase("fee_zero_amount", "arith_plain", one(q_plain), 0, 0)
    feecase("fee_floor", "arith_plain", one(q_plain), 0, 9999, None, "floor of amount * bps / 10000")
    feecase("fee_min_below", "arith_min", one(q_min), 0, 10 ** 8 - 1, None, "raw one below feeMin is raised")
    feecase("fee_min_at", "arith_min", one(q_min), 0, 10 ** 8, None, "raw equal to feeMin")
    feecase("fee_min_above", "arith_min", one(q_min), 0, 10 ** 8 + 100, None, "raw one above feeMin stands")
    feecase("fee_max_below", "arith_max", one(q_max), 0, 2 * 10 ** 8 - 100)
    feecase("fee_max_at", "arith_max", one(q_max), 0, 2 * 10 ** 8)
    feecase("fee_max_above", "arith_max", one(q_max), 0, 2 * 10 ** 8 + 100, None, "raw above feeMax is lowered")
    feecase("fee_min_over_max", "arith_minmax", one(q_minmax), 0, 1, None, "feeMin above feeMax: raised, then lowered to feeMax")
    feecase("fee_by_reference", "cap_ref", docs["cap_ref"], 0, 10 ** 9, None, "by reference: lf is null")
    q_edge = W.quote(premiumBps=10000, feeFixed=MAX - 1000, feeBps=10000, feeMax=5)
    feecase("fee_raw_at_max", "arith_edge", one(q_edge), 0, 1000, None, "raw is exactly 2^256 - 1, then lowered")
    feecase("fee_raw_over", "arith_edge", one(q_edge), 0, 1001, fault("E_OVERFLOW"), "overflow is decided before the two bounds")
    feecase("fee_amount_max", "arith_plain", one(q_plain), 0, MAX, None, "the full product, no intermediate overflow")
    feecase("fee_candidate_at_count", "arith_plain", one(q_plain), 1, 5, fault("E_ESCROW_CANDIDATE"))
    feecase("fee_candidate_last", "ok_base", B, 2, 5)
    g.case("fee_draft", "fee", ["@docs/ok_draft.md", "0", "5"], fault("E_ESCROW_CANDIDATE"), "a draft has no candidate")
    g.boundary("6.1 raw at most 2^256 - 1", [("fee_raw_at_max", {"ok": True, "lf": "5"})], [("fee_raw_over", {"token": "E_OVERFLOW"})])
    # a clamp's two sides meet in `lf` at the edge: the amount, which the premium of these quotes repeats, tells them apart
    FP = ("lf", "premium")
    g.boundary("6.1 raised to a nonzero feeMin", [g.part("fee_min_at", *FP), g.part("fee_min_above", *FP), g.part("fee_plain", *FP)],
               [g.part("fee_min_below", *FP)])
    g.boundary("6.1 lowered to a nonzero feeMax", [g.part("fee_max_at", *FP), g.part("fee_max_below", *FP)],
               [g.part("fee_max_above", *FP)])
    g.boundary("6.1 feeMin before feeMax", [g.part("fee_min_below", *FP)], [g.part("fee_min_over_max", *FP)])
    g.boundary("6.1 direct or by reference", [g.part("fee_plain", "lf")], [("fee_by_reference", {"lf": None})])
    g.boundary("6.1 candidate below the count", [("fee_candidate_last", {"ok": True})],
               [("fee_candidate_at_count", {"token": "E_ESCROW_CANDIDATE"}), ("fee_draft", {"token": "E_ESCROW_CANDIDATE"})])

    def esc(slug, dslug, d, c, predicted=None, note=""):
        arg, _ = with_doc(dslug, d)
        d = docs[dslug]
        if predicted is None:
            qraw = unhx(d["candidates"][c]["quote"])
            q = {f: int.from_bytes(qraw[32 * i:32 * i + 32], "big") for i, f in enumerate(G.QUOTE_FIELDS)}
            for f in ("token", "feeUnit", "feedToken", "feedUnit"):
                q[f] = hx(q[f].to_bytes(20, "big"))
            fee_, n_, extra, bond = int(d["fee"]), d["depositPeriods"], int(d["depositExtra"]), int(d["bond"])
            deposit = n_ * fee_ + extra
            reserve = (n_ * fee_ * q["premiumBps"]) // 10000
            _, lf = G.fee_of(q, deposit if deposit > bond else bond)
            due = fee_ + (fee_ * q["premiumBps"]) // 10000
            if lf is None:
                pt = st = None
            else:
                pt = deposit + reserve + (2 - d["servingRowBy"]) * lf
                st = bond + d["servingRowBy"] * lf
            predicted = ok(deposit=str(deposit), dueOf=str(due), lf=None if lf is None else str(lf),
                           payingTotal=None if pt is None else str(pt), reserve=str(reserve),
                           servingTotal=None if st is None else str(st))
        g.case(slug, "escrow", [arg, str(c)], predicted, note)
        return slug
    esc("escrow_base_0", "ok_base", B, 0)
    esc("escrow_base_1", "ok_base", B, 1)
    esc("escrow_base_2", "ok_base", B, 2, None, "by reference: lf and both totals are null")
    esc("escrow_row_by_serving", "arith_rowby", mut(one(q_plain), ["servingRowBy"], 1), 0)
    esc("escrow_bond_larger", "arith_bond", mut(one(q_plain), ["bond"], str(100 * W.fee)), 0, None,
        "the fee is priced on the larger of deposit and bond")
    esc("escrow_in_advance", "ok_in_advance", ADV, 0)
    esc("escrow_negative_extra", "ok_deposit_negative_extra", docs["ok_deposit_negative_extra"], 0)
    esc("escrow_extra_with_premium", "arith_extra", mut(one(q_plain), ["depositExtra"], "12345678"), 0, None,
        "reserve is the premium on the periodic part alone: the extra amount earns none")
    esc("escrow_min_alone", "arith_min", one(q_min), 0)
    esc("escrow_min_over_max", "arith_minmax", one(q_minmax), 0, None, "raised to feeMin, then lowered to feeMax: both rows carry feeMax")
    g.boundary("6.2 feeMin before feeMax in the totals", [g.part("escrow_min_alone", "lf", "payingTotal")],
               [g.part("escrow_min_over_max", "lf", "payingTotal")])
    esc("escrow_bond_larger_row_by_serving", "arith_bond_row",
        mut(mut(one(q_plain), ["bond"], str(100 * W.fee)), ["servingRowBy"], 1), 0, None,
        "priced on the bond, one row on each side")
    g.boundary("6.2 the fee priced on the larger of deposit and bond",
               [g.part("escrow_row_by_serving", "lf", "servingTotal"), g.part("escrow_base_0", "lf", "payingTotal")],
               [g.part("escrow_bond_larger_row_by_serving", "lf", "servingTotal"), g.part("escrow_bond_larger", "lf", "payingTotal")])
    esc("escrow_negative_extra_with_premium", "arith_negextra",
        mut(mut(one(q_plain), ["depositPeriods"], 3), ["depositExtra"], str(-W.fee)), 0, None,
        "reserve is the premium on three periods, the deposit being two")
    g.boundary("6.2 reserve on the periodic part", [g.part("escrow_base_0", "reserve")],
               [g.part("escrow_extra_with_premium", "reserve"), g.part("escrow_negative_extra_with_premium", "reserve")])
    esc("escrow_candidate_at_count", "ok_base", B, 3, fault("E_ESCROW_CANDIDATE"))
    g.case("escrow_draft", "escrow", ["@docs/ok_draft.md", "0"], fault("E_ESCROW_CANDIDATE"))
    q0 = W.quote(premiumBps=0, feeFixed=0, feeBps=0)
    qF = W.quote(premiumBps=0, feeFixed=F0, feeBps=0)
    q1 = W.quote(premiumBps=1, feeFixed=0, feeBps=0)
    qr0 = W.quote(premiumBps=0, feeUnit=g.addr())
    qr1 = W.quote(premiumBps=1, feeUnit=g.addr())

    def big(q, fee_, n_, extra, bond="0", row=0):
        d = one(q)
        d.update({"fee": str(fee_), "depositPeriods": n_, "depositExtra": str(extra), "bond": str(bond),
                  "servingRowBy": row})
        return d
    esc("escrow_dueof_at_max", "arith_due_ok", big(qr0, MAX, 1, 0), 0, None, "by reference, premium 0: dueOf is exactly 2^256 - 1")
    esc("escrow_dueof_over", "arith_due_over", big(qr1, MAX, 1, 0), 0, fault("E_OVERFLOW"),
        "by reference: dueOf alone overflows, the totals being null")
    esc("escrow_paying_total_at_max", "arith_pt_ok", big(qF, MAX - 2 * F0, 1, 0), 0, None,
        "deposit + reserve + 2 lf is exactly 2^256 - 1")
    esc("escrow_paying_total_over", "arith_pt_over", big(qF, MAX - 2 * F0 + 1, 1, 0), 0, fault("E_OVERFLOW"))
    esc("escrow_serving_total_at_max", "arith_st_ok", big(qF, 1, 1, 0, MAX - F0, 1), 0, None, "bond + lf is exactly 2^256 - 1")
    esc("escrow_serving_total_over", "arith_st_over", big(qF, 1, 1, 0, MAX - F0 + 1, 1), 0, fault("E_OVERFLOW"))
    esc("escrow_serving_total_row0", "arith_st_row0", big(qF, 1, 1, 0, MAX, 0), 0, None,
        "servingRowBy 0: the serving total is the bond alone")
    esc("escrow_raw_over", "arith_raw_over", big(W.quote(premiumBps=0, feeFixed=MAX, feeBps=10000, feeMax=1), W.fee, 1, 0), 0,
        fault("E_OVERFLOW"), "raw overflows before feeMax would lower it")
    esc("escrow_reserve_max", "arith_reserve", big(W.quote(premiumBps=10000, feeFixed=0, feeBps=0, feeUnit=g.addr()), (MAX - 1) // 2, 2, 0), 0,
        None, "premium 10000: reserve is the whole periodic part, 2^256 - 2")
    g.boundary("6.2 dueOf at most 2^256 - 1", [("escrow_dueof_at_max", {"ok": True, "dueOf": str(MAX)})],
               [("escrow_dueof_over", {"token": "E_OVERFLOW"})])
    g.boundary("6.2 payingTotal at most 2^256 - 1", [("escrow_paying_total_at_max", {"payingTotal": str(MAX)})],
               [("escrow_paying_total_over", {"token": "E_OVERFLOW"})])
    g.boundary("6.2 servingTotal at most 2^256 - 1", [("escrow_serving_total_at_max", {"servingTotal": str(MAX)}),
                                                     ("escrow_serving_total_row0", {"servingTotal": str(MAX)})],
               [("escrow_serving_total_over", {"token": "E_OVERFLOW"})])
    g.boundary("6.2 the fee's overflow carried", [("escrow_base_0", {"ok": True})], [("escrow_raw_over", {"token": "E_OVERFLOW"})])
    g.boundary("6.2 totals null by reference", [g.part("escrow_base_0", "lf", "payingTotal", "servingTotal")],
               [("escrow_base_2", {"lf": None, "payingTotal": None, "servingTotal": None})])
    g.boundary("6.2 rows by servingRowBy", [g.part("escrow_base_0", "payingTotal", "servingTotal")],
               [g.part("escrow_row_by_serving", "payingTotal", "servingTotal")])
    g.boundary("6.2 candidate below the count", [("escrow_base_2", {"ok": True})],
               [("escrow_candidate_at_count", {"token": "E_ESCROW_CANDIDATE"}), ("escrow_draft", {"token": "E_ESCROW_CANDIDATE"})])
    g.unobservable("6.2 reserve at most 2^256 - 1",
                   "reserve is at most depositPeriods * fee, which the deposit rule bounds (escrow_reserve_max reaches the largest)")

    def per(slug, amount, own, period, predicted=None, note=""):
        if predicted is None:
            predicted = ok(perPeriod=str(G.ceil_div(amount * period, own)))
        g.case(slug, "periodic", [str(amount), str(own), str(period)], predicted, note)
    per("periodic_exact", 900, 3, 1)
    per("periodic_round_up", 1000, 3, 1, None, "the ceiling")
    per("periodic_small_round_up", 1, 3, 2, None, "two thirds of a unit is one unit")
    per("periodic_zero", 0, 7, 5)
    per("periodic_same", 12345, 86400, 86400)
    per("periodic_longer_base", 100, 86400, 2592000)
    per("periodic_u32_ends", 7, U32, U32)
    per("periodic_at_max", MAX, 2, 2, None, "exactly 2^256 - 1")
    per("periodic_at_max_ceiling", MAX - 1, U32, U32)
    per("periodic_over", MAX, 1, 2, fault("E_OVERFLOW"))
    per("periodic_just_over", (MAX // 2) + 1, 1, 2, fault("E_OVERFLOW"))
    g.boundary("6.3 periodic at most 2^256 - 1", [("periodic_at_max", {"perPeriod": str(MAX)})],
               [("periodic_over", {"token": "E_OVERFLOW"}), ("periodic_just_over", {"token": "E_OVERFLOW"})])
    g.boundary("6.3 the ceiling", [("periodic_exact", {"perPeriod": "300"})], [("periodic_round_up", {"perPeriod": "334"}), ("periodic_small_round_up", {"perPeriod": "1"})])

    # ------------------------------------------------------------------ misuse
    m = [("misuse_no_command", None, []), ("misuse_unknown_command", "frobnicate", []),
         ("misuse_check_no_args", "check", []), ("misuse_check_two_args", "check", [base_arg, base_arg]),
         ("misuse_check_unreadable", "check", ["@docs/absent.md"]),
         ("misuse_quote_odd", "quote", ["0x123"]), ("misuse_quote_upper", "quote", ["0xAB"]),
         ("misuse_quote_noprefix", "quote", ["abcd"]),
         ("misuse_contract_pick_leadzero", "contract", [base_arg, W.paying, W.pfund, "00"]),
         ("misuse_contract_pick_negative", "contract", [base_arg, W.paying, W.pfund, "-1"]),
         ("misuse_contract_pick_empty", "contract", [base_arg, W.paying, W.pfund, ""]),
         ("misuse_contract_pick_2p53", "contract", [base_arg, W.paying, W.pfund, "9007199254740992"]),
         ("misuse_contract_key_upper", "contract", [base_arg, "0x" + "AB" * 20, W.pfund, "0"]),
         ("misuse_contract_fund_short", "contract", [base_arg, W.paying, "0x1234", "0"]),
         ("misuse_contract_missing_arg", "contract", [base_arg, W.paying, W.pfund]),
         ("misuse_contract_unreadable_bad_pick", "contract", ["@docs/absent.md", W.paying, W.pfund, "0"]),
         ("misuse_action_unknown_name", "action", CTX + ["Withdraw"]),
         ("misuse_action_wrong_count", "action", CTX + ["FileClaim", "0"]),
         ("misuse_action_extra_arg", "action", CTX + ["Terminate", "0"]),
         ("misuse_action_amount_form", "action", CTX + ["Settle", "0", "01", "5"]),
         ("misuse_action_no_name", "action", CTX),
         ("misuse_verify_action_party", "verify-action", CTX + ["judge", W.serving, "", "Release"]),
         ("misuse_verify_action_short", "verify-action", CTX + ["serving", W.serving, ""]),
         ("misuse_verify_action_no_key", "verify-action", CTX + ["serving", "", "Release"]),
         ("misuse_verify_action_key_short", "verify-action", CTX + ["serving", "0x1234", "", "Release"]),
         ("misuse_verify_action_key_upper", "verify-action", CTX + ["paying", "0x" + "AB" * 20, "", "Release"]),
         ("misuse_verify_action_key_noprefix", "verify-action", CTX + ["paying", "ab" * 20, "", "Release"]),
         ("misuse_verify_action_key_short_refused_document", "verify-action",
          ["@docs/ok_draft.md", W.paying, W.pfund, "0", "serving", "0x1234", "", "Release"]),
         ("misuse_verify_action_key_upper_refused_document", "verify-action",
          ["@docs/ok_draft.md", W.paying, W.pfund, "0", "paying", "0x" + "AB" * 20, "", "Terminate"]),
         ("misuse_verify_offer_no_sig", "verify-offer", [base_arg]),
         ("misuse_sign_priv_zero", "sign", ["0" * 64, hx(bytes(32))]),
         ("misuse_sign_priv_n", "sign", ["%064x" % G.SECP_N, hx(bytes(32))]),
         ("misuse_sign_priv_prefixed", "sign", ["0x" + "11" * 32, hx(bytes(32))]),
         ("misuse_sign_priv_upper", "sign", ["AB" * 32, hx(bytes(32))]),
         ("misuse_sign_digest_short", "sign", ["11" * 32, "0x" + "00" * 31]),
         ("misuse_fee_amount_form", "fee", [base_arg, "0", "1e3"]),
         ("misuse_fee_amount_over", "fee", [base_arg, "0", str(MAX + 1)]),
         ("misuse_escrow_c_form", "escrow", [base_arg, "x"]),
         ("misuse_periodic_own_zero", "periodic", ["5", "0", "1"]),
         ("misuse_periodic_period_over", "periodic", ["5", "1", str(U32 + 1)]),
         ("misuse_periodic_amount_form", "periodic", ["-5", "1", "1"])]
    for slug, cmd, args in m:
        if cmd is None:
            g.cases.append({"slug": slug, "cmd": "", "args": [], "predicted": MISUSE, "note": "no command at all"})
            g.slugs.add(slug)
        else:
            g.case(slug, cmd, args, MISUSE)
    g.boundary("harness: misuse exits 2 with no output", [("ok_base", {"ok": True})],
               [(slug, {"exit": 2}) for slug, _, _ in m])

    return g


if __name__ == "__main__":
    gen = main()
    man = gen.finish()
    print("miknah.terms/1 seed %d: %d cases, %d boundaries, %d unobservable"
          % (gen.seed, man["counts"]["cases"], man["counts"]["boundaries"], man["counts"]["unobservable"]))
