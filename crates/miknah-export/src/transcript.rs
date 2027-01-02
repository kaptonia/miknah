use miknah_contracts::when;
use miknah_dossier::check::Dossier;
use miknah_dossier::index::FileRef;
use miknah_galeed::hash::{hex_encode, sha256};
use miknah_galeed::Value;
use miknah_literals::constants as k7;
use miknah_literals::literals as lit;
use miknah_literals::units::{short, units_text};
use miknah_recheck::report::{self, Item, Name, State};
use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_standard::periods::{Period, Word};
use miknah_terms::derive::Party;
use miknah_vault::lang::{filln, t, Key};

use crate::flow::{self, Bit, Cell, Flow, Para, Row, Style};
use crate::pdf::mm;

pub struct Facts<'a> {
    pub seat: Party,
    pub now: u64,
    pub coin: (String, Option<u8>),
    pub report: &'a [Item],
    pub deal: &'a Deal,
    pub live: &'a Live,
    pub periods: &'a [Period],
    pub retired: Option<u64>,
    pub zip: &'a str,
}

const FILE_COLS: [f32; 3] = [mm(38.0), mm(32.0), 0.0];

fn originals(fl: &mut Flow, files: &[(String, String, String)]) {
    let head = [(t(Key::OrdersFileSheet).to_string(), false), (t(Key::DataContent).to_string(), false), ("sha256".to_string(), false)];
    let small = |x: &str, st: Style| Cell::of(Para { bits: vec![Bit::Text(x.to_string(), st)], lh: flow::BODY_LH });
    let row = |(name, said, hash): &(String, String, String)| Row::of(vec![small(name, Style { size: 7.6, ..Style::mono() }), Cell::text(said), small(hash.trim_start_matches("0x"), Style::hash())]);
    fl.table(&FILE_COLS, Some(&head), &files.iter().map(row).collect::<Vec<_>>());
}

pub fn utc(at: u64) -> String {
    if at == 0 { "\u{2014}".into() } else { when::write(at, 0, 16) }
}

pub fn money(raw: &str, coin: &(String, Option<u8>)) -> String {
    match coin.1 {
        Some(d) => format!("{} {}", padded(units_text(raw, d, true), usize::from(d).min(2)), coin.0),
        None => format!("{raw} {}", coin.0),
    }
}

pub fn figure(raw: &str, decimals: Option<u8>) -> String {
    decimals.map_or_else(|| raw.to_string(), |d| padded(units_text(raw, d, true), usize::from(d).min(2)))
}

pub fn padded(text: String, least: usize) -> String {
    if least == 0 {
        return text;
    }
    let (int, frac) = text.split_once('.').map_or((text.as_str(), ""), |(a, b)| (a, b));
    format!("{int}.{frac:0<least$}")
}

pub fn lasts(secs: u64) -> String {
    let of = |n: u64, one: Key, many: Key| if n == 1 { t(one).to_string() } else { filln(many, &[&n.to_string()]) };
    match secs {
        s if s.is_multiple_of(86_400) => of(s / 86_400, Key::LastsDay, Key::LastsDays),
        s if s.is_multiple_of(3_600) => of(s / 3_600, Key::LastsHour, Key::LastsHours),
        s => of(s.div_ceil(60), Key::LastsMinute, Key::MinutesN),
    }
}

pub fn network(chain: u64) -> String {
    let named = miknah_vault::deploy::KNOWN.iter().find(|d| d.chain_id == chain).map(|d| t(d.label).to_string());
    filln(Key::KbChain, &[&named.unwrap_or_else(|| filln(Key::ChainNumbered, &[&chain.to_string()])), &chain.to_string()])
}

pub fn ended(name: &str) -> String {
    match name {
        "Released" => t(Key::KsReleased).into(),
        "NoJudge" => t(Key::DxNoJudgeEnd).into(),
        "Voided" => t(Key::CdVoided).into(),
        _ => t(Key::ExNoTerminal).into(),
    }
}

