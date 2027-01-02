use std::cell::{OnceCell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;

use miknah_chain::deploy::Floors;
use miknah_chain::floor::Floor;
use miknah_chain::nodes::net_of;
use miknah_fundset::ways::{self, Ways};
use miknah_chain::{act, ChainSettings, Home, Net, NetSettings};
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_literals::misuse::Misuse;
use miknah_store::vault::Seat;
use miknah_terms::derive::Party;
use miknah_vault::acts::Desk;
use miknah_vault::session::Session;
use miknah_vault::sign::{Purpose, Signer};
use miknah_vault::store::{self, Store};

use crate::fault::{present, Fault, Rows, R};
use crate::shared::{Flags, CTX_REQUIRED};

pub const E_CHAIN_NOT_ADDED: &str = "E_CHAIN_NOT_ADDED";
pub const E_FUND_UNSET: &str = "E_FUND_UNSET";
pub const E_PAYOUT_UNSET: &str = "E_PAYOUT_UNSET";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Inline,
    File,
    Identity,
    Factory,
}

impl Source {
    pub const fn word(self) -> &'static str {
        match self {
            Source::Inline => "inline",
            Source::File => "file",
            Source::Identity => "identity",
            Source::Factory => "factory",
        }
    }
}

pub struct Ctx {
    pub data: String,
    pub now: u64,
    pub writer: String,
    pub seat: Seat,
    pub party: Party,
    pub asked_chain: Option<u64>,
    pub flags: Flags,
    given: Option<NetSettings>,
    lent: bool,
    session: OnceCell<Session>,
    chain_home: OnceCell<Home>,
    acts: RefCell<Vec<act::Act>>,
    pub sent: RefCell<Vec<crate::send::One>>,
    pub notes: RefCell<Vec<String>>,
    pub received: OnceCell<Vec<(String, miknah_link::payload::Payload)>>,
    pub promised: RefCell<Vec<((u64, String, String, Option<String>), miknah_terms::u256::U256)>>,
    pub strange: RefCell<Vec<(u64, bool)>>,
    pub stood: RefCell<Vec<(u64, u64)>>,
    pub papers: RefCell<Vec<miknah_standard::proposal::Original>>,
    pub stays: RefCell<Option<Net>>,
}

impl Ctx {
    pub fn of(f: &Flags, seat: Seat) -> Result<Ctx, Misuse> {
        let need = |k: &'static str| f.one(k).map(str::to_string).ok_or_else(|| Misuse::missing(k));
        let (data, now) = (need(CTX_REQUIRED[0])?, need(CTX_REQUIRED[1])?);
        let now = now.parse().map_err(|_| Misuse::not_int(CTX_REQUIRED[1], &now))?;
        Ok(Ctx {
            data,
            now,
            writer: f.one("--writer").unwrap_or(crate::verbs_own::PROGRAM).to_string(),
            seat,
            party: crate::seam::party_of(seat),
            asked_chain: f.one("--chain").and_then(|c| c.parse().ok()),
            flags: f.clone(),
            given: None,
            lent: false,
            session: OnceCell::new(),
            chain_home: OnceCell::new(),
            acts: RefCell::new(Vec::new()),
            sent: RefCell::new(Vec::new()),
            notes: RefCell::new(Vec::new()),
            received: OnceCell::new(),
            promised: RefCell::new(Vec::new()),
            strange: RefCell::new(Vec::new()),
            stood: RefCell::new(Vec::new()),
            papers: RefCell::new(Vec::new()),
            stays: RefCell::new(None),
        })
    }

    pub fn bare(f: &Flags) -> R<Ctx> {
        let machine = miknah_os::machine::here().map(|(m, _)| m.display().to_string()).unwrap_or_default();
        let chain = f.int("--chain")?;
        let mut c = Ctx {
            data: machine,
            now: store::now_secs(),
            writer: crate::verbs_own::PROGRAM.to_string(),
            seat: Seat::Serving,
            party: Party::Serving,
            asked_chain: chain,
            flags: f.clone(),
            given: None,
            lent: false,
            session: OnceCell::new(),
            chain_home: OnceCell::new(),
            acts: RefCell::new(Vec::new()),
            sent: RefCell::new(Vec::new()),
            notes: RefCell::new(Vec::new()),
            received: OnceCell::new(),
            promised: RefCell::new(Vec::new()),
            strange: RefCell::new(Vec::new()),
            stood: RefCell::new(Vec::new()),
            papers: RefCell::new(Vec::new()),
            stays: RefCell::new(None),
        };
        c.given = Some(NetSettings { chains: chain.and_then(k7::network_of).map(|n| ChainSettings { chain: n.chain_id, nodes: n.factory.iter().map(|x| x.to_string()).collect(), indexes: Vec::new(), block_ms: None, floors: None }).into_iter().collect(), proxy: None });
        Ok(c)
    }

