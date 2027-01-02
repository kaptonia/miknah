use miknah_casepost::host::{Keys, Said, Shelf, Store};
use miknah_casepost::observe::Seen;
use miknah_store::fault::Fault;
use miknah_store::record::Kind;
use miknah_vault::kept;
use miknah_vault::session::Session;
use miknah_vault::sign::Signer;
use miknah_vault::store;

const fn kind(shelf: Shelf) -> Kind {
    match shelf {
        Shelf::Post => Kind::CasePost,
        Shelf::Outbox => Kind::EvidenceOutbox,
    }
}

fn said(e: Fault) -> Said {
    (e.name().to_string(), e.detail())
}

fn or_none<T>(got: Result<T, Fault>) -> Result<Option<T>, Said> {
    match got {
        Ok(x) => Ok(Some(x)),
        Err(Fault::Missing(_)) => Ok(None),
        Err(e) => Err(said(e)),
    }
}

pub struct Kept<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub now: u64,
}

impl Store for Kept<'_> {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        let got = or_none(store::open_read(self.data).map_err(said)?.get(owner, kind(shelf).home(), name))?;
        Ok(got.filter(|r| r.kind == kind(shelf)).map(|r| r.fields))
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        or_none(store::open_read(self.data).map_err(said)?.part(owner, kind(shelf).home(), name, part))
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let s = store::open_write(self.data, self.writer, self.now).map_err(said)?;
        s.put(owner, kind(shelf), name, fields, parts, self.now).map(drop).map_err(said)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        let rows = or_none(store::open_read(self.data).map_err(said)?.list(owner, kind(shelf).home()))?.unwrap_or_default();
        Ok(rows.into_iter().filter(|r| r.kind == kind(shelf)).map(|r| r.id).collect())
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        store::open_write(self.data, self.writer, self.now).map_err(said)?.delete(owner, kind(shelf), name).map_err(said)
    }
}

pub struct Keyed<'a>(pub Option<&'a Session>);

impl Keyed<'_> {
    fn open(&self) -> Result<&Session, Said> {
        self.0.ok_or_else(|| ("E_VAULT_LOCKED".to_string(), String::new()))
    }
}

fn unsigned(e: miknah_vault::vfault::Fault) -> Said {
    (e.name().to_string(), e.detail())
}

impl Keys for Keyed<'_> {
    fn address(&self, owner: &str) -> Result<String, Said> {
        Ok(owner.to_ascii_lowercase())
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        kept::expanded(self.open()?, owner, info).map_err(unsigned)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        Signer::post(self.open()?, owner).and_then(|s| s.text(text)).map_err(unsigned)
    }
}

fn place(url: &str) -> String {
    let low = url.trim().to_ascii_lowercase();
    let Some((scheme, rest)) = low.split_once("://") else { return low };
    let (at, path) = rest.split_once('/').map_or((rest, String::new()), |(a, p)| (a, format!("/{p}")));
    let ported = at.rsplit_once(':').is_some_and(|(_, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let port = if matches!(scheme, "wss" | "https") { ":443" } else { ":80" };
    format!("{scheme}://{at}{}{}", if ported { "" } else { port }, if path.is_empty() { "/" } else { &path })
}

fn asked(s: &Seen) -> Vec<(String, miknah::json::Value)> {
    use miknah::json::Value::Str;
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(s.started_ms);
    let mut row = miknah::asks::row(at, &place(&s.url), "station", s.act, std::time::Duration::from_millis(s.took_ms), s.outcome);
    row.push(("role".into(), Str(s.role.word().to_string())));
    row.extend(s.refusal.map(|r| ("refusal".to_string(), Str(r.to_string()))));
    row
}

pub fn table() -> miknah_casepost::table::Stations {
    static SET: std::sync::Once = std::sync::Once::new();
    SET.call_once(|| {
        if let Some(t) = miknah_literals::constants::post_stations().and_then(|v| miknah_casepost::table::read_override(&v)) {
            miknah_casepost::table::set_stations(Some(t));
        }
        if miknah::asks::on() {
            miknah_casepost::observe::set(Some(std::sync::Arc::new(|s: &Seen| miknah::asks::put(asked(s)))));
        }
    });
    miknah_casepost::table::stations()
}

#[cfg(test)]
mod tests {
    use miknah_casepost::letter::Case;
    use miknah_casepost::member::{Reading, SeatRead, SEATED};
    use miknah_casepost::post::role_word;

    const SERVING: &str = "0x00000000000000000000000000000000000000a1";
    const PAYING: &str = "0x00000000000000000000000000000000000000b1";
    const JUDGE: &str = "0x00000000000000000000000000000000000000d1";

    #[test]
    fn a_station_is_named_in_the_record_of_questions_as_a_node_is() {
        assert_eq!(["wss://Nos.lol", "ws://127.0.0.1:81/x", "https://f.example/up"].map(super::place), ["wss://nos.lol:443/", "ws://127.0.0.1:81/x", "https://f.example:443/up"], "victim: one matching the record of two products by where each asked");
    }

    #[test]
    fn the_members_go_by_the_words_the_contract_answers_for_its_parties() {
        let case = Case::new(1, "0x00000000000000000000000000000000000000aa", "0x1").expect("a case");
        let r = Reading { case, roles: miknah_literals::literals::PARTY_ROLES.into(), parties: vec![SERVING.into(), PAYING.into()], seats: vec![SeatRead { judge: JUDGE.into(), state: SEATED, accepted: 0 }], current: Vec::new() };
        let m = r.members().expect("two parties and a judge");
        assert_eq!([SERVING, PAYING, JUDGE].map(|a| role_word(&m, a)), ["serving", "paying", "judge"], "victim: a provider whose letters are shown as the buyer's");
    }
}
