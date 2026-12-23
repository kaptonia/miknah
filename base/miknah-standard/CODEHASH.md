# The standard's identity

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
| 1 | `logicInitcodeHash` | `0x5d0178fae3210d54bce8ce9c464e2c7b143eebdef71ed20f2ef8be53c76e8811` |
| 1 | `logic` | `0x70Db9b682e79b1A68C88599E02fc8bf68E9E0387` |
| 1 | `proxyCodeHash` | `0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d` |
| 1 | `verifierInitcodeHash` | `0xdf3af8ee631406fa1069d390ca9e4858884334040fb149226a1f60fa2a09046c` |
| 1 | `verifier` | `0x609c570887d1580e3f778f523176f781ca2f5ad8` |
| 1 | `verifierCodeHash` | `0xd9036196c38dcec73cd6ba3a12a5a4ca2f7de7ecc62784cf25db98fd1623d8b3` |
| 1 | `panelInitcodeHash` | `0x7a8e34943181637c413e9889d06e945dfd2ed5496eac89f445e9f099f401e864` |
| 1 | `panel` | `0xC8B495E85131520d795E9779b47Fc71AdDCA22D9` |
| 1 | `panelCodeHash` | `0x91dc1b8a8092f9a24232897224f2cef9234c75b42e625d3b162092b49f5073d8` |
| 1 | `termInitcodeHash` | `0xf1d3153beaa0b1ff7b4781aa9905b1465fa51baf69ba5ad6b6874379d74430cf` |
| 1 | `term` | `0x4608401cC486107b93179C85a4fA74Bf3C0AD64a` |
| 1 | `termCodeHash` | `0x1980acecd07c0e7d6fc4fb16cb7b66a999f92c9d91eba8e7081a2d34cb0ac06e` |
| 1 | `benchInitcodeHash` | `0x216143e454b117f31d014bae627d199e8bb9f87e0d26d8df8b3e2b44459ec730` |
| 1 | `bench` | `0x2e63b80177836cc5b3e35742c9C84F6471dB2B04` |
| 1 | `benchCodeHash` | `0x2aac677c6c2e5ca779f25c969e0175cd0e2639afe67c5f2ef638a1c265f39fc3` |