pub fn exported_by(seat: Party, now: u64) -> String {
    filln(if seat == Party::Serving { Key::DxBy } else { Key::DxByPayer }, &[&utc(now)])
}

pub fn kind_said(kind: &str) -> &'static str {
    t(match kind {
        "deploy" => Key::DxKDeploy,
        "init" => Key::ActActivate,
        "redraw" => Key::ActDraw,
        "accept" => Key::DxKAccept,
        "pay" => Key::ActPay,
        "credit" => Key::ActCredit,
        "register" => Key::ActRegister,
        "claimOnce" => Key::ActClaimOnce,
        "fileClaim" => Key::ActFileClaim,
        "respondPay" => Key::ActRespondPay,
        "settle" => Key::ActSettle,
        "advanceClaim" => Key::DxKAdvClaim,
        "contest" => Key::ActContest,
        "followUp" => Key::ActFollowUp,
        "terminate" => Key::ActTerminate,
        "rule" => Key::DxKRule,
        "resign" => Key::OrdersResignOther,
        "advance" => Key::DxKAdvance,
        "commit" => Key::RvEvidence,
        "release" => Key::ActRelease,
        "sweep" => Key::RvWithdrawn,
        "withdraw" => Key::DxKWithdraw,
        "consent" => Key::ActConsent,
        "acceptFunding" => Key::ActAcceptFunding,
        "setPayout" => Key::DxKPayout,
        _ => Key::DxOther,
    })
}

fn period_word(w: Word) -> &'static str {
    match w {
        Word::Paid => t(Key::OutcomePaid),
        Word::ByDeposit => t(Key::PeByDeposit),
        Word::ByClaim => t(Key::PeByClaim),
        Word::WrittenOff => t(Key::PeWrittenOff),
        _ => t(Key::ExNoTerminal),
    }
}

fn outcome(word: Option<&str>) -> &'static str {
    t(match word {
        Some("paid") => Key::OutcomePaid,
        Some("executed") => Key::OutcomeExecuted,
        Some("ruled") => Key::OrdersWordRuled,
        Some("settled") => Key::OrdersWordSettled,
        Some("lapsed") => Key::OutcomeLapsed,
        Some("noJudge") => Key::OutcomeNoJudge,
        _ => Key::DxOpenYet,
    })
}

fn state_cell(s: Option<State>) -> Cell {
    match s {
        Some(State::Pass) => Cell::of(Para::checked(t(Key::DxMatch))),
        Some(State::Mismatch) => Cell::text(t(Key::DxDiffer)),
        Some(State::Unread) => Cell::text(t(Key::DxUnread)),
        None => Cell::empty(),
    }
}

pub fn worst<'i>(items: impl Iterator<Item = &'i Item>) -> Option<State> {
    items.map(|x| x.state).reduce(|a, b| match (a, b) {
        (State::Mismatch, _) | (_, State::Mismatch) => State::Mismatch,
        (State::Unread, _) | (_, State::Unread) => State::Unread,
        _ => State::Pass,
    })
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn int(v: &Value, k: &str) -> u64 {
    match v.get(k) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    }
}

