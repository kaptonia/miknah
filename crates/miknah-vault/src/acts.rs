use miknah_literals::json::Out;
use miknah_store::vault::Seat;

use crate::accounts::{self, Words};
use crate::onboard::{self, Births, Landing};
use crate::paper::Paper;
pub use crate::restore::Dest;
use crate::session::Session;
use crate::sign::{Purpose, Signer};
use crate::store;
use crate::vault;
use crate::vfault::{Fault, R};

pub type Rows = Vec<(&'static str, Out)>;

#[derive(Clone, Debug)]
pub struct Desk {
    pub data: String,
    pub seat: Seat,
    pub writer: String,
    pub now: u64,
    pub lent: bool,
}

fn s(x: impl Into<String>) -> Out {
    Out::S(x.into())
}

fn n(x: usize) -> Out {
    Out::N(x as u64)
}

pub struct Asked<'a> {
    pub label: Option<&'a str>,
    pub chain: Option<u64>,
    pub testing: Option<bool>,
}

const NEW_KEY: &str = "新钥";
const IMPORTED: &str = "导入的钥";
const MAIN: &str = "主钥";
const NEW_MAIN: &str = "新主钥";

const FORGOTTEN: (&str, &str) = (
    "夹里的文件没有动。往后的整机备份不含它;换过主身份之后,里面的内容就解不开了",
    "The files in the folder were not touched. Later backups of the machine leave it out, and once the primary identity changes its contents can no longer be opened",
);

impl Desk {
    fn open(&self, passcode: &str) -> R<Session> {
        if self.lent {
            return Session::borrowed(&self.data);
        }
        let mut o = Session::locked(&self.data);
        o.unlock(passcode)?;
        Ok(o)
    }

    fn write(&self) -> R<store::Store> {
        if !vault::exists(&self.data) {
            return Err(crate::fault::Fault::known(crate::fault::Known::KeyboxMissing, String::new()).into());
        }
        Ok(store::open_write(&self.data, &self.writer, self.now)?)
    }

    fn wrong(&self) -> R<Out> {
        Ok(Out::N(u64::from(vault::wrong_count(&self.data)?)))
    }

    fn landing(&self, a: &Asked<'_>) -> R<Landing> {
        let was = accounts::active(&self.data, self.seat)?;
        onboard::landing_of(&self.data, was.as_deref(), a.chain, a.testing).map_err(onboard::unlanded)
    }

    fn landed(&self, st: &store::Store, address: &str, l: Landing) -> Rows {
        let (Births { own, others }, then) = onboard::land_key(st, &self.data, address, l, self.now);
        let mut trouble: Vec<String> = others.into_iter().filter_map(R::err).chain(then.err()).map(|e| said_of(&e)).collect();
        let mut rows = match own {
            Ok(b) => vec![("endpoints", n(b.endpoints)), ("endpointsFrom", s(b.from))],
            Err(e) => {
                trouble.insert(0, said_of(&e));
                vec![("endpoints", n(0)), ("endpointsFrom", s(onboard::FROM_UNSET))]
            }
        };
        rows.extend(said(trouble));
        rows
    }

