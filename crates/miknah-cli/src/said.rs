use std::sync::LazyLock;

use miknah_literals::misuse::{lang, Lang};
use miknah_vault::fault::Known;

pub const OWN: [(&str, &str, &str); 131] = [
    ("E_CHAIN_LOG_INDEX", "日志索引节点没有答成,请稍后重试或换一个", "The log index node did not answer. Try again later or use another"),
    ("E_CHAIN_OVER_ASKS", "这次读取要问的次数过多,已停下", "This read needed too many questions and was stopped"),
    ("E_QUEUED", "已在队列,待用户在桌面上发", "Queued; waiting for the user to send it from the desktop"),
    ("E_V_DOWN", "这一步没有完成", "This step was not completed"),
    ("E_V_IO", "本机文件读写失败", "Reading or writing a file on this machine failed"),
    ("E_V_MISSING", "没有这一项", "There is no such item"),
    ("E_V_EXISTS", "这个位置已有文件,未覆盖", "A file is already there; it was not overwritten"),
    ("E_V_STATE", "当前状态不能执行这一步", "This step is not possible in the current state"),
    ("E_V_ARG", "参数无效", "An argument is not valid"),
    ("E_V_PRECHECK", "发送前的核对未通过,没有发送", "The check before sending did not pass; nothing was sent"),
    ("E_V_REVERTED", "交易已上链,但没有执行成功", "The transaction was included but did not succeed"),
    ("E_V_UNCONFIRMED", "交易已发出,结果还没有确认", "The transaction was sent; its outcome is not confirmed yet"),
    ("E_V_SENT_VOID", "先前那一笔已不可能上链,这次没有发送", "The earlier transaction can no longer be included; nothing was sent this time"),
    ("E_SEND_REFUSED", "节点没有收下这笔交易", "The nodes did not accept this transaction"),
    ("E_LOCAL_AFTER_SEND", "交易已上链,但本机记录保存失败,请勿重复发送", "The transaction was included, but the local record could not be saved. Do not send it again"),
    ("E_SOME_UNDONE", "有几项没有完成", "Some items were not completed"),
    ("E_NONCE_GAP", "前面有空着的序号;从这个账户再发一笔即可补上", "An earlier nonce is unused; send any transaction from this account to fill it"),
    ("E_WATCH_NOT_VOID", "这笔交易当前不能重发或作废", "This transaction cannot be resent or voided now"),
    ("E_TX_NO_CALL", "本机没有保存这笔交易的内容,不能重发", "This machine did not keep the content of this transaction, so it cannot be resent"),
    ("E_RESEND_LATE", "该操作的期限已过,未重发", "The deadline of this action has passed; it was not resent"),
    ("E_FILE_TOO_LARGE", "文件超过 16 MB,请减少附件", "The file is over 16 MB. Use fewer attachments"),
    ("E_FILE_KIND", "该文件不是 .miknah 文书,请选择 .miknah 文件", "This is not a .miknah document. Choose a .miknah file"),
    ("E_FILE_VERSION", "文件含有此版本不支持的内容,请更新 Miknah 后重试", "The file has content this version does not support. Update Miknah and try again"),
    ("E_FILE_OTHER_KIND", "这是另一种文书,请用对应的动词", "This is another kind of document. Use the matching command"),
    ("E_FILE_STANDARD", "合约版本与本应用不同,请双方更新到同一版本", "The contract version differs from this app. Both sides should update to the same version"),
    ("E_FILE_PARTY", "该文件不是给本席的,请切换席位或身份", "This file is not for this seat. Switch the seat or the identity"),
    ("E_FILE_NOT_REGULAR", "这不是一个普通文件", "This is not a regular file"),
    ("E_DOCUMENTS_MISMATCH", "文件与条款所写的摘要不一致,请向对方重新索取", "The files do not match the hashes in the terms. Ask the other side for them again"),
    ("E_TEXT_KIND", "这是另一种文字,请用对应的动词", "This is another kind of text. Use the matching command"),
    ("E_TEXT_OWN", "这是本方发出的要约,请交给对方", "This offer is from your own side. Give it to the other side"),
    ("E_TEXT_KEY_RETIRED", "签署的钥已更换,请对方以现行钥重新签署", "The key that signed it has been replaced. Ask the other side to sign again with its current key"),
    ("E_LINK_IS_CONTRACT", "这是合同链接,请用 contract-show 查看", "This is a contract link. Use contract-show"),
    ("E_CONTRACT_LINK_FORM", "合同链接无效,请向对方重新索取", "The contract link is not valid. Ask the other side for it again"),
    ("E_HOME_UNREACHABLE", "有一个数据文件夹不在原处,在外置盘上的请先接上;不再用的旧夹,用 home-change --forget 从册上去掉", "A data folder is not where it was. If it is on an external disk, attach it. A former folder no longer used can be taken off the record with home-change --forget"),
    ("E_DELETE_UNBACKED", "此身份的助记词还没有取出过,删除后无法找回;请先用 vault-phrase 取出", "The recovery phrase of this identity was never taken out, so deleting it could not be undone. Take it out with vault-phrase first"),
    ("E_TEMPLATE_FORM", "模板里有无效的一格", "A field of the template is not valid"),
    ("E_TEMPLATE_SHORT", "模板还缺几格", "The template is missing some fields"),
    ("E_TEMPLATE_USED", "还有要约在有效期内,到期之后才能删除", "Offers made from it are still valid. Delete it after they expire"),
    ("E_OFFER_CAND_OUT", "该候选不在这份要约里", "This candidate is not in the offer"),
    ("E_OFFER_CAND_UNREAD", "候选的资料没有读取到,无法判断", "The candidate's details could not be read"),
    ("E_OFFER_EXPIRED", "该要约已过期,请服务方重新签发", "The offer has expired. Ask the serving side to issue it again"),
    ("E_OFFER_TAKEN", "该要约已被接受,请导入合同", "The offer has been accepted. Import the contract"),
    ("E_OFFER_KEY_RETIRED", "服务方对这份要约的同意不成立:钥已更换,或尚未在合约上登记", "The serving side's consent to this offer does not stand: its key was replaced, or it is not recorded on the contract"),
    ("E_RECEIPT_NO_OFFER", "本机没有该回执所属的要约,请先导入该要约", "This machine does not have the offer this receipt belongs to. Import the offer first"),
    ("E_ACTIVATE_BY_PAYER", "须由付款方自行激活", "The paying side has to activate it"),
    ("E_FUND_UNBOUND", "外部金库尚未绑定,请绑定后重试", "The outside fund is not bound yet. Bind it and try again"),
    ("E_FUND_SHORT", "金库余额不足", "The fund does not hold enough"),
    ("E_FUND_ALLOWANCE", "外部金库的额度不足,请由金库自己的钱包调整", "The outside fund's allowance is too low. Change it from the fund's own wallet"),
    ("E_FUND_NOT_YOURS", "金库不是本席的钥,请由金库自己的钱包发送", "The fund is not this seat's key. Send from the fund's own wallet"),
    ("E_FUND_OWN", "金库就是本席的钥,无须绑定", "The fund is this seat's own key. No binding is needed"),
    ("E_FUND_TOKEN_FEE", "该代币转账时收费,不能用于合同", "This token charges a fee on transfer and cannot be used in a contract"),
    ("E_PAY_EARLIER_DUE", "请先付前面未付的一期", "Pay the earlier unpaid period first"),
    ("E_PAY_NOT_BEGUN", "这一期尚未开始", "This period has not begun"),
    ("E_PAY_SETTLED", "这一期已结", "This period is settled"),
    ("E_PAY_BY_DEPOSIT", "这一期已逾期,由押金补付,无须付款", "This period is overdue and is paid from the deposit. No payment is needed"),
    ("E_PAY_AFTER_END", "期已止,没有这一期", "The periods have ended. There is no such period"),
    ("E_PAY_IN_FLIGHT", "这一期的付款正在上链", "The payment for this period is on its way"),
    ("E_CREDIT_SHORT", "合同地址收到的款不足一期,请转入后再记入", "The contract address has not received enough for one period. Transfer first, then credit"),
    ("E_ONCE_NOT_YET", "该笔一次性款尚未到时", "This one-time amount is not due yet"),
    ("E_ONCE_DONE", "该笔一次性款已记入", "This one-time amount has been credited"),
    ("E_AMENDMENT_STALE", "修正案与上一份不连续,请重读后重新签署", "The amendment does not follow the last one. Read it again and sign again"),
    ("E_AMENDMENT_STOPPED", "期已止,链上不再登记修正案", "The periods have ended. No more amendments can be registered"),
    ("E_AMENDMENT_ONE_SIDED", "还缺一方的同意", "One side has not consented yet"),
    ("E_SUIT_TYPE_USED", "该索赔类型已起诉", "This type has already been claimed"),
    ("E_SUIT_WINDOW", "索赔窗已过", "The time to claim has passed"),
    ("E_SUIT_SIDE", "这一步由对方办理", "The other side takes this step"),
    ("E_SUIT_NONE", "没有该项索赔", "There is no such claim"),
    ("E_SUIT_STEP", "该项索赔当前不受理这一步,请刷新", "The claim does not take this step now. Refresh"),
    ("E_SUIT_LATE", "期限已过,请到期结清该项索赔", "The deadline has passed. Advance the claim to settle it"),
    ("E_SUIT_ENDED", "该项索赔已了结", "The claim has ended"),
    ("E_SUIT_NOT_DUE", "尚无到期事项", "Nothing is due yet"),
    ("E_SUIT_PERIODS_FIRST", "请先付足未付各期,再付清该项索赔", "Pay the unpaid periods first, then pay the claim"),
    ("E_SETTLE_EXPIRED", "和解要约已过期,请对方重新发送", "The settlement offer has expired. Ask the other side to send it again"),
    ("E_RELEASE_NOT_YET", "尚未到放行的时候;提前放行须两方同意", "It is not time to release yet. An early release needs both sides"),
    ("E_RELEASE_OTHER_OPEN", "对方有在审的索赔,请在该索赔了结后放行", "The other side has an open claim. Release after it ends"),
    ("E_NOTICE_GIVEN", "该合同的末期已定,不能再通知终止", "The last period is already set. Notice cannot be given again"),
    ("E_CONTRACT_NONE", "未找到该合同,请切换到签署该合同的身份后重试", "The contract was not found. Switch to the identity that signed it and try again"),
    ("E_CONTRACT_NO_PACK", "本机没有该合同的文件,请导入合同", "This machine does not have the contract's file. Import the contract"),
    ("E_CONTRACT_PENDING", "合同尚未上链", "The contract is not on the chain yet"),
    ("E_CONTRACT_NOT_BEGUN", "合同尚未生效,请待判官接单后重试", "The contract is not in force yet. Try again after the judge accepts"),
    ("E_CONTRACT_ENDED", "该合同已终结", "The contract has ended"),
    ("E_ADVANCE_NOTHING", "尚无到期事项", "Nothing is due yet"),
    ("E_DRAW_NONE", "当前没有待抽的签", "There is no draw to make"),
    ("E_DRAW_LATE", "抽签期限已过,请到期结清", "The time to draw has passed. Use advance"),
    ("E_DRAW_BLOCK", "本块不能抽签,请等待下一个区块", "The draw cannot be made in this block. Wait for the next one"),
    ("E_SWEEP_NOTHING", "没有待取回的款项", "There is nothing to collect"),
    ("E_CHAIN_NOT_ADDED", "未添加这条链", "This network has not been added"),
    ("E_TOKEN_DECIMALS", "没有读到该代币的小数位数,请给最小单位的数", "The token's decimals could not be read. Give the amount in the smallest unit"),
    ("E_APP_WRITE", "文件写入失败", "The file could not be written"),
    ("E_EVIDENCE_NONE", "没有可以提交的文件", "There are no files to submit"),
    ("E_EVIDENCE_LIST", "证据清单读不出,请重新列一份", "The evidence list cannot be read. Make it again"),
    ("E_EVIDENCE_CHANGED", "文件在列清单之后变了,请重新列一份", "A file changed after it was listed. Make the list again"),
    ("E_S9_ZK_OFF", "与 ZIKARON 的连接在本机关着", "The link with ZIKARON is off on this machine"),
    ("E_ZK_NOT_CONNECTED", "没有找到 ZIKARON 的数据文件夹", "ZIKARON's data folder was not found"),
    ("E_ZK_NO_KITS", "ZIKARON 里还没有披露包", "ZIKARON has no disclosure packages yet"),
    ("E_ZK_NO_SUCH_KIT", "没有这一个披露包", "There is no such disclosure package"),
    ("E_ZK_PACK", "这个披露包打不开", "This disclosure package cannot be opened"),
    ("E_ZK_IO", "ZIKARON 的文件夹读取失败", "Reading ZIKARON's folder failed"),
    ("E_ZK_ARG", "给 ZIKARON 的参数无效", "An argument for ZIKARON is not valid"),
    ("E_ZK_INDEX_FORM", "ZIKARON 的索引是这一版不支持的写法", "ZIKARON's index is in a form this version does not support"),
    ("E_ZK_INDEX_SHAPE", "ZIKARON 的索引格式无效", "ZIKARON's index is not valid"),
    ("E_ZK_POINTER_STALE", "ZIKARON 记下的文件夹已不在", "The folder ZIKARON recorded is gone"),
    ("E_A1_CODEHASH", "这不是标准合约,请勿付款或签名", "This is not the standard contract. Do not pay it or sign for it"),
    ("E_A1_ABI", "合约的答读不出", "The contract's answer could not be read"),
    ("E_A1_FORM", "合同的数据格式无效", "The contract's data is not valid"),
    ("E_A3_FORM", "链上记录的格式无效", "A record on the chain is not valid"),
    ("E_A3_REBUILD", "由链上记录还原不出这份合同", "The contract could not be rebuilt from the chain"),
    ("E_SCAN_UNTRACED", "节点不支持追踪,找不到激活时的条款;请添加一个支持追踪的节点", "The nodes do not trace, so the terms could not be found. Add a node that does"),
    ("E_POOL_NO_PANEL", "行会没有在期的名册", "The guild has no panel in force"),
    ("E_POOL_PANEL_HASH", "名册不是合同冻结的那一份", "The panel is not the one the contract froze"),
    ("E_CHAIN_USAGE", "链上请求的参数无效", "A request to the chain was not valid"),
    ("E_CHAIN_EXECUTION", "节点拒绝执行这次请求", "The node refused to run this request"),
    ("E_STORE_ARCHIVE", "存档无法读取", "The archive cannot be read"),
    ("E_STORE_CAP", "文件太大,存不下", "The file is too large to keep"),
    ("E_STORE_EXISTS", "已有同名的记录", "A record of this name already exists"),
    ("E_STORE_FORM", "本机记录的格式无效", "A local record is not valid"),
    ("E_STORE_IO", "本机存储读写失败", "Reading or writing local storage failed"),
    ("E_STORE_KIND", "本机记录的种类不对", "A local record is of another kind"),
    ("E_STORE_LOCKED", "另一个程序正在写这个数据文件夹,请稍后重试", "Another program is writing this data folder. Try again later"),
    ("E_STORE_MACHINE", "无法确认本机数据所在的文件夹", "This machine's data folder could not be confirmed"),
    ("E_STORE_MIRROR", "这是一份镜像,这里只能读", "This is a mirror; it can only be read here"),
    ("E_STORE_MISSING", "本机没有这一项", "This machine does not have this item"),
    ("E_STORE_NAME", "名称里有不能用的字符", "The name has characters that cannot be used"),
    ("E_STORE_NO_KEY", "数据已锁定,请给出口令", "The data is locked. Give the passcode"),
    ("E_STORE_OTHER_MACHINE", "由另一台机器写着,请回那台机器写", "Another machine writes this folder. Write from that machine"),
    ("E_STORE_ROOT", "这不是 Miknah 的数据文件夹", "This is not a Miknah data folder"),
    ("E_STORE_SEALED", "本机数据解不开", "Local data cannot be opened"),
    ("E_STORE_STALE", "记录已被改过,请重读后再试", "The record has changed. Read it again and retry"),
    ("E_STORE_TIME", "记录的时间无效", "The record's time is not valid"),
    ("E_STORE_UNREAD", "本机记录无法读取", "A local record cannot be read"),
    ("E_STORE_VERSION", "本机数据来自更新的版本,请更新 Miknah", "Local data is from a newer version. Update Miknah"),
];

