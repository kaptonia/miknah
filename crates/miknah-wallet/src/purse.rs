use std::cell::RefCell;

use miknah_chain::{view, Net};
use miknah_cli::fault::{Fault, R};
use miknah_cli::home::Ctx;
use miknah_cli::send::Sending;
use miknah_standard::chain::Asked;
use miknah_terms::u256::U256;
use miknah_vault::sign::Signer;

pub type Said = (String, String);

pub const E_FLOW_KEY_SHORT: &str = "E_FLOW_KEY_SHORT";

pub fn said(f: &Fault) -> Said {
    (f.token().to_string(), f.detail())
}

pub fn of_chain(f: miknah_chain::Fault) -> Said {
    said(&f.into())
}

pub fn of_standard(f: miknah_standard::fault::Fault) -> Said {
    said(&f.into())
}

pub fn down(token: &str, why: impl Into<String>) -> Fault {
    Fault::down("W2", token, why)
}

pub fn told((token, why): Said) -> Fault {
    down(&token, why)
}

pub struct Purse<'a> {
    pub c: &'a Ctx,
    pub me: String,
    pub writes: bool,
    nets: RefCell<Vec<(u64, Result<Net, Said>)>>,
}

impl<'a> Purse<'a> {
    pub fn of(c: &'a Ctx) -> R<Purse<'a>> {
        Ok(Purse { c, me: c.who()?, writes: c.writer_here().is_ok(), nets: RefCell::new(Vec::new()) })
    }

    pub fn net(&self, chain: u64) -> Result<Net, Said> {
        if let Some((_, got)) = self.nets.borrow().iter().find(|(c, _)| *c == chain) {
            return got.clone();
        }
        let got = self.c.net(chain).map_err(|f| said(&f));
        self.nets.borrow_mut().push((chain, got.clone()));
        got
    }

    pub fn need(&self, chain: u64) -> R<Net> {
        self.net(chain).map_err(told)
    }

    pub fn run(&self, chain: u64) -> R<Sending<'a>> {
        self.c.writer_here()?;
        Ok(Sending { c: self.c, net: self.need(chain)?, who: self.c.who_on(chain)? })
    }

    pub fn as_key(&self, chain: u64, key: &str) -> R<(Sending<'a>, Signer)> {
        let run = self.run(chain)?;
        if run.who.eq_ignore_ascii_case(key) {
            let signer = self.c.signer(chain, miknah_vault::sign::Purpose::Send)?;
            return Ok((run, signer));
        }
        self.c.left_to_the_desktop()?;
        let signer = Signer::former(self.c.session()?, key, &self.me).map_err(|_| down(crate::cross::E_FLOW_NOT_HELD, format!("这一条要由钥 {key} 签,本机没有这把钥")))?;
        Ok((Sending { who: key.to_ascii_lowercase(), ..run }, signer))
    }

    pub fn covers(&self, run: &Sending<'_>, deed: &miknah_chain::send::Deed, m: &mut Vec<(&'static str, miknah_literals::json::Out)>) -> R<u128> {
        use miknah_cli::answer::s;
        let chain = run.net.chain();
        let payer = self.run(chain)?;
        if payer.who.eq_ignore_ascii_case(&run.who) {
            m.push(("fee", s(run.afford(deed, &[])?.to_string())));
            return Ok(0);
        }
        let need = miknah_chain::send::price(&run.net, &miknah_standard::order::addr_of("发送者", &run.who)?, deed, height(&run.net)?)?.need_wei;
        let have = miknah_standard::money::wei(&native(&run.net, &run.who)?).unwrap_or(u128::MAX);
        let lack = if have >= need { 0 } else { need.saturating_add(need / 4) - have };
        m.extend([("fee", s(need.to_string())), ("from", s(&run.who)), ("paid", s(lack.to_string()))]);
        if lack > 0 {
            let short = |e: Fault| if crate::send::short(&e) { down(E_FLOW_KEY_SHORT, e.detail()).with(vec![("next", s(miknah_cli::fault::GASLESS))]) } else { e };
            let need = payer.afford(&miknah_cli::rotate::former::gift(&run.who, 0)?, &[]).map_err(short)?.saturating_add(lack);
            let have = miknah_standard::money::wei(&native(&run.net, &payer.who)?).unwrap_or(u128::MAX);
            if have < need {
                return Err(short(miknah_cli::send::short_of_gas(chain, &payer.who, have, need)));
            }
        }
        Ok(lack)
    }

    pub fn tops_up(&self, chain: u64, key: &str, lack: u128) -> R<()> {
        if lack == 0 { Ok(()) } else { miknah_cli::rotate::former::tops_up(self.c, chain, key, lack) }
    }
}

pub fn height(net: &Net) -> R<u64> {
    Ok(view::height(net)?.0)
}

pub fn asked(net: &Net) -> R<Asked<'_>> {
    Ok(Asked { net, at: height(net)? })
}

pub fn native(net: &Net, who: &str) -> R<U256> {
    miknah_cli::rotate::list::native(net, who, height(net)?)
}

pub fn chain_now(net: &Net) -> R<u64> {
    Ok(view::now(net, height(net)?)?.0.timestamp)
}

pub fn has_code(net: &Net, at: &str) -> R<bool> {
    Ok(!view::code(net, at, height(net)?)?.0.is_empty())
}

pub fn over(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == core::cmp::Ordering::Greater
}