    pub fn lent(mut self, session: Session) -> Ctx {
        self.lent = true;
        self.session = OnceCell::from(session);
        self
    }

    fn way(&self) -> R<Option<miknah_chain::transport::Choice>> {
        self.flags.one("--proxy").filter(|_| self.lent).map(|p| Ok(miknah_chain::transport::choice_of(p)?)).transpose()
    }

    pub fn is_lent(&self) -> bool {
        self.lent
    }

    pub fn take_route(&self) -> R<()> {
        miknah_chain::nodes::host()?;
        if self.lent {
            return Ok(());
        }
        let mut settings = self.settings()?;
        if let Some(p) = self.flags.one("--proxy") {
            settings.proxy = Some(p.to_string());
        }
        Ok(miknah_chain::nodes::take_route(&settings)?)
    }

    pub fn desk(&self) -> Desk {
        Desk { data: self.data.clone(), seat: self.seat, writer: self.writer.clone(), now: self.now, lent: self.lent }
    }

    pub fn note(&self, line: String) {
        let mut held = self.notes.borrow_mut();
        if !held.contains(&line) {
            held.push(line);
        }
    }

    pub fn txs(&self) -> Out {
        Out::A(self.sent.borrow().iter().map(crate::send::One::row).collect())
    }

    pub fn passcode(&self) -> R<&str> {
        if self.lent {
            return Ok("");
        }
        self.flags.one("--passcode").ok_or_else(|| Fault::down("H2", "E_VAULT_LOCKED", "要 --passcode-file 或 --passcode"))
    }

    pub fn machine(&self) -> R<PathBuf> {
        crate::desk::machine_of(std::path::Path::new(&self.data)).map_err(|e| {
            let (token, detail) = crate::sealed::unread_word(&e);
            Fault::down("A5", "E_STORE_MACHINE", format!("{token} {detail}"))
        })
    }

    pub fn session(&self) -> R<&Session> {
        if let Some(s) = self.session.get() {
            return Ok(s);
        }
        let mut s = Session::locked(&self.data);
        match self.flags.one("--passcode") {
            Some(p) => s.unlock(p)?,
            None if crate::desk::writes_alone(&self.machine()?) => open_session(&mut s, self.now)?,
            None => return Err(self.passcode().err().unwrap_or(Fault::State(String::new()))),
        }
        Ok(self.session.get_or_init(|| s))
    }

    pub fn fork(&self) -> R<Ctx> {
        Ok(Ctx {
            data: self.data.clone(),
            now: self.now,
            writer: self.writer.clone(),
            seat: self.seat,
            party: self.party,
            asked_chain: self.asked_chain,
            flags: self.flags.clone(),
            given: self.given.clone(),
            lent: self.lent,
            session: OnceCell::from(self.session()?.fork()?),
            chain_home: OnceCell::new(),
            acts: RefCell::new(Vec::new()),
            sent: RefCell::new(Vec::new()),
            notes: RefCell::new(Vec::new()),
            received: OnceCell::new(),
            promised: RefCell::new(Vec::new()),
            strange: RefCell::new(Vec::new()),
            stood: RefCell::new(Vec::new()),
            papers: RefCell::new(Vec::new()),
            stays: RefCell::new(None),
        })
    }

    pub fn beside(&self, seat: Seat, key: &str) -> R<Ctx> {
        let flags = self.flags.with("--address", key);
        Ok(Ctx { seat, party: crate::seam::party_of(seat), flags, asked_chain: None, ..self.fork()? })
    }

    pub(crate) fn by_program(&self) -> bool {
        !self.lent && self.flags.one("--passcode").is_none() && self.machine().is_ok_and(|m| crate::desk::writes_alone(&m))
    }