fn rows_in<'v>(v: &'v Value, k: &str) -> &'v [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn bytes<'f>(files: &'f [(String, Vec<u8>)], name: &str) -> &'f [u8] {
    files.iter().find(|(n, _)| n == name).map_or(&[], |(_, b)| b)
}

struct Ruling {
    seat: u64,
    id: String,
    said: String,
    ruled: bool,
}

fn rulings(d: &Dossier, files: &[(String, Vec<u8>)]) -> Vec<Ruling> {
    let seats = d.index.seats.iter().filter(|s| s.entry_id.is_some());
    let one = |(s, r): (&miknah_dossier::index::SeatRow, &FileRef)| {
        let e = miknah_galeed::entry::accept(bytes(files, &r.name)).ok()?;
        let ruled = e.body_of_type(miknah_galeed::body::JUDGMENT);
        let body = ruled.or_else(|| e.body_of_type(miknah_galeed::body::RESIGNATION))?;
        let said = match body {
            Value::Obj(m) => m.iter().filter(|(k, _)| k.ends_with("_md")).filter_map(|(_, v)| v.as_str()).filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join("\n\n"),
            _ => String::new(),
        };
        Some(Ruling { seat: s.seat, id: r.sha256.clone(), said, ruled: ruled.is_some() })
    };
    seats.zip(&d.index.entries).filter_map(one).collect()
}

pub fn file_said(name: &str, d: &Dossier, files: &[(String, Vec<u8>)]) -> String {
    named(name, d, &rulings(d, files))
}

fn named(name: &str, d: &Dossier, rulings: &[Ruling]) -> String {
    let nth = |head: &str| name.strip_prefix(head).and_then(|x| x.split('.').next()).and_then(|x| x.parse::<usize>().ok());
    let terms = &d.chain.pack.payload.terms;
    if name == lit::DOSSIER_INDEX_FILE {
        return t(Key::EvIndex).into();
    }
    if let Some(i) = nth("class-") {
        return terms.claim_types.get(i).and_then(|c| c.title.clone()).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| filln(Key::DxFileClass, &[&(i + 1).to_string()]));
    }
    if let Some(i) = nth("annex-") {
        return terms.annexes.get(i).map(|a| a.name.clone()).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| filln(Key::DxFileAnnex, &[&(i + 1).to_string()]));
    }
    if let Some(i) = nth("amendment-") {
        return filln(Key::AmN, &[&i.to_string()]);
    }
    if let Some(i) = nth("unlisted-entry-") {
        return filln(Key::DxFileOdd, &[&(i + 1).to_string()]);
    }
    if let Some(i) = nth("entry-") {
        let r = rulings.get(i);
        let k = if r.is_some_and(|r| !r.ruled) { Key::DxFileResign } else { Key::DxFileRuling };
        return filln(k, &[&r.map_or(i as u64, |r| r.seat + 1).to_string()]);
    }
    t(match name {
        "terms.md" => Key::DxFileTerms,
        "payload.json" => Key::NavOffers,
        "receipt.json" => Key::RcTitle,
        _ => Key::OrdersFileSheet,
    })
    .into()
}

pub fn finger(files: &[(String, Vec<u8>)]) -> String {
    hex_encode(&sha256(bytes(files, lit::DOSSIER_INDEX_FILE))).trim_start_matches("0x").to_string()
}

pub fn render(files: &[(String, Vec<u8>)], d: &Dossier, f: &Facts<'_>) -> Result<Vec<u8>, String> {
    let (doc, title) = compose(files, d, f)?;
    doc.finish(&title)
}

fn noted(e: &miknah_amend::envelope::Envelope) -> String {
    let said = miknah_amend::compose::note_of(&e.document);
    let said = if said.trim().is_empty() { e.amendment.note.clone().unwrap_or_default() } else { said };
    let said = said.lines().map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    if said.is_empty() { t(Key::DxNoAmendRow).to_string() } else { said }
}

fn faint(fl: &mut Flow, s: &str) {
    fl.gap(mm(2.4));
    fl.para(&Para::faint(s), flow::left(), flow::width());
}

