# Miknah

[中文](README.md) | English

Miknah is a desktop client for standing service contracts. A provider and a payer sign one contract and pay by period; a judge is seated from the moment the contract is activated, and a dispute is settled by the claim types and ladder written into the contract. The contract, the money and the rulings all live in contracts on chain. The client drafts the documents, checks them item by item, reads the chain, says plainly what state a contract is in, and sends transactions for the side that runs it. It has no server and never holds anyone's money.

## Download

The 0.1.0 packages ([release page](https://github.com/kaptonia/miknah/releases/tag/v0.1.0)):

| Platform | Download |
|---|---|
| macOS (Apple silicon, macOS 11 or later) | [`MIKNAH-0.1.0-macos-arm64.dmg`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-macos-arm64.dmg) · [`.pkg` installer](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-macos-arm64.pkg) |
| Windows 10 / 11 (x86_64) | [`MIKNAH-0.1.0-windows-x86_64.msi`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-windows-x86_64.msi) · [`.zip` package](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-windows-x86_64.zip) |
| Linux (x86_64, glibc 2.31 or later) | [`miknah-app_0.1.0_amd64.deb`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-app_0.1.0_amd64.deb) · [`AppImage`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-x86_64.AppImage) |
| Linux servers (command line only, x86_64 / aarch64) | [`miknah-0.1.0-linux-x86_64-musl.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-linux-x86_64-musl.tar.gz) · [`miknah-0.1.0-linux-aarch64-musl.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-linux-aarch64-musl.tar.gz) |
| Source | [`miknah-0.1.0-src.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-src.tar.gz) |

Check the SHA-256 against [`SHA256SUMS.txt`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/SHA256SUMS.txt) first, then install as described under "Install" below.

## What it does

The desktop application with a window and the command-line program `miknah` both take a contract from start to end: drafting, signing an offer, importing, activating, paying each period, signing amendments, claims and settlement, submitting evidence and the dossier, messages within a contract, ending and release; there are also key changes, the wallet and crossing chains, notifications and export, and a company can be a party. The command line can also serve AI assistants over MCP. The [user manual](docs/manual.en.md) says how.

The standard contracts are deployed on six chains: Ethereum mainnet, OP Mainnet and Base, and the test networks Sepolia, OP Sepolia and Base Sepolia; their identities are in [`base/miknah-standard/CODEHASH.md`](base/miknah-standard/CODEHASH.md). On mainnet, signing and paying cost real ETH for fees and settle in real tokens. To try it without real money, turn on **Test mode** when you choose networks on the first start.

No transaction has been sent on mainnet yet, and nobody has opened and used the window on Windows or Linux yet. What is not verified and the known limits are listed in the [changelog](CHANGELOG.en.md).

## Install

The 0.1.0 release provides macOS and Linux packages, command-line packages for Linux servers, and a Windows msi installer and zip. Each package carries the third-party licences (`THIRD-PARTY-LICENSES.txt`).

**macOS.** Install `Miknah.app` from the `.dmg` (drag it into Applications) or with the `.pkg` installer. The app is self-signed and is not notarized by Apple. Files downloaded in a browser carry macOS's quarantine flag, and macOS refuses to open them; on recent macOS, "Open Anyway" in System Settings > Privacy & Security does not always work either. Check the SHA-256 with `shasum -a 256 <file>` first, then remove the quarantine flag in Terminal:

- With the dmg: before opening the dmg, run the command below, then open the dmg and drag `Miknah.app` to Applications:

  ```
  xattr -d com.apple.quarantine ~/Downloads/MIKNAH-0.1.0-macos-arm64.dmg
  ```

  If you have already dragged the app in, run this instead:

  ```
  xattr -dr com.apple.quarantine /Applications/Miknah.app
  ```

- With the pkg: run the command below, then double-click the pkg to install:

  ```
  xattr -d com.apple.quarantine ~/Downloads/MIKNAH-0.1.0-macos-arm64.pkg
  ```

Change the paths to wherever you downloaded the files.

The command line is `Miknah.app/Contents/MacOS/miknah`; the pkg also installs a copy at `/usr/local/bin/miknah`. After installing from the dmg, drag the app into Applications first, then turn on "Enable the miknah command" in the app's Settings > Command line and AI control (it places a link in `/usr/local/bin`, and the system may ask for an administrator) to type `miknah` in a terminal. Machine data lives in `~/Library/Application Support/MIKNAH/`.

**Linux.** On x86_64, use the `.deb` or the AppImage. Install the `.deb` with `sudo apt install ./miknah-app_0.1.0_amd64.deb`, which puts the window program `miknah-app` and the command line `miknah` in `/usr/bin` and Miknah in the applications menu. The AppImage installs nothing: make it executable with `chmod +x MIKNAH-0.1.0-x86_64.AppImage` and run it to open the window; the command line is inside but not exposed, and "Enable the miknah command" is not available in it; without FUSE, run `./MIKNAH-0.1.0-x86_64.AppImage --appimage-extract-and-run window`. Both need glibc 2.31 or later; the packages are not signed, so check them with `sha256sum <file>` first. The system file dialog goes through the desktop portal, so `xdg-desktop-portal` and a backend such as `xdg-desktop-portal-gtk` should be installed (the `.deb` recommends both). Machine data lives in `~/.local/share/MIKNAH/`.

**Linux servers.** On a machine without a desktop, x86_64 or aarch64, use `miknah-0.1.0-linux-<arch>-musl.tar.gz`: only the command line `miknah`, statically linked and needing no system libraries; check it with `sha256sum <file>` first. Unpack it with `tar xzf miknah-0.1.0-linux-x86_64-musl.tar.gz` and put `miknah-0.1.0-linux-x86_64-musl/miknah` on your `PATH` (for example `sudo install -m 755 miknah-0.1.0-linux-x86_64-musl/miknah /usr/local/bin/`). Its verbs are those of the `miknah` in the desktop packages, and `miknah mcp` connects an AI app. Machine data lives in `~/.local/share/MIKNAH/` here too.

**Windows.** On Windows 10 or 11 (x86_64) use `MIKNAH-0.1.0-windows-x86_64.msi` or the zip; check the SHA-256 first in PowerShell with `Get-FileHash <file> -Algorithm SHA256`. Double-click the msi to install: for the current user (into `%LOCALAPPDATA%\Apps\Miknah`, no administrator rights needed) or for all users (into `C:\Program Files\Miknah`), with options to add the command line to `PATH` and to create a desktop shortcut (both chosen by default); then open "Miknah" from the Start menu. The command line is `miknah-cli.exe` in the install folder, and the app is removed under Settings › Apps. Or unpack the zip into any folder and double-click `miknah-app.exe`; the command line is `miknah-cli.exe` in the same folder (run it in a terminal), and nothing is installed. Neither needs a runtime. The programs are not signed: on first start Windows says "Windows protected your PC"; click "More info", then "Run anyway". On Windows 11 with Smart App Control on, unsigned programs are blocked outright and cannot be allowed one by one; turn it off first in Windows Security › App & browser control › Smart App Control settings. Machine data lives in `%LOCALAPPDATA%\MIKNAH\` by default; uninstalling the msi or deleting the unpacked folder does not delete it. With the zip, to type `miknah-cli` in any terminal, turn on "Enable the miknah command" in the app's Settings > Command line and AI control, which adds the command line's folder to this user's `PATH`.

On all three systems, `miknah://` links and `.miknah` files open in Miknah.

The user manual: [English](docs/manual.en.md), [中文](docs/manual.zh.md). What changed in each version is in [`CHANGELOG.en.md`](CHANGELOG.en.md).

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
| `CHANGELOG.en.md` | The changelog |
| `BASE-LOCK.json`, `VENDOR-LOCK.json` | The SHA-256 of every file under `base/` and under `vendor/` |

## Build from source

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