    pub(crate) fn desktop_holds(&self, e: Fault) -> Fault {
        if !self.by_program() || e.token() != "E_STORE_LOCKED" {
            return e;
        }
        Fault::down("desk", E_CREDENTIAL_DESKTOP_HOLDS, "桌面正占着这个数据目录,经凭据的命令写不成;请先退出桌面再写,或在桌面上关掉「经凭据操作」后加 --desktop 经桌面写")
    }

    pub fn read(&self) -> R<Store> {
        self.session()?;
        Ok(store::open_read(&self.data)?)
    }

    pub fn write(&self) -> R<Store> {
        self.session()?;
        Ok(store::open_write(&self.data, &self.writer, self.now)?)
    }

    pub fn writer_here(&self) -> R<()> {
        if let Some(f) = miknah_store::writer::mark_trouble(&self.data) {
            return Err(f.into());
        }
        if !std::path::Path::new(&self.data).is_dir() {
            return Ok(());
        }
        if self.flags.sends() {
            return self.write().map(drop);
        }
        if let Some(m) = miknah_store::writer::other_machine(&self.data)? {
            return Err(miknah_store::fault::Fault::OtherMachine(miknah_store::writer::by_another(&m)).into());
        }
        miknah_store::mirror::gate(&self.data)?;
        match miknah_store::writer::probe(&self.data)? {
            Some(w) => Err(miknah_store::fault::Fault::Locked { holder: String::from_utf8_lossy(&miknah_literals::json::write(&Out::O(vec![("pid", Out::N(u64::from(w.pid))), ("since", Out::N(w.since)), ("writer", Out::S(w.writer))]))).into_owned() }.into()),
            None => Ok(()),
        }
    }

    pub fn who(&self) -> R<String> {
        self.session()?;
        Ok(self.desk().who(self.flags.one("--address")).map(|a| a.to_ascii_lowercase())?)
    }

    pub fn who_on(&self, chain: u64) -> R<String> {
        let who = self.who()?;
        Ok(miknah_vault::accounts::office_on(&self.data, &who, chain)?.to_ascii_lowercase())
    }

    pub fn identity(&self) -> R<miknah_store::settings::Identity> {
        self.session()?;
        crate::company::identity_of(&self.data, &self.who()?)
    }

    pub fn company_at(&self, chain: u64) -> R<Option<String>> {
        if let Some(a) = self.flags.one(crate::company::COMPANY).filter(|_| crate::company::exporting(self)) {
            return Ok(Some(a.to_ascii_lowercase()));
        }
        let t = self.identity()?;
        Ok(t.company_at(chain).filter(|_| t.company_on()).map(str::to_ascii_lowercase))
    }

    pub fn party_on(&self, chain: u64) -> R<String> {
        match self.company_at(chain)? {
            Some(a) => Ok(a),
            None => self.who_on(chain),
        }
    }

    pub fn left_to_the_desktop(&self) -> R<()> {
        if self.lent {
            return Ok(());
        }
        self.session()?;
        let machine = miknah_vault::machine::read()?;
        match miknah_seal::machine::turn(anchor_now(&machine), 1) {
            miknah_seal::machine::Turn::Leave => Err(Fault::down("desk", E_CLI_QUEUE_ONLY, "桌面设为「仅加入队列」;请加 --desktop <数据目录> 交给桌面,在卡片上同意后签发")),
            miknah_seal::machine::Turn::Send | miknah_seal::machine::Turn::Nothing => Ok(()),
        }
    }

    pub fn agrees(&self, chain: u64, digest: &[u8; 32]) -> R<String> {
        crate::stop::signs()?;
        Ok(self.signer(chain, Purpose::Agree)?.agree(digest)?)
    }

    pub fn rehearses(&self, chain: u64, digest: &[u8; 32]) -> R<String> {
        crate::stop::may()?;
        Ok(self.signer(chain, Purpose::Agree)?.agree(digest)?)
    }

    pub fn signer(&self, chain: u64, purpose: Purpose) -> R<Signer> {
        self.left_to_the_desktop()?;
        self.signer_here(chain, purpose)
    }

    pub(crate) fn signer_here(&self, chain: u64, purpose: Purpose) -> R<Signer> {
        Ok(Signer::on(self.session()?, self.seat, &self.who_on(chain)?, purpose, chain)?)
    }

