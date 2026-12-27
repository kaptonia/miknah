use miknah_addrbook::{Entry, Hit, Related};
use miknah_cli::labels;
use miknah_contracts::near;

use crate::house::desk::Site;
use crate::house::landed::Landed;
use crate::house::parts::Said;
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub me: String,
    pub entries: Option<Result<Vec<Entry>, (String, String)>>,
    pub related: Vec<Related>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Add,
    Edit(String),
    Readdress(String),
    Delete(String),
    Party(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub mode: Mode,
    pub label: String,
    pub to: String,
}

impl Form {
    pub fn of(mode: Mode, label: &str) -> Form {
        Form { mode, label: label.to_string(), to: String::new() }
    }
}

impl Book {
    pub fn list(&self) -> &[Entry] {
        match &self.entries {
            Some(Ok(e)) => e,
            _ => &[],
        }
    }

    pub fn hits(&self, q: &str) -> Vec<Hit> {
        miknah_addrbook::search(self.list(), &self.related, q).into_iter().map(|h| self.beside(h)).collect()
    }

    fn beside(&self, h: Hit) -> Hit {
        if !h.orders.is_empty() {
            return h;
        }
        let orders = self.related.iter().filter(|r| miknah_addrbook::same(&r.address, &h.entry.address)).cloned().collect();
        Hit { orders, ..h }
    }

    pub fn met(&self, q: &str) -> Vec<Hit> {
        near::unlabelled(self.list(), &self.related, q)
    }

    pub fn near(&self, address: &str) -> Option<(&str, &str)> {
        near::near(self.list(), &self.related, address)
    }

    pub fn label(&self, address: &str) -> Option<&str> {
        miknah_addrbook::named(self.list(), address).map(|e| e.label.as_str())
    }
}

impl Shell {
    pub(crate) fn name_of(&self, address: &str) -> String {
        let known = self.desk.held.book.as_ref().and_then(|b| b.label(address));
        known.map_or_else(|| miknah_contracts::table::short(address), str::to_string)
    }

    pub(crate) fn book_read(&mut self) -> bool {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        self.house_spawn(Kind::Addrbook, Site::Page, false, move || {
            let told = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let entries = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| labels::entries(&c).map_err(told)).map_err(|s| (s.name, s.detail));
            Landed::Book(Box::new(Book { me, entries: Some(entries), ..Book::default() }))
        })
    }

    pub(crate) fn book_meets(&mut self) {
        let met = self.deals().table.as_ref().and_then(|t| t.as_ref().ok()).map(|t| labels::met(t));
        if let (Some(met), Some(b)) = (met, &mut self.desk.held.book) {
            b.related = met;
        }
    }

    pub(crate) fn book_forget(&mut self) {
        self.desk.held.book = None;
        self.desk.book_form = None;
        self.desk.book_bad = None;
        self.desk.book_q.clear();
    }
}

pub(crate) fn landed(sh: &mut Shell, b: Book) {
    if b.me.eq_ignore_ascii_case(&sh.desk.addr) {
        sh.desk.held.book = Some(b);
        sh.book_meets();
        if sh.deals().table.is_none() {
            sh.contracts_read();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_follows_its_address_and_an_address_with_none_is_said_short() {
        let a = "0x2222222222222222222222222222222222222222";
        let r = Related { address: a.into(), chain: 8453, instance: "0x1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9f3c".into(), number: "Base · 0x1a2b…9f3c".into() };
        let b = Book { me: "0xme".into(), entries: Some(Ok(vec![Entry { address: a.into(), label: "小吴".into() }])), related: vec![r.clone()] };
        assert_eq!((b.label(&a.to_uppercase().replacen("0X", "0x", 1)), b.met("").len(), b.hits("")[0].orders.len()), (Some("小吴"), 0, 1));
        let none = Book { related: vec![r], entries: Some(Ok(Vec::new())), ..Book::default() };
        assert_eq!((none.label(a), none.met("").len()), (None, 1), "victim: one who looks for whom he contracted with and is told there is nobody");
    }
}
