#!/usr/bin/env python3
"""compare.py <terms|link|amendment|dossier> [<corpus dir>]

Runs the criterion of one MIKNAH law over its corpus and, where the
candidate variable is set (MKT_CANDIDATE, MKL_CANDIDATE, MKA_CANDIDATE,
MKD_CANDIDATE: a command line, split on spaces), a candidate beside it.
Prints first the manifest's law, seed and sha256.  Then checks, in this
order: the shape of the manifest (the key set of every case, unique slugs,
the counts); that every file of the corpus tree belongs to a case and that
no entry is a link or a special file the manifest does not list, every
directory of `dirs` being there as a directory; that the criterion's answer on every case is the manifest's prediction (exit code
and the exact bytes of stdout); that the candidate's answer is the
criterion's; that every boundary of the manifest has both sides and that
the criterion's answer on every case a boundary names matches the pattern of
its side; and that every token of the law's closed vocabularies is witnessed
by some answer or named in the `tokens` of one of the manifest's
unobservable halves.  A boundary's pattern is never empty, a refusal's
pattern carries its token, and no predicted answer of one side matches a
pattern of the other.  Exits 0 when all of it holds and 1 otherwise.  The
criterion runs with -B and writes nothing into the tree.  MK_OUT names a
file for the divergences (default: none written); MK_JOBS is the number of
cases run at once (default 8; a seat that measures one program at a time
keeps one compare running).  Where the manifest lists `specials` (a named
pipe, a socket: entries no store of files keeps), the cases run on a copy
of the corpus made under the host's temporary directory, in which those
entries are made; the copy is removed at the end."""
import concurrent.futures
import hashlib
import json
import os
import shutil
import socket
import stat
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LAWS = {
    "terms": ("miknah.terms/1", "terms-py/mkt.py", "terms-corpus", "MKT_CANDIDATE"),
    "link": ("miknah.link/1", "link-py/mkl.py", "link-corpus", "MKL_CANDIDATE"),
    "amendment": ("miknah.amendment/1", "amendment-py/mka.py", "amendment-corpus", "MKA_CANDIDATE"),
    "dossier": ("miknah.dossier/1", "dossier-py/mkd.py", "dossier-corpus", "MKD_CANDIDATE"),
}
CASE_KEYS = {"slug", "cmd", "args", "predicted", "note"}
OWN = {"manifest.json", "README.md", "gen.py"}
CANON = ["E_UTF8", "E_JSON", "E_DEPTH", "E_NUMBER", "E_DUP_KEY", "E_KEY_CHARSET",
         "E_VALUE_CHARSET", "E_NOT_CANONICAL"]
SIG5 = ["E_SIG_V", "E_SIG_RANGE", "E_SIG_HIGH_S", "E_SIG_RECOVER", "E_SIG_SIGNER"]
REFS = ["E_REF", "E_REF_MISSING", "E_REF_CLOSED", "E_REF_KIND", "E_REF_CHAIN", "E_REF_ADDRESS",
        "E_REF_ID", "E_REF_PROMISE"]
