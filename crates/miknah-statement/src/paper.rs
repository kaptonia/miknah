use miknah_export::flow::{self, Cell, Flow, Row};
use miknah_export::num;
use miknah_export::pdf::mm;
use miknah_export::transcript::{ended, exported_by, figure, network, number, utc};
use miknah_galeed::Value;
use miknah_literals::units::{short, units_text};
use miknah_terms::derive::Party;
use miknah_vault::lang::{filln, t, Key};

use crate::{Dir, Line, Role, Statement, What};

const PERIOD_COLS: [f32; 6] = [mm(33.0), mm(23.5), mm(31.0), 0.0, mm(16.5), mm(24.0)];
const OTHER_COLS: [f32; 5] = [mm(33.0), mm(49.0), 0.0, mm(16.5), mm(24.0)];

pub struct Facts<'a> {
    pub seat: Party,
    pub now: u64,
    pub coin: (String, Option<u8>),
    pub unit: (String, Option<u8>),
    pub compliance: Option<&'a Value>,
}

pub fn what_said(l: &Line) -> String {
    let nth = |k: Key| l.nth.map_or_else(|| t(k).to_string(), |n| format!("{} \u{b7} {}", t(k), filln(Key::CardClaimN, &[&n.to_string()])));
    match l.what {
        What::Deposit => t(Key::OrdersKvBond).into(),
        What::Reserve => t(Key::OfReserve).into(),
        What::Bond => t(Key::TpBond).into(),
        What::Fees => t(Key::OrdersKvLf).into(),
        What::Dues => t(Key::CardDues).into(),
        What::Standby => t(Key::CardStandby).into(),
        What::ByDeposit => t(Key::PeByDeposit).into(),
        What::TopUp => l.nth.map_or_else(|| t(Key::DsAmends).to_string(), |n| format!("{} \u{b7} #{n}", t(Key::DsAmends))),
        What::Once => t(Key::AmOnceSum).into(),
        What::Lock => nth(Key::DsLock),
        What::Paid => nth(Key::DsClaimPaid),
        What::Settled => nth(Key::DsClaimSettled),
        What::Awarded => nth(Key::DsClaimAwarded),
        What::Returned => t(Key::DsReturned).into(),
        What::Withdrawn => t(Key::DsWithdrawn).into(),
        What::Moved => t(Key::DsMoved).into(),
    }
}

pub fn dir_said(d: Dir) -> &'static str {
    t(match d {
        Dir::In => Key::DsIn,
        Dir::Out => Key::DsOut,
        Dir::Within => Key::DsWithin,
    })
}

pub fn role_said(r: Role) -> &'static str {
    t(match r {
        Role::Serving => Key::IdSeatAuthor,
        Role::Paying => Key::IdSeatGrantee,
        Role::Judge => Key::PlCands,
        Role::Other => Key::DsOther,
    })
}

pub fn period_said(l: &Line) -> String {
    match l.period {
        Some((a, b)) if a == b => filln(Key::CardPeriodN, &[&(a + 1).to_string()]),
        Some((a, b)) => filln(Key::DsPeriodsN, &[&(a + 1).to_string(), &(b + 1).to_string()]),
        None => String::new(),
    }
}

fn converted(s: &Statement, raw: &str) -> Option<String> {
    let r = s.rate.as_ref()?;
    num::times(raw, &r.num.to_dec(), &r.den.to_dec())
}

fn rows_of(s: &Statement, f: &Facts<'_>, inside: bool) -> Vec<Row> {
    s.lines
        .iter()
        .filter(|l| l.period.is_some() == inside)
        .map(|l| {
            let raw = l.amount.to_dec();
            let sign = if l.dir == Dir::Out { "\u{2212}" } else { "" };
            let mut amount = Cell::figure(&format!("{sign}{}", figure(&raw, f.coin.1)));
            if let Some(x) = converted(s, &raw) {
                amount = amount.note(&format!("\u{2248} {} {}", figure(&x, f.unit.1), f.unit.0));
            }
            let who = if l.address.is_empty() { role_said(l.role).to_string() } else { format!("{} {}", role_said(l.role), short(&l.address)) };
            let first = if inside { period_said(l) } else { what_said(l) };
            let second = if inside { what_said(l) } else { who.clone() };
            let mut cells = vec![Cell::text(&utc(l.at)), Cell::text(&first), Cell::text(&second)];
            if inside {
                cells.push(Cell::text(&who));
            }
            cells.extend([Cell::text(dir_said(l.dir)), amount]);
            Row::of(cells).hashed(&l.tx)
        })
        .collect()
}

fn amount_head(f: &Facts<'_>) -> String {
    format!("{} \u{b7} {}", t(Key::OrdersAmount), f.coin.0)
}

