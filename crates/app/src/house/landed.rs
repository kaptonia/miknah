use crate::house::desk::Flying;
use crate::house::parts::Said;
use crate::house::queue::Row;
use crate::house::refresh::Round;
use crate::shell::Shell;

#[derive(Clone)]
pub enum Landed {
    Round(Box<Round>),
    Queue(String, Result<Vec<Row>, Said>),
    Fee(String, Result<String, Said>),
    Sent(crate::house::action::Action, String, String),
    Card(u64, crate::house::card::Shown),
    FirstSeat(miknah_store::vault::Seat, Result<miknah_vault::onboard::Born, Said>),
    FirstPayout(Result<(), Said>),
    Own(crate::house::action::Action, Vec<(&'static str, String)>, String),
    Funds(String, Vec<crate::house::ours::Fund>),
    Keys(String, Option<Box<crate::house::keys::Got>>),
    Chain(crate::action::chain::Then, Vec<String>, String),
    Allow(u64, String, String, Option<String>),
    Calls(String, Result<Vec<crate::house::ours::Call>, Said>),
    Cands(String, Result<std::sync::Arc<crate::house::cands::Came>, Said>),
    Papers(String, Box<crate::house::papers::Lists>),
    Paper(String, Box<crate::house::papers::Back>),
    Audit(String, String, Result<Box<miknah_claims::audit::Audit>, Said>),
    Doc(String, crate::house::docs::At, Result<Box<crate::house::docs::Doc>, Said>),
    Looked(String, String, std::sync::Arc<miknah_cli::offers::Looked>),
    Plan(String, String, String),
    Deal(String, crate::house::act::Act, String),
    Came(String, Vec<crate::house::came::Row>),
    Ran(String, Vec<(usize, Result<miknah_literals::json::In, Said>)>),
    One(String, Box<crate::house::came::Row>, Option<String>),
    Survey(String, String, Result<Box<miknah_cli::evidence::Survey>, Said>),
    Past(String, String, Result<Box<miknah_cli::evidence::Past>, Said>),
    Term(String, crate::house::term::Of, Result<std::sync::Arc<miknah_cli::standing::Standing>, Said>),
    Dues(String, Result<std::sync::Arc<miknah_cli::standing::Dues>, Said>),
    Contracts(String, Result<std::sync::Arc<miknah_cli::standing::Table>, Said>),
    Drew(String, crate::house::term::Of, Result<miknah_cli::bench::Kept, Said>),
    Book(Box<crate::house::addrbook::Book>),
    JudgeKey(String, (u64, String), Result<String, &'static str>),
    Leaves(String, crate::house::leaves::Seats),
    Post(String, Box<crate::house::post::Got>),
    Wallet(String, Result<std::sync::Arc<crate::house::purse::Wallet>, Said>),
    Ways(String, Result<std::sync::Arc<crate::house::purse::Ways>, Said>),
    Quote(String, String, String),
    Purse(String, crate::house::action::Action, Vec<(&'static str, String)>, String),
    Proposed(String, crate::house::act::Act, bool, Vec<String>),
    Company(String, Vec<crate::house::company::Seen>),
    Leaving(String, u64, Result<(usize, u64), Said>),
    Exported(String, crate::house::export::Done, String),
    Others(String, Vec<crate::house::home::Other>),
    Rang(String, Vec<(String, Option<String>)>),
}

impl std::fmt::Debug for Landed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Landed::Round(_) => "Landed::round",
            Landed::Queue(..) => "Landed::queue",
            Landed::Fee(..) => "Landed::fee",
            Landed::Sent(..) => "Landed::sent",
            Landed::Card(..) => "Landed::card",
            Landed::FirstSeat(..) => "Landed::first-seat",
            Landed::FirstPayout(_) => "Landed::first-payout",
            Landed::Own(..) => "Landed::own",
            Landed::Funds(..) => "Landed::funds",
            Landed::Keys(..) => "Landed::keys",
            Landed::Chain(..) => "Landed::chain",
            Landed::Allow(..) => "Landed::allow",
            Landed::Calls(..) => "Landed::calls",
            Landed::Cands(..) => "Landed::cands",
            Landed::Papers(..) => "Landed::papers",
            Landed::Paper(..) => "Landed::paper",
            Landed::Audit(..) => "Landed::audit",
            Landed::Doc(..) => "Landed::doc",
            Landed::Looked(..) => "Landed::looked",
            Landed::Plan(..) => "Landed::plan",
            Landed::Deal(..) => "Landed::deal",
            Landed::Came(..) => "Landed::came",
            Landed::Ran(..) => "Landed::ran",
            Landed::One(..) => "Landed::one",
            Landed::Survey(..) => "Landed::survey",
            Landed::Past(..) => "Landed::past",
            Landed::Term(..) => "Landed::term",
            Landed::Dues(..) => "Landed::dues",
            Landed::Contracts(..) => "Landed::contracts",
            Landed::Drew(..) => "Landed::drew",
            Landed::Book(_) => "Landed::book",
            Landed::JudgeKey(..) => "Landed::judge_key",
            Landed::Leaves(..) => "Landed::leaves",
            Landed::Post(..) => "Landed::post",
            Landed::Wallet(..) => "Landed::wallet",
            Landed::Ways(..) => "Landed::ways",
            Landed::Quote(..) => "Landed::quote",
            Landed::Purse(..) => "Landed::purse",
            Landed::Proposed(..) => "Landed::proposed",
            Landed::Company(..) => "Landed::company",
            Landed::Leaving(..) => "Landed::leaving",
            Landed::Exported(..) => "Landed::exported",
            Landed::Others(..) => "Landed::others",
            Landed::Rang(..) => "Landed::rang",
        })
    }
}

pub(crate) fn land(sh: &mut Shell, got: Landed, stale: bool, fl: Flying) {
    sh.desk.rows_gen += 1;
    if fl.act && !stale {
        crate::house::remeasure(sh);
    }
    match got {
        Landed::Round(r) => sh.round_landed(*r, stale),
        Landed::Queue(me, rows) => {
            if !stale && me.eq_ignore_ascii_case(&sh.desk.addr) {
                sh.queue_rows(rows);
            }
        }
        Landed::Fee(tx, got) => crate::house::exec::queue::fee_landed(sh, &tx, got),
        Landed::Sent(step, tx, body) => crate::house::exec::queue::landed(sh, step, &tx, &body),
        Landed::Card(id, got) => crate::house::approve::card_landed(sh, id, got),
        Landed::FirstSeat(seat, got) => crate::house::exec::first::land_seat(sh, seat, got),
        Landed::FirstPayout(got) => crate::house::exec::first::land_payout(sh, got),
        Landed::Own(step, args, body) => crate::house::ours::landed(sh, step, args, &body),
        Landed::Keys(me, got) => crate::house::keys::landed(sh, &me, got.map(|g| *g)),
        Landed::Funds(me, rows) => {
            if !stale && me.eq_ignore_ascii_case(&sh.desk.addr) {
                sh.desk.held.funds = Some(rows);
            }
        }
        Landed::Chain(then, cells, body) => sh.chain_checked(then, cells, &body),
        Landed::Allow(chain, token, body, fee) => crate::house::ours::allow_landed(sh, chain, &token, &body, fee),
        Landed::Cands(me, got) => crate::house::cands::landed(sh, &me, got, stale),
        Landed::Papers(me, lists) => crate::house::papers::listed(sh, &me, *lists),
        Landed::Paper(me, back) => crate::house::papers::landed(sh, &me, *back),
        Landed::Audit(me, address, got) => crate::house::cands::audited(sh, &me, &address, got),
        Landed::Term(me, k, got) => crate::house::term::looked(sh, &me, k, got),
        Landed::Dues(me, got) => crate::house::term::dues_in(sh, &me, got),
        Landed::Contracts(me, got) => crate::house::deals::listed(sh, &me, got),
        Landed::Others(me, all) => {
            if crate::house::docs::mine(sh, &me) {
                sh.home_held().others = all;
            }
        }
        Landed::Rang(me, went) => crate::house::home::rang(sh, &me, went),
        Landed::Drew(me, k, got) => crate::house::deals::drew(sh, &me, k, got),
        Landed::JudgeKey(me, at, got) => crate::house::deals::keyed(sh, &me, at, got),
        Landed::Wallet(me, got) => crate::house::purse::wallet_landed(sh, &me, got),
        Landed::Ways(me, got) => crate::house::purse::ways_landed(sh, &me, got),
        Landed::Quote(me, key, body) => crate::house::purse::quote_landed(sh, &me, key, &body),
        Landed::Purse(me, step, args, body) => crate::house::purse::landed(sh, &me, step, args, &body),
        Landed::Proposed(me, act, late, all) => crate::house::company::proposed(sh, &me, &act, late, &all),
        Landed::Company(me, all) => crate::house::company::seen_in(sh, &me, all),
        Landed::Leaving(me, chain, got) => crate::house::company::leaving_in(sh, &me, chain, got),
        Landed::Exported(me, done, body) => crate::house::export::landed(sh, &me, done, &body),
        Landed::Post(me, got) => crate::house::post::landed(sh, &me, *got),
        Landed::Leaves(id, got) => crate::house::leaves::landed(sh, &id, got),
        Landed::Book(b) => crate::house::addrbook::landed(sh, *b),
        Landed::Doc(me, at, got) => crate::house::docs::read_in(sh, &me, &at, got),
        Landed::Looked(me, id, got) => crate::house::docs::looked_in(sh, &me, &id, got),
        Landed::Plan(me, key, body) => crate::house::docs::planned(sh, &me, &key, &body),
        Landed::Deal(me, act, body) => crate::house::docs::dealt(sh, &me, &act, &body),
        Landed::Came(me, rows) => crate::house::came::listed(sh, &me, rows),
        Landed::Ran(me, got) => crate::house::came::ran(sh, &me, got),
        Landed::One(me, row, body) => crate::house::came::one_in(sh, &me, *row, body),
        Landed::Survey(me, key, got) => crate::house::evidence::surveyed(sh, &me, &key, got),
        Landed::Past(me, key, got) => crate::house::evidence::past_in(sh, &me, &key, got),
        Landed::Calls(amount, got) => {
            if let Some(a) = sh.desk.held.allow.as_mut() {
                a.calls = Some((amount, got));
            }
        }
    }
}