pub fn compose(files: &[(String, Vec<u8>)], d: &Dossier, f: &Facts<'_>) -> Result<(crate::pdf::Doc, String), String> {
    let (ix, pack) = (&d.index, &d.chain.pack);
    let terms = &pack.payload.terms;
    let sum = |raw: &str| money(raw, &f.coin);
    let finger = finger(files);
    let rulings = rulings(d, files);
    let title = t(Key::AcDossierRow).to_string();
    let name = miknah_terms::compose::title_of(&pack.payload.document).unwrap_or_default();
    let mut fl = Flow::new()?;
    fl.masthead(&title, &[name, exported_by(f.seat, f.now)]);

    fl.section(1, t(Key::QueueColContract), true);
    let closed = ix.value.get("terminal").map(|v| text(v, "name")).unwrap_or_default();
    let counts = filln(Key::DxCounts, &State::ALL.map(|s| report::count(f.report, s).to_string()).each_ref().map(String::as_str));
    let check = match worst(f.report.iter()) {
        Some(State::Pass) => Cell::of(Para::checked(t(Key::DxAllMatch))),
        s => state_cell(s),
    };
    fl.kv(vec![
        (t(Key::KiContract).into(), Cell::mono(&ix.contract_id)),
        (t(Key::AcAt).into(), Cell::mono(&ix.instance)),
        (t(Key::SetNetwork).into(), Cell::text(&network(ix.chain_id))),
        (t(Key::DxEnd).into(), Cell::text(&ended(&closed))),
        (t(Key::DxChainCheck).into(), check.note(&counts)),
        (t(Key::DxFinger).into(), Cell::mono(&finger).note(t(Key::DxFingerNote))),
    ]);

    fl.section(2, t(Key::DxParties), false);
    let mut rows = vec![
        (t(Key::IdSeatAuthor).to_string(), Cell::mono(&terms.serving_key).note(&format!("{} {} \u{b7} {} {}", t(Key::SetPayout), terms.serving_payout, t(Key::WlVault), terms.serving_fund))),
        (t(Key::IdSeatGrantee).to_string(), Cell::mono(&pack.receipt.paying_key).note(&format!("{} {}", t(Key::WlVault), pack.receipt.paying_fund))),
    ];
    for s in &ix.seats {
        let of = s.claim.map_or_else(|| t(Key::JgStanding).to_string(), |n| filln(Key::CardClaimN, &[&(n + 1).to_string()]));
        rows.push((t(Key::PlCands).into(), Cell::mono(&s.judge).note(&filln(Key::DxSeatOf, &[&(s.seat + 1).to_string(), &of]))));
    }
    fl.kv(rows);

    fl.section(3, t(Key::EvTerms), false);
    fl.kv(vec![
        (t(Key::CardDues).into(), Cell::text(&sum(&terms.fee.to_dec()))),
        (t(Key::CardPeriodLong).into(), Cell::text(&lasts(terms.period))),
        (t(Key::TpTiming).into(), Cell::text(t(if terms.in_advance { Key::TpAdvance } else { Key::TpArrears }))),
        (t(Key::CardNotice).into(), Cell::text(&filln(Key::TvPeriodsN, &[&terms.notice.to_string()]))),
        (t(Key::OrdersKvBond).into(), Cell::text(&sum(&f.live.escrow.deposit_target.to_dec()))),
        (t(Key::TpBond).into(), Cell::text(&sum(&terms.bond.to_dec()))),
        (t(Key::DxTermsHash).into(), Cell::mono(&hex_encode(&terms.terms_hash))),
    ]);
    let head = [Key::CardClaimType, Key::TyClaimant, Key::TpClaimWindow, Key::CdNoJudge].map(|k| (t(k).to_string(), false));
    let types: Vec<Row> = terms
        .claim_types
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let named = c.title.clone().filter(|x| !x.trim().is_empty()).unwrap_or_else(|| filln(Key::TvTypeN, &[&(i + 1).to_string()]));
            let side = if c.claimant == 0 { Key::IdSeatAuthor } else { Key::IdSeatGrantee };
            Row::of(vec![Cell::text(&named), Cell::text(t(side)), Cell::text(&lasts(c.claim_window)), Cell::text(&filln(Key::TpRungN, &[&c.no_judge_rung.to_string()]))]).hashed(&c.class_hash)
        })
        .collect();
    fl.table(&[0.0, mm(30.0), mm(34.0), mm(40.0)], Some(&head), &types);
    let body = miknah_terms::compose::prose_of(&pack.payload.document);
    if !body.trim().is_empty() {
        fl.sub(t(Key::DxFrozen));
        fl.gap(mm(2.4));
        fl.prose(&body, flow::BODY, flow::BODY_LH, mm(1.6));
    }

    fl.section(4, t(Key::DxConsents), false);
    let signed = [pack.payload.sig.as_deref().is_some_and(|x| !x.is_empty()), !pack.receipt.sig.is_empty()];
    let way = |on: bool| if on { Cell::of(Para::checked(t(Key::DxSignedOk))) } else { Cell::text(t(Key::DxByCall)) };
    let place = |on: bool, k: Key| Cell::text(t(if on { k } else { Key::DxSeeTxs }));
    let head = [Key::DxParty, Key::CandsWay, Key::DxWhere].map(|k| (t(k).to_string(), false));
    fl.table(&[flow::label_w(), mm(55.0), 0.0], Some(&head), &[Row::of(vec![Cell::label(t(Key::IdSeatAuthor)), way(signed[0]), place(signed[0], Key::DxInOffer)]), Row::of(vec![Cell::label(t(Key::IdSeatGrantee)), way(signed[1]), place(signed[1], Key::DxInReceipt)])]);
    if signed.contains(&true) {
        fl.note(t(Key::DxSigsNote));
    }

    fl.section(5, t(Key::CardSeq), false);
    let registered = |n: u64| f.report.iter().any(|x| x.item == Name::Link && x.row == Some(n));
    let amends: Vec<Row> = d
        .envelopes
        .iter()
        .enumerate()
        .filter_map(|(i, b)| miknah_amend::envelope::envelope(b).ok().map(|e| (i as u64 + 1, e)))
        .map(|(n, e)| Row::of(vec![Cell::mono(&format!("#{n}")), Cell::text(&noted(&e)), Cell::text(t(if registered(n) { Key::AmRegistered } else { Key::DxNotRegistered }))]).hashed(&hex_encode(&e.amendment.hash)))
        .collect();
    if amends.is_empty() {
        faint(&mut fl, t(Key::DxNoAmend));
    } else {
        fl.table(&[mm(14.0), 0.0, mm(34.0)], Some(&[("#".into(), false), (t(Key::BoNote).into(), false), (t(Key::SetZkState).into(), false)]), &amends);
    }
    if let Some(n) = f.retired {
        fl.note(&filln(Key::DxRetired, &[&n.to_string()]));
    }

    fl.section(6, t(Key::DxPeriods), false);
    let done: Vec<Row> = f
        .periods
        .iter()
        .filter(|p| matches!(p.word, Word::Paid | Word::ByDeposit | Word::ByClaim | Word::WrittenOff))
        .map(|p| Row::of(vec![Cell::mono(&format!("#{}", p.n + 1)), Cell::text(&utc(p.due_at)), Cell::figure(&figure(&p.dues.to_dec(), f.coin.1)), Cell::figure(&p.standby.filter(|x| !x.is_zero()).map_or_else(|| "\u{2014}".to_string(), |x| figure(&x.to_dec(), f.coin.1))), Cell::text(period_word(p.word))]))
        .collect();
    if done.is_empty() {
        faint(&mut fl, t(Key::DxNoPeriods));
    } else {
        let head = [(t(Key::CardPeriod).to_string(), false), (format!("{} \u{b7} UTC", t(Key::DuDue)), false), (format!("{} \u{b7} {}", t(Key::CardDues), f.coin.0), true), (t(Key::CardStandby).to_string(), true), (t(Key::SetZkState).to_string(), false)];
        fl.table(&[mm(18.0), 0.0, mm(42.0), mm(32.0), mm(34.0)], Some(&head), &done);
    }

    fl.section(7, t(Key::DxClaims), false);
    if ix.claims.is_empty() && rulings.is_empty() {
        faint(&mut fl, t(Key::DxNoClaims));
    }
    for c in &ix.claims {
        let demand = f.live.claims.get(c.claim as usize).map(|x| sum(&x.demand.to_dec())).unwrap_or_default();
        let named = terms.claim_types.get(c.claim_type as usize).and_then(|x| x.title.clone()).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| filln(Key::TvTypeN, &[&(c.claim_type + 1).to_string()]));
        fl.kv(vec![(filln(Key::CardClaimN, &[&(c.claim + 1).to_string()]), Cell::text(&named)), (t(Key::CardRung).into(), Cell::text(&filln(Key::DxRungFiled, &[&c.rung.to_string(), &demand]))), (t(Key::CardOutcome).into(), Cell::text(outcome(c.outcome.as_deref())))]);
    }
    for r in &rulings {
        fl.sub(&format!("{} \u{b7} {}", t(if r.ruled { Key::DxRuling } else { Key::DxResignText }), filln(Key::DxSeatN, &[&(r.seat + 1).to_string()])));
        fl.gap(mm(2.4));
        fl.kv(vec![(t(Key::DxEntryId).into(), Cell::mono(&r.id))]);
        if !r.said.trim().is_empty() {
            fl.prose(&r.said, 9.6, 9.6 * 1.8, mm(2.0));
        }
    }

    fl.section(8, t(Key::DxTxs), false);
    let head = [(format!("{} \u{b7} UTC", t(Key::PeTime)), false), (t(Key::RcEvent).to_string(), false), (t(Key::DxBlock).to_string(), true), (t(Key::DxChainCheck).to_string(), true)];
    let of_row = |i: usize| f.report.iter().filter(move |x| x.row == Some(i as u64) && matches!(x.item, Name::RowTx | Name::RowTime | Name::RowKind));
    let txs: Vec<Row> = rows_in(&ix.value, "transactions")
        .iter()
        .enumerate()
        .map(|(i, x)| Row::of(vec![Cell::text(&utc(int(x, "timestamp"))), Cell::text(kind_said(&text(x, "kind"))), Cell::figure(&int(x, "block").to_string()), state_cell(worst(of_row(i))).right()]).hashed(&text(x, "tx")))
        .collect();
    fl.table(&[flow::label_w(), 0.0, mm(32.0), mm(28.0)], Some(&head), &txs);

    fl.section(9, t(Key::DxMoney), false);
    fl.kv(vec![(t(Key::DxEnd).into(), Cell::text(&ended(&closed)))]);
    match ix.value.get("terminal") {
        None => faint(&mut fl, t(Key::DxLater)),
        Some(v) => {
            let of = |k: &str| text(v, k);
            let paid = [(Key::FeServing, of("servingPaid")), (Key::FePaying, of("payingPaid")), (Key::FeJudge, of("judgePaid"))];
            let all = paid.iter().filter_map(|(_, x)| miknah_terms::u256::U256::from_dec(x)).fold(miknah_terms::u256::U256::ZERO, |a, b| miknah_standard::ladder::plus(&a, &b));
            let mut rows: Vec<Row> = paid.iter().map(|(k, x)| Row::of(vec![Cell::label(t(*k)), Cell::empty(), Cell::figure(&figure(x, f.coin.1))])).collect();
            rows.push(Row::total(vec![Cell::text(t(Key::CardTotal)).strong(), Cell::empty(), Cell::figure(&figure(&all.to_dec(), f.coin.1)).strong()]));
            fl.table(&[flow::label_w(), 0.0, mm(40.0)], Some(&[(t(Key::DxParty).into(), false), (String::new(), false), (format!("{} \u{b7} {}", t(Key::OrdersAmount), f.coin.0), true)]), &rows);
        }
    }

    fl.section(10, t(Key::DxCompliance), false);
    compliance(&mut fl, ix.value.get("compliance"));

    fl.section(11, t(Key::DxFiles), false);
    fl.note(&filln(Key::DxPack, &[f.zip]));
    originals(&mut fl, &files.iter().map(|(n, b)| (n.clone(), named(n, d, &rulings), hex_encode(&sha256(b)))).collect::<Vec<_>>());

    fl.section(12, t(Key::DxVerify), false);
    fl.list(&[t(Key::DxVerifyStep).to_string()]);
    fl.note(t(Key::DxNoSecrets));

    let running = format!("{title} \u{b7} {}", short(&ix.contract_id));
    Ok((fl.close(&running, &filln(Key::DxFoot, &[&finger])), title))
}

