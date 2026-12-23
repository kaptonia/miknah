#!/usr/bin/env python3
"""mkd: the miknah.dossier/1 criterion behind the command-line contract of
HARNESS-DOSSIER.md.  One canonical JSON value on stdout and exit 0, or exit 2
with empty stdout on misuse."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "galeed-conformance", "impl-py"))

from glcanon import Obj, canon             # noqa: E402
import mkdlaw as L                         # noqa: E402

LIMIT = 16 * 1024 * 1024


class Misuse(Exception):
    pass


def run(argv):
    if len(argv) != 2:
        raise Misuse()
    cmd, path = argv
    if cmd == "index":
        try:
            with open(path, "rb") as f:
                b = f.read(LIMIT + 1)
        except (OSError, ValueError):
            raise Misuse()
        if len(b) > LIMIT:
            raise Misuse()
        ix = L.index(b)
        return Obj([("ok", True), ("claims", len(ix.claims)), ("files", len(ix.refs)),
                    ("seats", len(ix.seats))])
    if cmd == "check":
        try:
            os.listdir(os.fsencode(path))
        except OSError:
            raise Misuse()
        try:
            return Obj([("ok", True)] + L.dossier(path))
        except L.HostRefused:
            raise Misuse()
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
