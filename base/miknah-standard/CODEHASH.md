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
| 1 | `logicInitcodeHash` | `0x67319d86644d3c69418964704bd23da6ad455a69d9c47b680a171a415b0d8363` |
| 1 | `logic` | `0x1694Dc753dADB1d9E4FBd94289cBbC807Ac6e3e1` |
| 1 | `proxyCodeHash` | `0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281` |
| 1 | `verifierInitcodeHash` | `0xdf3af8ee631406fa1069d390ca9e4858884334040fb149226a1f60fa2a09046c` |
| 1 | `verifier` | `0x609c570887d1580e3f778f523176f781ca2f5ad8` |
| 1 | `verifierCodeHash` | `0xd9036196c38dcec73cd6ba3a12a5a4ca2f7de7ecc62784cf25db98fd1623d8b3` |
| 1 | `panelInitcodeHash` | `0x7a8e34943181637c413e9889d06e945dfd2ed5496eac89f445e9f099f401e864` |
| 1 | `panel` | `0xC8B495E85131520d795E9779b47Fc71AdDCA22D9` |
| 1 | `panelCodeHash` | `0x91dc1b8a8092f9a24232897224f2cef9234c75b42e625d3b162092b49f5073d8` |
| 1 | `termInitcodeHash` | `0x1e2ac5ba063b6427126d0e30644882139c565083a880e3dcf2eee195c3cfd3b0` |
| 1 | `term` | `0x1AbC8f20DD9FF19fCF9ff23b5d1E8dF5e94a7c99` |
| 1 | `termCodeHash` | `0x807702636c077129384b36b842565d6d52cc631785347e04df051b9f614f0067` |
| 1 | `benchInitcodeHash` | `0x9f9132a5040e44b0920ac04a0be533d134a853883bd46d83a4672556c2e6bb57` |
| 1 | `bench` | `0x5D10b7791E3af0A72c615E0396aE2EC913A35A35` |
| 1 | `benchCodeHash` | `0x6ecf712851dde0e8e0123dccb8d94e46905c226839b5099140c89d426776180e` |
