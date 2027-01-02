use miknah_amend::envelope::envelope;
use miknah_cands::bound::{self, Bound};
use miknah_cands::table::Side;
use miknah_chain::Net;
use miknah_dossier::check::Dossier;
use miknah_galeed::hash::{hex_encode, sha256};
use miknah_galeed::Value;
use miknah_literals::literals as lit;
use miknah_scan::scan::{self, Linked, Moment, Rebuilt};
use miknah_scan::succession;
use miknah_standard::chain::{live, Asked, Live, Standing};
use miknah_standard::order::{amount, bytes_of, hex_of, who, Deal};
use miknah_standard::sol;
use miknah_terms::derive::Party;

use crate::fault::{Fault, R};
use crate::place::{self, Began};
use crate::report::{Item, Name};
use crate::rows;

struct Desk<'a> {
    net: &'a Net,
    kin: &'a [Net],
    at: u64,
    c: &'a Dossier,
    d: Deal,
    live: Live,
    own: Vec<Moment>,
    all: Vec<Moment>,
    built: Result<Rebuilt, String>,
    book: miknah_galeed::book::Logs,
}

fn int(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn text<'v>(v: &'v Value, k: &str) -> &'v str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn arr<'v>(v: &'v Value, k: &str) -> &'v [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn small(m: &Moment, i: usize) -> Option<u64> {
    m.log.at(i).ok()?.small().ok()
}

fn slot(s: &Option<String>) -> Vec<u8> {
    s.as_deref().filter(|x| !x.is_empty()).and_then(|x| bytes_of("签名", x).ok()).unwrap_or_default()
}

pub fn run(net: &Net, kin: &[Net], c: &Dossier, at: u64) -> R<Vec<Item>> {
    crate::mark::mark(miknah_literals::trace::Feature::D1);
    let ix = &c.index;
    let asked = Asked { net, at };
    match asked.instance(&ix.instance)? {
        Standing::Ours => {}
        Standing::Absent => return Ok(vec![Item::judged(Name::Code, false, format!("{} 上没有合约", ix.instance))]),
        Standing::Other(got) => return Ok(vec![Item::judged(Name::Code, false, format!("{} 上不是标准合约:{got}", ix.instance))]),
    }
    let own = scan::own_events(net, &ix.instance, rows::deploy_floor(net), at)?;
    let opened = scan::opened_at(&own, &ix.instance)?;
    let built = match scan::rebuild(net, &opened, at) {
        Ok(b) => Ok(b),
        Err(miknah_scan::fault::Fault::Untraced(why)) => Err(why),
        Err(e) => return Err(e.into()),
    };
    let mut d = Deal::of_contract(&c.chain.pack.contract())?;
    d.frozen = scan::frozen_in(&own, &opened.tx)?;
    let live = live(net, &d, at)?;
    let papers = c.envelopes.iter().map(|b| envelope(b).map(|e| e.amendment)).collect::<Result<Vec<_>, _>>().map_err(|f| Fault::Form(f.token.name().into()))?;
    let all = scan::history(net, &d, &papers, rows::deploy_floor(net), at)?;
    let mut keys = vec![d.offer().serving_key.clone(), d.terms.paying_key.clone()];
    keys.extend(live.seats.iter().map(|s| s.judge.clone()));
    let book = succession::lines(net, &keys, at)?;
    let k = Desk { net, kin, at, c, d, live, own, all, built, book };
    let mut out = vec![Item::judged(Name::Code, true, format!("{} 是标准合约开出的合同", ix.instance)), k.init(&opened.tx)];
    k.transactions(&mut out)?;
    k.consents(&opened, &mut out)?;
    k.amendments(&mut out)?;
    k.claims(&mut out);
    k.seats(&mut out)?;
    k.entries(&mut out)?;
    k.terminal(&mut out);
    out.push(k.whole());
    Ok(out)
}

impl Desk<'_> {
    fn moments(&self, name: &'static str) -> impl Iterator<Item = &Moment> {
        self.own.iter().filter(move |m| m.log.name == name)
    }

    fn key(&self, p: Party) -> &str {
        miknah_standard::consent::key_of(&self.d, p)
    }

    fn current_at(&self, p: Party, at: (u64, u64)) -> String {
        succession::current_at(&self.book, &self.key(p).to_ascii_lowercase(), at)
    }

    fn init(&self, tx: &str) -> Item {
        match &self.built {
            Err(why) => Item::unread(Name::Init, format!("激活那一笔是 {tx}"), why.clone()),
            Ok(b) => {
                let ours = self.d.id == b.deal.id && self.d.quote.bytes == b.deal.quote.bytes;
                Item::judged(Name::Init, ours, format!("激活那一笔 {tx} 带的条款、付款方与候选{}案卷里的", if ours { "就是" } else { "不是" }))
            }
        }
    }

    fn transactions(&self, out: &mut Vec<Item>) -> R<()> {
        let all = arr(&self.c.index.value, "transactions");
        let hashes: Vec<String> = all.iter().map(|r| text(r, "tx").to_string()).collect();
        miknah_chain::txs::ahead_transactions(self.net, &hashes);
        for (i, r) in all.iter().enumerate() {
            let (i, kind, tx) = (i as u64, text(r, "kind"), text(r, "tx"));
            let (block, stamp) = (int(r, "block").unwrap_or(0), int(r, "timestamp").unwrap_or(0));
            let Some(found) = miknah_chain::txs::proved(self.net, tx)?.filter(|t| t.block_number.is_some()) else {
                out.push(Item::judged(Name::RowTx, false, format!("链上没有 {tx}")).at(i).of(kind));
                continue;
            };
            let there = found.block_number.unwrap_or(0);
            out.push(Item::judged(Name::RowTx, there == block, format!("{tx} 在第 {there} 块,案卷写第 {block} 块")).at(i).of(kind));
            let at = scan::block_stamp(self.net, there)?;
            out.push(Item::judged(Name::RowTime, at == stamp, format!("第 {there} 块的时刻是 {at},案卷写 {stamp}")).at(i).of(kind));
            let kinds = rows::kinds_of(self.net, &self.d, tx, &self.all)?;
            out.push(Item::judged(Name::RowKind, kinds.contains(&kind), format!("{tx} 做的是 {}", if kinds.is_empty() { "与这份合同无关的事".to_string() } else { kinds.join("、") })).at(i).of(kind));
        }
        Ok(())
    }

    fn recorded(&self, p: Party, digest: &[u8; 32]) -> R<bool> {
        Ok(Asked { net: self.net, at: self.at }.consented(self.key(p), digest)?)
    }

    fn agreed(&self, name: Name, p: Party, file: &[u8], chain: &[u8], by: &str, began: &Began, digest: &[u8; 32]) -> R<Item> {
        let side = p.name();
        if !chain.is_empty() {
            let same = file == chain;
            return Ok(Item::judged(name, same, format!("链上那一次带着签名,与案卷里的{}", if same { "逐字节相同" } else { "不同" })).by(side));
        }
        if self.recorded(p, digest)? {
            return Ok(Item::judged(name, true, "链上那一次没有带签名;标准合约上登记过这份同意").by(side));
        }
        let at = match began {
            Began::At(at) => *at,
            Began::Untold(why) => return Ok(Item::unread(name, format!("由 {by} 发出,没有带签名"), why.clone()).by(side)),
        };
        let now = self.current_at(p, at);
        let own = now.eq_ignore_ascii_case(by);
        Ok(Item::judged(name, own, format!("由 {by} 发出,没有带签名;那时的现行钥是 {now}")).by(side))
    }

    fn consents(&self, opened: &scan::Opened, out: &mut Vec<Item>) -> R<()> {
        let pack = &self.c.chain.pack;
        let b = match &self.built {
            Ok(b) => b,
            Err(why) => {
                for (name, p) in [(Name::Offer, Party::Serving), (Name::Contract, Party::Paying)] {
                    out.push(Item::unread(name, format!("激活那一笔是 {}", opened.tx), why.clone()).by(p.name()));
                }
                return Ok(());
            }
        };
        let began = place::began(self.net, &place::Asked { tx: &opened.tx, to: &opened.instance, fun: &sol::INIT })?;
        out.push(self.agreed(Name::Offer, Party::Serving, &slot(&pack.payload.sig), &b.init.serving, &b.by, &began, &self.d.offer_digest())?);
        out.push(self.agreed(Name::Contract, Party::Paying, &slot(&Some(pack.receipt.sig.clone())), &b.init.paying, &b.by, &began, &self.d.contract_digest())?);
        Ok(())
    }

    fn amendments(&self, out: &mut Vec<Item>) -> R<()> {
        for (i, (bytes, r)) in self.c.envelopes.iter().zip(&self.c.index.amendments).enumerate() {
            let n = i as u64 + 1;
            let e = envelope(bytes).map_err(|f| Fault::Form(f.token.name().into()))?;
            let slots = [(Party::Serving, slot(&e.serving_sig), &r.serving_key), (Party::Paying, slot(&e.paying_sig), &r.paying_key)];
            let digest = e.amendment.digest();
            let Some(m) = self.moments("Registered").find(|m| small(m, 0) == Some(n)) else {
                self.open_link(n, &slots, &digest, out)?;
                continue;
            };
            let hash = m.log.at(1).ok().and_then(|v| v.word().ok());
            out.push(Item::judged(Name::Link, hash == Some(e.amendment.hash), format!("第 {n} 环登记在 {},哈希是 {}", m.tx, hash.map(|h| hex_of(&h)).unwrap_or_default())).at(n));
            let link = match &self.built {
                Ok(b) => b.links.iter().find(|l| l.amendment.seq == n).ok_or_else(|| b.broken.as_ref().map_or_else(|| "登记那一次调用读不出".to_string(), |(_, f)| f.detail())),
                Err(why) => Err(why.clone()),
            };
            let link: &Linked = match link {
                Ok(l) => l,
                Err(why) => {
                    let read = format!("第 {n} 环登记在 {}", m.tx);
                    out.push(Item::unread(Name::LinkKeys, read, why).at(n));
                    continue;
                }
            };
            let began = place::began(self.net, &place::Asked { tx: &link.tx, to: &self.d.instance, fun: &sol::REGISTER })?;
            for (p, file, key) in slots {
                out.push(
                    match &began {
                        Began::At(at) => {
                            let now = self.current_at(p, *at);
                            Item::judged(Name::LinkKeys, now.eq_ignore_ascii_case(key), format!("登记那一次的现行钥是 {now},案卷写 {key}"))
                        }
                        Began::Untold(why) => Item::unread(Name::LinkKeys, format!("案卷写 {key}"), why.clone()),
                    }
                    .at(n)
                    .by(p.name()),
                );
                let chain = if p == Party::Serving { &link.serving } else { &link.paying };
                out.push(self.agreed(Name::LinkSlots, p, &file, chain, &link.by, &began, &digest)?.at(n));
            }
        }
        Ok(())
    }

    fn open_link(&self, n: u64, slots: &[(Party, Vec<u8>, &String); 2], digest: &[u8; 32], out: &mut Vec<Item>) -> R<()> {
        for (p, file, key) in slots {
            let now = self.live.current(*p);
            out.push(Item::judged(Name::Open, now.eq_ignore_ascii_case(key), format!("第 {n} 环还没有登记;此刻的现行钥是 {now},案卷写 {key}")).at(n).by(p.name()));
            if file.is_empty() {
                let given = self.recorded(*p, digest)?;
                out.push(Item::judged(Name::LinkSlots, given, if given { "没有签名;标准合约上登记过这份同意" } else { "没有签名,标准合约上也没有登记" }).at(n).by(p.name()));
            }
        }
        Ok(())
    }

    fn claims(&self, out: &mut Vec<Item>) {
        for r in &self.c.index.claims {
            let filed = self.moments("ClaimFiled").find(|m| small(m, 0) == Some(r.claim));
            let same = filed.is_some_and(|m| (small(m, 1), small(m, 2)) == (Some(r.claim_type), Some(r.rung)));
            let read = filed.map_or_else(|| "链上没有这一起".to_string(), |m| format!("起诉在 {},第 {} 类第 {} 阶", m.tx, small(m, 1).map_or(0, |n| n + 1), small(m, 2).unwrap_or(0)));
            out.push(Item::judged(Name::Claim, same, read).at(r.claim + 1));
            let ended = self.moments("ClaimEnded").find(|m| small(m, 0) == Some(r.claim));
            let word = ended.and_then(|m| small(m, 1)).and_then(|n| lit::CLAIM_OUTCOMES.get(usize::try_from(n.checked_sub(1)?).ok()?).copied());
            out.push(Item::judged(Name::Outcome, word == r.outcome.as_deref(), format!("链上的了结是 {},案卷写 {}", word.unwrap_or("还没有"), r.outcome.as_deref().unwrap_or("还没有"))).at(r.claim + 1));
        }
    }

    fn seats(&self, out: &mut Vec<Item>) -> R<()> {
        let picked = self.d.picked();
        let (word, quote) = (hex_of(&picked.amanah_hash), hex_of(&picked.quote_hash));
        for r in &self.c.index.seats {
            let n = r.seat + 1;
            let (seated, now) = (self.moments("Seated").find(|m| small(m, 2) == Some(r.seat)), usize::try_from(r.seat).ok().and_then(|i| self.live.seats.get(i)));
            let judge = seated.and_then(|m| who(m.log.at(0).ok()?).ok());
            let same = judge.as_ref().is_some_and(|j| j.eq_ignore_ascii_case(&r.judge)) && now.is_some_and(|x| x.judge.eq_ignore_ascii_case(&r.judge));
            out.push(Item::judged(Name::Seat, same, format!("第 {n} 席开给 {}", judge.unwrap_or_else(|| "没有人".into()))).at(n));
            let agreed = r.amanah_hash.eq_ignore_ascii_case(&word) && r.quote_hash.eq_ignore_ascii_case(&quote);
            out.push(match &self.built {
                Ok(_) => Item::judged(Name::SeatPick, agreed, format!("激活时冻结的约法哈希是 {word},报价哈希是 {quote}")),
                Err(why) => Item::unread(Name::SeatPick, "约法与报价由激活那一次调用定", why.clone()),
            }
            .at(n));
            let Some(x) = now else { continue };
            let of = self.live.claims.iter().position(|c| self.d.offer().claim_types.get(c.ctype as usize).is_some_and(|t| t.class_hash.eq_ignore_ascii_case(&hex_of(&x.terms_hash)))).filter(|_| x.terms_hash != self.d.offer().terms_hash);
            out.push(Item::judged(Name::SeatClaim, of.map(|i| i as u64) == r.claim, format!("这一席审的是 {}", of.map_or_else(|| "整份合同".to_string(), |i| format!("第 {} 起索赔", i + 1)))).at(n));
        }
        Ok(())
    }

    fn entries(&self, out: &mut Vec<Item>) -> R<()> {
        for r in self.c.index.seats.iter().filter(|r| r.entry_id.is_some()) {
            let (n, id) = (r.seat + 1, r.entry_id.clone().unwrap_or_default());
            let bytes = |m: &Moment| m.log.at(2).ok().and_then(|v| v.bytes().ok()).map(<[u8]>::to_vec);
            let found = self.moments("Anchored").find(|m| bytes(m).is_some_and(|b| hex_encode(&sha256(&b)) == id));
            let Some(m) = found else {
                out.push(Item::judged(Name::Entry, false, format!("链上没有刻过 {id}")).at(n));
                continue;
            };
            let v = bytes(m).and_then(|b| miknah_galeed::entry::accept(&b).ok());
            out.push(Item::judged(Name::Entry, v.is_some(), format!("刻在 {}", m.tx)).at(n));
            let sender = m.log.at(0).ok().and_then(|x| who(x).ok()).unwrap_or_default();
            let seat = usize::try_from(r.seat).ok().and_then(|i| self.live.seats.get(i)).map(|s| s.judge.to_ascii_lowercase()).unwrap_or_default();
            let now = succession::current_at(&self.book, &seat, (m.block, m.log_index));
            out.push(Item::judged(Name::EntryJudge, now.eq_ignore_ascii_case(&sender), format!("由 {sender} 刻下,那时这一席判官的现行钥是 {now}")).at(n));
            let word = v.as_ref().and_then(|v| v.value.get("body")?.get("amanah")).and_then(Value::as_str).unwrap_or_default().to_string();
            out.push(self.word(&seat, &word, &r.amanah_hash).at(n));
        }
        Ok(())
    }

    fn word(&self, judge: &str, named: &str, seated: &str) -> Item {
        if !self.d.by_guild() {
            return Item::judged(Name::EntryWord, named.eq_ignore_ascii_case(seated), format!("条目写的约法哈希是 {named},这一席的是 {seated}"));
        }
        let unread = |why: String| Item::unread(Name::EntryWord, format!("条目点名的约法条目 {named}"), why);
        match bound::on(self.net, self.kin, Side::Judge, judge, named) {
            Bound::Held(v) => {
                let sum = hex_encode(&sha256(v.text.as_bytes()));
                Item::judged(Name::EntryWord, sum.eq_ignore_ascii_case(seated), format!("条目点名的约法条目 {named} 全文的 sha256 是 {sum},这一席的是 {seated}"))
            }
            Bound::Discarded => Item::judged(Name::EntryWord, false, format!("条目点名的约法条目 {named} 已被判官的账本弃用")),
            Bound::Missing => unread(format!("在 {judge} 的账本里没有读到")),
            Bound::Unread(why) => unread(why),
        }
    }

    fn terminal(&self, out: &mut Vec<Item>) {
        let told = self.c.index.value.get("terminal");
        let closed = self.moments("Closed").next();
        let item = match (told, closed) {
            (None, None) => Item::judged(Name::Terminal, true, "合同还没有结束"),
            (None, Some(m)) => Item::judged(Name::Terminal, false, format!("链上在 {} 结束,案卷没有写", m.tx)),
            (Some(_), None) => Item::judged(Name::Terminal, false, "链上还没有结束,案卷写了终局"),
            (Some(t), Some(m)) => {
                let name = small(m, 0).and_then(|n| lit::TERMINAL_NAMES.get(n as usize).copied()).unwrap_or_default();
                let sum = |i: usize| m.log.at(i).ok().and_then(|v| amount(v).ok()).map(|x| x.to_dec()).unwrap_or_default();
                let (a, b, c) = (sum(1), sum(2), sum(3));
                let same = text(t, "name") == name && text(t, "servingPaid") == a && text(t, "payingPaid") == b && text(t, "judgePaid") == c;
                Item::judged(Name::Terminal, same, format!("链上是 {name},服务方 {a}、付款方 {b}、判官 {c}"))
            }
        };
        out.push(item);
    }

    fn whole(&self) -> Item {
        let ix = &self.c.index;
        let listed: Vec<&str> = arr(&ix.value, "transactions").iter().map(|r| text(r, "tx")).collect();
        let mut lacks: Vec<String> = Vec::new();
        for m in &self.own {
            if !listed.iter().any(|t| t.eq_ignore_ascii_case(&m.tx)) && !lacks.contains(&m.tx) {
                lacks.push(m.tx.clone());
            }
        }
        let (claims, seats, links) = (self.moments("ClaimFiled").count(), self.moments("Seated").count(), self.moments("Registered").count());
        let missing = [("起索赔", claims.saturating_sub(ix.claims.len())), ("席", seats.saturating_sub(ix.seats.len())), ("环修正案", links.saturating_sub(ix.amendments.len()))];
        let mut said: Vec<String> = lacks.iter().map(|t| format!("交易 {t}")).collect();
        said.extend(missing.iter().filter(|(_, n)| *n > 0).map(|(w, n)| format!("{n} {w}")));
        let same = said.is_empty();
        Item::judged(Name::Whole, same, if same { "链上有的,案卷里都有".to_string() } else { format!("链上有而案卷里没有:{}", said.join("、")) })
    }
}
