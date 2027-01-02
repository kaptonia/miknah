# Miknah

中文 | [English](README.en.md)

Miknah 是常设服务合同的桌面客户端。服务方与付款方签一份合同，按期付款，判官从合同激活起就在席；有争议时，按合同里写好的索赔类型与阶梯结算。合同、钱与裁决都在链上的合约里。客户端起草文书、逐项核对、读链、把合约状态说清楚，并替使用它的这一方发出交易。它没有服务器，也不保管任何人的钱。

## 下载

0.1.0 的安装包（[发布页](https://github.com/kaptonia/miknah/releases/tag/v0.1.0)）：

| 平台 | 下载 |
|---|---|
| macOS（Apple 芯片，macOS 11 起） | [`MIKNAH-0.1.0-macos-arm64.dmg`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-macos-arm64.dmg) · [`.pkg` 安装包](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-macos-arm64.pkg) |
| Windows 10 / 11（x86_64） | [`MIKNAH-0.1.0-windows-x86_64.msi`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-windows-x86_64.msi) · [`.zip` 包](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-windows-x86_64.zip) |
| Linux（x86_64，glibc 2.31 起） | [`miknah-app_0.1.0_amd64.deb`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-app_0.1.0_amd64.deb) · [`AppImage`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/MIKNAH-0.1.0-x86_64.AppImage) |
| Linux 服务器（只有命令行，x86_64 / aarch64） | [`miknah-0.1.0-linux-x86_64-musl.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-linux-x86_64-musl.tar.gz) · [`miknah-0.1.0-linux-aarch64-musl.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-linux-aarch64-musl.tar.gz) |
| 源码 | [`miknah-0.1.0-src.tar.gz`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/miknah-0.1.0-src.tar.gz) |

下载后先用 [`SHA256SUMS.txt`](https://github.com/kaptonia/miknah/releases/download/v0.1.0/SHA256SUMS.txt) 核对 SHA-256，再按下文「安装」一节安装。

## 能做什么

带窗口的桌面应用与命令行程序 `miknah` 都能把一份合同从头走到尾：起草、签要约、导入、激活、按期付款、签修正案、索赔与和解、提交证据与案卷、案内消息、终止与放行；另有换钥、钱包与跨链、通知、导出，公司也可以作当事方。命令行也能作为 MCP 服务供 AI 助手调用。用法见[用户手册](docs/manual.zh.md)。

标准合约已部署在六条链上：以太坊主网、OP Mainnet、Base，与测试网 Sepolia、OP Sepolia、Base Sepolia；合约身份值见 [`base/miknah-standard/CODEHASH.md`](base/miknah-standard/CODEHASH.md)。在主网上签约与付款都要花真实的 ETH 付手续费，结算用真实的代币；想不花真钱先试，首次启动选网络时打开 **测试模式**。

还没有在主网上发过一笔交易，Windows 与 Linux 上的窗口也还没有人实际开起来用过。还没验证的各处与已知限制，逐条写在[更新记录](CHANGELOG.md)里。

## 安装

0.1.0 提供 macOS 与 Linux 安装包、Linux 服务器用的命令行包、Windows 的 msi 安装包与 zip 包，各包附带第三方组件许可（`THIRD-PARTY-LICENSES.txt`）。

**macOS。** 从 `.dmg` 安装 `Miknah.app`（拖进「应用程序」），或用 `.pkg` 安装包安装。应用是自签的，未经 Apple 公证。从浏览器下载的文件带有 macOS 的隔离标记，系统会拒绝打开；在较新的 macOS 上，「系统设置 > 隐私与安全性」里的「仍要打开」也不一定有效。先用 `shasum -a 256 <文件>` 核对 SHA-256，再在「终端」里去掉隔离标记：

- 用 dmg：打开 dmg 之前先运行下面这条，再打开 dmg，把 `Miknah.app` 拖进「应用程序」：

  ```
  xattr -d com.apple.quarantine ~/Downloads/MIKNAH-0.1.0-macos-arm64.dmg
  ```

  如果已经拖进去了，改为运行：

  ```
  xattr -dr com.apple.quarantine /Applications/Miknah.app
  ```

- 用 pkg：先运行下面这条，再双击安装：

  ```
  xattr -d com.apple.quarantine ~/Downloads/MIKNAH-0.1.0-macos-arm64.pkg
  ```

命令里的路径按你实际下载的位置改。

命令行在 `Miknah.app/Contents/MacOS/miknah`；用 pkg 安装时，另装一份到 `/usr/local/bin/miknah`；用 dmg 安装时，先把应用拖进「应用程序」，再在应用的「设置 > 命令行与 AI 控制」里打开「启用 miknah 命令」（它在 `/usr/local/bin` 放一个链接，系统可能要管理员确认），即可在终端里直接敲 `miknah`。本机数据在 `~/Library/Application Support/MIKNAH/`。

**Linux。** x86_64 用 `.deb` 或 AppImage。`.deb` 用 `sudo apt install ./miknah-app_0.1.0_amd64.deb` 安装，把窗口程序 `miknah-app` 与命令行 `miknah` 装进 `/usr/bin`，应用菜单里即有 Miknah。AppImage 不用安装：`chmod +x MIKNAH-0.1.0-x86_64.AppImage` 之后直接运行，打开的是窗口；命令行在包内但不直接暴露，「启用 miknah 命令」在 AppImage 里也不可用；系统没有 FUSE 时运行 `./MIKNAH-0.1.0-x86_64.AppImage --appimage-extract-and-run window`。两者都要求 glibc 2.31 或更新，包没有签名，先用 `sha256sum <文件>` 核对。系统文件对话框经由桌面门户，所以要装 `xdg-desktop-portal` 和一个后端，如 `xdg-desktop-portal-gtk`（`.deb` 把两者列为推荐依赖）。本机数据在 `~/.local/share/MIKNAH/`。

**Linux 服务器。** 没有图形界面的 x86_64 或 aarch64 机器用 `miknah-0.1.0-linux-<架构>-musl.tar.gz`：只有命令行 `miknah`，静态链接，不依赖系统库，先用 `sha256sum <文件>` 核对。`tar xzf miknah-0.1.0-linux-x86_64-musl.tar.gz` 解开后，把 `miknah-0.1.0-linux-x86_64-musl/miknah` 放进 `PATH`（如 `sudo install -m 755 miknah-0.1.0-linux-x86_64-musl/miknah /usr/local/bin/`）。动词与桌面包里的 `miknah` 相同，`miknah mcp` 接 AI 应用。本机数据同在 `~/.local/share/MIKNAH/`。

**Windows。** x86_64 的 Windows 10 或 11 用 `MIKNAH-0.1.0-windows-x86_64.msi` 或 zip 包，先在 PowerShell 里用 `Get-FileHash <文件> -Algorithm SHA256` 核对 SHA-256。msi 双击即装：可选为当前用户安装（装在 `%LOCALAPPDATA%\Apps\Miknah`，不用管理员权限）或为所有用户安装（装在 `C:\Program Files\Miknah`），可选「添加到 PATH」与「创建桌面快捷方式」（默认都选上）；装好后从开始菜单的「Miknah」打开，命令行是安装文件夹里的 `miknah-cli.exe`；在「设置 › 应用」里卸载。zip 包解压到任意文件夹，双击 `miknah-app.exe` 即开，命令行是同一文件夹里的 `miknah-cli.exe`（在终端里运行），不用安装。两种都不需另装运行库。程序没有签名，首次打开时 Windows 会提示「Windows 已保护你的电脑」，按「更多信息」再按「仍要运行」。Windows 11 开着「智能应用控制」时，未签名的程序会被直接拦下、不能单独放行，要先在「Windows 安全中心 › 应用和浏览器控制 › 智能应用控制设置」里关掉它。本机数据默认在 `%LOCALAPPDATA%\MIKNAH\`，卸载 msi 或删掉解压的文件夹都不会删掉它。用 zip 包时，要在任何终端里直接敲 `miknah-cli`，在应用的「设置 > 命令行与 AI 控制」里打开「启用 miknah 命令」，它把命令行所在的文件夹加进本用户的 `PATH`。

三个系统上，`miknah://` 链接与 `.miknah` 文件都由 Miknah 打开。

用户手册：[中文](docs/manual.zh.md)、[English](docs/manual.en.md)。各版本的更新见 [`CHANGELOG.md`](CHANGELOG.md)。

## 仓库里有什么

| 路径 | 内容 |
|---|---|
| `crates/` | 客户端的 Rust 源码：四部文书规范的实现、读链与发交易、本机加密存储与密钥库、桌面窗口、命令行 |
| `vendor/` | 取自 [Galeed](https://github.com/kaptonia/galeed) 与 [Zikaron](https://github.com/kaptonia/zikaron) 的库，照它们发布的原样收入 |
| `tools/` | 开发与测试用的小工具 |
| `docs/` | 用户手册（[中文](docs/manual.zh.md)、[English](docs/manual.en.md)）与投诉文件的格式 |
| `packaging/` | macOS、Linux、Windows 三个系统的打包脚本与图标 |
| `base/` | 规范文本、参考实现、一致性语料与标准合约，见下一节 |
| `CLI-SCHEMA.md` | 命令行的全部命令、参数、退出码与拒绝原因 |
| `CHANGELOG.md` | 更新记录 |
| `BASE-LOCK.json`、`VENDOR-LOCK.json` | `base/` 与 `vendor/` 下每个文件的 SHA-256 |

## 从源码构建

需要 Rust 1.97.1（见 `rust-toolchain.toml`）。

```
cargo fetch --locked
cargo build --release -p app
```

第一条取齐全部依赖，编译时要列出它们的许可。编出两个程序：`target/release/miknah-app` 是带窗口的应用，`target/release/miknah` 是命令行，`miknah contract` 列出全部命令。只要命令行时：

```
cargo build --release -p app --no-default-features --bin miknah
```

在 Ubuntu 24.04 上编带窗口的应用，要先装这些系统包：

```
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

## `base/` 里有什么

| 路径 | 内容 |
|---|---|
| `base/docs/` | 规范文本。Miknah 的四部文书规范 `miknah.terms/1`（条款）、`miknah.link/1`（传输）、`miknah.amendment/1`（修正案）、`miknah.dossier/1`（案卷），与说明链上行为的标准文档 `miknah-standard-v1.md`；另有它们所依的 Galeed 各规范与证据规范 |
| `base/miknah-conformance/` | 四部规范各自的参考实现（Python）、量具约定与一致性语料（条款 881 例、传输 728 例、修正案 395 例、案卷 416 例），以及比对工具。任何实现都以与它逐字节同答为准 |
| `base/miknah-standard/` | 标准合约的 Solidity 源码与 Foundry 测试（973 项），合约身份值见 `CODEHASH.md` |
| `base/galeed-conformance/`、`base/galeed-core/` | Galeed 各规范的参考实现与语料；判官登记、继任簿与路由器三份合约 |
| `base/contracts/lib/forge-std/` | Foundry 测试库（第三方，保留其原有许可） |

各目录自带说明，从 [`base/miknah-conformance/README.md`](base/miknah-conformance/README.md) 与 [`base/docs/miknah-standard-v1.md`](base/docs/miknah-standard-v1.md) 读起。

## 同一家族

Miknah 与 [Eravon](https://github.com/kaptonia/eravon)、[Galeed](https://github.com/kaptonia/galeed)、[Zikaron](https://github.com/kaptonia/zikaron) 出自同一家族。Miknah 合同里的判官经 Galeed 的判官台接单与裁决。

## 许可

`base/` 下的规范文本、标准合约、一致性语料与参考实现，凡版权属 Kaptonia 的，由版权人 Kaptonia 以 CC0 1.0 放弃全部著作权及相关权利，归入公有领域，见 [`LICENSE-CC0`](LICENSE-CC0)；各档内若另有许可标注，此项放弃仍然适用。其中的第三方材料不在此列，保留其原有许可：`base/contracts/lib/forge-std`（Foundry 测试库）。`base/` 之外的代码与文档以 MIT 许可，见 [`LICENSE`](LICENSE)；所用第三方库的许可见 [`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt)。