const BY_LAYER: [&str; 34] = [
    "E_VAULT_RULE",
    "E_VAULT_PASSCODE",
    "E_VAULT_DEAD",
    "E_VAULT_LOCKED",
    "E_VAULT_MNEMONIC",
    "E_VAULT_SEALED",
    "E_VAULT_FORM",
    "E_VAULT_KDF_BOUND",
    "E_VAULT_PATH",
    "E_VAULT_IO",
    "E_VAULT_KEYFILE_BROKEN",
    "E_VAULT_EXISTS",
    "E_VAULT_NO_IDENTITY",
    "E_VAULT_MIGRATE",
    "E_VAULT_ADDRESS",
    "E_VAULT_NOT_BACKUP",
    "E_VAULT_BACKUP_PASSWORD",
    "E_VAULT_BACKUP_VERSION",
    "E_VAULT_KEYSTORE_PARAMS",
    "E_VAULT_HEAD_UNREAD",
    "E_VAULT_NAME_KEY",
    "E_VAULT_PASSWORD_LONG",
    "E_VAULT_BACKUP_NOT_LANDED",
    "E_VAULT_KDF_FLOOR",
    "E_VAULT_BACKUP_SHAPE",
    "E_VAULT_PARTY_KEY",
    "E_CHAIN_DISAGREE",
    "E_CHAIN_ECHO",
    "E_CHAIN_ENDPOINT",
    "E_CHAIN_LOG_INDEX",
    "E_CHAIN_OVER_ASKS",
    "E_CHAIN_TRANSPORT",
    "E_CHAIN_UNREAD",
    "E_CHAIN_WRONG",
];

