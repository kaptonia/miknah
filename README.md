# Miknah

中文 | [English](README.en.md)

Miknah 是常设服务合同的桌面客户端。服务方与付款方签一份合同，按期付款，判官从合同激活起就在席；有争议时，按合同里写好的索赔类型与阶梯结算。合同、钱与裁决都在链上的合约里。客户端起草文书、逐项核对、读链、把合约状态说清楚，并替使用它的这一方发出交易。它没有服务器，也不保管任何人的钱。

## 现在的状态

客户端还在开发，没有发布过版本；标准合约还没有部署到任何一条链上。

这个仓库现在只有 `base/`：Miknah 所依据的规范文本、参考实现、一致性语料与标准合约。

## `base/` 里有什么

| 路径 | 内容 |
|---|---|
| `base/docs/` | 规范文本。Miknah 的四部文书规范 `miknah.terms/1`（条款）、`miknah.link/1`（传输）、`miknah.amendment/1`（修正案）、`miknah.dossier/1`（案卷），与说明链上行为的标准文档 `miknah-standard-v1.md`；另有它们所依的 Galeed 各规范与证据规范 |
| `base/miknah-conformance/` | 四部规范各自的参考实现（Python）、量具约定与一致性语料（条款 881 例、传输 728 例、修正案 395 例、案卷 416 例），以及比对工具。任何实现都以与它逐字节同答为准 |
| `base/miknah-standard/` | 标准合约的 Solidity 源码与 Foundry 测试（385 项），合约身份值见 `CODEHASH.md` |
| `base/galeed-conformance/`、`base/galeed-core/` | Galeed 各规范的参考实现与语料；判官登记、继任簿与路由器三份合约 |
| `base/contracts/lib/forge-std/` | Foundry 测试库（第三方，保留其原有许可） |

各目录自带说明，从 [`base/miknah-conformance/README.md`](base/miknah-conformance/README.md) 与 [`base/docs/miknah-standard-v1.md`](base/docs/miknah-standard-v1.md) 读起。

## 同一家族

Miknah 与 [Eravon](https://github.com/kaptonia/eravon)、[Galeed](https://github.com/kaptonia/galeed)、[Zikaron](https://github.com/kaptonia/zikaron) 出自同一家族。Miknah 合同里的判官经 Galeed 的判官台接单与裁决。

## 许可

`base/` 下的规范文本、标准合约、一致性语料与参考实现，凡版权属 Kaptonia 的，由版权人 Kaptonia 以 CC0 1.0 放弃全部著作权及相关权利，归入公有领域，见 [`LICENSE-CC0`](LICENSE-CC0)；各档内若另有许可标注，此项放弃仍然适用。其中的第三方材料不在此列，保留其原有许可：`base/contracts/lib/forge-std`（Foundry 测试库）。`base/` 之外的代码与文档以 MIT 许可，见 [`LICENSE`](LICENSE)。
