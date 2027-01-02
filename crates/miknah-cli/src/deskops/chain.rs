use miknah_chain::{ChainSettings, Net};
use miknah_literals::constants as k7;
use miknah_literals::json::{In, Out};
use miknah_standard::present::{self, Ground, Part, Stands, Unfound};
use miknah_store::settings::TokenRow;
use miknah_vault::chains::{self as cs, Asked, Kept, Kind, Refused};
use miknah_vault::settings::Settings;
use miknah_vault::tokens;

use crate::answer::{maybe, s, strs};
use crate::fault::{Fault, Rows, R};

pub const E_CHAIN_CELL: &str = "E_CHAIN_CELL";
pub const E_CHAIN_PRESET: &str = "E_CHAIN_PRESET";
pub const E_CHAIN_KEPT: &str = "E_CHAIN_KEPT";
pub const E_CHAIN_GAS_CAP: &str = "E_CHAIN_GAS_CAP";
pub const E_CHAIN_START_UNFOUND: &str = "E_CHAIN_START_UNFOUND";
pub const E_CONTRACT_CHECK: &str = "E_CONTRACT_CHECK";
pub const E_NETWORK_LISTED: &str = "E_NETWORK_LISTED";
pub const E_TEST_MODE_FIXED: &str = "E_TEST_MODE_FIXED";
pub const E_WALLET_CHAIN: &str = "E_WALLET_CHAIN";

pub const WALLET: &str = "wallet";
pub const TRADE: &str = "trade";

pub const CONTRACT_WORDS: [&str; cs::FIXED] = ["deployer", "multicall", "standard", "verifier", "panelBook", "term", "bench", "successionBook", "judgeRegistry"];

pub const TOKEN_WORD: &str = "token";

fn cell_word(i: usize) -> &'static str {
    match i {
        cs::CELL_NAME => "label",
        cs::CELL_CHAIN => "chain",
        cs::CELL_FROM => "from-block",
        cs::CELL_NODES => "nodes",
        cs::CELL_REST => "rest",
        cs::CELL_INDEXES => "log-index",
        cs::CELL_TOKEN => TOKEN_WORD,
        i => CONTRACT_WORDS.get(i.wrapping_sub(cs::CELL_CONTRACTS)).copied().unwrap_or("cell"),
    }
}

pub fn refused(r: &Refused, wallet: bool) -> Fault {
    let cell = |i: usize, why: &str| Fault::down("desk", E_CHAIN_CELL, format!("{} {why}", if wallet && i == cs::CELL_COINS { "coins" } else { cell_word(i) }));
    match r {
        Refused::Missing(v) => Fault::down("desk", E_CHAIN_CELL, v.iter().map(|i| format!("{} missing", if wallet && *i == cs::CELL_COINS { "coins" } else { cell_word(*i) })).collect::<Vec<_>>().join(", ")),
        Refused::Whole(i) => cell(*i, "is not a whole number"),
        Refused::Address(i) => cell(*i, "is not an address"),
        Refused::Fixed(i) => cell(*i, "stands at a fixed address"),
        Refused::Node(u) => Fault::down("desk", E_CHAIN_CELL, format!("nodes {}", said_node(u))),
        Refused::Index(u) => Fault::down("desk", E_CHAIN_CELL, format!("log-index {}", said_node(u))),
        Refused::Rest(b) => Fault::down("desk", E_CHAIN_CELL, format!("rest {}", said_node(b))),
        Refused::TestMode => Fault::down("desk", E_TEST_MODE_FIXED, ""),
        Refused::Listed(c) => Fault::down("desk", E_NETWORK_LISTED, c.to_string()),
        Refused::Preset(c) => Fault::down("desk", E_CHAIN_PRESET, preset_said(*c)),
    }
}

fn said_node(url: &str) -> String {
    miknah_vault::chainx::address_said(url)
}

