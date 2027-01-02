# Miknah

[中文](README.md) | English

Miknah is a desktop client for standing service contracts. A provider and a payer sign one contract and pay by period; a judge is seated from the moment the contract is activated, and a dispute is settled by the claim types and ladder written into the contract. The contract, the money and the rulings all live in contracts on chain. The client drafts the documents, checks them item by item, reads the chain, says plainly what state a contract is in, and sends transactions for the side that runs it. It has no server and never holds anyone's money.

## Status

The client is under development and has not been released. The standard contracts are deployed on six chains: Ethereum mainnet, OP Mainnet and Base, and the test networks Sepolia, OP Sepolia and Base Sepolia; their identities are in [`base/miknah-standard/CODEHASH.md`](base/miknah-standard/CODEHASH.md).

This repository holds the client's source and what it is built against: the specification texts, reference implementations, conformance corpora and standard contracts. The desktop application with a window and the command-line program `miknah` both take a contract from start to end: drafting, signing an offer, importing, activating, paying each period, signing amendments, claims and settlement, submitting evidence and the dossier, messages within a contract, ending and release; there are also key changes, the wallet and crossing chains, notifications and export, and a company can be a party. The command line can also serve AI assistants over MCP. The [user manual](docs/manual.en.md) says how.

There are no packages to install yet; to use it, build it. The application with a window has only been run on macOS so far; on Linux and Windows it has been built and tested, and its window has not yet been opened and looked at.

## What is in this repository

| Path | Contents |
|---|---|
| `crates/` | The client's Rust source: implementations of the four document specifications, chain reading and sending, encrypted local storage and the key store, the desktop window, the command line |
| `vendor/` | Libraries from [Galeed](https://github.com/kaptonia/galeed) and [Zikaron](https://github.com/kaptonia/zikaron), included as they publish them |
| `tools/` | Small tools for development and testing |
| `docs/` | The user manual ([中文](docs/manual.zh.md), [English](docs/manual.en.md)) and the format of a complaint file |
| `packaging/` | The packaging scripts for macOS, Linux and Windows, and the icon |
| `base/` | Specification texts, reference implementations, conformance corpora and standard contracts; see the next section |
| `CLI-SCHEMA.md` | Every command, flag, exit code and refusal of the command line |
| `BASE-LOCK.json`, `VENDOR-LOCK.json` | The SHA-256 of every file under `base/` and under `vendor/` |

## Building

Rust 1.97.1 is required (see `rust-toolchain.toml`).

```
cargo fetch --locked
cargo build --release -p app
```

The first line fetches every dependency; the build lists their licences. This builds two programs: `target/release/miknah-app` is the application with a window, and `target/release/miknah` is the command line; `miknah contract` lists every command. For the command line alone:

```
cargo build --release -p app --no-default-features --bin miknah
```

To build the application with a window on Ubuntu 24.04, install these system packages first:

```
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

## What is in `base/`

| Path | Contents |
|---|---|
| `base/docs/` | Specification texts. Miknah's four document specifications, `miknah.terms/1` (terms), `miknah.link/1` (transport), `miknah.amendment/1` (amendments) and `miknah.dossier/1` (dossiers), and the standard document `miknah-standard-v1.md`, which describes behaviour on chain; also the Galeed specifications and the evidence specifications they rest on |
| `base/miknah-conformance/` | A reference implementation (Python) of each of the four specifications, the harness contracts, the conformance corpora (881 cases for terms, 728 for transport, 395 for amendments, 416 for dossiers) and the comparison tool. An implementation conforms when it answers byte for byte as these do |
| `base/miknah-standard/` | Solidity source of the standard contracts and their Foundry tests (973); contract identities are in `CODEHASH.md` |
| `base/galeed-conformance/`, `base/galeed-core/` | Reference implementations and corpora for the Galeed specifications; the judge registry, succession book and router contracts |
| `base/contracts/lib/forge-std/` | The Foundry test library (third party, under its own license) |

Each directory carries its own notes. Start from [`base/miknah-conformance/README.md`](base/miknah-conformance/README.md) and [`base/docs/miknah-standard-v1.md`](base/docs/miknah-standard-v1.md).

## The family

Miknah belongs to the same family as [Eravon](https://github.com/kaptonia/eravon), [Galeed](https://github.com/kaptonia/galeed) and [Zikaron](https://github.com/kaptonia/zikaron). Judges in a Miknah contract accept and rule through Galeed's judge desk.

## License

The specification texts, standard contracts, conformance corpora and reference implementations under `base/`, wherever the copyright in them belongs to Kaptonia, are dedicated to the public domain: the copyright holder, Kaptonia, waives all copyright and related rights in them under CC0 1.0, see [`LICENSE-CC0`](LICENSE-CC0). The waiver applies whatever licence line a file there carries. Third-party material there is not covered and keeps its own licence: `base/contracts/lib/forge-std` (the Foundry test library). Code and documents outside `base/` are under the MIT licence, see [`LICENSE`](LICENSE); the licences of third-party libraries are in [`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt).
