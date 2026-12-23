#!/usr/bin/env python3
"""Tooling: writes the initcode and runtime code hashes of the contracts the
standard designates by code into the sources that pin them (standard s1,
s14), so that no contract's initcode embeds another. Two passes, in order of
dependence: the panel book's and the verifier's hashes go into
src/MiknahStore.sol, which the logic and both modules inherit; then the two
modules' hashes, which depend on the verifier's, go into src/Miknah.sol. Run
inside miknah/standard after any change to a source file. identity.sh
recomputes every value, and every test that opens a contract proves them: the
logic derives each address from an initcode hash and refuses code whose hash
differs."""
import json, os, re, subprocess
HERE = os.path.dirname(os.path.abspath(__file__))
def build():
    subprocess.run(["forge", "build", "--silent", "--skip", "test", "--skip", "script"], cwd=HERE, check=True,
                   env=dict(os.environ, FOUNDRY_TEST="/nonexistent"))
def keccak(hexstr):
    return subprocess.run(["cast", "keccak", hexstr], capture_output=True, text=True, check=True).stdout.strip()
def art(name):
    return json.load(open(os.path.join(HERE, "out", name + ".sol", name + ".json")))
def pin(path, pairs):
    p = os.path.join(HERE, "src", path)
    s = open(p).read()
    for key, name in pairs:
        a = art(name)
        for suffix, field in (("_INITCODE_HASH", "bytecode"), ("_CODEHASH", "deployedBytecode")):
            v = keccak(a[field]["object"])
            s, n = re.subn(r"(bytes32 internal constant %s = )0x[0-9a-fA-F]{64};" % (key + suffix), r"\g<1>%s;" % v, s)
            assert n == 1, key + suffix
            print(key + suffix, v)
    open(p, "w").write(s)
build()
pin("MiknahStore.sol", (("PANEL", "MiknahPanelBook"), ("VERIFIER", "MiknahVerifier")))
build()
pin("Miknah.sol", (("TERM", "MiknahTerm"), ("BENCH", "MiknahBench")))
build()