fn moved(fl: &mut Flow, s: &Statement, f: &Facts<'_>, inside: bool) {
    let rows = rows_of(s, f, inside);
    if inside && rows.is_empty() {
        fl.gap(mm(2.4));
        fl.para(&flow::Para::faint(t(Key::DxNoPeriods)), flow::left(), flow::width());
        return;
    }
    let time = format!("{} \u{b7} UTC", t(Key::PeTime));
    let words: &[Key] = if inside { &[Key::CardPeriod, Key::DsItem, Key::DsWho, Key::DsDir] } else { &[Key::DsItem, Key::DsWho, Key::DsDir] };
    let head: Vec<(String, bool)> = std::iter::once((time, false)).chain(words.iter().map(|k| (t(*k).to_string(), false))).chain([(amount_head(f), true)]).collect();
    fl.table(if inside { &PERIOD_COLS } else { &OTHER_COLS }, Some(&head), &rows);
}

pub fn render(s: &Statement, f: &Facts<'_>) -> Result<Vec<u8>, String> {
    let (doc, title) = compose(s, f)?;
    doc.finish(&title)
}

pub fn compose(s: &Statement, f: &Facts<'_>) -> Result<(miknah_export::pdf::Doc, String), String> {
    let title = t(Key::DxStatement).to_string();
    let fig = |x: &miknah_terms::u256::U256| Cell::figure(&figure(&x.to_dec(), f.coin.1));
    let mut fl = Flow::new()?;
    fl.masthead(&title, &[exported_by(f.seat, f.now)]);

    fl.section(1, t(Key::QueueColContract), true);
    fl.kv(vec![
        (t(Key::KiContract).into(), Cell::mono(&s.contract_id)),
        (t(Key::AcAt).into(), Cell::mono(&s.instance).note(&number(s.chain, &s.instance))),
        (t(Key::SetNetwork).into(), Cell::text(&network(s.chain))),
        (t(Key::SetSecTokens).into(), Cell::text(&f.coin.0).note(&s.token)),
        (t(Key::DxEnd).into(), Cell::text(&ended(&s.state))),
    ]);

    fl.section(2, t(Key::DxPeriods), false);
    moved(&mut fl, s, f, true);
    fl.section(3, t(Key::DsRest), false);
    moved(&mut fl, s, f, false);
    fl.note(t(Key::DsNote));

    fl.section(4, t(Key::CardTotal), false);
    let row = |k: Key, x: &miknah_terms::u256::U256| Row::of(vec![Cell::label(t(k)), Cell::empty(), fig(x)]);
    let head = [(t(Key::DataContent).to_string(), false), (String::new(), false), (amount_head(f), true)];
    fl.table(
        &[flow::label_w(), 0.0, mm(44.0)],
        Some(&head),
        &[
            row(Key::DsInSum, &s.came),
            row(Key::DsOutSum, &s.went),
            row(Key::FeServing, &s.received(Role::Serving)),
            row(Key::FePaying, &s.received(Role::Paying)),
            row(Key::FeJudge, &s.received(Role::Judge)),
            row(Key::KcCollect, &s.unpaid),
            Row::total(vec![Cell::text(t(Key::DsBalance)).strong(), Cell::empty(), fig(&s.balance).strong()]),
        ],
    );

    fl.section(5, t(Key::DxCompliance), false);
    miknah_export::transcript::compliance(&mut fl, f.compliance);
    match (&s.rate, s.priced) {
        (Some(_), _) => {}
        (None, true) => fl.note(t(Key::DxRateUnread)),
        (None, false) => fl.note(t(Key::DxNoRate)),
    }
    let running = format!("{title} \u{b7} {}", short(&s.contract_id));
    Ok((fl.close(&running, &filln(Key::DsFoot, &[&s.contract_id])), title))
}

fn plain(raw: &str, decimals: Option<u8>) -> String {
    decimals.map_or_else(|| raw.to_string(), |d| units_text(raw, d, false))
}

