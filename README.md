# Miknah

中文 | [English](README.en.md)

Miknah 是常设服务合同的桌面客户端。服务方与付款方签一份合同，按期付款，判官从合同激活起就在席；有争议时，按合同里写好的索赔类型与阶梯结算。合同、钱与裁决都在链上的合约里。客户端起草文书、逐项核对、读链、把合约状态说清楚，并替使用它的这一方发出交易。它没有服务器，也不保管任何人的钱。

## 现在的状态

客户端还在开发，没有发布过版本。标准合约已部署在六条链上：以太坊主网、OP Mainnet、Base，与测试网 Sepolia、OP Sepolia、Base Sepolia；合约身份值见 [`base/miknah-standard/CODEHASH.md`](base/miknah-standard/CODEHASH.md)。

这个仓库里是客户端的源码，和它所依据的规范文本、参考实现、一致性语料与标准合约。带窗口的桌面应用与命令行程序 `miknah` 都能把一份合同从头走到尾：起草、签要约、导入、激活、按期付款、签修正案、索赔与和解、提交证据与案卷、案内消息、终止与放行；另有换钥、钱包与跨链、通知、导出，公司也可以作当事方。命令行也能作为 MCP 服务供 AI 助手调用。用法见[用户手册](docs/manual.zh.md)。

还没有打好的安装包，要用得自己编。带窗口的应用目前只在 macOS 上运行过；在 Linux 与 Windows 上只经过编译与测试，窗口还没有实际开起来看过。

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
| `BASE-LOCK.json`、`VENDOR-LOCK.json` | `base/` 与 `vendor/` 下每个文件的 SHA-256 |

## 怎样编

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