    pub fn ways(&self) -> R<Ways> {
        self.ways_of(self.who()?)
    }

    pub fn ways_on(&self, chain: u64) -> R<Ways> {
        let mut w = self.ways_of(self.who_on(chain)?)?;
        if let Some(co) = self.company_at(chain)? {
            let of = |at: String| ways::Place { at, kept: String::new(), own: false };
            w.fund = of(miknah_standard::company::wallet_of(&co));
            w.payout = w.payout.map(|_| of(miknah_standard::company::ledger_of(&co)));
        }
        Ok(w)
    }

    fn ways_of(&self, who: String) -> R<Ways> {
        self.session()?;
        let kept = ways::read(&self.data, self.seat, &who)?;
        Ok(kept)
    }

    pub fn fund(&self, chain: u64) -> R<String> {
        self.ways_on(chain)?.fund.set().map(str::to_string).ok_or_else(|| Fault::named(E_FUND_UNSET, format!("请先用 {}-fund-set 设置金库", self.seat.word())))
    }

    pub fn payout(&self, chain: u64) -> R<String> {
        let w = self.ways_on(chain)?;
        w.payout.as_ref().and_then(|p| p.set()).map(str::to_string).ok_or_else(|| Fault::named(E_PAYOUT_UNSET, "请先用 serving-payout-set 设置收款地址"))
    }

    pub fn keys(&self) -> R<Vec<String>> {
        let who = self.who()?;
        let mut keys = store::keys_of(&self.data, &who).map_err(Fault::from)?;
        if !keys.iter().any(|k| k.eq_ignore_ascii_case(&who)) {
            keys.push(who);
        }
        Ok(keys.into_iter().map(|k| k.to_ascii_lowercase()).collect())
    }

    pub fn keys_on(&self, chain: u64) -> R<Vec<String>> {
        let mut keys = self.keys()?;
        let given = self.company_at(chain)?;
        for k in given.into_iter().chain(self.identity()?.seen(&self.who()?, chain)) {
            if !keys.iter().any(|x| x.eq_ignore_ascii_case(&k)) {
                keys.push(k.to_ascii_lowercase());
            }
        }
        Ok(keys)
    }

    fn settings(&self) -> R<NetSettings> {
        if let Some(g) = &self.given {
            return Ok(g.clone());
        }
        Ok(store::nets(&self.data, &self.who()?)?)
    }

    pub fn set_on(&self, chain: u64) -> R<Option<ChainSettings>> {
        Ok(self.settings()?.chains.into_iter().find(|c| c.chain == chain))
    }

    pub fn home_chains(&self) -> R<Vec<u64>> {
        Ok(self.settings()?.chains.iter().map(|c| c.chain).collect())
    }

    pub fn chain(&self) -> R<u64> {
        if let Some(c) = self.asked_chain {
            return Ok(c);
        }
        Ok(store::network(&self.data, &self.who()?)?)
    }

    fn typed_nodes(&self) -> R<Option<(Vec<String>, Source)>> {
        let inline = self.flags.many("--endpoint");
        if !inline.is_empty() {
            return Ok(Some((inline, Source::Inline)));
        }
        let Some(path) = self.flags.one("--table") else { return Ok(None) };
        let body = std::fs::read(path).map_err(|e| Fault::Io(format!("{path}: {e}")))?;
        let v = miknah_literals::json::read(&body).map_err(|e| Fault::Arg(format!("节点表读不成 JSON:{e}")))?;
        let rows = v.get("endpoints").and_then(|a| a.as_arr()).ok_or_else(|| Fault::Arg("节点表里要有 endpoints 一列".into()))?;
        let nodes: Option<Vec<String>> = rows.iter().map(|x| x.as_str().map(str::to_string)).collect();
        Ok(Some((nodes.filter(|n| !n.is_empty()).ok_or_else(|| Fault::Arg("节点表的 endpoints 要是一列地址".into()))?, Source::File)))
    }

    pub fn stay_on(&self, net: &Net) {
        *self.stays.borrow_mut() = Some(net.clone());
    }

