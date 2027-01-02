use miknah_cli::answer::{ok, s};
use miknah_cli::fault::{Rows, R};
use miknah_cli::home::Ctx;
use miknah_cli::shared::Flags;
use miknah_literals::json::Out;

use crate::purse::{told, Purse};

pub fn install() {
    miknah_cli::walletport::install(run);
}

fn whole(rows: R<Rows>) -> R<Out> {
    rows.map(ok)
}

fn flows(p: &Purse<'_>, f: &Flags) -> R<Rows> {
    let mut m: Rows = Vec::new();
    if let Some(tx) = f.one("--tx") {
        p.c.writer_here()?;
        let chain = f.int("--from-chain")?.map_or_else(|| p.c.chain(), Ok)?;
        m.push(("found", s(p.find(chain, tx).map_err(told)?)));
    } else if f.on("--scan") {
        p.c.writer_here()?;
        m.push(("scanned", Out::A(p.scan().map_err(told)?.iter().map(crate::flows::Scanned::out).collect())));
    }
    let _ = crate::tx::fill(p);
    m.push(("flows", Out::A(p.rows().map_err(told)?.iter().map(crate::flows::Row::out).collect())));
    Ok(m)
}

fn bridge(p: &Purse<'_>, f: &Flags) -> R<Rows> {
    let from = f.int("--from-chain")?.map_or_else(|| p.c.chain(), Ok)?;
    p.bridge(from, f.need_int("--to-chain")?, f)
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> R<Out> {
    let p = || Purse::of(c);
    match verb {
        "wallet-balance" => crate::balance::balance(c),
        "wallet-tx" => crate::tx::answer(c, f),
        "wallet-send" => crate::send::send(c, f),
        "wallet-quote" => whole(p()?.quoted(c.chain()?, f)),
        "wallet-swap" => whole(p()?.swap(c.chain()?, f)),
        "wallet-swap-cancel" => whole(p()?.cancel(f.need("--flow")?, f)),
        "wallet-wrap" => whole(p()?.wrap(c.chain()?, false, f)),
        "wallet-unwrap" => whole(p()?.wrap(c.chain()?, true, f)),
        "wallet-allowance-revoke" => whole(p()?.revoke(c.chain()?, f)),
        "wallet-bridge" => whole(bridge(&p()?, f)),
        "wallet-bridge-next" => whole(p()?.next(f.need("--flow")?, f)),
        "wallet-flows" => whole(flows(&p()?, f)),
        _ => Err(miknah_cli::fault::Fault::State(verb.to_string())),
    }
}