    pub fn init(&self, words: Option<Words<'_>>, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        if vault::exists(&self.data) {
            return self.init_seat(words, a, passcode);
        }
        let words = words.ok_or_else(|| Fault::Mnemonic("没有给助记词,也没有说新生的写进哪一份文件".into()))?;
        let (landed, file) = onboard::first(&self.data, onboard::First { seat: self.seat, label: a.label.unwrap_or(MAIN), words, passcode, chain: a.chain, testing: a.testing == Some(true) }, self.now)?;
        let mut rows = vec![("address", s(landed.address)), ("identities", n(landed.identities)), ("seat", s(self.seat.word()))];
        if let Some((p, ms)) = landed.sealed_at {
            rows.extend([("kdfLogN", Out::N(p.log_n.into())), ("kdfMs", Out::N(ms))]);
        }
        rows.extend(file.map(|f| ("file", s(f))));
        Ok(rows)
    }

    fn init_seat(&self, words: Option<Words<'_>>, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let v = open.vault()?;
        let one = accounts::primary_of(&v, self.seat).ok_or_else(|| Fault::NoIdentity(self.seat.word().to_string()))?.clone();
        let exists = || Fault::Exists(format!("{} 里已经有一本密钥库了,这一席用它主身份的钥", self.data));
        match words {
            None => {}
            Some(Words::Given(p)) if crate::identity::from_words(p)?.address(vault::role_of(self.seat)).is_some_and(|x| x.hex().eq_ignore_ascii_case(&one.address)) => {}
            Some(_) => return Err(exists()),
        }
        if a.chain.is_some() || a.testing.is_some() {
            self.landing(a)?;
        }
        if onboard::seat_ready(&self.data, self.seat)? {
            return Err(exists());
        }
        let l = self.landing(a)?;
        onboard::seat(&self.data, self.seat, &one.address, l.ground, self.now)?;
        if a.chain.is_some() || a.testing.is_some() {
            onboard::found_row(&self.data, &one.address, l.ground, l.testing, l.custom)?;
        }
        Ok(vec![("address", s(one.address)), ("identities", n(v.identities.len())), ("seat", s(self.seat.word()))])
    }

    pub fn import(&self, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let st = self.write()?;
        let open = self.open(passcode)?;
        let l = self.landing(a)?;
        let address = crate::add::made(&open, self.seat, a.label.unwrap_or(NEW_KEY), a.label.is_some())?;
        let mut rows = self.landed(&st, &address, l);
        rows.extend([("address", s(address)), ("identities", n(open.vault()?.identities.len())), ("kind", s(miknah_store::vault::IdentityKind::Words.word()))]);
        Ok(rows)
    }

    pub fn import_words(&self, phrase: &str, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let st = self.write()?;
        let open = self.open(passcode)?;
        let l = self.landing(a)?;
        let label = a.label.unwrap_or(IMPORTED);
        let address = accounts::import_words_as(&open, self.seat, label, a.label.is_some(), phrase, self.now)?;
        let mut rows = self.landed(&st, &address, l);
        rows.extend([("address", s(address)), ("kind", s(miknah_store::vault::IdentityKind::Words.word())), ("label", s(label))]);
        Ok(rows)
    }

    pub fn new_key(&self, out: &Paper, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let st = self.write()?;
        let open = self.open(passcode)?;
        let l = self.landing(a)?;
        let label = a.label.unwrap_or(NEW_KEY);
        let made = accounts::new_words_as(&open, self.seat, label, a.label.is_some(), out, self.now)?;
        let mut rows = self.landed(&st, &made.address, l);
        rows.extend([("address", s(made.address)), ("file", s(made.file)), ("label", s(label)), ("seat", s(self.seat.word()))]);
        Ok(rows)
    }

    pub fn derive(&self, address: Option<&str>, role: Option<&str>, passcode: &str) -> R<Rows> {
        let open = self.open(passcode)?;
        let who = self.who(address)?;
        let role = role.unwrap_or(self.seat.word());
        let (path, at) = crate::add::derive_role(&open, &who, role, 0)?;
        Ok(vec![("address", s(at)), ("path", s(path)), ("role", s(role))])
    }

    pub fn who(&self, address: Option<&str>) -> R<String> {
        match address {
            Some(a) => Ok(accounts::find(&vault::read(&self.data)?, a)?.address.clone()),
            None => accounts::who(&self.data, self.seat),
        }
    }

    pub fn door(&self) -> R<Rows> {
        let (door, wrong) = vault::gate(&self.data)?;
        Ok(vec![("door", s(door)), ("open", Out::B(door == crate::seam::GATE_OPEN)), ("wrongCount", Out::N(u64::from(wrong)))])
    }

    pub fn lock(&self) -> R<Rows> {
        vault::lock_now();
        self.door()
    }

    pub fn unlock(&self, passcode: &str) -> R<Rows> {
        let _open = self.open(passcode)?;
        let mut rows = self.door()?;
        rows.push(("opened", Out::B(true)));
        Ok(rows)
    }

    pub fn passcode(&self, now: &str, next: &str, again: &str) -> R<Rows> {
        let _st = self.write()?;
        vault::passcode(&self.data, now, next, again)?;
        Ok(vec![("changed", Out::B(true)), ("wrongCount", self.wrong()?)])
    }

    pub fn recover(&self, phrase: &str, next: &str, again: &str) -> R<Rows> {
        let _st = self.write()?;
        vault::recover(&self.data, phrase, next, again)?;
        Ok(vec![("recovered", Out::B(true)), ("wrongCount", self.wrong()?)])
    }

    pub fn list(&self, passcode: Option<&str>) -> R<Rows> {
        let open = passcode.map(|p| self.open(p)).transpose()?;
        let (door, wrong) = vault::gate(&self.data)?;
        let mut rows = vec![("count", n(vault::count(&self.data)?)), ("locked", Out::B(door != crate::seam::GATE_OPEN)), ("wrongCount", Out::N(u64::from(wrong)))];
        if let Some(o) = &open {
            let v = o.vault()?;
            let each = |i: &vault::Identity| Out::O(vec![("address", s(&i.address)), ("kind", s(i.kind.word())), ("label", s(&i.label)), ("primary", Out::B(i.primary)), ("seat", s(i.seat.word()))]);
            rows.push(("identities", Out::A(v.identities.iter().map(each).collect())));
        }
        Ok(rows)
    }

    pub fn accounts(&self, passcode: &str) -> R<Rows> {
        let open = self.open(passcode)?;
        let now = accounts::active(&self.data, self.seat)?;
        Ok(vec![("accounts", Out::A(accounts::rows(&open.vault()?, self.seat, now.as_deref()))), ("current", s(now.unwrap_or_default())), ("seat", s(self.seat.word()))])
    }

    pub fn backup(&self, address: Option<&str>, to: Dest<'_>, file_passcode: &str, again: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let who = self.who(address)?;
        let file = crate::restore::export_at(&open, passcode, &who, file_passcode, again, to)?;
        let bytes = std::fs::metadata(&file).map_or(0, |m| m.len());
        Ok(vec![("address", s(who)), ("bytes", Out::N(bytes)), ("file", s(file)), ("landed", Out::B(true))])
    }

    pub fn phrase(&self, address: Option<&str>, out: &Paper, passcode: &str) -> R<Rows> {
        let open = self.open(passcode)?;
        let who = self.who(address)?;
        let file = crate::restore::phrase_to(&open, passcode, &who, out)?;
        Ok(vec![("address", s(who)), ("file", s(file)), ("words", n(crate::seam::WORDS))])
    }

    pub fn rebuild(&self, bytes: &[u8], file_passcode: &str, next: &str, again: &str) -> R<Rows> {
        let _st = self.write()?;
        let (address, lost) = crate::restore::rebuild(&self.data, bytes, file_passcode, next, again, self.seat, MAIN, self.now)?;
        let nodes = self.open(next).and_then(|_open| Ok(store::endpoints(&self.data, &address, store::network(&self.data, &address)?)?.len()));
        let mut rows = vec![("address", s(address)), ("endpoints", n(*nodes.as_ref().unwrap_or(&0))), ("endpointsFrom", s(if nodes.is_ok() { onboard::FROM_KEPT } else { onboard::FROM_UNSET })), ("otherKeysCounted", Out::B(lost.is_some())), ("otherKeysLost", n(lost.unwrap_or(0))), ("primary", Out::B(true))];
        rows.extend(said(nodes.err().map(|e| said_of(&e)).into_iter().collect()));
        Ok(rows)
    }

    pub fn remove(&self, address: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let next = accounts::remove(&open, address)?;
        Ok(vec![("current", s(next.unwrap_or_default())), ("homeKept", Out::B(true)), ("removed", s(address))])
    }

    pub fn primary(&self, address: Option<&str>, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let mut open = self.open(passcode)?;
        let who = self.who(address)?;
        let mut rows = vec![("address", s(crate::rooms::told(accounts::primary_to(&mut open, &who, passcode))?)), ("primary", Out::B(true))];
        rows.extend(kept_rows());
        Ok(rows)
    }

    pub fn reset(&self, words: Words<'_>, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let st = self.write()?;
        let mut open = self.open(passcode)?;
        let l = self.landing(a)?;
        let (address, file, trouble) = crate::rooms::told(accounts::new_primary(&mut open, self.seat, a.label.unwrap_or(NEW_MAIN), a.label.is_some(), words, passcode, self.now))?;
        let mut rows = self.landed(&st, &address, l);
        if !trouble.is_empty() && !rows.iter().any(|(k, _)| *k == "trouble") {
            rows.extend(said(trouble));
        }
        rows.extend([("address", s(address)), ("identities", n(open.vault()?.identities.len()))]);
        rows.extend(file.map(|f| ("file", s(f))));
        rows.extend(kept_rows());
        Ok(rows)
    }

    pub fn restore(&self) -> R<Rows> {
        Err(crate::add::outside_key())
    }

    pub fn switch(&self, address: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let _open = self.open(passcode)?;
        let now = accounts::switch(&self.data, self.seat, address)?;
        let home = crate::records::home_recorded(&now)?.map(|p| p.display().to_string()).unwrap_or_default();
        Ok(vec![("current", s(now)), ("home", s(home)), ("seat", s(self.seat.word()))])
    }

    pub fn rename(&self, address: Option<&str>, label: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let who = self.who(address)?;
        accounts::rename(&open, &who, label)?;
        Ok(vec![("address", s(who)), ("label", s(label.trim()))])
    }

    pub fn export(&self, to: Dest<'_>, file_password: &str, again: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let got = crate::rooms::told(crate::whole::export_at(&open, to, file_password, again, self.now))?;
        Ok(vec![("count", n(got.summary.records)), ("file", s(got.path.display().to_string()))])
    }

    pub fn bring_back(&self, file: &str, file_password: &str, passcode: &str) -> R<Rows> {
        use crate::whole::Was;
        let (got, was) = crate::whole::bring_back(&self.data, file, file_password, passcode, self.now)?;
        let say = |(zh, en): (&str, &str)| s(if miknah_literals::misuse::lang() == miknah_literals::misuse::Lang::Zh { zh } else { en });
        let mut after: Vec<Out> = crate::whole::restored_says().into_iter().map(say).collect();
        let mut rows = vec![("count", n(got.summary.records)), ("file", s(file))];
        match was {
            Was::Nothing => {}
            Was::Unopened => {
                after.push(say(crate::whole::UNOPENED));
                rows.push(("unopened", Out::B(true)));
            }
            Was::Kept { at, missing } => {
                let row = |i: vault::Identity| Out::O(vec![("address", s(i.address)), ("label", s(i.label)), ("seat", s(i.seat.word()))]);
                rows.extend(missing.map(|m| ("missing", Out::A(m.into_iter().map(row).collect()))));
                rows.push(("savedFirst", s(at.display().to_string())));
            }
        }
        rows.push(("after", Out::A(after)));
        Ok(rows)
    }

    pub fn seat_set(&self, address: Option<&str>, a: &Asked<'_>, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let _open = self.open(passcode)?;
        let who = self.who(address)?;
        let l = self.landing(a)?;
        let b = onboard::seat(&self.data, self.seat, &who, l.ground, self.now)?;
        Ok(vec![("address", s(who)), ("endpointCount", n(b.endpoints)), ("seat", s(self.seat.word()))])
    }

    pub fn stand(&self) -> R<Rows> {
        let mut rows = miknah_store::mirror::stand(&self.data)?.rows();
        rows.push(("data", s(&self.data)));
        rows.sort_by_key(|(k, _)| *k);
        Ok(rows)
    }

    pub fn measure(&self, address: Option<&str>, passcode: &str) -> R<Rows> {
        let open = self.open(passcode)?;
        let m = crate::rooms::told(crate::rooms::measure(&open, &self.who(address)?))?;
        let mut rows = vec![("bytes", Out::N(m.bytes)), ("items", Out::N(m.items)), ("records", Out::N(m.records))];
        rows.extend(kept_rows());
        Ok(rows)
    }

    pub fn change_home(&self, address: Option<&str>, to: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let c = crate::rooms::change(&open, &self.who(address)?, to)?;
        let mut rows = vec![("fresh", Out::B(c.fresh)), ("home", s(c.home.display().to_string())), ("mode", s(c.mode.as_str()))];
        rows.extend(kept_rows());
        Ok(rows)
    }

    pub fn forget_home(&self, at: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let at = crate::rooms::forget(&open, at)?;
        let (zh, en) = FORGOTTEN;
        let after = if miknah_literals::misuse::lang() == miknah_literals::misuse::Lang::Zh { zh } else { en };
        let mut rows = vec![("after", Out::A(vec![s(after)])), ("forgotten", s(at.display().to_string()))];
        rows.extend(kept_rows());
        Ok(rows)
    }

    pub fn move_home(&self, address: Option<&str>, to: &str, passcode: &str) -> R<Rows> {
        let _st = self.write()?;
        let open = self.open(passcode)?;
        let at = crate::rooms::migrate(&open, &self.who(address)?, to)?;
        Ok(vec![("home", s(at.display().to_string())), ("moved", Out::B(true))])
    }

    pub fn consent(&self, address: Option<&str>, identity: &str, passcode: &str) -> R<Rows> {
        let open = self.open(passcode)?;
        let c = Signer::of(&open, self.seat, &self.who(address)?, Purpose::Consent)?.consent(identity)?;
        Ok(vec![("consent", s(c.text())), ("identity", s(crate::key::Address(c.root).hex())), ("role", s(c.role))])
    }
}

fn kept_rows() -> Rows {
    let kept = crate::rooms::kept().unwrap_or_else(|e| {
        crate::local::note_trouble(e.into());
        Vec::new()
    });
    if kept.is_empty() { Vec::new() } else { vec![("kept", Out::A(kept.into_iter().map(Out::S).collect()))] }
}

pub fn said_of(e: &Fault) -> String {
    format!("{} {}", e.name(), e.detail())
}

fn said(trouble: Vec<String>) -> Rows {
    if trouble.is_empty() { Vec::new() } else { vec![("trouble", Out::A(trouble.into_iter().map(Out::S).collect()))] }
}