const KEYS: [Known; 67] = [
    Known::LocalSeal,
    Known::Locked,
    Known::NoIdentity,
    Known::SeatUnseated,
    Known::KeyboxMissing,
    Known::KeyMalformed,
    Known::KeyNotStored,
    Known::SignFailed,
    Known::ChainNotAdded,
    Known::PinShape,
    Known::TestModeFixed,
    Known::IdentityNameTaken,
    Known::KeyboxShape,
    Known::CopyMismatch,
    Known::NotAHome,
    Known::IdentitiesShape,
    Known::IdentityExists,
    Known::IdentityHereAs,
    Known::KeychainMissing,
    Known::NoWords,
    Known::PhraseConfirm,
    Known::PhraseInvalid,
    Known::PhraseWords,
    Known::PrimaryDelete,
    Known::SettingsShape,
    Known::CannotLay,
    Known::FileMissing,
    Known::MachineHeld,
    Known::MachineShape,
    Known::NoHomeDir,
    Known::PathRelative,
    Known::BackupNotLanded,
    Known::BackupNotOurs,
    Known::BackupPassword,
    Known::BackupShape,
    Known::BackupTooNew,
    Known::PasswordLong,
    Known::PasswordShort,
    Known::PasswordsDiffer,
    Known::PrimaryAlready,
    Known::PrimaryNoKeyFile,
    Known::AddressMismatch,
    Known::BadPassword,
    Known::KeystoreParams,
    Known::KeystoreShape,
    Known::Unreachable,
    Known::InsideHome,
    Known::Occupied,
    Known::NotAFolder,
    Known::VExists,
    Known::Entropy,
    Known::LocalSetAside,
    Known::NoHome,
    Known::RestorePartial,
    Known::Denied,
    Known::LockedOut,
    Known::KeyboxSlot,
    Known::KeyboxLocked,
    Known::KeyboxNotEmpty,
    Known::KdfBelowFloor,
    Known::PinSet,
    Known::PinWrong,
    Known::RecoveryNoMatch,
    Known::RecoveryNotPrimary,
    Known::CredentialNote,
    Known::CredentialFull,
    Known::CredentialRowGone,
];