TEXT = ["E_TEXT_PREFIX", "E_TEXT_ALPHABET", "E_TEXT_LENGTH", "E_TEXT_TAIL"]
VOCAB = {
    "terms": CANON[1:] + SIG5 + REFS + """E_TERMS_UTF8 E_TERMS_BLOCK E_TERMS_FENCES
        E_TERMS_UNCLOSED E_TERMS E_TERMS_MISSING E_TERMS_CLOSED E_TERMS_V E_TERMS_CHAIN
        E_TERMS_LOGIC E_TERMS_TOKEN E_TERMS_SERVING E_TERMS_SERVING_PAYOUT E_TERMS_SERVING_FUND
        E_TERMS_PAYING E_TERMS_PAYING_FUND E_TERMS_FEE E_TERMS_PERIOD E_TERMS_ADVANCE
        E_TERMS_DUE E_TERMS_DEPOSIT_PERIODS E_TERMS_DEPOSIT_EXTRA E_TERMS_DEPOSIT E_TERMS_BOND
        E_TERMS_NOTICE E_TERMS_ROW E_TERMS_RESPONSE E_TERMS_FOLLOWUP E_TERMS_CLAIMS
        E_TERMS_CANDIDATES E_TERMS_ANNEXES E_TERMS_REFS E_TERMS_NONCE E_TERMS_EXPIRY
        E_TERMS_COMPLIANCE E_TERMS_DUP_CLASS E_TERMS_DUP_JUDGE E_TERMS_DUP_GUILD
        E_TERMS_DUP_ANNEX E_ANNEX E_ANNEX_MISSING E_ANNEX_CLOSED E_ANNEX_NAME E_ANNEX_HASH E_CLAIM
        E_CLAIM_MISSING E_CLAIM_CLOSED E_CLAIM_CLAIMANT E_CLAIM_WINDOW E_CLAIM_CLASS
        E_CLAIM_LADDER E_CLAIM_RUNG E_CLAIM_NOJUDGE E_CLAIM_TITLE E_CANDIDATE E_CANDIDATE_FORM
        E_CANDIDATE_MISSING E_CANDIDATE_CLOSED E_CANDIDATE_ADDRESS E_CANDIDATE_AMANAH
        E_CANDIDATE_QUOTE E_CANDIDATE_TOKEN E_RUNG E_RUNG_MISSING E_RUNG_CLOSED E_RUNG_UNPAID
        E_RUNG_NOTICE E_RUNG_PERIODS E_RUNG_ESCROW E_RUNG_PREPAID E_RUNG_FIXED E_RUNG_BEARER
        E_RUNG_NOTE E_RUNG_SIDE E_LADDER_EMPTY E_LADDER_FIRST E_QUOTE_LEN E_QUOTE_FIELD
        E_QUOTE_FEED E_OFFER_NO_CANDIDATE E_CONTRACT_PICK E_CONTRACT_PAYING E_CONTRACT_FUND
        E_CONTRACT_NAMED E_CONTRACT_CAP E_ACTION_TYPE E_ACTION_RUNG E_ACTION_PARTY
        E_ESCROW_CANDIDATE E_OVERFLOW E_SIG_FORM SIG_SIGNED SIG_BY_CALL""".split(),
    "link": CANON + SIG5 + TEXT + """E_LINK E_LINK_MISSING E_LINK_CLOSED E_LINK_V E_LINK_CHAIN
        E_LINK_LOGIC E_LINK_CODEHASH E_LINK_TERMS E_LINK_HASH E_LINK_DOC E_LINK_MISMATCH
        E_LINK_STAGE E_LINK_SIG E_LINK_ENCLOSURES E_LINK_ENCLOSURE E_RECEIPT E_RECEIPT_MISSING E_RECEIPT_CLOSED E_RECEIPT_V
        E_RECEIPT_TERMS E_RECEIPT_PICK E_RECEIPT_PAYING E_RECEIPT_FUND E_RECEIPT_SIG E_PACK
        E_PACK_MISSING E_PACK_CLOSED E_PACK_V E_PACK_CHAIN E_PACK_INSTANCE E_PACK_ID
        E_PACK_PAYLOAD E_PACK_RECEIPT E_PACK_BIND E_PACK_MISMATCH E_SETTLE E_SETTLE_MISSING
        E_SETTLE_CLOSED E_SETTLE_V E_SETTLE_CHAIN E_SETTLE_INSTANCE E_SETTLE_BY E_SETTLE_CLAIM
        E_SETTLE_AMOUNT E_SETTLE_EXPIRY E_SETTLE_SIG E_RELEASE E_RELEASE_MISSING
        E_RELEASE_CLOSED E_RELEASE_V E_RELEASE_CHAIN E_RELEASE_INSTANCE E_RELEASE_BY
        E_RELEASE_SIG E_BIND_DRAFT E_BIND_TERMS E_BIND_INSTANCE E_CONTRACT_PICK
        E_CONTRACT_PAYING E_CONTRACT_FUND E_CONTRACT_NAMED E_CONTRACT_CAP draft offer
        receipt settle release SIG_SIGNED SIG_BY_CALL RECEIPT_BOUND RECEIPT_BY_CALL SETTLE_BOUND SETTLE_BY_CALL
        RELEASE_BOUND RELEASE_BY_CALL""".split(),
    "amendment": CANON + SIG5 + REFS + """E_AMEND_UTF8 E_AMEND_BLOCK E_AMEND_FENCES
        E_AMEND_UNCLOSED E_AMEND E_AMEND_MISSING E_AMEND_CLOSED E_AMEND_V E_AMEND_CHAIN
        E_AMEND_INSTANCE E_AMEND_PREV E_AMEND_SEQ E_AMEND_ITEMS E_AMEND_DEPOSIT_PERIODS
        E_AMEND_DEPOSIT_EXTRA E_AMEND_BOND E_AMEND_NOTICE E_AMEND_REFS_ADD
        E_AMEND_REFS_REMOVE E_AMEND_NOTE E_ITEM E_ITEM_MISSING E_ITEM_CLOSED E_ITEM_AMOUNT
        E_ITEM_FORM E_ITEM_PERIOD E_ITEM_AT E_ITEM_TITLE E_ITEM_SIGN E_ENV E_ENV_MISSING
        E_ENV_CLOSED E_ENV_V E_ENV_CHAIN E_ENV_INSTANCE E_ENV_AMENDMENT E_ENV_HASH E_ENV_DOC
        E_ENV_MISMATCH E_ENV_SERVING_SIG E_ENV_PAYING_SIG CHAIN_BOUND CHAIN_PACK
        CHAIN_ENVELOPE CHAIN_INSTANCE CHAIN_SEQ CHAIN_PREV CHAIN_REFS CHAIN_ITEMS CHAIN_DUES
        CHAIN_DEPOSIT CHAIN_BOND CHAIN_CAP CHAIN_OVERFLOW CHAIN_SIG CHAIN_OPEN E_OVERFLOW
        SIG_SIGNED SIG_BY_CALL serving paying""".split(),
    "dossier": CANON + SIG5 + """E_ENVELOPE E_ENVELOPE_MISSING E_ENVELOPE_CLOSED E_SPEC E_ENTRYTYPE
        E_JUDGE E_SEQ E_PREV E_PREV_SEQ E_BODY E_SIG_FORM E_GENESIS_PLACE E_BODY_FIELD
        E_DOSSIER E_DOSSIER_MISSING E_DOSSIER_CLOSED E_DOSSIER_V
        E_DOSSIER_CHAIN E_DOSSIER_INSTANCE E_DOSSIER_ID E_DOSSIER_LOGIC E_DOSSIER_CODEHASH
        E_DOSSIER_FILES E_DOSSIER_CLAIMS E_DOSSIER_SEATS E_DOSSIER_TRANSACTIONS
        E_DOSSIER_TERMINAL E_DOSSIER_COMPLIANCE E_DOSSIER_FILE E_CLAIMROW E_CLAIMROW_MISSING
        E_CLAIMROW_CLOSED E_CLAIMROW_CLAIM E_CLAIMROW_TYPE E_CLAIMROW_RUNG E_CLAIMROW_OUTCOME
        E_DOSSIER_DUP_CLAIM E_DOSSIER_DUP_TYPE E_SEAT E_SEAT_MISSING E_SEAT_CLOSED E_SEAT_SEAT
        E_SEAT_JUDGE E_SEAT_AMANAH E_SEAT_QUOTE E_SEAT_CLAIM E_SEAT_ENTRY E_DOSSIER_DUP_SEAT
        E_DOSSIER_SEAT_CLAIM E_TX E_TX_MISSING E_TX_CLOSED E_TX_KIND E_TX_HASH E_TX_BLOCK
        E_TX_TIME E_TX_NOTE E_FILE_UNREADABLE E_FILE_HASH E_DOSSIER_TEXT E_DOSSIER_ENTRY
        E_DOSSIER_ENTRY_TYPE E_DOSSIER_ENTRY_SUBJECT E_DOSSIER_ENTRY_SEAT E_DOSSIER_PAYLOAD
        E_DOSSIER_RECEIPT E_DOSSIER_BIND E_DOSSIER_AMENDMENTS E_DOSSIER_DUP_TEXT
        E_DOSSIER_CLAIM_TYPE E_DOSSIER_CLAIM_RUNG E_DOSSIER_SEAT_PICK E_DOSSIER_SEAT_JUDGE
        E_DOSSIER_MISMATCH E_DOSSIER_ENTRIES SIG_SIGNED SIG_BY_CALL""".split(),
}