pub fn preset_said(chain: u64) -> String {
    let Some(n) = k7::network_of(chain) else { return chain.to_string() };
    let zh = miknah_literals::misuse::lang() == miknah_literals::misuse::Lang::Zh;
    let named = n.kind != k7::PresetKind::Test;
    let what = match (zh, n.kind.trades()) {
        (true, true) => "预置交易链",
        (true, false) => "预置钱包链",
        (false, true) => "a preset trade chain",
        (false, false) => "a preset wallet chain",
    };
    match (zh, named) {
        (true, true) => format!("{} 是{what},请用 --preset {} 添加", n.name, n.name),
        (true, false) => format!("{} 是{what},请用 --chain {chain} 添加,不带 --chain-kind", n.name),
        (false, true) => format!("{} is {what}; add it with --preset {}", n.name, n.name),
        (false, false) => format!("{} is {what}; add it with --chain {chain} and no --chain-kind", n.name),
    }
}

pub fn nodes_in(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == ',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Sheet<'a> {
    pub preset: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub chain: Option<u64>,
    pub label: Option<&'a str>,
    pub from: Option<u64>,
    pub nodes: Vec<String>,
    pub token: Option<&'a str>,
    pub coins: Vec<String>,
}

pub fn cells_of(f: &Sheet<'_>) -> R<Vec<String>> {
    let cell = |why: String| Fault::down("desk", E_CHAIN_CELL, why);
    let named = match f.preset {
        Some(name) => Some(k7::preset_named(name.trim()).filter(|n| n.kind != k7::PresetKind::Test).ok_or_else(|| Fault::down("desk", E_CHAIN_PRESET, name.to_string()))?),
        None => None,
    };
    if let (Some(n), Some(c)) = (&named, f.chain)
        && n.chain_id != c
    {
        return Err(Fault::down("desk", E_CHAIN_PRESET, format!("{} is chain {}, not {c}", n.name, n.chain_id)));
    }
    let known = f.chain.and_then(k7::network_of);
    if let (None, Some(n)) = (&named, &known)
        && (f.kind.is_some() || f.token.is_some() || f.from.is_some() || !f.coins.is_empty())
    {
        return Err(Fault::down("desk", E_CHAIN_PRESET, preset_said(n.chain_id)));
    }
    let named = known.or(named);
    let wallet = match (f.kind.map(str::trim), &named) {
        (Some(WALLET), Some(n)) if n.kind.trades() => return Err(Fault::down("desk", E_CHAIN_PRESET, preset_said(n.chain_id))),
        (Some(TRADE), Some(n)) if !n.kind.trades() => return Err(Fault::down("desk", E_CHAIN_PRESET, preset_said(n.chain_id))),
        (Some(WALLET), _) => true,
        (Some(TRADE) | None, Some(n)) => !n.kind.trades(),
        (Some(TRADE) | None, None) => false,
        (Some(other), _) => return Err(cell(format!("chain-kind {other} is neither {TRADE} nor {WALLET}"))),
    };
    let mut cells = match (wallet, &named) {
        (true, Some(n)) => cs::of_wallet_cells(n),
        (true, None) => cs::blank_wallet_cells(),
        (false, Some(n)) => cs::of_preset_cells(n),
        (false, None) => cs::blank_cells(),
    };
    if wallet {
        if f.from.is_some() {
            return Err(cell("from-block is not asked for a wallet chain".into()));
        }
        if f.token.is_some() {
            return Err(cell("token is not asked for a wallet chain, give --coins".into()));
        }
        if let (Some(n), false) = (&named, f.coins.is_empty()) {
            return Err(cell(format!("the coins of {} are its preset table, give no --coins", n.name)));
        }
        if !f.coins.is_empty() {
            cells[cs::CELL_COINS] = f.coins.join("\n");
        }
    } else {
        if !f.coins.is_empty() {
            return Err(cell("coins are asked for a wallet chain only, give --token".into()));
        }
        if let Some(b) = f.from {
            cells[cs::CELL_FROM] = b.to_string();
        }
        if let Some(t) = f.token {
            cells[cs::CELL_TOKEN] = t.to_string();
        }
    }
    if let Some(c) = f.chain {
        cells[cs::CELL_CHAIN] = c.to_string();
    }
    if let Some(l) = f.label {
        cells[cs::CELL_NAME] = l.to_string();
    }
    if !f.nodes.is_empty() {
        cells[cs::CELL_NODES] = f.nodes.join("\n");
    }
    if !wallet {
        cs::index_follows(&mut cells);
    }
    Ok(cells)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    NoCode,
    NotPinned,
    NotToken,
    NoDecimals,
    Down,
}

impl Lack {
    pub const ALL: [Lack; 5] = [Lack::NoCode, Lack::NotPinned, Lack::NotToken, Lack::NoDecimals, Lack::Down];

    pub const fn word(self) -> &'static str {
        match self {
            Lack::NoCode => "no-code",
            Lack::NotPinned => "not-pinned",
            Lack::NotToken => "not-token",
            Lack::NoDecimals => "no-decimals",
            Lack::Down => "down",
        }
    }

    pub fn of_word(w: &str) -> Option<Lack> {
        Lack::ALL.into_iter().find(|l| l.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judgement {
    pub cell: usize,
    pub word: &'static str,
    pub at: String,
    pub lack: Option<Lack>,
}

impl Judgement {
    fn out(&self) -> Out {
        let mut m = vec![("at", s(&self.at)), ("contract", s(self.word)), ("ok", Out::B(self.lack.is_none()))];
        m.extend(self.lack.map(|l| ("lack", s(l.word()))));
        Out::O(m)
    }
}

pub struct Checked {
    pub asked: Asked,
    pub contracts: Vec<Judgement>,
    pub from: Result<u64, Option<Unfound>>,
    pub found: bool,
    pub gas_cap: Option<u64>,
    pub block_ms: Option<u64>,
    pub decimals: Option<u8>,
    pub wallet: Option<WalletCheck>,
    pub unread: Option<Fault>,
}

fn part_of(cell: usize) -> Option<Part> {
    let at = cs::fixed().get(cell.wrapping_sub(cs::CELL_CONTRACTS)).copied()?;
    present::five().into_iter().find(|p| p.address.eq_ignore_ascii_case(at))
}

pub fn wired(a: &Asked) -> ChainSettings {
    let nodes = miknah_vault::store::specs_on(a.chain.chain_id, &a.chain.nodes);
    let nodes = miknah_vault::store::urls_on(&nodes, a.chain.chain_id);
    ChainSettings { chain: a.chain.chain_id, nodes, indexes: a.chain.log_indexes.clone(), block_ms: None, floors: Some(miknah_chain::deploy::Floors::default()) }
}

fn lack_of(got: miknah_standard::fault::R<Stands>, token: bool) -> Option<Lack> {
    match got {
        Ok(Stands::Yes) => None,
        Ok(Stands::Absent) => Some(Lack::NoCode),
        Ok(Stands::Other(_)) if token => Some(Lack::NoDecimals),
        Ok(Stands::Other(_)) => Some(Lack::NotPinned),
        Err(_) => Some(Lack::Down),
    }
}

impl Checked {
    fn blank(asked: &Asked) -> Checked {
        Checked { asked: asked.clone(), contracts: Vec::new(), from: Err(None), found: false, gas_cap: None, block_ms: None, decimals: None, wallet: None, unread: None }
    }

    pub fn missing(&self) -> Vec<Part> {
        let gone: Vec<usize> = self.contracts.iter().filter(|j| j.lack == Some(Lack::NoCode)).map(|j| j.cell).collect();
        let absent: Vec<Part> = gone.into_iter().filter_map(part_of).collect();
        present::five().into_iter().filter(|p| absent.iter().any(|a| a.name == p.name)).collect()
    }

    pub fn deployable(&self) -> bool {
        let ground = |j: &Judgement| part_of(j.cell).is_none();
        self.contracts.iter().filter(|j| ground(j)).all(|j| j.lack.is_none()) && self.contracts.iter().filter(|j| !ground(j)).all(|j| matches!(j.lack, None | Some(Lack::NoCode))) && !self.missing().is_empty()
    }

    fn stands(&self) -> bool {
        !self.contracts.is_empty() && self.contracts.iter().all(|j| j.lack.is_none())
    }

    pub fn passed(&self) -> bool {
        match &self.wallet {
            Some(w) => w.passed(),
            None => self.stands() && self.gas_cap.is_some_and(|g| g >= present::gas_needed()) && self.from.is_ok(),
        }
    }

    pub fn rows(&self) -> Rows {
        let c = &self.asked.chain;
        let mut m = vec![("chainId", Out::N(c.chain_id)), ("logIndexes", said_all(&c.log_indexes)), ("passed", Out::B(self.passed())), ("blockMs", self.block_ms.map_or(Out::Null, Out::N))];
        if let Some(w) = &self.wallet {
            m.push(("wallet", w.out()));
            return m;
        }
        m.extend([
            ("contracts", Out::A(self.contracts.iter().map(Judgement::out).collect())),
            ("missing", strs(self.missing().iter().map(|p| p.name))),
            ("fromBlock", self.from.as_ref().map_or(Out::Null, |b| Out::N(*b))),
            ("fromBlockFound", Out::B(self.found)),
            ("drawWindowMs", self.block_ms.map_or(Out::Null, |ms| Out::N(ms.saturating_mul(miknah_standard::state::SEED_BLOCKS)))),
            ("txGasCap", self.gas_cap.map_or(Out::Null, Out::N)),
        ]);
        m
    }

    pub fn stop(&self) -> Option<Fault> {
        if let Some(f) = &self.unread {
            return Some(f.clone());
        }
        if self.wallet.is_some() {
            return None;
        }
        if let Some(j) = self.contracts.iter().find(|j| j.lack == Some(Lack::Down)) {
            return Some(Fault::down("A2", "E_CHAIN_UNREAD", format!("{}: {}", j.word, j.at)));
        }
        if let Some(g) = self.gas_cap.filter(|g| *g < present::gas_needed()) {
            return Some(Fault::down("A1", E_CHAIN_GAS_CAP, format!("{g} < {}", present::gas_needed())));
        }
        match &self.from {
            Err(Some(u)) if self.stands() => Some(Fault::down("A1", E_CHAIN_START_UNFOUND, u.token()).with(vec![("cause", s(u.token()))])),
            _ => None,
        }
    }

    pub fn failed(&self) -> Fault {
        let said = match &self.wallet {
            Some(w) => w.first_failed().map(|r| r.word().to_string()).unwrap_or_default(),
            None => self.contracts.iter().filter_map(|j| Some(format!("{}: {}", j.word, j.lack?.word()))).collect::<Vec<_>>().join(", "),
        };
        Fault::down("A1", E_CONTRACT_CHECK, said)
    }

    pub fn lay(&self, s: &mut Settings) -> bool {
        if cs::may_add(s, self.asked.chain.chain_id).is_err() {
            return false;
        }
        let mut c = self.asked.chain.clone();
        if let Ok(from) = self.from {
            c.from_block = from;
        }
        cs::put(s, c, cs::Measured { guild_lane: Some(self.wallet.is_none()), block_ms: self.block_ms, wallet: self.asked.kind == Kind::Wallet });
        true
    }

    pub fn coins(&self) -> Vec<TokenRow> {
        let chain = self.asked.chain.chain_id;
        if let Some(n) = k7::network_of(chain) {
            return n.tokens.iter().map(|t| TokenRow { chain, address: t.address.to_ascii_lowercase(), label: t.symbol.to_string(), decimals: Some(t.decimals), source: tokens::FROM_FACTORY.to_string() }).collect();
        }
        let row = |at: &str, d: Option<u8>| TokenRow { chain, address: at.to_string(), label: tokens::short(at), decimals: d, source: if d.is_some() { tokens::FROM_CHAIN } else { tokens::FROM_PENDING }.to_string() };
        match &self.wallet {
            Some(w) => w.coins.iter().map(|(a, d)| row(a, *d)).collect(),
            None => vec![row(&self.asked.token, self.decimals)],
        }
    }
}

pub fn check(asked: &Asked, from: Option<u64>, net_of: &dyn Fn(ChainSettings) -> R<Net>) -> Checked {
    let mut c = Checked::blank(asked);
    if asked.kind == Kind::Wallet {
        let w = wallet_check(asked, net_of);
        c.block_ms = w.block_ms;
        c.wallet = Some(w);
        return c;
    }
    let net = match net_of(wired(asked)) {
        Ok(n) => n,
        Err(f) => {
            c.unread = Some(f);
            return c;
        }
    };
    let head = match miknah_chain::view::height(&net) {
        Ok((h, _)) => h,
        Err(f) => {
            c.unread = Some(f.into());
            return c;
        }
    };
    let mut multicall = false;
    let below = present::below();
    let mut rows: Vec<Judgement> = Vec::new();
    for (i, at) in cs::fixed().iter().enumerate() {
        let cell = cs::CELL_CONTRACTS + i;
        let lack = match (below.iter().find(|b| b.1.eq_ignore_ascii_case(at)), part_of(cell)) {
            (Some(b), _) => {
                let lack = lack_of(present::below_stands(&net, b, head), false);
                multicall |= b.0 == Ground::Multicall && lack.is_none();
                lack
            }
            (None, Some(p)) if p.code_hash.is_none() && !multicall => lack_of(miknah_chain::view::code(&net, p.address, head).map(|(b, _)| if b.is_empty() { Stands::Absent } else { Stands::Other(String::new()) }).map_err(Into::into), false),
            (None, Some(p)) => lack_of(present::part_stands(&net, &p, head), false),
            (None, None) => Some(Lack::Down),
        };
        rows.push(Judgement { cell, word: CONTRACT_WORDS[i], at: at.to_ascii_lowercase(), lack });
    }
    let (lack, decimals) = match present::token_stands(&net, &asked.token, multicall, head) {
        Ok((Stands::Yes, d)) => (None, d),
        got => (lack_of(got.map(|(s, _)| s), true), None),
    };
    c.decimals = decimals;
    rows.push(Judgement { cell: cs::CELL_TOKEN, word: TOKEN_WORD, at: asked.token.clone(), lack });
    c.contracts = rows;
    match present::gas_cap(&net, head) {
        Ok(g) => c.gas_cap = Some(g),
        Err(f) => c.unread = Some(f.into()),
    }
    c.block_ms = present::block_ms(&net, head).ok().flatten();
    if let Some(b) = from.or(k7::network_of(asked.chain.chain_id).map(|_| asked.chain.from_block)) {
        c.from = Ok(b);
    } else if c.stands() {
        let got = present::start_of(&net, &present::five());
        c.found = got.is_ok();
        c.from = got.map_err(Some);
    }
    c
}

fn wallet_check(a: &Asked, net_of: &dyn Fn(ChainSettings) -> R<Net>) -> WalletCheck {
    let all = wired(a);
    let mut w = WalletCheck { chain: a.chain.chain_id, nodes: all.nodes.len(), coins: a.coins.iter().map(|c| (c.to_ascii_lowercase(), None)).collect(), ..WalletCheck::default() };
    for n in &all.nodes {
        match net_of(ChainSettings { nodes: vec![n.clone()], ..all.clone() }).and_then(|net| Ok(miknah_chain::view::height(&net)?)) {
            Ok(_) => w.reached += 1,
            Err(f) if f.token() == "E_CHAIN_WRONG" => {
                w.reached += 1;
                w.other = w.other.or(serves(&f.detail())).or(Some(0));
            }
            Err(_) => {}
        }
    }
    if w.reached == 0 || w.other.is_some() {
        return w;
    }
    let Ok(net) = net_of(all) else { return w };
    let Ok((head, r)) = miknah_chain::view::height(&net) else { return w };
    w.agreed = !r.single() && net.places() >= miknah_chain::view::ENOUGH;
    w.base_fee = miknah_chain::block::block_by_number(&net, head).ok().map(|(b, _)| b.get("baseFeePerGas").is_some_and(|x| !matches!(x, miknah_literals::json::In::Null)));
    for (at, d) in w.coins.iter_mut() {
        if let Ok((Stands::Yes, got)) = present::token_stands(&net, at, true, head) {
            *d = got;
        }
    }
    w.block_ms = present::block_ms(&net, head).ok().flatten();
    w
}

fn serves(said: &str) -> Option<u64> {
    said.split_once(": chain ").and_then(|(_, n)| n.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok())
}

pub fn kept(chain: u64, k: Kept) -> Fault {
    match k {
        Kept::NotAdded => Fault::named(crate::home::E_CHAIN_NOT_ADDED, chain.to_string()),
        Kept::TestMode => Fault::down("desk", E_TEST_MODE_FIXED, chain.to_string()),
        Kept::Contracts(n) | Kept::Offers(n) => Fault::down("desk", E_CHAIN_KEPT, format!("{} {n}", k.word())),
        k => Fault::down("desk", E_CHAIN_KEPT, k.word()),
    }
}

pub fn unhomed(u: cs::Unhomed) -> Fault {
    match u {
        cs::Unhomed::TestMode => Fault::down("desk", E_TEST_MODE_FIXED, ""),
        cs::Unhomed::NotAdded(c) => Fault::named(crate::home::E_CHAIN_NOT_ADDED, c.to_string()),
        cs::Unhomed::Wallet(c) => Fault::down("desk", E_WALLET_CHAIN, c.to_string()),
    }
}

pub fn said_all(urls: &[String]) -> Out {
    strs(urls.iter().map(|u| miknah_chain::deploy::said(u)))
}

pub fn list_row(home: &Settings, chain: u64, removable: Option<Result<(), Kept>>) -> Out {
    let Some(r) = cs::record(home, chain) else { return Out::Null };
    let c = &r.chain;
    let from = |preset: Option<u64>| if r.preset.is_some() { preset.map_or(Out::Null, Out::N) } else { Out::N(c.from_block) };
    let mut m = vec![
        ("blockMs", r.block_ms().map_or(Out::Null, Out::N)),
        ("can", Out::O(cs::abilities(home, chain).into_iter().map(|(k, why)| (k, Out::B(why.is_none()))).collect())),
        ("chainId", Out::N(chain)),
        ("drawWindowMs", r.block_ms().filter(|_| r.kind() == Kind::Trade).map_or(Out::Null, |ms| Out::N(ms.saturating_mul(miknah_standard::state::SEED_BLOCKS)))),
        ("fromBlock", Out::O(vec![("panel", from(r.preset.and_then(|n| n.panel_first_block.get().copied()))), ("standard", from(r.preset.and_then(|n| n.standard_first_block.get().copied())))])),
        ("home", Out::B(cs::home_record(home).is_some_and(|h| h.chain_id == chain))),
        ("kind", s(r.kind().word())),
        ("logIndexes", said_all(&c.log_indexes)),
        ("name", maybe(c.name.clone().or_else(|| r.preset.map(|n| n.name.to_string())))),
        ("nodes", said_all(&c.nodes)),
        ("rest", said_all(&c.rest)),
    ];
    match removable {
        Some(Ok(())) => m.push(("removable", Out::B(true))),
        Some(Err(k)) => {
            m.extend([("removable", Out::B(false)), ("kept", s(k.word()))]);
            if let Kept::Contracts(n) | Kept::Offers(n) = k {
                m.push(("keptCount", Out::N(n as u64)));
            }
        }
        None => {}
    }
    Out::O(m)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalletCheck {
    pub chain: u64,
    pub nodes: usize,
    pub reached: usize,
    pub other: Option<u64>,
    pub agreed: bool,
    pub base_fee: Option<bool>,
    pub coins: Vec<(String, Option<u8>)>,
    pub block_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalletRow {
    Reach,
    Chain,
    Agree,
    BaseFee,
    Coins,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    Passed,
    Partly,
    Failed,
    Unjudged,
}

impl Judged {
    pub const fn word(self) -> &'static str {
        match self {
            Judged::Passed => "ok",
            Judged::Partly => "warn",
            Judged::Failed => "bad",
            Judged::Unjudged => "todo",
        }
    }
}

impl WalletRow {
    pub const ALL: [WalletRow; 5] = [WalletRow::Reach, WalletRow::Chain, WalletRow::Agree, WalletRow::BaseFee, WalletRow::Coins];

    pub const fn word(self) -> &'static str {
        match self {
            WalletRow::Reach => "reach",
            WalletRow::Chain => "chainId",
            WalletRow::Agree => "agree",
            WalletRow::BaseFee => "baseFee",
            WalletRow::Coins => "decimals",
        }
    }
}

impl WalletCheck {
    pub fn passes(&self, row: WalletRow) -> bool {
        match row {
            WalletRow::Reach => self.reached > 0,
            WalletRow::Chain => self.reached > 0 && self.other.is_none(),
            WalletRow::Agree => self.agreed,
            WalletRow::BaseFee => self.base_fee == Some(true),
            WalletRow::Coins => !self.coins.is_empty() && self.coins.iter().all(|(_, d)| d.is_some()),
        }
    }

    pub fn passed(&self) -> bool {
        WalletRow::ALL.iter().all(|r| self.passes(*r))
    }

    pub fn first_failed(&self) -> Option<WalletRow> {
        [WalletRow::Chain, WalletRow::Reach, WalletRow::Agree, WalletRow::BaseFee, WalletRow::Coins].into_iter().find(|r| match r {
            WalletRow::Chain => self.other.is_some(),
            r => !self.passes(*r),
        })
    }

    pub fn judged(&self, row: WalletRow) -> Judged {
        let at = |r: WalletRow| WalletRow::ALL.iter().position(|x| *x == r);
        match self.first_failed() {
            Some(f) if f == row => Judged::Failed,
            Some(f) if at(row) > at(f) => Judged::Unjudged,
            _ if row == WalletRow::Reach && self.reached < self.nodes => Judged::Partly,
            _ => Judged::Passed,
        }
    }

    pub fn unread_coins(&self) -> Vec<String> {
        self.coins.iter().filter(|(_, d)| d.is_none()).map(|(a, _)| a.clone()).collect()
    }

    pub fn decimals(&self) -> Vec<(String, u8)> {
        self.coins.iter().filter_map(|(a, d)| d.map(|d| (a.clone(), d))).collect()
    }

    pub fn read(v: &In) -> Option<WalletCheck> {
        let whole = |v: &In, k: &str| match v.get(k) {
            Some(In::Int(n)) => u64::try_from(*n).ok(),
            _ => None,
        };
        let coin = |c: &In| Some((c.get("address")?.as_str()?.to_string(), whole(c, "decimals").and_then(|d| u8::try_from(d).ok())));
        Some(WalletCheck {
            chain: whole(v, "chainId")?,
            nodes: usize::try_from(whole(v, "nodes")?).ok()?,
            reached: usize::try_from(whole(v, "reached")?).ok()?,
            other: whole(v, "otherChain"),
            agreed: v.get("agreed") == Some(&In::Bool(true)),
            base_fee: match v.get("baseFee") {
                Some(In::Bool(b)) => Some(*b),
                _ => None,
            },
            coins: v.get("coins")?.as_arr()?.iter().filter_map(coin).collect(),
            block_ms: whole(v, "blockMs"),
        })
    }

    pub fn out(&self) -> Out {
        let rows = WalletRow::ALL.iter().map(|r| Out::O(vec![("judged", Out::S(self.judged(*r).word().to_string())), ("ok", Out::B(self.passes(*r))), ("row", Out::S(r.word().to_string()))])).collect();
        Out::O(vec![
            ("agreed", Out::B(self.agreed)),
            ("baseFee", self.base_fee.map_or(Out::Null, Out::B)),
            ("blockMs", self.block_ms.map_or(Out::Null, Out::N)),
            ("chainId", Out::N(self.chain)),
            ("coins", Out::A(self.coins.iter().map(|(a, d)| Out::O(vec![("address", Out::S(a.clone())), ("decimals", d.map_or(Out::Null, |d| Out::N(u64::from(d))))])).collect())),
            ("nodes", Out::N(self.nodes as u64)),
            ("otherChain", self.other.map_or(Out::Null, Out::N)),
            ("passed", Out::B(self.passed())),
            ("reached", Out::N(self.reached as u64)),
            ("rows", Out::A(rows)),
        ])
    }
}