    pub fn net(&self, chain: u64) -> R<Net> {
        if let Some(net) = self.stays.borrow().as_ref().filter(|n| n.chain() == chain) {
            return Ok(net.clone());
        }
        let mut settings = self.settings()?;
        let typed = self.typed_nodes()?;
        let indexes = self.flags.many("--log-index");
        let here = settings.chains.iter().position(|c| c.chain == chain);
        let named = k7::network_of(chain).is_some();
        match (typed, here) {
            (Some((nodes, _)), at) => {
                let was = at.map(|i| settings.chains.remove(i));
                let floors = was.as_ref().map_or_else(|| (!named).then(Floors::default), |w| w.floors);
                settings.chains.push(ChainSettings { chain, nodes, indexes, block_ms: was.and_then(|w| w.block_ms), floors });
            }
            (None, Some(i)) if !indexes.is_empty() => settings.chains[i].indexes = indexes,
            (None, Some(_)) => {}
            (None, None) => return Err(Fault::named(E_CHAIN_NOT_ADDED, format!("本机没有添过第 {chain} 条链;给 --endpoint 可以只用这一次"))),
        }
        self.wired(settings, chain)
    }

    pub fn net_beside(&self, one: ChainSettings) -> R<Net> {
        let (chain, mut settings) = (one.chain, self.settings()?);
        settings.chains.retain(|c| c.chain != chain);
        settings.chains.push(one);
        self.wired(settings, chain)
    }

    fn wired(&self, mut settings: NetSettings, chain: u64) -> R<Net> {
        if !self.lent {
            if let Some(p) = self.flags.one("--proxy") {
                settings.proxy = Some(p.to_string());
            }
            miknah_chain::nodes::take_route(&settings)?;
        }
        if let Some(path) = self.flags.one("--roots") {
            trust(path)?;
        }
        let net = net_of(&settings, chain)?;
        let opened = act::open(self.chain_home()?, std::slice::from_ref(&net));
        crate::stop::cuts_reads();
        self.acts.borrow_mut().push(opened);
        self.heed_floors(&net)?;
        Ok(net)
    }

    fn heed_floors(&self, net: &Net) -> R<()> {
        if let Some(tx) = self.flags.one("--floor-tx") {
            if miknah_chain::floor::told_tx(net, tx)?.is_none() {
                return Err(Fault::down("A2", "E_CHAIN_UNREAD", format!("没有节点给得出 {tx},读到的可能早于它")));
            }
        }
        if let Some(b) = self.flags.int("--floor-block")? {
            if !miknah_chain::floor::told_block(net, b)? {
                return Err(Fault::down("A2", "E_CHAIN_UNREAD", format!("节点还没有读到第 {b} 块")));
            }
        }
        Ok(())
    }

    pub fn source(&self, chain: u64) -> R<Source> {
        if let Some((_, s)) = self.typed_nodes()? {
            return Ok(s);
        }
        let factory = k7::network_of(chain).is_some_and(|n| self.settings().is_ok_and(|s| s.chains.iter().any(|c| c.chain == chain && c.nodes.iter().map(String::as_str).eq(n.factory.iter().copied()))));
        Ok(if factory { Source::Factory } else { Source::Identity })
    }

    pub fn chain_home(&self) -> R<&Home> {
        if let Some(h) = self.chain_home.get() {
            return Ok(h);
        }
        let machine = self.machine()?;
        let (keeper, floors): (Option<Arc<dyn miknah_chain::settled::Keep>>, Vec<Floor>) = if self.given.is_some() {
            (None, Vec::new())
        } else {
            self.session()?;
            miknah_scan::judged::keep_in(Some(Arc::new(miknah_send::checked::Sealed(machine.clone()))));
            let rows = present(store::read_floors(&self.data, &self.who()?))?.unwrap_or_default().rows;
            (Some(Arc::new(miknah_send::checked::Logs(miknah_send::checked::Sealed(machine.clone())))), rows.into_iter().map(|r| Floor { chain: r.chain, block: r.block, at: r.at }).collect())
        };
        let home = Home::new(machine, keeper, floors).reading(&self.settings()?).by(self.way()?);
        Ok(self.chain_home.get_or_init(|| home))
    }

    pub fn keep_floors(&self) -> R<()> {
        let Some(h) = self.chain_home.get() else { return Ok(()) };
        let who = self.who()?;
        store::change_floors(&self.data, &who, |f| {
            for x in h.floors() {
                f.put(miknah_store::floor::Row { chain: x.chain, block: x.block, node: String::new(), at: x.at });
            }
            Ok(())
        })?;
        Ok(())
    }

