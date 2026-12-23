#!/usr/bin/env python3
"""The miknah.link/1 corpus: every case with a hand-written prediction and
the boundary list (law s10.1) as manifest data.  `gen.py --seed N [--out
DIR]`; seed 1 is the committed corpus beside this file.  No prediction
passes through a criterion: values are computed by ../gencommon.py."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import gencommon as G  # noqa: E402
from gencommon import (ok, fault, inner, MISUSE, MAX, cj, cjb, hx, unhx, Z20, Z32, World, Deal,  # noqa: E402
                       mut, drop, doc, payload_of, receipt_of, canon_faults)

PREFIXES = [("miknah-receipt:", "receipt"), ("miknah-settle:", "settle"), ("miknah://settle?s=", "settle"),
            ("miknah-release:", "release"), ("miknah://release?r=", "release")]


def main():
    seed, out = G.parse_args(sys.argv[1:])
    g = G.Gen("miknah.link/1", seed, out or HERE)
    W = World(g)
    B = W.base
    D = Deal(W)                                   # both sides signed
    T = {"ok": True}

    def put(kind, slug, raw):
        return g.write("%s/%s.json" % (kind, slug), raw)

    def case1(cmd, kind, slug, value, predicted, note=""):
        """A one-file case; value is an object (written canonically) or bytes."""
        raw = value if isinstance(value, bytes) else cjb(value)
        g.case(slug, cmd, [put(kind, slug, raw)], predicted, note)
        return slug

    def table_cases(cmd, kind, tag, good, required, rows, order, extra_ok=()):
        """The common head of a table and its rows.  rows: [(token, key,
        [(label, bad value)])]; order: [(token, key, bad value)] in the
        table's order, every adjacent pair witnessed."""
        okslug = "%s_ok" % kind
        for tok, raw in canon_faults(cjb(good)):
            s = case1(cmd, kind, "%s_canon_%s" % (kind, tok[2:].lower()), raw, fault(tok))
            g.boundary("%s: galeed/1 3.5 %s" % (kind, tok), [(okslug, T)], [(s, {"token": tok})])
        roots = []
        for label, v in (("array", []), ("string", "x"), ("null", None), ("int", 7)):
            roots.append((case1(cmd, kind, "%s_root_%s" % (kind, label), v, fault(tag)), {"token": tag}))
        g.boundary("%s: root is an object" % kind, [(okslug, T)], roots)
        s = case1(cmd, kind, "%s_canon_before_root" % kind, b"[1, 2]", fault("E_NOT_CANONICAL"))
        g.boundary("%s: canonical before the root's shape" % kind, [(roots[0][0], {"token": tag})],
                   [(s, {"token": "E_NOT_CANONICAL"})])
        miss = []
        for k in required:
            miss.append((case1(cmd, kind, "%s_missing_%s" % (kind, k), drop(good, [k]), fault(tag + "_MISSING")),
                         {"token": tag + "_MISSING"}))
        miss.append((case1(cmd, kind, "%s_missing_all" % kind, {}, fault(tag + "_MISSING")), {"token": tag + "_MISSING"}))
        g.boundary("%s: required members" % kind, [(okslug, T)], miss)
        s1 = case1(cmd, kind, "%s_closed" % kind, mut(good, ["extra"], 1), fault(tag + "_CLOSED"))
        s2 = case1(cmd, kind, "%s_missing_and_extra" % kind, mut(drop(good, [required[-1]]), ["extra"], 1),
                   fault(tag + "_MISSING"))
        g.boundary("%s: no member beyond the list" % kind, [(okslug, T)], [(s1, {"token": tag + "_CLOSED"})])
        g.boundary("%s: missing before closed" % kind, [(s1, {"token": tag + "_CLOSED"})], [(s2, {"token": tag + "_MISSING"})])
        for tok, key, bad in rows:
            fails = []
            for label, v in bad:
                fails.append((case1(cmd, kind, "%s_%s_%s" % (kind, key, label), mut(good, [key], v), fault(tok)),
                              {"token": tok}))
            g.boundary("%s: row %s" % (kind, key), [(okslug, T)] + list(extra_ok), fails)
        seq = [(tag + "_CLOSED", "extra", 1)] + order
        for a, b in zip(seq, seq[1:]):
            s = case1(cmd, kind, "%s_order_%s_%s" % (kind, a[1], b[1]), mut(mut(good, [b[1]], b[2]), [a[1]], a[2]),
                      fault(a[0]))
            g.boundary("%s: order %s before %s" % (kind, a[0], b[0]), [(okslug, T)], [(s, {"token": a[0]})])

    up20 = "0x" + "AB" * 20
    h20 = [("upper", up20), ("short", W.logic[:-2]), ("int", 7), ("null", None)]
    h32 = [("upper", "0x" + "AB" * 32), ("short", "0x" + "ab" * 31), ("hex20", W.logic), ("int", 7)]
    ints = [("string", "1"), ("bool", True), ("null", None)]
    slots = [("empty_hex", "0x"), ("short", "0x" + "ab" * 64), ("upper", "0x" + "AB" * 65), ("int", 7),
             ("null", None), ("space", " ")]

    # ------------------------------------------------------------------ s2 the payload
    P = D.payload

    def pans(d, raw, sig):
        m = {"candidates": len(d["candidates"]), "stage": "offer" if d["candidates"] else "draft",
             "termsHash": hx(G.sha256(raw))}
        if d["candidates"]:
            _, _, od = G.offer_values(d, raw)
            m["offerDigest"] = hx(od)
            m["serving"] = "SIG_BY_CALL" if sig == "" else "SIG_SIGNED"
        return ok(**m)
    case1("payload", "payload", "payload_ok", P, pans(B, D.raw, D.ssig))
    case1("payload", "payload", "payload_ok_by_call", mut(P, ["sig"], ""), pans(B, D.raw, ""),
          "the empty slot: the serving side consents by a call")
    DR = mut(B, ["candidates"], [])
    DRraw = doc(DR)
    PDR = payload_of(DR, DRraw)
    case1("payload", "payload", "payload_ok_draft", PDR, pans(DR, DRraw, None), "a draft carries no sig")
    case1("payload", "payload", "payload_ok_uri", mut(P, ["terms", "uri"], "https://example.org/terms.md"),
          pans(B, D.raw, D.ssig))
    case1("payload", "payload", "payload_ok_uri_empty", mut(P, ["terms", "uri"], ""), pans(B, D.raw, D.ssig))
    NAMED = mut(mut(B, ["payingKey"], W.paying), ["payingFund"], W.pfund)
    DN = Deal(W, NAMED)
    case1("payload", "payload", "payload_ok_named", DN.payload, pans(NAMED, DN.raw, DN.ssig))
    other_logic = g.addr()
    prow = [("E_LINK_V", "v", [("other", "miknah.link/2"), ("int", 1), ("receipt", "miknah.receipt/1")]),
            ("E_LINK_CHAIN", "chainId", ints),
            ("E_LINK_LOGIC", "logic", h20 + [("zero", Z20)]),
            ("E_LINK_CODEHASH", "proxyCodeHash",
             h32 + [("other_logic", hx(G.proxy_code_hash(unhx(other_logic)))),
                    ("initcode_hash", hx(G.keccak256(G.initcode(unhx(W.logic))))), ("zero", Z32)]),
            ("E_LINK_TERMS", "terms",
             [("int", 7), ("array", []), ("no_hash", {"inline_md": P["terms"]["inline_md"]}),
              ("no_inline", {"hash": P["terms"]["hash"]}),
              ("extra", dict(P["terms"], extra=1)),
              ("hash_form", dict(P["terms"], hash="0x12")),
              ("inline_int", dict(P["terms"], inline_md=7)),
              ("uri_int", dict(P["terms"], uri=7)), ("uri_null", dict(P["terms"], uri=None))])]
    porder = [("E_LINK_V", "v", 7), ("E_LINK_CHAIN", "chainId", "x"), ("E_LINK_LOGIC", "logic", 7),
              ("E_LINK_CODEHASH", "proxyCodeHash", 7), ("E_LINK_TERMS", "terms", 7)]
    table_cases("payload", "payload", "E_LINK", P, ["v", "chainId", "logic", "proxyCodeHash", "terms", "enclosures"],
                prow, porder, extra_ok=[("payload_ok_uri", T), ("payload_ok_draft", T)])
    # hash, document, mismatch, stage, sig
    flipped = "0x" + ("0" if P["terms"]["hash"][2] != "0" else "1") + P["terms"]["hash"][3:]
    case1("payload", "payload", "payload_hash_flipped", mut(P, ["terms", "hash"], flipped), fault("E_LINK_HASH"))
    case1("payload", "payload", "payload_hash_of_other_bytes", mut(P, ["terms", "inline_md"], P["terms"]["inline_md"] + "\n"),
          fault("E_LINK_HASH"), "one more byte of prose is another document")
    g.boundary("payload: sha256(inline_md) is hash", [("payload_ok", T)],
               [("payload_hash_flipped", {"token": "E_LINK_HASH"}), ("payload_hash_of_other_bytes", {"token": "E_LINK_HASH"})])

    def with_doc(d, sig="sign", **kw):
        raw = doc(d) if not isinstance(d, bytes) else d
        dd = d if not isinstance(d, bytes) else B
        s = sig
        if sig == "sign":
            try:
                _, _, od = G.offer_values(dd, raw)
                s = G.sign(W.sk, od)
            except Exception:
                s = D.ssig
        p = {"v": "miknah.link/1", "chainId": dd["chainId"], "logic": dd["logic"],
             "proxyCodeHash": hx(G.proxy_code_hash(unhx(dd["logic"]))),
             "terms": {"hash": hx(G.sha256(raw)), "inline_md": raw.decode("utf-8")},
             "enclosures": G.enclosures_of(dd)}
        if s is not None:
            p["sig"] = s
        p.update(kw)
        return p
    docf = []
    for label, d, inn in (
            ("fee", mut(B, ["fee"], "0"), inner("E_TERMS_FEE")),
            ("no_block", b"# no machine block\n", inner("E_TERMS_BLOCK")),
            ("two_fences", doc(B) + doc(B), inner("E_TERMS_FENCES")),
            ("not_canonical", G.text("{ }"), inner("E_NOT_CANONICAL")),
            ("claim_index", mut(B, ["claimTypes", 1, "claimant"], 2), inner("E_CLAIM_CLAIMANT", index=1)),
            ("rung_nested", mut(B, ["claimTypes", 0, "ladder", 1, "prepaidBps"], 1),
             inner("E_CLAIM_RUNG", index=0, inner=inner("E_RUNG_SIDE", index=1))),
            ("quote_nested", mut(B, ["candidates", 2, "quote"], "0x"),
             inner("E_CANDIDATE_QUOTE", index=2, inner=inner("E_QUOTE_LEN"))),
            ("quote_field", mut(B, ["candidates", 0, "quote"], hx(G.quote_bytes(W.quote(feeBps=10001)))),
             inner("E_CANDIDATE_QUOTE", index=0, inner=inner("E_QUOTE_FIELD", field=7)))):
        s = case1("payload", "payload", "payload_doc_" + label, with_doc(d), fault("E_LINK_DOC", inner=inn))
        docf.append((s, {"token": "E_LINK_DOC", "inner": {"token": inn["token"]}}))
    g.boundary("payload: the inline document is a terms document", [("payload_ok", T), ("payload_ok_draft", T)], docf)
    g.unobservable("payload: E_TERMS_UTF8 inside E_LINK_DOC",
                   "the bytes of a string are valid UTF-8, so the terms law's first test has no failing side here")
    o2 = mut(B, ["chainId"], B["chainId"] + 1)
    mm = [(case1("payload", "payload", "payload_mismatch_chain", with_doc(o2, chainId=B["chainId"]), fault("E_LINK_MISMATCH")),
           {"token": "E_LINK_MISMATCH"})]
    o3 = mut(B, ["logic"], other_logic)
    mm.append((case1("payload", "payload", "payload_mismatch_logic",
                     with_doc(o3, logic=W.logic, proxyCodeHash=hx(G.proxy_code_hash(unhx(W.logic)))),
                     fault("E_LINK_MISMATCH")), {"token": "E_LINK_MISMATCH"}))
    g.boundary("payload: the document's chainId and logic are the payload's", [("payload_ok", T)], mm)
    st = [(case1("payload", "payload", "payload_stage_offer_without_sig", drop(P, ["sig"]), fault("E_LINK_STAGE")),
           {"token": "E_LINK_STAGE"}),
          (case1("payload", "payload", "payload_stage_draft_with_sig", mut(PDR, ["sig"], D.ssig), fault("E_LINK_STAGE")),
           {"token": "E_LINK_STAGE"}),
          (case1("payload", "payload", "payload_stage_draft_with_empty_sig", mut(PDR, ["sig"], ""), fault("E_LINK_STAGE"),
                 "an empty slot is a member present"), {"token": "E_LINK_STAGE"})]
    g.boundary("payload: sig present exactly on an offer", [("payload_ok", T), ("payload_ok_draft", T)], st)
    sf = [(case1("payload", "payload", "payload_sig_" + label, mut(P, ["sig"], v), fault("E_LINK_SIG")), {"token": "E_LINK_SIG"})
          for label, v in slots]
    g.boundary("payload: sig a slot", [("payload_ok", T), ("payload_ok_by_call", {"serving": "SIG_BY_CALL"})], sf)

    def sigvars(digest32, priv):
        good = G.sign(priv, digest32)
        r, s, v = G.sig_parts(good)
        n = G.SECP_N
        x = 5
        while pow(x ** 3 + 7, (G.FIELD_P - 1) // 2, G.FIELD_P) == 1:
            x += 1
        return [("v", G.sig_join(r, s, 29), "E_SIG_V"), ("range", G.sig_join(r, 0, v), "E_SIG_RANGE"),
                ("high_s", G.sig_join(r, n - s, 55 - v), "E_SIG_HIGH_S"),
                ("recover", G.sig_join(x, s, v), "E_SIG_RECOVER"),
                ("signer", G.sign(W.ok_, digest32), "E_SIG_SIGNER")]
    sv = []
    for label, sig, tok in sigvars(D.c["offerDigest"], W.sk):
        sv.append((case1("payload", "payload", "payload_sigtoken_" + label, mut(P, ["sig"], sig), fault(tok)), {"token": tok}))
    sv.append((case1("payload", "payload", "payload_sigtoken_paying_key", mut(P, ["sig"], G.sign(W.pk, D.c["offerDigest"])),
                     fault("E_SIG_SIGNER"), "the paying key signs no offer"), {"token": "E_SIG_SIGNER"}))
    g.boundary("payload: sig verifies under servingKey", [("payload_ok", {"serving": "SIG_SIGNED"})], sv)
    oo = [("codehash_terms", mut(mut(P, ["terms"], 7), ["proxyCodeHash"], Z32), "E_LINK_CODEHASH"),
          ("terms_hash", mut(mut(P, ["terms", "hash"], flipped), ["terms", "extra"], 1), "E_LINK_TERMS"),
          ("hash_doc", mut(with_doc(mut(B, ["fee"], "0")), ["terms", "hash"], flipped), "E_LINK_HASH"),
          ("doc_mismatch", with_doc(mut(o2, ["expiry"], "x"), chainId=B["chainId"]), "E_LINK_DOC"),
          ("mismatch_stage", drop(with_doc(o2, chainId=B["chainId"]), ["sig"]), "E_LINK_MISMATCH"),
          ("stage_sig", mut(PDR, ["sig"], 7), "E_LINK_STAGE"),
          ("sig_before_verify", mut(P, ["sig"], "0x" + "00" * 64), "E_LINK_SIG")]
    for label, v, tok in oo:
        s = case1("payload", "payload", "payload_order_" + label, v, fault(tok, inner=inner("E_TERMS_EXPIRY")) if tok == "E_LINK_DOC" else fault(tok))
        g.boundary("payload: order %s (%s)" % (tok, label), [("payload_ok", T)], [(s, {"token": tok})])

    # ------------------------------------------------------------------ s2 the enclosures
    E = P["enclosures"]
    NC, NE = len(B["claimTypes"]), len(P["enclosures"])     # the first NC enclosures are class documents
    A0 = NC                                                 # the place of the first annex

    def b64(b):
        return G.b64u(b).decode("ascii")

    def enc(slug, value, predicted, note=""):
        return case1("payload", "payload", "payload_enclosures_" + slug, value, predicted, note)

    def pe(v, p=None):
        return mut(P if p is None else p, ["enclosures"], v)

    def at(i, e, es=None):
        out = list(E if es is None else es)
        out[i] = e
        return out
    FORM, BYTES = fault("E_LINK_ENCLOSURES"), "E_LINK_ENCLOSURE"
    other = b64(b"another file\n")
    # a document whose files are small ones: no file at all, one byte, two bytes, three bytes that spell the two
    # characters the standard alphabet writes otherwise, and a class document of no text encoding
    small = [b"", b"\x00", b"\x00\x00", b"\xfb\xff\xbf"]
    XS = mut(mut(B, ["annexes"], [{"name_md": "file %d" % k, "sha256": G.named(b)} for k, b in enumerate(small)]),
             ["claimTypes", 1, "classHash"], G.named(b"\xff\xfe\x00class document\x80\n"))
    PS = with_doc(XS)
    ES = PS["enclosures"]
    assert ES[A0:] == ["", "AA", "AAA", "-_-_"]
    XSraw = doc(XS)
    enc("ok_small_files", PS, pans(XS, XSraw, PS["sig"]),
        "the empty string spells a file of no bytes; a class document need be no text")
    X0 = mut(B, ["annexes"], [])
    P0 = with_doc(X0)
    enc("ok_no_annex", P0, pans(X0, doc(X0), P0["sig"]), "a document of no annex encloses its class documents alone")
    # the array and its elements
    nf = [(enc("not_array_" + label, pe(v), FORM), {"token": "E_LINK_ENCLOSURES"})
          for label, v in (("object", {}), ("string", E[0]), ("int", 7), ("null", None), ("bool", True))]
    g.boundary("payload: enclosures an array", [("payload_ok", T), ("payload_ok_draft", T)], nf)
    ns = [(enc("element_" + label, pe(at(i, v)), FORM), {"token": "E_LINK_ENCLOSURES"})
          for label, i, v in (("int", 0, 7), ("null", 0, None), ("array", 0, [E[0]]), ("object", 0, {"b64": E[0]}),
                              ("bool_last", NE - 1, False), ("int_last", NE - 1, 0))]
    g.boundary("payload: each enclosure a string", [("payload_ok", T)], ns)
    one = ES[A0 + 1]            # "AA": one byte
    two = ES[A0 + 2]            # "AAA": two bytes
    al = [("plus", at(A0 + 3, "+_-_", ES), "the standard alphabet's 62nd character"),
          ("slash", at(A0 + 3, "-/-_", ES), "the standard alphabet's 63rd character"),
          ("standard_alphabet", at(A0 + 3, "+/+/", ES), "the same three bytes in the standard alphabet"),
          ("padding_two", at(A0 + 1, one + "==", ES), "padding is refused"),
          ("padding_one", at(A0 + 2, two + "=", ES), "padding is refused"),
          ("space_inside", at(0, ES[0][:8] + " " + ES[0][8:], ES), ""),
          ("space_after", at(A0 + 1, one + " ", ES), ""),
          ("space_alone", at(A0, " ", ES), "the file of no bytes is spelled by the empty string alone"),
          ("dot", at(0, ES[0][:-1] + ".", ES), ""),
          ("percent", at(0, "%2D" + ES[0][3:], ES), "")]
    # every other printable character outside the alphabet, each at a place of its own in an element of four
    REST = [chr(c) for c in range(0x21, 0x7f) if not (chr(c).isalnum() or chr(c) in "-_+/=.%")]
    assert len(REST) == 25
    al += [("char_%02x" % ord(c), at(A0 + 3, "-_-_"[:k % 4] + c + "-_-_"[k % 4 + 1:], ES), "U+%04X" % ord(c)) for k, c in enumerate(REST)]
    # every printable character outside the alphabet as the one fault of an element: four of it inside a good
    # spelling, so that the length's class and the last character stand, and a reader that drops it reads the file
    ALL = [chr(c) for c in range(0x20, 0x7f) if not (chr(c).isalnum() or chr(c) in "-_")]
    assert len(ALL) == 31
    al += [("alone_%02x" % ord(c), at(A0 + 3, "-_" + c * 4 + "-_", ES), "four of U+%04X inside the spelling of a file" % ord(c))
           for c in ALL]
    af = [(enc("alphabet_" + label, pe(v, PS), FORM, note), {"token": "E_LINK_ENCLOSURES"}) for label, v, note in al]
    g.boundary("payload: every character of an enclosure of the alphabet", [("payload_enclosures_ok_small_files", T)], af)
    lf = [(enc("length_" + label, pe(at(A0 + 1, v, ES), PS), FORM), {"token": "E_LINK_ENCLOSURES"})
          for label, v in (("1", "A"), ("5", "AAAAA"), ("9", "AAAAAAAAA"))]
    g.boundary("payload: the length of an enclosure not 1 modulo 4", [("payload_enclosures_ok_small_files", T)], lf)
    tf = [(enc("tail_" + label, pe(at(i, v, ES), PS), FORM, note), {"token": "E_LINK_ENCLOSURES"})
          for label, i, v, note in (("2_low_bit", A0 + 1, "AB", "two characters: the low 4 bits of the last must be zero, "
                                     "and a reader that drops them finds the file's own byte"),
                                    ("2_bit_8", A0 + 1, "AI", ""), ("2_all", A0 + 1, "AP", ""),
                                    ("3_low_bit", A0 + 2, "AAB", "three characters: the low 2 bits of the last must be zero"),
                                    ("3_bit_2", A0 + 2, "AAC", ""), ("3_all", A0 + 2, "AAD", ""))]
    g.boundary("payload: the unused trailing bits of an enclosure are zero", [("payload_enclosures_ok_small_files", T)], tf)
    # canonical form reads the string before this law does
    cf = [(enc("canon_line_feed", pe(at(0, E[0][:76] + "\n" + E[0][76:])), fault("E_VALUE_CHARSET"),
               "a line feed inside the string, as a wrapped encoding has: canonical form refuses the string"),
           {"token": "E_VALUE_CHARSET"}),
          (enc("canon_non_ascii", pe(at(0, E[0] + "é")), fault("E_VALUE_CHARSET")), {"token": "E_VALUE_CHARSET"})]
    g.boundary("payload: canonical form before the enclosures", [("payload_enclosures_alphabet_space_inside", {"token": "E_LINK_ENCLOSURES"})], cf)
    # as many elements as claim types and annexes together
    cn = [("none", [], P), ("one_fewer", E[:-1], P), ("first_dropped", E[1:], P), ("class_documents_alone", E[:NC], P),
          ("annexes_alone", E[NC:], P), ("one_more_empty", E + [""], P), ("one_more_repeat", E + [E[-1]], P),
          ("one_more_other", E + [other], P), ("twice", E + E, P),
          ("no_annex_one_more", P0["enclosures"] + [other], P0), ("no_annex_one_fewer", P0["enclosures"][:1], P0)]
    cnf = [(enc("count_" + label, pe(v, p_), FORM), {"token": "E_LINK_ENCLOSURES"}) for label, v, p_ in cn]
    g.boundary("payload: as many enclosures as claim types and annexes together",
               [("payload_ok", T), ("payload_enclosures_ok_no_annex", T), ("payload_enclosures_ok_small_files", T)], cnf)
    # each enclosure in its place
    swap_ca = at(0, E[A0], at(A0, E[0]))
    swap_aa = at(A0, E[A0 + 1], at(A0 + 1, E[A0]))
    swap_cc = at(0, E[1], at(1, E[0]))
    file0 = G.FILES[B["claimTypes"][0]["classHash"]]
    by = [("first", at(0, other), 0, "the first class document is another file"),
          ("last_class_document", at(NC - 1, other), NC - 1, ""),
          ("first_annex", at(A0, other), A0, ""),
          ("last_annex", at(NE - 1, other), NE - 1, ""),
          ("class_document_and_annex_exchanged", swap_ca, 0, "every file is there, two of them in each other's place"),
          ("two_annexes_exchanged", swap_aa, A0, "every file is there, two of them in each other's place"),
          ("two_class_documents_exchanged", swap_cc, 0, ""),
          ("reversed", E[::-1], 0, ""),
          ("annexes_first", E[NC:] + E[:NC], 0, "the annexes, then the class documents"),
          ("two_wrong", at(1, other, at(NE - 1, other)), 1, "the first element that fails is named"),
          ("one_byte_more", at(0, b64(file0 + b"\n")), 0, ""),
          ("one_byte_fewer", at(0, b64(file0[:-1])), 0, ""),
          ("empty_for_a_file", at(A0, ""), A0, "the empty string spells no bytes, and the annex's file has some"),
          ("the_digest_itself", at(A0, b64(unhx(B["annexes"][0]["sha256"]))), A0, "the 32 bytes of the digest are not the file"),
          ("the_same_file_twice", at(A0 + 1, E[A0]), A0 + 1, "")]
    byf = [(enc("file_" + label, pe(v), fault(BYTES, index=k), note), {"token": BYTES, "index": k}) for label, v, k, note in by]
    bys = [("small_empty_place_filled", at(A0, one, ES), A0, "the annex's file has no bytes, and the element spells one"),
           ("small_one_byte_other", at(A0 + 1, "AQ", ES), A0 + 1, "a b64 whose trailing bits are zero, of another byte"),
           ("small_two_bytes_other", at(A0 + 2, "AAE", ES), A0 + 2, "a b64 whose trailing bits are zero, of other bytes"),
           ("small_one_byte_for_two", at(A0 + 2, one, ES), A0 + 2, ""),
           ("small_class_document", at(1, ES[0], ES), 1, "")]
    byf += [(enc("file_" + label, pe(v, PS), fault(BYTES, index=k), note), {"token": BYTES, "index": k}) for label, v, k, note in bys]
    g.boundary("payload: each enclosure is the file its place names",
               [("payload_ok", T), ("payload_enclosures_ok_small_files", T), ("payload_ok_draft", T)], byf)
    # the most a document names: sixteen claim types and thirty-two annexes
    XM = mut(mut(B, ["claimTypes"], [dict(B["claimTypes"][0], classHash=G.named(G.class_document(hx(G.sha256(b"class %d" % k)))))
                                     for k in range(16)]),
             ["annexes"], [{"name_md": "Annex %d" % k, "sha256": G.named(g.filebytes(24 + k))} for k in range(32)])
    PM = with_doc(XM)
    EM = PM["enclosures"]
    enc("ok_forty_eight", PM, pans(XM, doc(XM), PM["sig"]), "sixteen claim types and thirty-two annexes")
    m1 = enc("forty_eight_last_wrong", pe(at(47, other, EM), PM), fault(BYTES, index=47))
    m2 = enc("forty_eight_first_annex_wrong", pe(at(16, other, EM), PM), fault(BYTES, index=16))
    m3 = enc("forty_seven", pe(EM[:47], PM), FORM)
    m4 = enc("forty_nine", pe(EM + [EM[47]], PM), FORM)
    g.boundary("payload: forty-eight enclosures", [("payload_enclosures_ok_forty_eight", T)],
               [(m1, {"token": BYTES, "index": 47}), (m2, {"token": BYTES, "index": 16}), (m3, {"token": "E_LINK_ENCLOSURES"}),
                (m4, {"token": "E_LINK_ENCLOSURES"})])
    # a file of ninety-six kibibytes
    big = g.filebytes(96 * 1024)
    XL = mut(B, ["annexes"], [{"name_md": "Recording", "sha256": G.named(big)}])
    PL = with_doc(XL)
    enc("ok_large_file", PL, pans(XL, doc(XL), PL["sig"]), "an annex of 98,304 bytes")
    flip = bytearray(big)
    flip[len(big) // 2] ^= 1
    l1 = enc("large_file_one_bit", pe(at(NC, b64(bytes(flip)), PL["enclosures"]), PL), fault(BYTES, index=NC),
             "one bit of the file is another")
    g.boundary("payload: a large enclosure, every byte of it", [("payload_enclosures_ok_large_file", T)],
               [(l1, {"token": BYTES, "index": NC})])
    # a draft encloses as an offer does
    df = [(case1("payload", "payload", "payload_draft_no_enclosures", drop(PDR, ["enclosures"]), fault("E_LINK_MISSING"),
                 "a draft is exempt from nothing"), {"token": "E_LINK_MISSING"}),
          (enc("draft_none", pe([], PDR), FORM), {"token": "E_LINK_ENCLOSURES"}),
          (enc("draft_one_fewer", pe(PDR["enclosures"][:-1], PDR), FORM), {"token": "E_LINK_ENCLOSURES"}),
          (enc("draft_file_wrong", pe(at(A0, other, PDR["enclosures"]), PDR), fault(BYTES, index=A0)), {"token": BYTES, "index": A0})]
    g.boundary("payload: a draft carries its enclosures", [("payload_ok_draft", T)], df)
    # the rows in order
    bad_sig = G.sign(W.ok_, D.c["offerDigest"])
    eo = [("sigtoken_enclosures", mut(pe(7), ["sig"], bad_sig), fault("E_SIG_SIGNER"),
           "a signature that fails and enclosures that fail: the signature's token"),
          ("sigtoken_file", mut(pe(at(0, other)), ["sig"], bad_sig), fault("E_SIG_SIGNER"), ""),
          ("sig_enclosures", mut(pe(7), ["sig"], "0x"), fault("E_LINK_SIG"), ""),
          ("stage_enclosures", pe(7, mut(PDR, ["sig"], "")), fault("E_LINK_STAGE"), "a draft with a sig"),
          ("doc_enclosures", pe(7, with_doc(mut(B, ["fee"], "0"))), fault("E_LINK_DOC", inner=inner("E_TERMS_FEE")), ""),
          ("form_before_files", pe(at(0, other, at(NE - 1, E[NE - 1] + "="))), FORM,
           "the first file is another and the last element is no b64: every element's form is decided first"),
          ("count_before_files", pe(at(0, other) + [other]), FORM,
           "the first file is another and there is one element too many"),
          ("form_and_count", pe(E[:-1] + [7]), FORM, "")]
    for label, v, pred, note in eo:
        tok = __import__("json").loads(pred["stdout"])["token"]
        s_ = enc("order_" + label, v, pred, note)
        g.boundary("payload: order %s (%s)" % (tok, label), [("payload_ok", T)], [(s_, {"token": tok})])

    # ------------------------------------------------------------------ s3 the receipt
    R = D.receipt
    case1("receipt", "receipt", "receipt_ok", R, ok())
    case1("receipt", "receipt", "receipt_ok_by_call", mut(R, ["sig"], ""), ok())
    case1("receipt", "receipt", "receipt_ok_zero_addresses", mut(mut(R, ["payingKey"], Z20), ["payingFund"], Z20), ok(),
          "the receipt's table tests forms; the binding decides zero")
    case1("receipt", "receipt", "receipt_ok_pick_max", mut(R, ["pick"], G.INT_MAX), ok())
    rrow = [("E_RECEIPT_V", "v", [("other", "miknah.receipt/2"), ("int", 1), ("link", "miknah.link/1")]),
            ("E_RECEIPT_TERMS", "termsHash", h32), ("E_RECEIPT_PICK", "pick", ints),
            ("E_RECEIPT_PAYING", "payingKey", h20), ("E_RECEIPT_FUND", "payingFund", h20),
            ("E_RECEIPT_SIG", "sig", slots)]
    rorder = [("E_RECEIPT_V", "v", 7), ("E_RECEIPT_TERMS", "termsHash", 7), ("E_RECEIPT_PICK", "pick", "x"),
              ("E_RECEIPT_PAYING", "payingKey", 7), ("E_RECEIPT_FUND", "payingFund", 7), ("E_RECEIPT_SIG", "sig", 7)]
    table_cases("receipt", "receipt", "E_RECEIPT", R, ["v", "termsHash", "pick", "payingKey", "payingFund", "sig"],
                rrow, rorder, extra_ok=[("receipt_ok_by_call", T), ("receipt_ok_zero_addresses", T)])

    # ------------------------------------------------------------------ s3.2 binding
    def bind(slug, payload, receipt, predicted, note=""):
        a = put("payload", "bind_" + slug + "_p", cjb(payload) if not isinstance(payload, bytes) else payload)
        b = put("receipt", "bind_" + slug + "_r", cjb(receipt) if not isinstance(receipt, bytes) else receipt)
        g.case("bind_" + slug, "bind-receipt", [a, b], predicted, note)
        return "bind_" + slug

    def bans(deal, answer=None):
        return ok(answer=answer or ("RECEIPT_BOUND" if deal.psig != "" else "RECEIPT_BY_CALL"),
                  contractDigest=hx(deal.c["contractDigest"]), contractId=hx(deal.c["contractId"]),
                  instance=hx(deal.c["instance"]), serving=deal.form(deal.ssig))
    bind("ok", P, R, bans(D))
    Dc = Deal(W, paying_sig="")
    bind("ok_by_call", Dc.payload, Dc.receipt, bans(Dc), "the paying side's slot is empty")
    Dcc = Deal(W, serving_sig="", paying_sig="")
    bind("ok_both_by_call", Dcc.payload, Dcc.receipt, bans(Dcc))
    Ds = Deal(W, serving_sig="")
    bind("ok_serving_by_call", Ds.payload, Ds.receipt, bans(Ds))
    D1 = Deal(W, pick=1)
    bind("ok_pick1", D1.payload, D1.receipt, bans(D1), "the guild candidate")
    D2 = Deal(W, pick=2)
    bind("ok_pick2", D2.payload, D2.receipt, bans(D2))
    Dk = Deal(W, pf=W.paying)
    bind("ok_fund_is_key", Dk.payload, Dk.receipt, bans(Dk))
    bind("ok_named", DN.payload, DN.receipt, bans(DN))
    bind("draft", PDR, R, fault("E_BIND_DRAFT"))
    bind("terms_other", P, mut(R, ["termsHash"], g.h32()), fault("E_BIND_TERMS"))
    bind("terms_of_named", P, DN.receipt, fault("E_BIND_TERMS"), "a receipt for another offer")
    bind("pick_at_count", P, mut(R, ["pick"], 3), fault("E_CONTRACT_PICK"))
    bind("paying_zero", P, mut(R, ["payingKey"], Z20), fault("E_CONTRACT_PAYING"))
    bind("paying_is_serving", P, mut(R, ["payingKey"], W.serving), fault("E_CONTRACT_PAYING"))
    bind("paying_is_judge", P, mut(R, ["payingKey"], W.judge2), fault("E_CONTRACT_PAYING"))
    bind("fund_zero", P, mut(R, ["payingFund"], Z20), fault("E_CONTRACT_FUND"))
    bind("named_other_key", DN.payload, mut(DN.receipt, ["payingKey"], W.other), fault("E_CONTRACT_NAMED"))
    CAPD = mut(B, ["fee"], str(W.fee + 1))
    Dcap = Deal(W, CAPD, pick=0)
    bind("cap_over", Dcap.payload, mut(Dcap.receipt, ["pick"], 1), fault("E_CONTRACT_CAP"))
    bsv = []
    for label, sig, tok in sigvars(D.c["contractDigest"], W.pk):
        bsv.append((bind("sigtoken_" + label, P, mut(R, ["sig"], sig), fault(tok)), {"token": tok}))
    bsv.append((bind("sig_other_pick", P, mut(R, ["pick"], 1), fault("E_SIG_SIGNER"),
                     "a signature over pick 0 presented with pick 1"), {"token": "E_SIG_SIGNER"}))
    bsv.append((bind("sig_other_fund", P, mut(R, ["payingFund"], W.sfund), fault("E_SIG_SIGNER")), {"token": "E_SIG_SIGNER"}))
    bsv.append((bind("sig_offer_sig", P, mut(R, ["sig"], D.ssig), fault("E_SIG_SIGNER")), {"token": "E_SIG_SIGNER"}))
    g.boundary("bind: an offer payload", [("bind_ok", T)], [("bind_draft", {"token": "E_BIND_DRAFT"})])
    g.boundary("bind: termsHash is the document's", [("bind_ok", T)],
               [("bind_terms_other", {"token": "E_BIND_TERMS"}), ("bind_terms_of_named", {"token": "E_BIND_TERMS"})])
    g.boundary("bind: contract yields", [("bind_ok", T), ("bind_ok_pick1", T), ("bind_ok_pick2", T), ("bind_ok_fund_is_key", T), ("bind_ok_named", T)],
               [("bind_pick_at_count", {"token": "E_CONTRACT_PICK"}), ("bind_paying_zero", {"token": "E_CONTRACT_PAYING"}),
                ("bind_paying_is_serving", {"token": "E_CONTRACT_PAYING"}), ("bind_paying_is_judge", {"token": "E_CONTRACT_PAYING"}),
                ("bind_fund_zero", {"token": "E_CONTRACT_FUND"}), ("bind_named_other_key", {"token": "E_CONTRACT_NAMED"}),
                ("bind_cap_over", {"token": "E_CONTRACT_CAP"})])
    g.boundary("bind: sig verifies under payingKey", [("bind_ok", {"answer": "RECEIPT_BOUND"})], bsv)
    g.boundary("bind: RECEIPT_BOUND or RECEIPT_BY_CALL", [("bind_ok", {"answer": "RECEIPT_BOUND"}), ("bind_ok_serving_by_call", {"answer": "RECEIPT_BOUND", "serving": "SIG_BY_CALL"})],
               [("bind_ok_by_call", {"answer": "RECEIPT_BY_CALL"}), ("bind_ok_both_by_call", {"answer": "RECEIPT_BY_CALL", "serving": "SIG_BY_CALL"})])
    bo = [("draft_terms", PDR, mut(R, ["termsHash"], g.h32()), "E_BIND_DRAFT"),
          ("terms_pick", P, mut(mut(R, ["termsHash"], g.h32()), ["pick"], 9), "E_BIND_TERMS"),
          ("contract_sig", P, mut(mut(R, ["pick"], 9), ["sig"], D.ssig), "E_CONTRACT_PICK"),
          ("contract_by_call", P, mut(mut(R, ["payingFund"], Z20), ["sig"], ""), "E_CONTRACT_FUND")]
    for label, p_, r_, tok in bo:
        s = bind("order_" + label, p_, r_, fault(tok))
        g.boundary("bind: order %s (%s)" % (tok, label), [("bind_ok", T)], [(s, {"token": tok})])
    s = bind("payload_fault_first", mut(P, ["v"], "x"), mut(R, ["v"], "x"), fault("E_LINK_V"), "harness: the payload is decided first")
    s3 = bind("payload_enclosure_fault", pe(at(1, other)), R, fault("E_LINK_ENCLOSURE", index=1),
              "the payload's last row is decided before the receipt is bound to it")
    s2 = bind("receipt_fault_before_binding", PDR, mut(R, ["sig"], 7), fault("E_RECEIPT_SIG"),
              "harness: the receipt is decided before the binding")
    g.boundary("harness: payload, receipt, then binding", [("bind_draft", {"token": "E_BIND_DRAFT"})],
               [(s, {"token": "E_LINK_V"}), (s2, {"token": "E_RECEIPT_SIG"}), (s3, {"token": "E_LINK_ENCLOSURE", "index": 1})])

    # ------------------------------------------------------------------ s4 the pack
    PK = D.pack

    def kans(deal):
        return ok(contractDigest=hx(deal.c["contractDigest"]), contractId=hx(deal.c["contractId"]),
                  instance=hx(deal.c["instance"]), paying=deal.form(deal.psig), pick=deal.pick,
                  serving=deal.form(deal.ssig), termsHash=hx(G.sha256(deal.raw)))
    case1("pack", "pack", "pack_ok", PK, kans(D))
    case1("pack", "pack", "pack_ok_by_call", Dcc.pack, kans(Dcc))
    case1("pack", "pack", "pack_ok_pick2", D2.pack, kans(D2))
    case1("pack", "pack", "pack_ok_named", DN.pack, kans(DN))
    krow = [("E_PACK_V", "v", [("other", "miknah.pack/2"), ("int", 1)]), ("E_PACK_CHAIN", "chainId", ints),
            ("E_PACK_INSTANCE", "instance", h20), ("E_PACK_ID", "contractId", h32)]
    korder = [("E_PACK_V", "v", 7), ("E_PACK_CHAIN", "chainId", "x"), ("E_PACK_INSTANCE", "instance", 7),
              ("E_PACK_ID", "contractId", 7)]
    table_cases("pack", "pack", "E_PACK", PK, ["v", "chainId", "instance", "contractId", "payload", "receipt"],
                krow, korder, extra_ok=[("pack_ok_by_call", T)])
    pp = []
    for label, v, inn in (("int", 7, inner("E_LINK")), ("null", None, inner("E_LINK")),
                          ("string", cj(with_doc(mut(B, ["annexes", 1, "name_md"], "Annex 2"))), inner("E_LINK")),
                          ("v", mut(P, ["v"], "x"), inner("E_LINK_V")),
                          ("doc", with_doc(mut(B, ["fee"], "0")), inner("E_LINK_DOC", inner=inner("E_TERMS_FEE"))),
                          ("sig", mut(P, ["sig"], G.sign(W.ok_, D.c["offerDigest"])), inner("E_SIG_SIGNER")),
                          ("no_enclosures", drop(P, ["enclosures"]), inner("E_LINK_MISSING")),
                          ("enclosures_count", pe(E[:-1]), inner("E_LINK_ENCLOSURES")),
                          ("enclosures_file", pe(at(A0, other)), inner("E_LINK_ENCLOSURE", index=A0))):
        pp.append((case1("pack", "pack", "pack_payload_" + label, mut(PK, ["payload"], v), fault("E_PACK_PAYLOAD", inner=inn)),
                   {"token": "E_PACK_PAYLOAD", "inner": {"token": inn["token"]}}))
    g.boundary("pack: the payload member is a payload", [("pack_ok", T)], pp)
    pr = []
    for label, v, inn in (("int", 7, inner("E_RECEIPT")), ("string", cj(R), inner("E_RECEIPT")),
                          ("sig", mut(R, ["sig"], "0x"), inner("E_RECEIPT_SIG")),
                          ("missing", drop(R, ["pick"]), inner("E_RECEIPT_MISSING"))):
        pr.append((case1("pack", "pack", "pack_receipt_" + label, mut(PK, ["receipt"], v), fault("E_PACK_RECEIPT", inner=inn)),
                   {"token": "E_PACK_RECEIPT", "inner": {"token": inn["token"]}}))
    g.boundary("pack: the receipt member is a receipt", [("pack_ok", T)], pr)
    pb = []
    for label, pv, rv, inn in (("draft", PDR, R, inner("E_BIND_DRAFT")),
                               ("terms", P, mut(R, ["termsHash"], g.h32()), inner("E_BIND_TERMS")),
                               ("pick", P, mut(R, ["pick"], 3), inner("E_CONTRACT_PICK")),
                               ("signer", P, mut(R, ["sig"], D.ssig), inner("E_SIG_SIGNER")),
                               ("high_s", P, mut(R, ["sig"], sigvars(D.c["contractDigest"], W.pk)[2][1]), inner("E_SIG_HIGH_S"))):
        pb.append((case1("pack", "pack", "pack_bind_" + label, mut(mut(PK, ["payload"], pv), ["receipt"], rv),
                         fault("E_PACK_BIND", inner=inn)), {"token": "E_PACK_BIND", "inner": {"token": inn["token"]}}))
    g.boundary("pack: the receipt binds to the payload", [("pack_ok", T)], pb)
    pm = [(case1("pack", "pack", "pack_mismatch_chain", mut(PK, ["chainId"], PK["chainId"] + 1), fault("E_PACK_MISMATCH")), {"token": "E_PACK_MISMATCH"}),
          (case1("pack", "pack", "pack_mismatch_chain_alone", mut(PK, ["chainId"], PK["chainId"] + 7), fault("E_PACK_MISMATCH"),
                 "instance and contractId are the ones the binding gives: the chain alone differs"), {"token": "E_PACK_MISMATCH"}),
          (case1("pack", "pack", "pack_mismatch_instance", mut(PK, ["instance"], g.addr()), fault("E_PACK_MISMATCH")), {"token": "E_PACK_MISMATCH"}),
          (case1("pack", "pack", "pack_mismatch_id", mut(PK, ["contractId"], g.h32()), fault("E_PACK_MISMATCH")), {"token": "E_PACK_MISMATCH"}),
          (case1("pack", "pack", "pack_mismatch_other_pick", mut(mut(PK, ["instance"], D1.pack["instance"]), ["contractId"], D1.pack["contractId"]),
                 fault("E_PACK_MISMATCH"), "the scalars of the contract over pick 1"), {"token": "E_PACK_MISMATCH"})]
    g.boundary("pack: the three scalars are the bound contract's", [("pack_ok", T), ("pack_ok_pick2", T)], pm)
    ko = [("id_payload", mut(mut(PK, ["payload"], 7), ["contractId"], 7), fault("E_PACK_ID")),
          ("payload_receipt", mut(mut(PK, ["payload"], 7), ["receipt"], 7), fault("E_PACK_PAYLOAD", inner=inner("E_LINK"))),
          ("receipt_bind", mut(mut(PK, ["payload"], PDR), ["receipt"], 7), fault("E_PACK_RECEIPT", inner=inner("E_RECEIPT"))),
          ("bind_mismatch", mut(mut(PK, ["receipt", "pick"], 3), ["chainId"], PK["chainId"] + 1),
           fault("E_PACK_BIND", inner=inner("E_CONTRACT_PICK")))]
    for label, v, pred in ko:
        s = case1("pack", "pack", "pack_order_" + label, v, pred)
        g.boundary("pack: order (%s)" % label, [("pack_ok", T)], [(s, {"ok": False})])
    g.unobservable("pack: a canonical token inside payload or receipt",
                   "a member's canonical bytes are canonical by construction (law s10.1)")
    g.unobservable("E_SIG_FORM", "each table decides the slot's form under its own token first (law s8)")
    g.unobservable("int at most 2^53 - 1", "galeed/1 s3.2 bounds every JSON integer; canonical form names E_NUMBER first")

    # ------------------------------------------------------------------ s5, s6 settle and release
    ch, inst = B["chainId"], hx(D.c["instance"])

    def settle_obj(by, claim, amount, expiry, sig="sign", **over):
        dg = D.action_digest("Settle", [claim, amount, expiry])
        if sig == "sign":
            sig = G.sign(W.sk if by == 0 else W.pk, dg)
        o = {"v": "miknah.settle/1", "chainId": ch, "instance": inst, "by": by, "claim": claim,
             "amount": str(amount), "expiry": expiry, "sig": sig}
        o.update(over)
        return o, dg

    def release_obj(by, sig="sign", **over):
        dg = D.action_digest("Release", [])
        if sig == "sign":
            sig = G.sign(W.sk if by == 0 else W.pk, dg)
        o = {"v": "miknah.release/1", "chainId": ch, "instance": inst, "by": by, "sig": sig}
        o.update(over)
        return o, dg
    S0, sdg = settle_obj(0, 1, 12345, 2 * 10 ** 9)
    case1("settle", "settle", "settle_ok", S0, ok())
    case1("settle", "settle", "settle_ok_ends", settle_obj(1, G.INT_MAX, MAX, 0, sig="")[0], ok())
    srow = [("E_SETTLE_V", "v", [("other", "miknah.settle/2"), ("int", 1), ("release", "miknah.release/1")]),
            ("E_SETTLE_CHAIN", "chainId", ints), ("E_SETTLE_INSTANCE", "instance", h20),
            ("E_SETTLE_BY", "by", [("two", 2), ("string", "0"), ("bool", False)]),
            ("E_SETTLE_CLAIM", "claim", ints),
            ("E_SETTLE_AMOUNT", "amount", [("int", 5), ("leadzero", "01"), ("neg", "-1"), ("over", str(MAX + 1)), ("empty", "")]),
            ("E_SETTLE_EXPIRY", "expiry", ints), ("E_SETTLE_SIG", "sig", slots)]
    sorder = [("E_SETTLE_V", "v", 7), ("E_SETTLE_CHAIN", "chainId", "x"), ("E_SETTLE_INSTANCE", "instance", 7),
              ("E_SETTLE_BY", "by", 2), ("E_SETTLE_CLAIM", "claim", "x"), ("E_SETTLE_AMOUNT", "amount", 7),
              ("E_SETTLE_EXPIRY", "expiry", "x"), ("E_SETTLE_SIG", "sig", 7)]
    table_cases("settle", "settle", "E_SETTLE", S0, ["v", "chainId", "instance", "by", "claim", "amount", "expiry", "sig"],
                srow, sorder, extra_ok=[("settle_ok_ends", T)])
    R0, rdg = release_obj(0)
    case1("release", "release", "release_ok", R0, ok())
    case1("release", "release", "release_ok_paying_by_call", release_obj(1, sig="")[0], ok())
    lrow = [("E_RELEASE_V", "v", [("other", "miknah.release/2"), ("int", 1), ("settle", "miknah.settle/1")]),
            ("E_RELEASE_CHAIN", "chainId", ints), ("E_RELEASE_INSTANCE", "instance", h20),
            ("E_RELEASE_BY", "by", [("two", 2), ("string", "1"), ("bool", True)]), ("E_RELEASE_SIG", "sig", slots)]
    lorder = [("E_RELEASE_V", "v", 7), ("E_RELEASE_CHAIN", "chainId", "x"), ("E_RELEASE_INSTANCE", "instance", 7),
              ("E_RELEASE_BY", "by", 2), ("E_RELEASE_SIG", "sig", 7)]
    table_cases("release", "release", "E_RELEASE", R0, ["v", "chainId", "instance", "by", "sig"], lrow, lorder,
                extra_ok=[("release_ok_paying_by_call", T)])
    pack_arg = put("pack", "pack_ok", cjb(PK))

    def bindx(cmd, kind, slug, value, predicted, pack=None, note="", key=None):
        a = pack_arg if pack is None else put("pack", "for_" + slug, cjb(pack) if not isinstance(pack, bytes) else pack)
        b = put(kind, slug, cjb(value) if not isinstance(value, bytes) else value)
        if key is None:
            # the key in office handed in: the key the documents record for the party `by` names, unless a
            # case says otherwise
            key = W.paying if isinstance(value, dict) and value.get("by") == 1 else W.serving
        g.case(slug, cmd, [a, b, key], predicted, note)
        return slug
    bs = "bind-settle"
    bindx(bs, "settle", "bsettle_ok_serving", S0, ok(answer="SETTLE_BOUND", digest=hx(sdg)))
    S1, sdg1 = settle_obj(1, 0, 0, 0)
    bindx(bs, "settle", "bsettle_ok_paying", S1, ok(answer="SETTLE_BOUND", digest=hx(sdg1)))
    bindx(bs, "settle", "bsettle_ok_by_call", mut(S0, ["sig"], ""), ok(answer="SETTLE_BY_CALL", digest=hx(sdg)))
    Sm, sdgm = settle_obj(1, G.INT_MAX, MAX, G.INT_MAX, sig="")
    bindx(bs, "settle", "bsettle_ok_ends", Sm, ok(answer="SETTLE_BY_CALL", digest=hx(sdgm)))
    bindx(bs, "settle", "bsettle_instance_chain", mut(S0, ["chainId"], ch + 1), fault("E_BIND_INSTANCE"))
    bindx(bs, "settle", "bsettle_instance_address", mut(S0, ["instance"], g.addr()), fault("E_BIND_INSTANCE"))
    bindx(bs, "settle", "bsettle_instance_by_call", mut(mut(S0, ["instance"], g.addr()), ["sig"], ""), fault("E_BIND_INSTANCE"),
          note="the instance before the empty slot")
    bindx(bs, "settle", "bsettle_by_flipped", mut(S0, ["by"], 1), fault("E_SIG_SIGNER"), note="the serving side's signature under by = 1")
    bindx(bs, "settle", "bsettle_amount_changed", mut(S0, ["amount"], "12346"), fault("E_SIG_SIGNER"))
    bindx(bs, "settle", "bsettle_claim_changed", mut(S0, ["claim"], 2), fault("E_SIG_SIGNER"))
    bindx(bs, "settle", "bsettle_expiry_changed", mut(S0, ["expiry"], 2 * 10 ** 9 + 1), fault("E_SIG_SIGNER"))
    bindx(bs, "settle", "bsettle_release_sig", mut(S0, ["sig"], R0["sig"]), fault("E_SIG_SIGNER"), note="a release signature is no settlement")
    stv = [(bindx(bs, "settle", "bsettle_sigtoken_" + label, mut(S0, ["sig"], sig), fault(tok)), {"token": tok})
           for label, sig, tok in sigvars(sdg, W.sk)]
    bindx(bs, "settle", "bsettle_other_pack", S0, fault("E_BIND_INSTANCE"), pack=D1.pack, note="a settlement of another contract")
    bindx(bs, "settle", "bsettle_pack_fault_first", mut(S0, ["v"], "x"), fault("E_PACK_V"), pack=mut(PK, ["v"], "x"),
          note="harness: the pack is decided first")
    bindx(bs, "settle", "bsettle_settle_fault", mut(mut(S0, ["instance"], g.addr()), ["by"], 2), fault("E_SETTLE_BY"),
          note="harness: the offer's own table before the binding")
    g.boundary("bind-settle: chainId and instance are the pack's", [("bsettle_ok_serving", T), ("bsettle_ok_paying", T)],
               [("bsettle_instance_chain", {"token": "E_BIND_INSTANCE"}), ("bsettle_instance_address", {"token": "E_BIND_INSTANCE"}),
                ("bsettle_other_pack", {"token": "E_BIND_INSTANCE"})])
    g.boundary("bind-settle: instance before the slot", [("bsettle_ok_by_call", {"answer": "SETTLE_BY_CALL"})],
               [("bsettle_instance_by_call", {"token": "E_BIND_INSTANCE"})])
    g.boundary("bind-settle: sig verifies under the key by names", [("bsettle_ok_serving", {"answer": "SETTLE_BOUND"}), ("bsettle_ok_paying", {"answer": "SETTLE_BOUND"})],
               stv + [(s, {"token": "E_SIG_SIGNER"}) for s in ("bsettle_by_flipped", "bsettle_amount_changed", "bsettle_claim_changed",
                                                                "bsettle_expiry_changed", "bsettle_release_sig")])
    g.boundary("bind-settle: SETTLE_BOUND or SETTLE_BY_CALL", [("bsettle_ok_serving", {"answer": "SETTLE_BOUND"})],
               [("bsettle_ok_by_call", {"answer": "SETTLE_BY_CALL"}), ("bsettle_ok_ends", {"answer": "SETTLE_BY_CALL"})])
    g.boundary("harness: pack, offer, then binding", [("bsettle_instance_address", {"token": "E_BIND_INSTANCE"})],
               [("bsettle_pack_fault_first", {"token": "E_PACK_V"}), ("bsettle_settle_fault", {"token": "E_SETTLE_BY"})])
    # s5.2: the slot is verified against the key handed in, the key in office of the party `by` names
    sm_ok, sm_bad = [], []
    for by, priv, word in ((0, W.sk, "serving"), (1, W.pk, "paying")):
        Sx, dgx = settle_obj(by, 3, 777, 2 * 10 ** 9, sig="")
        sm_ok.append(bindx(bs, "settle", "bsettle_key_in_office_signs_" + word, mut(Sx, ["sig"], G.sign(W.ok_, dgx)),
                           ok(answer="SETTLE_BOUND", digest=hx(dgx)), key=W.other,
                           note="the party's record has moved: its key in office signs and is handed in"))
        sm_bad.append(bindx(bs, "settle", "bsettle_recorded_key_signs_after_move_" + word, mut(Sx, ["sig"], G.sign(priv, dgx)),
                            fault("E_SIG_SIGNER"), key=W.other,
                            note="the key the documents record signs and another key is handed in"))
        bindx(bs, "settle", "bsettle_call_under_another_key_" + word, Sx, ok(answer="SETTLE_BY_CALL", digest=hx(dgx)), key=W.other,
              note="an empty slot reads no key")
    Sx, dgx = settle_obj(0, 3, 777, 2 * 10 ** 9, sig="")
    sm_bad.append(bindx(bs, "settle", "bsettle_key_in_office_signs_recorded_handed", mut(Sx, ["sig"], G.sign(W.ok_, dgx)),
                        fault("E_SIG_SIGNER"), note="the key in office signs and the recorded key is handed in"))
    sm_ok.append(bindx(bs, "settle", "bsettle_by_names_no_key", mut(mut(Sx, ["by"], 1), ["sig"], G.sign(W.sk, dgx)),
                       ok(answer="SETTLE_BOUND", digest=hx(dgx)), key=W.serving,
                       note="`by` takes no key from the documents: the key handed in decides"))
    sm_bad.append(bindx(bs, "settle", "bsettle_zero_key_handed", mut(Sx, ["sig"], G.sign(W.sk, dgx)), fault("E_SIG_SIGNER"),
                        key=G.Z20, note="the zero address names no recorded key and no call"))
    g.boundary("bind-settle: an empty slot reads no key",
               [("bsettle_call_under_another_key_serving", {"answer": "SETTLE_BY_CALL"}),
                ("bsettle_call_under_another_key_paying", {"answer": "SETTLE_BY_CALL"})],
               [("bsettle_recorded_key_signs_after_move_serving", {"token": "E_SIG_SIGNER"}),
                ("bsettle_recorded_key_signs_after_move_paying", {"token": "E_SIG_SIGNER"})])
    g.boundary("bind-settle: the slot is verified against the key handed in", [(x, {"answer": "SETTLE_BOUND"}) for x in sm_ok],
               [(x, {"token": "E_SIG_SIGNER"}) for x in sm_bad])
    bindx(bs, "settle", "bsettle_instance_before_the_key", mut(mut(Sx, ["instance"], W.other), ["sig"], G.sign(W.ok_, dgx)),
          fault("E_BIND_INSTANCE"), key=W.other)
    br = "bind-release"
    bindx(br, "release", "brelease_ok_serving", R0, ok(answer="RELEASE_BOUND", digest=hx(rdg)))
    R1, _ = release_obj(1)
    bindx(br, "release", "brelease_ok_paying", R1, ok(answer="RELEASE_BOUND", digest=hx(rdg)))
    bindx(br, "release", "brelease_ok_by_call", mut(R1, ["sig"], ""), ok(answer="RELEASE_BY_CALL", digest=hx(rdg)))
    bindx(br, "release", "brelease_instance_chain", mut(R0, ["chainId"], ch + 1), fault("E_BIND_INSTANCE"))
    bindx(br, "release", "brelease_instance_address", mut(mut(R0, ["instance"], g.addr()), ["sig"], ""), fault("E_BIND_INSTANCE"))
    bindx(br, "release", "brelease_by_flipped", mut(R0, ["by"], 1), fault("E_SIG_SIGNER"))
    bindx(br, "release", "brelease_settle_sig", mut(R0, ["sig"], S0["sig"]), fault("E_SIG_SIGNER"))
    rtv = [(bindx(br, "release", "brelease_sigtoken_" + label, mut(R0, ["sig"], sig), fault(tok)), {"token": tok})
           for label, sig, tok in sigvars(rdg, W.sk)]
    bindx(br, "release", "brelease_other_pack", R0, fault("E_BIND_INSTANCE"), pack=D2.pack)
    g.boundary("bind-release: chainId and instance are the pack's", [("brelease_ok_serving", T)],
               [("brelease_instance_chain", {"token": "E_BIND_INSTANCE"}), ("brelease_instance_address", {"token": "E_BIND_INSTANCE"}),
                ("brelease_other_pack", {"token": "E_BIND_INSTANCE"})])
    g.boundary("bind-release: sig verifies under the key by names", [("brelease_ok_serving", {"answer": "RELEASE_BOUND"}), ("brelease_ok_paying", {"answer": "RELEASE_BOUND"})],
               rtv + [("brelease_by_flipped", {"token": "E_SIG_SIGNER"}), ("brelease_settle_sig", {"token": "E_SIG_SIGNER"})])
    g.boundary("bind-release: RELEASE_BOUND or RELEASE_BY_CALL", [("brelease_ok_paying", {"answer": "RELEASE_BOUND"})],
               [("brelease_ok_by_call", {"answer": "RELEASE_BY_CALL"})])
    bindx(br, "release", "brelease_ok_serving_by_call", mut(R0, ["sig"], ""), ok(answer="RELEASE_BY_CALL", digest=hx(rdg)),
          note="the serving side's empty slot")
    g.boundary("bind-release: the empty slot under either party", [("brelease_ok_serving_by_call", {"answer": "RELEASE_BY_CALL"})],
               [("brelease_ok_serving", {"answer": "RELEASE_BOUND"})])

    # the bytes of a string are its UTF-8 encoding: prose in other scripts
    rawn = doc(B, pre="# Conditions g\u00e9n\u00e9rales \u00b7 \u670d\u52a1\u6761\u6b3e\n\nLes parties conviennent de ce qui suit, \u53cc\u65b9\u7ea6\u5b9a\u5982\u4e0b\u3002\n\n")
    _, _, odn = G.offer_values(B, rawn)
    Pn = G.payload_of(B, rawn, G.sign(W.sk, odn))
    case1("payload", "payload", "payload_ok_prose_in_other_scripts", Pn, pans(B, rawn, "signed"),
          "inline_md carries characters past ASCII: its bytes are their UTF-8")
    s16 = case1("payload", "payload", "payload_hash_of_utf16", mut(Pn, ["terms", "hash"], hx(G.sha256(rawn.decode("utf-8").encode("utf-16-le")))),
                fault("E_LINK_HASH"), "the digest of the same characters in another encoding")
    g.boundary("payload: the bytes of inline_md are its UTF-8", [("payload_ok_prose_in_other_scripts", T)], [(s16, {})])

    # a hex row that states a form and no nonzero rule admits zero; what refuses a zero is the comparison after it
    z1 = case1("pack", "pack", "pack_instance_zero", mut(PK, ["instance"], G.Z20), fault("E_PACK_MISMATCH"))
    z2 = case1("pack", "pack", "pack_id_zero", mut(PK, ["contractId"], G.Z32), fault("E_PACK_MISMATCH"))
    rm_ok, rm_bad = [], []
    for by, priv, word in ((0, W.sk, "serving"), (1, W.pk, "paying")):
        Rx, _ = release_obj(by, sig="")
        rm_ok.append(bindx(br, "release", "brelease_key_in_office_signs_" + word, mut(Rx, ["sig"], G.sign(W.ok_, rdg)),
                           ok(answer="RELEASE_BOUND", digest=hx(rdg)), key=W.other))
        rm_bad.append(bindx(br, "release", "brelease_recorded_key_signs_after_move_" + word, mut(Rx, ["sig"], G.sign(priv, rdg)),
                            fault("E_SIG_SIGNER"), key=W.other))
        bindx(br, "release", "brelease_call_under_another_key_" + word, Rx, ok(answer="RELEASE_BY_CALL", digest=hx(rdg)), key=W.other)
    Rx, _ = release_obj(1, sig="")
    rm_bad.append(bindx(br, "release", "brelease_key_in_office_signs_recorded_handed", mut(Rx, ["sig"], G.sign(W.ok_, rdg)),
                        fault("E_SIG_SIGNER")))
    rm_bad.append(bindx(br, "release", "brelease_zero_key_handed", mut(Rx, ["sig"], G.sign(W.pk, rdg)), fault("E_SIG_SIGNER"),
                        key=G.Z20, note="the zero address is a 20-byte address like another"))
    rm_ok.append(bindx(br, "release", "brelease_handed_the_other_sides_recorded_key", mut(Rx, ["sig"], G.sign(W.sk, rdg)),
                       ok(answer="RELEASE_BOUND", digest=hx(rdg)), key=W.serving,
                       note="`by` names the paying side; the serving side's recorded key is handed in and verifies its own signature"))
    g.boundary("bind-release: an empty slot reads no key",
               [("brelease_call_under_another_key_serving", {"answer": "RELEASE_BY_CALL"}),
                ("brelease_call_under_another_key_paying", {"answer": "RELEASE_BY_CALL"})],
               [("brelease_recorded_key_signs_after_move_serving", {"token": "E_SIG_SIGNER"}),
                ("brelease_recorded_key_signs_after_move_paying", {"token": "E_SIG_SIGNER"})])
    g.boundary("bind-release: the slot is verified against the key handed in", [(x, {"answer": "RELEASE_BOUND"}) for x in rm_ok],
               [(x, {"token": "E_SIG_SIGNER"}) for x in rm_bad])

    f1 = case1("pack", "pack", "pack_instance_one_byte", mut(PK, ["instance"], "0x12"), fault("E_PACK_INSTANCE"))
    f2 = case1("pack", "pack", "pack_id_one_byte", mut(PK, ["contractId"], "0x12"), fault("E_PACK_ID"))
    g.boundary("pack: instance and contractId are hex of their length, zero included", [(z1, {}), (z2, {})], [(f1, {}), (f2, {})])
    z3 = case1("settle", "settle", "settle_ok_instance_zero", mut(S0, ["instance"], G.Z20), ok())
    z4 = case1("release", "release", "release_ok_instance_zero", mut(R0, ["instance"], G.Z20), ok())
    f3 = case1("settle", "settle", "settle_instance_one_byte", mut(S0, ["instance"], "0x12"), fault("E_SETTLE_INSTANCE"))
    f4 = case1("release", "release", "release_instance_one_byte", mut(R0, ["instance"], "0x12"), fault("E_RELEASE_INSTANCE"))
    g.boundary("settle, release: instance a hex20, zero included", [(z3, T), (z4, T)], [(f3, {}), (f4, {})])
    z5 = bindx(bs, "settle", "bsettle_instance_zero", mut(mut(S0, ["instance"], G.Z20), ["sig"], ""), fault("E_BIND_INSTANCE"))
    g.boundary("bind-settle: a zero instance is refused by the binding", [("bsettle_ok_by_call", {"answer": "SETTLE_BY_CALL"})], [(z5, {})])

    # ------------------------------------------------------------------ s7 transport
    bodies = {"receipt": cjb(R), "settle": cjb(S0), "release": cjb(R0)}
    enc_ok, dec_ok = [], []
    for i, (prefix, kind) in enumerate(PREFIXES):
        body = bodies[kind]
        text = prefix.encode() + G.b64u(body)
        src = put(kind, "%s_ok" % kind, body)
        enc_ok.append(g.case("encode_%d_%s" % (i, kind), "encode", [prefix, src], ok(text=text.decode())))
        t = g.write("texts/ok_%d_%s.txt" % (i, kind), text)
        dec_ok.append(g.case("decode_%d_%s" % (i, kind), "decode", [t],
                             ok(kind=kind, length=len(body), prefix=prefix, sha256=hx(G.sha256(body)))))

    def dec(slug, text, predicted, note=""):
        g.case("decode_" + slug, "decode", [g.write("texts/%s.txt" % slug, text)], predicted, note)
        return "decode_" + slug

    def dok(prefix, kind, body):
        return ok(kind=kind, length=len(body), prefix=prefix, sha256=hx(G.sha256(body)))
    p0 = b"miknah-receipt:"
    for n in (0, 1, 2, 3, 4, 5):
        body = bytes(range(1, n + 1))
        dec("len_%d" % n, p0 + G.b64u(body), dok("miknah-receipt:", "receipt", body), "%d bytes carried" % n)
        g.case("encode_len_%d" % n, "encode", ["miknah-receipt:", g.write("texts/body_%d.bin" % n, body)],
               ok(text=(p0 + G.b64u(body)).decode()))
    dec("all_alphabet", p0 + b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
        dok("miknah-receipt:", "receipt", __import__("base64").urlsafe_b64decode(
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_")))
    pf_ = [dec("prefix_none", G.b64u(cjb(R)), fault("E_TEXT_PREFIX")), dec("prefix_empty", b"", fault("E_TEXT_PREFIX")),
           dec("prefix_partial", b"miknah-receipt", fault("E_TEXT_PREFIX")),
           dec("prefix_case", b"Miknah-receipt:" + G.b64u(cjb(R)), fault("E_TEXT_PREFIX")),
           dec("prefix_leading_space", b" miknah-receipt:" + G.b64u(cjb(R)), fault("E_TEXT_PREFIX")),
           dec("prefix_of_amendment_law", b"miknah-amend:" + G.b64u(cjb(R)), fault("E_TEXT_PREFIX"),
               "the amendment law's prefix is no prefix of this law"),
           dec("prefix_https", b"https://miknah-receipt:" + G.b64u(cjb(R)), fault("E_TEXT_PREFIX")),
           dec("prefix_payload_as_text", b"miknah://open?p=" + G.b64u(cjb(PDR)), fault("E_TEXT_PREFIX"),
               "a payload travels as a file and has no text"),
           dec("prefix_pack_as_text", b"miknah://import?p=" + G.b64u(cjb(PK)), fault("E_TEXT_PREFIX"),
               "a pack travels as a file and has no text")]
    g.boundary("7.2 one of the five prefixes", [(s, T) for s in dec_ok], [(s, {"token": "E_TEXT_PREFIX"}) for s in pf_])
    al = [dec("alphabet_plus", p0 + b"ab+d", fault("E_TEXT_ALPHABET")), dec("alphabet_slash", p0 + b"ab/d", fault("E_TEXT_ALPHABET")),
          dec("alphabet_padding", p0 + b"AQ==", fault("E_TEXT_ALPHABET"), "padding is refused"),
          dec("alphabet_newline", p0 + G.b64u(cjb(R)) + b"\n", fault("E_TEXT_ALPHABET"), "a trailing line feed is a byte outside the alphabet"),
          dec("alphabet_space", p0 + b"AQ ID", fault("E_TEXT_ALPHABET")),
          dec("alphabet_high_byte", p0 + b"AQ\xc3\xa9", fault("E_TEXT_ALPHABET")),
          dec("alphabet_dot", p0 + b"AQ.D", fault("E_TEXT_ALPHABET"))]
    al += [dec("alphabet_char_%02x" % ord(c), p0 + (b"AQID"[:k % 4] + c.encode() + b"AQID"[k % 4 + 1:]), fault("E_TEXT_ALPHABET"),
               "U+%04X" % ord(c)) for k, c in enumerate(REST)]
    # the same one fault in a text, under a short prefix and under the two prefixes of URI form in turn; there the
    # characters a URI's reader consumes stand as it would consume them
    al += [dec("alphabet_alone_%02x" % ord(c), p0 + b"AQ" + c.encode() * 4 + b"ID", fault("E_TEXT_ALPHABET"),
               "four of U+%04X inside a good spelling" % ord(c)) for c in ALL]
    URIP = (b"miknah://settle?s=", b"miknah://release?r=")
    as_uri = {"%": b"AQ%49D", "&": b"AQID&x=AQID", "#": b"AQID#AQID"}
    al += [dec("alphabet_uri_%02x" % ord(c), URIP[k % 2] + as_uri.get(c, b"AQ" + c.encode() * 4 + b"ID"), fault("E_TEXT_ALPHABET"),
               "U+%04X after a prefix of URI form: the prefix is bytes, and what follows it is no query value" % ord(c))
           for k, c in enumerate(ALL)]
    g.boundary("7.2 every byte of the alphabet", [("decode_all_alphabet", T)], [(s, {"token": "E_TEXT_ALPHABET"}) for s in al])
    ln = [dec("length_1", p0 + b"A", fault("E_TEXT_LENGTH")), dec("length_5", p0 + b"AQIDB", fault("E_TEXT_LENGTH")),
          dec("length_9", p0 + b"AQIDBAUGB", fault("E_TEXT_LENGTH"))]
    g.boundary("7.2 length not 1 modulo 4", [("decode_len_0", {"length": 0}), ("decode_len_1", {"length": 1}), ("decode_len_2", {"length": 2}),
                                           ("decode_len_3", {"length": 3})], [(s, {"token": "E_TEXT_LENGTH"}) for s in ln])
    tl = [dec("tail_2_low_bit", p0 + b"AR", fault("E_TEXT_TAIL"), "two characters: the low 4 bits of the last must be zero"),
          dec("tail_2_bit_8", p0 + b"AY", fault("E_TEXT_TAIL")),
          dec("tail_3_low_bit", p0 + b"AQJ", fault("E_TEXT_TAIL"), "three characters: the low 2 bits of the last must be zero"),
          dec("tail_3_bit_2", p0 + b"AQK", fault("E_TEXT_TAIL")),
          dec("tail_6", p0 + b"AQIDBB", fault("E_TEXT_TAIL"))]
    dec("tail_2_ok_bit_16", p0 + b"AQ", dok("miknah-receipt:", "receipt", b"\x01"))
    dec("tail_3_ok_bit_4", p0 + b"AQI", dok("miknah-receipt:", "receipt", b"\x01\x02"))
    g.boundary("7.2 unused trailing bits are zero", [("decode_tail_2_ok_bit_16", T), ("decode_tail_3_ok_bit_4", T), ("decode_len_4", T)],
               [(s, {"token": "E_TEXT_TAIL"}) for s in tl])
    o1 = dec("order_prefix_alphabet", b"miknah-receipt" + b"+", fault("E_TEXT_PREFIX"))
    o2_ = dec("order_alphabet_length", p0 + b"+", fault("E_TEXT_ALPHABET"), "one character outside the alphabet: the alphabet before the length")
    o3_ = dec("order_alphabet_tail", p0 + b"A+R", fault("E_TEXT_ALPHABET"))
    g.boundary("7.2 order of the text tests", [("decode_length_1", {"token": "E_TEXT_LENGTH"})],
               [(o1, {"token": "E_TEXT_PREFIX"}), (o2_, {"token": "E_TEXT_ALPHABET"}), (o3_, {"token": "E_TEXT_ALPHABET"})])
    dec("carries_non_document", b"miknah://settle?s=" + G.b64u(b"not json"), dok("miknah://settle?s=", "settle", b"not json"),
        "decoding decides nothing about the bytes")

    # ------------------------------------------------------------------ misuse
    m = [("misuse_no_command", "", []), ("misuse_unknown", "verify", [pack_arg]),
         ("misuse_payload_no_arg", "payload", []), ("misuse_payload_two", "payload", [pack_arg, pack_arg]),
         ("misuse_payload_unreadable", "payload", ["@payload/absent.json"]),
         ("misuse_bind_one_arg", "bind-receipt", [pack_arg]),
         ("misuse_bind_unreadable_second", "bind-settle", [pack_arg, "@settle/absent.json", W.serving]),
         ("misuse_bind_settle_no_key", "bind-settle", [pack_arg, "@settle/bsettle_ok_serving.json"]),
         ("misuse_bind_release_no_key", "bind-release", [pack_arg, "@release/brelease_ok_serving.json"]),
         ("misuse_bind_settle_key_short", "bind-settle", [pack_arg, "@settle/bsettle_ok_serving.json", "0x1234"]),
         ("misuse_bind_release_key_upper", "bind-release", [pack_arg, "@release/brelease_ok_serving.json", "0x" + "AB" * 20]),
         ("misuse_bind_receipt_three", "bind-receipt", [pack_arg, pack_arg, W.serving]),
         ("misuse_bind_settle_key_short_refused_pack", "bind-settle",
          [put("pack", "misuse_refused", b"{}"), "@settle/bsettle_ok_serving.json", "0x1234"]),
         ("misuse_bind_release_key_upper_refused_offer", "bind-release",
          [pack_arg, put("release", "misuse_refused", b"{}"), "0x" + "AB" * 20]),
         ("misuse_encode_prefix", "encode", ["miknah-amend:", pack_arg]),
         ("misuse_encode_prefix_payload", "encode", ["miknah://open?p=", "@payload/payload_ok.json"]),
         ("misuse_encode_prefix_pack", "encode", ["miknah://import?p=", pack_arg]),
         ("misuse_encode_prefix_partial", "encode", ["miknah-receipt", pack_arg]),
         ("misuse_encode_no_file", "encode", ["miknah-receipt:"]),
         ("misuse_decode_unreadable", "decode", ["@texts/absent.txt"])]
    for slug, cmd, args in m:
        if cmd == "":
            g.cases.append({"slug": slug, "cmd": "", "args": [], "predicted": MISUSE, "note": "no command at all"})
            g.slugs.add(slug)
        else:
            g.case(slug, cmd, args, MISUSE)
    g.boundary("harness: misuse exits 2 with no output", [("payload_ok", T)], [(slug, {"exit": 2}) for slug, _, _ in m])
    return g


if __name__ == "__main__":
    gen = main()
    man = gen.finish()
    print("miknah.link/1 seed %d: %d cases, %d boundaries, %d unobservable"
          % (gen.seed, man["counts"]["cases"], man["counts"]["boundaries"], man["counts"]["unobservable"]))