pub fn compliance(fl: &mut Flow, v: Option<&Value>) {
    let Some(v) = v else { return faint(fl, t(Key::DxNoCompliance)) };
    let mut rows = Vec::new();
    for (k, key) in [("serving_md", Key::DxServingId), ("paying_md", Key::DxPayingId), ("serial", Key::DxSerial)] {
        let said = text(v, k);
        rows.push((t(key).to_string(), Cell::text(&if said.trim().is_empty() { "\u{2014}".to_string() } else { said.lines().map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ") })));
    }
    fl.kv(rows);
    let conv = rows_in(v, "conversions");
    if !conv.is_empty() {
        fl.sub(t(Key::DxRates));
        let head = [(format!("{} \u{b7} UTC", t(Key::PeTime)), false), (t(Key::DxRateSource).to_string(), false), (t(Key::DxRate).to_string(), true)];
        let rows: Vec<Row> = conv
            .iter()
            .map(|x| {
                let rate = text(x, "rate");
                let shown = rate.split_once('/').and_then(|(a, b)| crate::num::ratio(a, b, 8)).unwrap_or_else(|| rate.clone());
                Row::of(vec![Cell::text(&utc(int(x, "at"))), Cell::mono(&text(x, "source")), Cell::figure(&shown)]).hashed(&text(x, "tx"))
            })
            .collect();
        fl.table(&[flow::label_w(), 0.0, mm(40.0)], Some(&head), &rows);
    }
    fl.note(t(Key::DxRateNote));
}

pub fn number(chain: u64, instance: &str) -> String {
    k7::order_number(chain, instance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_vault::lang::{set, Lang};

    #[test]
    fn the_note_an_amendment_was_signed_with_stands_in_the_paper() {
        use miknah_amend::{compose, envelope};
        set(Lang::Zh);
        let said = |note: Option<&str>| {
            let mut s = compose::Sheet::standing(3, "0".into(), "50".into(), 1);
            s.note = note.map(str::to_string);
            let (doc, _) = compose::document(11, "0x3333333333333333333333333333333333333333", &[7; 32], 2, &s).expect("written");
            let (b, _) = compose::envelope_bytes(&doc, None, None).expect("an envelope");
            noted(&envelope::envelope(&b).expect("reads"))
        };
        assert_eq!(said(Some("自下一期起多维护一台。\n\n另加一笔。")), "自下一期起多维护一台。 另加一笔。", "victim: one whose judge reads on paper that the change he signed had no word of why");
        assert_eq!(said(None), t(Key::DxNoAmendRow));
    }

    #[test]
    fn an_original_and_its_whole_hash_stand_on_one_line_in_either_tongue() {
        crate::pdf::faces_from(miknah_ui::fonts::embedded);
        for lang in [Lang::Zh, Lang::En] {
            set(lang);
            let said = [Key::EvIndex, Key::DxFileTerms, Key::NavOffers, Key::RcTitle].map(|k| t(k).to_string()).into_iter().chain([filln(Key::AmN, &["12"]), filln(Key::DxFileRuling, &["3"]), filln(Key::DxFileResign, &["3"])]);
            let files: Vec<_> = said.map(|w| ("unlisted-entry-0.json".to_string(), w, format!("0x{}", "8a".repeat(32)))).collect();
            let mut fl = Flow::new().unwrap();
            originals(&mut fl, &files);
            assert_eq!(fl.doc.drawn().iter().map(|p| flow::baselines(p)).sum::<usize>(), files.len() + 1, "victim: one who copies a hash off the paper and leaves its last letter behind: {lang:?}");
        }
        set(Lang::Zh);
    }
}
