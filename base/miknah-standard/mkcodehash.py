#!/usr/bin/env python3
"""Tooling: writes CODEHASH.md's table from the identity script's lines (standard s14). Run inside
miknah/standard after pin-hashes.py; identity.sh then compares the file with a fresh computation."""
import os, re, subprocess
HERE = os.path.dirname(os.path.abspath(__file__))
subprocess.run(["forge", "build", "--silent"], cwd=HERE, check=True)
out = subprocess.run(["forge", "script", "script/Identity.s.sol"], cwd=HERE, capture_output=True, text=True).stdout
rows = re.findall(r"^  ((?:logic|verifier|panel|term|bench)(?:InitcodeHash|CodeHash)?|proxyCodeHash) (0x[0-9a-fA-F]+)$", out, re.M)
assert len(rows) == 15, rows
head = """# The standard's identity

Computed by `identity.sh` from the compiled creation code under the pinned
settings of `foundry.toml` (solc 0.8.28, evm_version cancun, optimizer 200,
via_ir, no metadata), standard s14. The judge declares `proxyCodeHash`. The
logic is deployed by whoever first uses it, through the public deployer
`0x4e59b44847b379578588920cA78FbF26c0B4956C` under the salt
`keccak256("miknah/1")`, and lands at `logic` on every chain the deployer
exists on; the verifier under `keccak256("miknah/1/verify")`, the chain's
panel book under `keccak256("miknah/1/panel")`, the term module under
`keccak256("miknah/1/term")` and the bench module under
`keccak256("miknah/1/bench")` the same way, each at its own address. Fifteen
values. The logic names the four other contracts by the hash of their
creation code and refuses any code at those addresses whose hash differs, so
that `proxyCodeHash` alone fixes all five.

| chainId | key | value |
|---|---|---|
"""
open(os.path.join(HERE, "CODEHASH.md"), "w").write(head + "".join("| 1 | `%s` | `%s` |\n" % r for r in rows))
print("CODEHASH.md written:", dict(rows)["proxyCodeHash"])