    pub fn nodes_said(&self, net: &Net) -> R<Rows> {
        Ok(vec![("endpointCount", Out::N(net.nodes().len() as u64)), ("endpointSource", Out::S(self.source(net.chain())?.word().to_string()))])
    }

    pub fn decimals(&self, chain: u64, token: &str) -> R<u8> {
        let rows = miknah_vault::tokens::list(&self.data);
        if let Some(d) = miknah_vault::tokens::decimals_of(&rows, chain, token, None).or_else(|| crate::book::learned(chain, token)) {
            return Ok(d);
        }
        let net = self.net(chain)?;
        let (at, _) = miknah_chain::view::height(&net)?;
        let (raw, _) = miknah_chain::view::call(&net, token, "0x313ce567", at)?;
        let digits = raw.trim_start_matches("0x");
        u8::from_str_radix(digits.get(digits.len().saturating_sub(2)..).unwrap_or_default(), 16)
            .ok()
            .filter(|d| *d <= 77 && digits.len() == 64 && digits[..62].bytes().all(|b| b == b'0'))
            .inspect(|d| crate::book::learn(chain, token, *d))
            .ok_or_else(|| Fault::named("E_TOKEN_DECIMALS", format!("读不出 {token} 的小数位数,请用 --amount 给最小单位")))
    }
}

pub fn anchor_live(m: &miknah_vault::machine::Machine) -> bool {
    m.cli_path() == miknah_vault::machine::CliPath::Desktop
}

pub fn anchor_now(m: &miknah_vault::machine::Machine) -> miknah_seal::machine::CliAnchor {
    if anchor_live(m) { m.cli_anchor } else { miknah_seal::machine::CliAnchor::Send }
}

pub const E_CREDENTIAL_DESKTOP_HOLDS: &str = "E_CREDENTIAL_DESKTOP_HOLDS";

pub const E_CLI_QUEUE_ONLY: &str = "E_CLI_QUEUE_ONLY";

pub fn open_session(s: &mut Session, now: u64) -> R<()> {
    let refused = |t: miknah_seal::Trouble| crate::named::credential(&t).unwrap_or_else(|| Fault::from(miknah_vault::fault::Fault::from(t)));
    let u = crate::sealed::unlocked(now, std::path::Path::new(s.data())).map_err(refused)?;
    if u.account != miknah_vault::places::key_account() {
        let at = crate::desk::machine_of(std::path::Path::new(s.data())).unwrap_or_default();
        return Err(refused(miknah_seal::Trouble::new(miknah_seal::Code::CredentialShape, miknah_seal::credential::path(&at, &u.account).display().to_string())));
    }
    Ok(s.opened()?)
}

pub fn store_refused(f: &miknah_store::fault::Fault) -> crate::out::Answer {
    crate::verbwire::answer_of(&crate::answer::refuse(&Fault::from(f.clone())))
}

pub fn this_machines(home: &std::path::Path, machine: &std::path::Path) -> Result<(), miknah_store::fault::Fault> {
    use miknah_store::fault::Fault;
    miknah_store::writer::machine_at(Some(machine.to_path_buf()));
    let data = home.display().to_string();
    if let Some(f) = miknah_store::writer::mark_trouble(&data) {
        return Err(Fault::OtherMachine(format!("写者标读不懂:{};标原样留着,请回原来写它的那台机器写", f.detail())));
    }
    match miknah_store::writer::other_machine(&data)? {
        Some(m) => Err(Fault::OtherMachine(miknah_store::writer::by_another(&m))),
        None => Ok(()),
    }
}

fn trust(path: &str) -> R<()> {
    let bad = || Fault::Arg("--roots 要是一张 PEM 证书".into());
    let text = std::fs::read_to_string(path).map_err(|e| Fault::Io(format!("{path}: {e}")))?;
    let body = text.split("-----BEGIN CERTIFICATE-----").nth(1).and_then(|t| t.split("-----END CERTIFICATE-----").next()).ok_or_else(bad)?;
    let mut der = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in body.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(bad()),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            der.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    if der.is_empty() {
        return Err(bad());
    }
    Ok(miknah_chain::nodes::trust(&der)?)
}
