# Miknah

[中文](README.md) | English

Miknah is a desktop client for standing service contracts. A provider and a payer sign one contract and pay by period; a judge is seated from the moment the contract is activated, and a dispute is settled by the claim types and ladder written into the contract. The contract, the money and the rulings all live in contracts on chain. The client drafts the documents, checks them item by item, reads the chain, says plainly what state a contract is in, and sends transactions for the side that runs it. It has no server and never holds anyone's money.

## Status

The client is under development and has not been released. The standard contracts are not deployed on any chain.

This repository currently holds `base/` only: the specification texts, reference implementations, conformance corpora and standard contracts that Miknah is built against.

## What is in `base/`

| Path | Contents |
|---|---|
| `base/docs/` | Specification texts. Miknah's four document specifications, `miknah.terms/1` (terms), `miknah.link/1` (transport), `miknah.amendment/1` (amendments) and `miknah.dossier/1` (dossiers), and the standard document `miknah-standard-v1.md`, which describes behaviour on chain; also the Galeed specifications and the evidence specifications they rest on |
| `base/miknah-conformance/` | A reference implementation (Python) of each of the four specifications, the harness contracts, the conformance corpora (881 cases for terms, 728 for transport, 395 for amendments, 416 for dossiers) and the comparison tool. An implementation conforms when it answers byte for byte as these do |
| `base/miknah-standard/` | Solidity source of the standard contracts and their Foundry tests (385); contract identities are in `CODEHASH.md` |
| `base/galeed-conformance/`, `base/galeed-core/` | Reference implementations and corpora for the Galeed specifications; the judge registry, succession book and router contracts |
| `base/contracts/lib/forge-std/` | The Foundry test library (third party, under its own license) |

Each directory carries its own notes. Start from [`base/miknah-conformance/README.md`](base/miknah-conformance/README.md) and [`base/docs/miknah-standard-v1.md`](base/docs/miknah-standard-v1.md).

## The family

Miknah belongs to the same family as [Eravon](https://github.com/kaptonia/eravon), [Galeed](https://github.com/kaptonia/galeed) and [Zikaron](https://github.com/kaptonia/zikaron). Judges in a Miknah contract accept and rule through Galeed's judge desk.

## License

The specification texts, standard contracts, conformance corpora and reference implementations under `base/`, wherever the copyright in them belongs to Kaptonia, are dedicated to the public domain: the copyright holder, Kaptonia, waives all copyright and related rights in them under CC0 1.0, see [`LICENSE-CC0`](LICENSE-CC0). The waiver applies whatever licence line a file there carries. Third-party material there is not covered and keeps its own licence: `base/contracts/lib/forge-std` (the Foundry test library). Code and documents outside `base/` are under the MIT licence, see [`LICENSE`](LICENSE).