pub fn headed(name: &str) -> String {
    if name.starts_with("E_") { name.to_string() } else { format!("E_{}", name.to_ascii_uppercase().replace('-', "_")) }
}

static KEY_NAMES: LazyLock<Vec<(&'static str, Known)>> = LazyLock::new(|| KEYS.iter().map(|k| (&*Box::leak(headed(k.as_str()).into_boxed_str()), *k)).collect());

pub fn names() -> Vec<&'static str> {
    let own = OWN.iter().map(|(n, _, _)| *n);
    own.chain(BY_LAYER).chain(KEY_NAMES.iter().map(|(n, _)| *n)).chain(miknah_literals::schema::PARTIAL.iter().copied()).collect()
}

pub fn words(name: &str) -> Option<(&'static str, &'static str)> {
    if let Some((_, zh, en)) = OWN.iter().find(|(n, _, _)| *n == name) {
        return Some((zh, en));
    }
    if let Some(known) = KEY_NAMES.iter().find(|(n, _)| *n == name).map(|(_, k)| *k).or_else(|| Known::of_str(name)) {
        return Some(miknah_vault::fault::translate(known));
    }
    crate::codes_own::law_names().contains(&name).then_some(("文书没有通过核对,请向对方重新索取", "The document did not pass the check. Ask the other side for it again"))
}