def fail(msg):
    print("compare: " + msg)
    sys.exit(1)


def match(pattern, value):
    if isinstance(pattern, dict):
        if not isinstance(value, dict):
            return False
        return all(k in value and match(v, value[k]) for k, v in pattern.items())
    if isinstance(pattern, list):
        return (isinstance(value, list) and len(pattern) == len(value)
                and all(match(p, v) for p, v in zip(pattern, value)))
    return type(pattern) is type(value) and pattern == value


def words(v, acc):
    """Every string value and the token/verdict names of an answer."""
    if isinstance(v, dict):
        for x in v.values():
            words(x, acc)
    elif isinstance(v, list):
        for x in v:
            words(x, acc)
    elif isinstance(v, str):
        acc.add(v)


def run(cmdline, cmd, args, root):
    argv = list(cmdline)
    if cmd != "":
        argv.append(cmd)
    for a in args:
        argv.append(os.path.join(root, a[1:]) if a[:1] == "@" else a)
    try:
        p = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=120)
    except subprocess.TimeoutExpired:
        return {"exit": "timeout", "stdout": ""}
    return {"exit": p.returncode, "stdout": p.stdout.decode("utf-8", "backslashreplace")}


def materialise(root, man):
    """The tree the cases run on, and the directory to remove afterwards:
    the corpus itself, or, where the manifest lists special entries, a copy
    that holds them."""
    if not man["specials"]:
        return root, None
    tmp = tempfile.mkdtemp(prefix="mk-")
    dst = os.path.join(tmp, "c")
    shutil.copytree(root, dst, symlinks=True)
    for x in man["specials"]:
        p = os.path.join(dst, x["path"])
        try:
            if x["kind"] == "fifo":
                os.mkfifo(p)
            elif x["kind"] == "socket":
                here = os.getcwd()
                os.chdir(os.path.dirname(p))
                try:
                    s = socket.socket(socket.AF_UNIX)
                    s.bind(os.path.basename(p))
                    s.close()
                finally:
                    os.chdir(here)
            else:
                raise OSError("no kind %r" % x["kind"])
        except OSError as e:
            shutil.rmtree(tmp, ignore_errors=True)
            fail("the host makes no %s at %s (%s); TMPDIR names where the copy goes" % (x["kind"], p, e))
    return dst, tmp


