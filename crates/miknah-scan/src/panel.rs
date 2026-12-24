use miknah_chain::logs::engaged_under;
use miknah_chain::seam::Upto;
use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_roster::book::{Engaged, PanelBook, PanelRecord};
use miknah_standard::abi::Val;
use miknah_standard::chain::{number, returned, Asked};
use miknah_standard::order::{address, b32_of, hex_of, who};
use miknah_standard::sol::{self, src_abi as at, Fun};
use miknah_standard::{call, event};

use crate::fault::{Fault, R};
use crate::log::Log;

pub struct OnBook<'a> {
    pub net: &'a Net,
    pub at: u64,
}

impl OnBook<'_> {
    fn ask(&self, f: &Fun, vals: &[Val]) -> R<Vec<u8>> {
        Ok(Asked { net: self.net, at: self.at }.one(k7::PANEL, call::view(f, vals)?)?)
    }

    fn records(&self, root: &str, terms_hash: &str) -> R<u64> {
        let n = number(&sol::BOOK_COUNT, &self.ask(&sol::BOOK_COUNT, &[address("行会的根", root)?, Val::B32(b32_of("名册的主题", terms_hash)?)])?)?;
        n.to_dec().parse().map_err(|_| Fault::Form("名册簿的条数超出范围".into()))
    }

    fn record(&self, root: &str, terms_hash: &str, index: u64) -> R<PanelRecord> {
        let v = returned(&sol::BOOK_PANEL_AT, &self.ask(&sol::BOOK_PANEL_AT, &[address("行会的根", root)?, Val::B32(b32_of("名册的主题", terms_hash)?), Val::u64(index)])?)?;
        Ok(PanelRecord {
            index,
            panel_hash: hex_of(&v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_PANEL_HASH].word()?),
            roster_hash: hex_of(&v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_ROSTER_HASH].word()?),
            expires: v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_EXPIRES].small()?,
            recorded: v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_RECORDED].small()?,
            router: who(&v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_ROUTER])?,
            router_hash: hex_of(&v[at::MIKNAH_PANEL_BOOK_PANEL_AT_COL_ROUTER_HASH].word()?),
        })
    }

    pub fn panels(&self, root: &str, terms_hash: &str) -> R<Vec<Engaged>> {
        let (rows, _) = engaged_under(self.net, root, Upto::Block(self.at))?;
        let mut out = Vec::new();
        for row in &rows {
            let l = Log::read(row)?;
            let e = event::decode(&l.topics, &l.data)?;
            if !l.address.eq_ignore_ascii_case(k7::PANEL) || !hex_of(&e.at(1)?.word()?).eq_ignore_ascii_case(terms_hash) {
                continue;
            }
            out.push(Engaged {
                index: e.at(2)?.small()?,
                members: e.at(4)?.items()?.iter().map(who).collect::<Result<_, _>>()?,
                amanah_hashes: e.at(5)?.items()?.iter().map(|w| w.word().map(|w| hex_of(&w))).collect::<Result<_, _>>()?,
                roster_hash: hex_of(&e.at(6)?.word()?),
                expires: e.at(7)?.small()?,
                router: who(e.at(8)?)?,
            });
        }
        out.sort_by_key(|e| e.index);
        Ok(out)
    }
}

impl OnBook<'_> {
    pub fn standing(&self, guild: &str, now: u64) -> R<Option<Engaged>> {
        let up = |why: String| Fault::Form(format!("名册簿:{why}"));
        let root = self.root_of(guild).map_err(up)?;
        let Some(rec) = miknah_roster::pool::frozen(self, &root, k7::PROXY_CODE_HASH, now, self.at).map_err(up)? else { return Ok(None) };
        self.engaged(&root, k7::PROXY_CODE_HASH, rec.index).map_err(up)
    }

    pub fn of_hash(&self, root: &str, panel_hash: &str) -> R<Option<Engaged>> {
        Ok(self.panels(root, k7::PROXY_CODE_HASH)?.into_iter().find(|e| miknah_roster::pool::panel_matches(e, panel_hash)))
    }
}

fn said<T>(r: R<T>) -> Result<T, String> {
    r.map_err(|f| format!("{} {}", f.name(), f.detail()))
}

impl PanelBook for OnBook<'_> {
    fn root_of(&self, guild: &str) -> Result<String, String> {
        said(crate::succession::root_of(self.net, guild, self.at))
    }

    fn count(&self, root: &str, terms_hash: &str) -> Result<u64, String> {
        said(self.records(root, terms_hash))
    }

    fn panel_at(&self, root: &str, terms_hash: &str, index: u64) -> Result<Option<PanelRecord>, String> {
        if index >= said(self.records(root, terms_hash))? {
            return Ok(None);
        }
        said(self.record(root, terms_hash, index)).map(Some)
    }

    fn engaged(&self, root: &str, terms_hash: &str, index: u64) -> Result<Option<Engaged>, String> {
        Ok(said(self.panels(root, terms_hash))?.into_iter().find(|e| e.index == index))
    }
}