pub fn of_vault(f: &miknah_vault::fault::Fault) -> String {
    let what = f.which().map(miknah_vault::fault::translate).map_or_else(|| f.said().to_string(), |(zh, en)| if lang() == Lang::Zh { zh } else { en }.to_string());
    match f.tail() {
        "" => what,
        tail => format!("{what} · {tail}"),
    }
}

pub fn line(name: &str) -> Option<&'static str> {
    words(name).map(|(zh, en)| if lang() == Lang::Zh { zh } else { en })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZH: [&str; 12] = ["订单", "买家", "卖家", "买方", "卖方", "商品", "商家", "店铺", "上架", "付款链接", "退款", "收货"];
    const EN: [&str; 14] = ["order", "orders", "buyer", "buyers", "seller", "sellers", "product", "products", "shop", "listing", "listings", "payment link", "refund", "goods"];

    #[test]
    fn every_refusal_is_said_in_both_languages_and_in_this_products_words() {
        for n in names().into_iter().chain(crate::codes_own::law_names()) {
            let Some((zh, en)) = words(n) else { panic!("{n} has no words") };
            assert!(!zh.trim().is_empty() && !en.trim().is_empty(), "{n}");
            let low = format!(" {} ", en.to_lowercase().replace(|c: char| !c.is_alphanumeric(), " "));
            let found: Vec<&str> = ZH.iter().filter(|w| zh.contains(**w)).chain(EN.iter().filter(|w| low.contains(&format!(" {w} ")))).copied().collect();
            assert!(found.is_empty(), "victim: one who reads of an order he never placed: {n} {found:?}: {zh} / {en}");
        }
    }

    #[test]
    fn no_name_is_listed_twice_and_none_is_left_unsaid() {
        let mut own: Vec<&str> = OWN.iter().map(|(n, _, _)| *n).collect();
        let all = own.len();
        own.sort_unstable();
        own.dedup();
        assert_eq!(own.len(), all);
    }
}