def same(answer, predicted):
    if predicted.get("exit") == 2:
        return answer["exit"] == 2 and answer["stdout"] == ""
    return answer["exit"] == predicted["exit"] and answer["stdout"] == predicted["stdout"]


def main():
    if len(sys.argv) not in (2, 3) or sys.argv[1] not in LAWS:
        fail("usage: compare.py <terms|link|amendment|dossier> [<corpus dir>]")
    law, crit, corpus, var = LAWS[sys.argv[1]]
    root = os.path.abspath(sys.argv[2] if len(sys.argv) == 3 else os.path.join(HERE, corpus))
    mpath = os.path.join(root, "manifest.json")
    raw = open(mpath, "rb").read()
    man = json.loads(raw)
    print("law %s  seed %s  manifest sha256 %s" % (man.get("law"), man.get("seed"),
                                                   hashlib.sha256(raw).hexdigest()))
    if man.get("law") != law:
        fail("the manifest is for %r" % man.get("law"))
    need = {"law", "seed", "cases", "boundaries", "unobservable", "links", "dirs", "specials", "counts"}
    if not isinstance(man, dict) or set(man.keys()) != need:
        fail("the manifest's keys are %r, not %r" % (sorted(man.keys()), sorted(need)))
    cases = man["cases"]
    slugs = set()
    for c in cases:
        if set(c.keys()) != CASE_KEYS:
            fail("case %r has keys %r" % (c.get("slug"), sorted(c.keys())))
        if c["slug"] in slugs:
            fail("slug %r twice" % c["slug"])
        slugs.add(c["slug"])
        p = c["predicted"]
        if not (p == {"exit": 2} or (set(p.keys()) == {"exit", "stdout"} and p["exit"] == 0
                                    and isinstance(p["stdout"], str))):
            fail("case %r has no prediction of either shape" % c["slug"])
    by_cmd = {}
    for c in cases:
        by_cmd[c["cmd"]] = by_cmd.get(c["cmd"], 0) + 1
    if man["counts"] != {"cases": len(cases), "boundaries": len(man["boundaries"]),
                         "unobservable": len(man["unobservable"]), "byCommand": by_cmd}:
        fail("the manifest's counts do not match its contents")
    names = VOCAB[sys.argv[1]]
    if len(set(names)) != len(names):
        fail("the law's vocabulary names one token twice: %s" % sorted(t for t in set(names) if names.count(t) > 1))
    exempt = set()
    for u in man["unobservable"]:
        if set(u.keys()) != {"name", "reason", "tokens"}:
            fail("an unobservable half of other keys: %r" % u.get("name"))
        for t in u["tokens"]:
            if t not in names:
                fail("unobservable %r exempts %r, no token of the law" % (u["name"], t))
            exempt.add(t)
    # ownership of every entry of the tree
    owned_files, owned_dirs = set(), set()
    for c in cases:
        for a in c["args"]:
            if a[:1] == "@":
                p = os.path.join(root, a[1:])
                if os.path.isdir(p) and not os.path.islink(p):
                    owned_dirs.add(os.path.normpath(p))
                else:
                    owned_files.add(os.path.normpath(p))
    links = dict((os.path.normpath(os.path.join(root, x["path"])), x["target"]) for x in man["links"])
    for d in man["dirs"]:
        p = os.path.normpath(os.path.join(root, d))
        if os.path.islink(p) or not os.path.isdir(p):
            fail("a listed directory is absent: %s" % p)
        owned_dirs.add(p)
    for x in man["specials"]:
        if set(x.keys()) != {"path", "kind"} or x["kind"] not in ("fifo", "socket"):
            fail("a special entry of another shape: %r" % (x,))
        if os.path.lexists(os.path.join(root, x["path"])):
            fail("a listed special entry stands in the stored tree: %s" % x["path"])
    for dp, dn, fn in os.walk(root):
        for name in list(dn) + fn:
            p = os.path.normpath(os.path.join(dp, name))
            st = os.lstat(p)
            if stat.S_ISLNK(st.st_mode):
                if links.get(p) != os.readlink(p):
                    fail("a link the manifest does not list: %s" % p)
                continue
            if stat.S_ISDIR(st.st_mode):
                if not (p in owned_dirs or any(p.startswith(d + os.sep) for d in owned_dirs)
                        or any(q.startswith(p + os.sep) for q in list(owned_files) + list(owned_dirs) + list(links))):
                    fail("a directory no case owns: %s" % p)
                continue
            if not stat.S_ISREG(st.st_mode):
                fail("a special file: %s" % p)
            if dp == root and name in OWN:
                continue
            if p in owned_files or any(p.startswith(d + os.sep) for d in owned_dirs):
                continue
            fail("a file no case owns: %s" % p)
    for p in links:
        if not os.path.islink(p):
            fail("a listed link is absent: %s" % p)
    criterion = [sys.executable, "-B", os.path.join(HERE, crit)]
    root, scratch = materialise(root, man)
    cand = os.environ.get(var)
    cand = cand.split() if cand else None
    print("criterion %s%s" % (crit, "" if cand else "  (no candidate: the criterion against the predictions alone)"))

    def one(c):
        a = run(criterion, c["cmd"], c["args"], root)
        b = run(cand, c["cmd"], c["args"], root) if cand else None
        return c["slug"], a, b
    try:
        with concurrent.futures.ThreadPoolExecutor(max_workers=int(os.environ.get("MK_JOBS", "8"))) as ex:
            results = list(ex.map(one, cases))
    finally:
        if scratch:
            shutil.rmtree(scratch, ignore_errors=True)
    answers = {}
    disagreements, divergences = [], []
    for c, (slug, a, b) in zip(cases, results):
        answers[slug] = a
        if not same(a, c["predicted"]):
            disagreements.append({"slug": slug, "predicted": c["predicted"], "criterion": a})
        if b is not None and (a["exit"] != b["exit"] or a["stdout"] != b["stdout"]):
            divergences.append({"slug": slug, "cmd": c["cmd"], "args": c["args"], "criterion": a,
                                "candidate": b})
    # boundaries
    bad_bounds = []
    seen = set()

    def parsed(slug):
        a = answers[slug]
        if a["exit"] == 2 and a["stdout"] == "":
            return {"exit": 2}
        try:
            return json.loads(a["stdout"])
        except ValueError:
            return None
    predicted_of = {}
    for c in cases:
        p = c["predicted"]
        try:
            predicted_of[c["slug"]] = {"exit": 2} if p.get("exit") == 2 else json.loads(p["stdout"])
        except ValueError:
            predicted_of[c["slug"]] = None
    for b in man["boundaries"]:
        if set(b.keys()) != {"name", "pass", "fail"} or not b["pass"] or not b["fail"]:
            bad_bounds.append("%r lacks a side" % b.get("name"))
            continue
        if b["name"] in seen:
            bad_bounds.append("%r twice" % b["name"])
        seen.add(b["name"])
        shaped = True
        for side in ("pass", "fail"):
            for w in b[side]:
                if not isinstance(w, dict) or set(w.keys()) != {"case", "expect"}:
                    bad_bounds.append("%r has a witness of other keys" % b["name"])
                    shaped = False
                elif w["case"] not in answers:
                    bad_bounds.append("%r names unknown case %r" % (b["name"], w["case"]))
                    shaped = False
                elif not w["expect"] or (isinstance(predicted_of[w["case"]], dict)
                                         and predicted_of[w["case"]].get("ok") is False
                                         and not (isinstance(w["expect"], dict) and "token" in w["expect"])):
                    bad_bounds.append("%r: the pattern of %r is empty or names no token" % (b["name"], w["case"]))
                elif not match(w["expect"], parsed(w["case"])):
                    bad_bounds.append("%r: case %r does not stand on its %s side (%s)"
                                      % (b["name"], w["case"], side, answers[w["case"]]["stdout"][:120]))
        if not shaped:
            continue
        for side, other in (("pass", "fail"), ("fail", "pass")):
            for w in b[side]:
                for x in b[other]:
                    if match(w["expect"], predicted_of[x["case"]]):
                        bad_bounds.append("%r: the prediction of %r, of the %s side, matches the pattern of %r"
                                          % (b["name"], x["case"], other, w["case"]))
        both = set(w["case"] for w in b["pass"]) & set(w["case"] for w in b["fail"])
        if both:
            bad_bounds.append("%r has %r on both sides" % (b["name"], sorted(both)))
    # vocabulary
    witnessed = set()
    for slug in answers:
        v = parsed(slug)
        if v is not None:
            words(v, witnessed)
    unwitnessed = [t for t in names if t not in witnessed and t not in exempt]
    tag = sys.argv[1]
    print("%s: cases %d  boundaries %d  unobservable %d" % (tag, len(cases), len(man["boundaries"]),
                                                             len(man["unobservable"])))
    print("=== differs from prediction %d" % len(disagreements))
    for d in disagreements[:40]:
        print("  %s\n    predicted %s\n    criterion %s" % (d["slug"], json.dumps(d["predicted"])[:300],
                                                             json.dumps(d["criterion"])[:300]))
    print("=== boundary faults %d" % len(bad_bounds))
    for x in bad_bounds[:40]:
        print("  " + x)
    print("=== unwitnessed vocabulary %d" % len(unwitnessed))
    for x in unwitnessed:
        print("  " + x)
    if cand:
        print("=== divergences %d" % len(divergences))
        for d in divergences[:40]:
            print("  %s %s\n    criterion %s\n    candidate %s" % (d["slug"], d["cmd"],
                                                                   json.dumps(d["criterion"])[:300],
                                                                   json.dumps(d["candidate"])[:300]))
    out = os.environ.get("MK_OUT")
    if out:
        with open(out, "w") as f:
            json.dump({"disagreements": disagreements, "divergences": divergences,
                       "boundaries": bad_bounds, "unwitnessed": unwitnessed}, f, indent=1)
    sys.exit(1 if (disagreements or divergences or bad_bounds or unwitnessed) else 0)


if __name__ == "__main__":
    main()