pub fn csv(s: &Statement, f: &Facts<'_>) -> Vec<u8> {
    let unit = s.rate.as_ref().map(|r| r.unit.clone()).unwrap_or_default();
    let heads = [Key::PeTime, Key::CardPeriod, Key::DsItem, Key::DsDir, Key::DxParty, Key::DsWho, Key::OrdersAmount, Key::SetSecTokens, Key::DxRates, Key::DxRate, Key::DxRateSource, Key::DxBlock, Key::WlHash];
    let mut rows: Vec<Vec<String>> = vec![heads.map(|k| t(k).to_string()).to_vec()];
    rows[0][0] = format!("{} (UTC)", rows[0][0]);
    for l in &s.lines {
        let raw = l.amount.to_dec();
        let value = converted(s, &raw).map(|x| format!("{} {}", plain(&x, f.unit.1), f.unit.0)).unwrap_or_default();
        let (rate, source) = s.rate.as_ref().map(|r| (num::ratio(&r.num.to_dec(), &r.den.to_dec(), 8).unwrap_or_default(), format!("Priced {} {} {unit}", utc(r.at), r.tx))).unwrap_or_default();
        let sign = if l.dir == Dir::Out { "-" } else { "" };
        rows.push(vec![utc(l.at), period_said(l), what_said(l), dir_said(l.dir).into(), role_said(l.role).into(), l.address.clone(), format!("{sign}{}", plain(&raw, f.coin.1)), f.coin.0.clone(), value, rate, source, l.block.to_string(), l.tx.clone()]);
    }
    for (k, x) in [(Key::DsInSum, &s.came), (Key::DsOutSum, &s.went), (Key::DsBalance, &s.balance)] {
        let mut row = vec![String::new(); heads.len()];
        (row[2], row[6], row[7]) = (t(k).to_string(), plain(&x.to_dec(), f.coin.1), f.coin.0.clone());
        rows.push(row);
    }
    if s.rate.is_none() {
        let mut row = vec![String::new(); heads.len()];
        row[2] = t(if s.priced { Key::DxRateUnread } else { Key::DxNoRate }).to_string();
        rows.push(row);
    }
    miknah_export::zip::csv(&rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_terms::u256::U256;
    use miknah_vault::lang::{set, Lang};

    fn line(what: What, dir: Dir, role: Role, period: Option<(u64, u64)>, nth: Option<u64>) -> Line {
        Line { period, nth, what, dir, amount: U256::from_dec("12345670000").unwrap(), role, address: format!("0x{}", "8".repeat(40)), tx: format!("0x{}", "8".repeat(64)), block: 1, at: 1_830_297_600 }
    }

    #[test]
    fn a_line_goes_by_the_name_the_contracts_fees_page_gives_the_same_money() {
        for lang in [Lang::Zh, Lang::En] {
            set(lang);
            let said = |w: What| what_said(&line(w, Dir::In, Role::Paying, None, None));
            for (what, on_the_page) in [(What::Deposit, Key::OrdersKvBond), (What::Reserve, Key::OfReserve), (What::Bond, Key::TpBond), (What::Standby, Key::CardStandby)] {
                assert_eq!(said(what), t(on_the_page), "victim: one who finds the same money under two names, in his statement and on the contract's page");
            }
            for row in [Key::FeRowPaying, Key::FeRowServing] {
                assert!(t(row).starts_with(&format!("{} \u{b7} ", said(What::Fees))), "{} and {}", said(What::Fees), t(row));
            }
        }
        set(Lang::Zh);
    }

    #[test]
    fn each_movement_stands_on_one_line_over_its_hash_in_either_tongue() {
        miknah_export::pdf::faces_from(miknah_ui::fonts::embedded);
        let inside = [(What::Dues, Dir::In, Role::Paying, 11), (What::Dues, Dir::Out, Role::Serving, 11), (What::Standby, Dir::In, Role::Paying, 11), (What::Standby, Dir::Out, Role::Judge, 11), (What::Dues, Dir::Within, Role::Paying, 11), (What::ByDeposit, Dir::Out, Role::Serving, 11)];
        let rest = [(What::Deposit, Dir::In, Role::Paying), (What::Reserve, Dir::In, Role::Paying), (What::Bond, Dir::In, Role::Serving), (What::Fees, Dir::In, Role::Serving), (What::Once, Dir::Out, Role::Serving), (What::TopUp, Dir::In, Role::Paying), (What::Lock, Dir::In, Role::Serving), (What::Awarded, Dir::Out, Role::Paying), (What::Settled, Dir::Out, Role::Paying), (What::Returned, Dir::Out, Role::Serving), (What::Withdrawn, Dir::Out, Role::Judge), (What::Moved, Dir::In, Role::Other)];
        let mut lines: Vec<Line> = inside.iter().map(|(w, d, r, from)| line(*w, *d, *r, Some((*from, 11)), None)).collect();
        lines.extend(rest.iter().map(|(w, d, r)| line(*w, *d, *r, None, matches!(w, What::Awarded | What::Settled | What::TopUp | What::Lock).then_some(1))));
        let zero = U256::ZERO;
        let s = Statement { chain: 1, instance: String::new(), contract_id: String::new(), token: String::new(), state: String::new(), lines, came: zero, went: zero, balance: zero, credited: [zero; 3], unpaid: zero, settled: 0, rate: None, priced: false };
        let f = Facts { seat: Party::Paying, now: 0, coin: ("USDC".into(), Some(6)), unit: (String::new(), None), compliance: None };
        for lang in [Lang::Zh, Lang::En] {
            set(lang);
            for (within, rows) in [(true, inside.len()), (false, rest.len())] {
                let mut fl = Flow::new().unwrap();
                moved(&mut fl, &s, &f, within);
                let pages = fl.doc.drawn();
                assert_eq!((pages.len(), pages.iter().map(|p| flow::baselines(p)).sum::<usize>()), (1, 1 + rows * 2), "victim: one whose accounts run to twice the pages: {lang:?} {}", fl.doc.text());
            }
        }
        set(Lang::Zh);
    }
}
