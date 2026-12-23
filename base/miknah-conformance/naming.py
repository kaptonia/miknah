#!/usr/bin/env python3
"""naming.py --check | naming.py <YYYY-MM-DD> --evidence <file>

The naming-day tool of the four MIKNAH document laws.  In order of
dependence (terms, link, amendment, dossier) it computes a law's release
digest with that law's criterion-digest script, writes it into the law's
identity section in the family's form, and writes the same digest, with its
date, into the pinning section of the law that embeds it, so that the next
script's guard finds it.  The evidence file is JSON, one string for each
law's name (`terms`, `link`, `amendment`, `dossier`): whole sentences, the
last ending in a full stop, that say how that law converged (the closing
round, seeds 1 to 6, the probes and the fuzz samples), which the identity
section then carries.  The digest stands on a line of its own, indented, as
the family's laws set theirs; the pinning section of the embedding law
quotes it in backticks, where that law's guard reads it.  Every
paragraph the tool writes is filled at 76 columns.  `--check` runs the
whole of it on copies and prints the four digests without touching the
tree; the naming itself first runs on copies too and touches the tree only
once that run has succeeded, so that no failure leaves a law half named.
The tool edits the two sentences that say no digest is named yet, each of
which must occur exactly once."""
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
LAWS = [("terms", "10.5", None), ("link", "10.5", "10.4"), ("amendment", "8.5", "8.4"), ("dossier", "6.5", "6.4")]
FILES = {"terms": "`mkt.py`, `mktlaw.py`, `mktcrypto.py`", "link": "`mkl.py`, `mkllaw.py`",
         "amendment": "`mka.py`, `mkalaw.py`", "dossier": "`mkd.py`, `mkdlaw.py`"}
UP = {"terms": "`galeed/1`", "link": "`miknah.terms/1`", "amendment": "`miknah.link/1`",
      "dossier": "`miknah.amendment/1`"}


def flat(pattern):
    return r"\s+".join(re.escape(w) for w in pattern.split())


def fill(text):
    """Paragraphs filled at 76 columns; an indented or a lone backticked value stays on its line, and no line
    starts with a word that reads as a list marker."""
    out = []
    for para in text.split("\n\n"):
        if para.startswith("    ") or re.match(r"^`[^`]*`$", para.strip()):
            out.append(para.rstrip())
            continue
        words = []
        for w in para.split():
            # a word that would read as a list, heading or quote marker at a line's start rides with the word before it
            if words and re.fullmatch(r"\d+[.)]|[-*+>]|#{1,6}", w):
                words[-1] += "\x00" + w
            else:
                words.append(w)
        out.append(textwrap.fill(" ".join(words), width=76, break_long_words=False,
                                 break_on_hyphens=False).replace("\x00", " "))
    return "\n\n".join(out)


def replace_once(text, rx, make, where):
    found = list(re.finditer(rx, text))
    if len(found) != 1:
        sys.exit("naming: the sentence to replace occurs %d times in %s" % (len(found), where))
    m = found[0]
    return text[:m.start()] + make(m) + text[m.end():]


def name(root, date, evidence):
    out = []
    for i, (law, ident, _pin) in enumerate(LAWS):
        doc = os.path.join(root, "docs", "miknah-%s-v1.md" % law)
        script = os.path.join(root, "miknah-conformance", "criterion-digest-%s.sh" % law)
        p = subprocess.run(["sh", script], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p.returncode != 0:
            sys.exit("naming: %s refused: %s" % (os.path.basename(script), p.stderr.decode().strip()))
        digest = p.stdout.decode().strip()
        s = open(doc, encoding="utf-8").read()
        rx = (r"(?P<head>(?:[^\n]+\n)*?[^\n]*?)" + flat("No release digest is named yet; until one is, the reference "
                                                       "implementation in `miknah-conformance/%s-py/`" % law)
              + r"\s+\((?P<files>[^)]*)\)\s+" + flat("is the candidate that `criterion-digest-%s.sh` will name." % law))

        def identity(m, law=law, ident=ident, digest=digest):
            files = " ".join(m.group("files").split())
            return fill(
                "%sThe release digest of the `miknah.%s/1` core is\n\n    %s\n\nnamed on %s: the pure Python "
                "implementation in `miknah-conformance/%s-py/` (%s), whose release digest "
                "`miknah-conformance/criterion-digest-%s.sh` computes over those source files and the %s core "
                "digest of §%s; the corpus, the harness contract, and the review record beside it say how it "
                "converged. %s From the naming the core binds and this text is its textbook; a dispute about "
                "what `miknah.%s/1` says on some input is settled by running the core on it. A change to any of "
                "the files is a new core and a new digest named by the same act."
                % (m.group("head"), law, digest, date, law, files, law, UP[law], ident[:-1] + "4",
                   evidence[law].strip(), law))
        s = replace_once(s, rx, identity, doc)
        open(doc, "w", encoding="utf-8").write(s)
        out.append((law, digest))
        if i + 1 < len(LAWS):
            nlaw, _nid, npin = LAWS[i + 1]
            ndoc = os.path.join(root, "docs", "miknah-%s-v1.md" % nlaw)
            s = open(ndoc, encoding="utf-8").read()
            rx = (r"(?P<head>(?:[^\n]+\n)*?[^\n]*?)" + flat(
                "of the release digest that law's §%s names; no such digest is named yet, and this section "
                "quotes it in full, with its naming date, by the act that names this law's own." % ident)
                + r"(?P<tail>[^\n]*(?:\n[^\n]+)*)")

            def pin(m, digest=digest, ident=ident):
                return (fill(m.group("head") + "of release digest") + "\n\n`%s`\n\n" % digest
                        + fill("named in that law's §%s on %s.%s" % (ident, date, m.group("tail"))))
            s = replace_once(s, rx, pin, ndoc)
            open(ndoc, "w", encoding="utf-8").write(s)
    return out


def on_copies(date, evidence):
    tmp = tempfile.mkdtemp(prefix="mkname-")
    try:
        for d in ("docs", "miknah-conformance", "galeed-conformance"):
            shutil.copytree(os.path.join(ROOT, d), os.path.join(tmp, d), symlinks=True,
                            ignore=shutil.ignore_patterns("__pycache__", "*corpus*", "venue-replay"))
        return name(tmp, date, evidence)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main():
    blank = dict((law, "The closing round is told here.") for law, _, _ in LAWS)
    if sys.argv[1:] == ["--check"]:
        for law, digest in on_copies("0000-00-00", blank):
            print("%-10s %s" % (law, digest))
        return
    if len(sys.argv) != 4 or sys.argv[2] != "--evidence":
        sys.exit(__doc__)
    try:
        if not re.match(r"^\d{4}-\d{2}-\d{2}$", sys.argv[1]):
            raise ValueError
        datetime.date.fromisoformat(sys.argv[1])
        evidence = json.load(open(sys.argv[3], encoding="utf-8"))
        assert set(evidence) == set(blank) and all(isinstance(v, str) and v.strip().endswith(".")
                                                   for v in evidence.values())
    except (ValueError, OSError, AssertionError):
        sys.exit(__doc__)
    on_copies(sys.argv[1], evidence)          # a failure here leaves the tree as it was
    for law, digest in name(ROOT, sys.argv[1], evidence):
        print("%-10s %s" % (law, digest))


if __name__ == "__main__":
    main()
