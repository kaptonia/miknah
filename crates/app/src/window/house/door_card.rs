use super::*;
use crate::house::card::{Card, Shown};

const SHEET: &str = "door-ask";

impl Win {
    pub(super) fn door_card(&mut self, ctx: &egui::Context) {
        let Some(q) = crate::house::approve::awaiting(&self.shell).cloned() else { return };
        if self.own_sheet_up() {
            return;
        }
        if !self.shell.vault.absent() && crate::window::chrome::chord(ctx, egui::Key::L) {
            self.lock_now(motion::now(ctx));
            return;
        }
        let Some(card) = crate::house::approve::awaiting_card(&self.shell).cloned() else { return };
        let flags = q.args.iter().map(|(k, v)| format!("--{k} {v}")).collect::<Vec<_>>().join("\n");
        let warn = crate::house::card::warning(&q);
        let action = crate::house::card::action_line(&q);
        let (_, go, back) = Self::sheet_with(ctx, SHEET, miknah_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, t(Key::DoorAskTitle), "");
            let lines = lines(&action, &card);
            let all: Vec<(&str, kv::Val)> = lines.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            kv::kv(ui, &all);
            if let Some(s) = card.shown.as_ref().and_then(|s| s.refused.as_ref()) {
                Self::sheet_said(ui, "door-refused", Some(s));
            }
            if card.was.is_some() {
                states::banner(ui, states::Banner::Warn, t(Key::DoorCardChanged), |_| ());
            }
            let asked = [(t(Key::DoorAskFlags), whole_val(ui, &format!("{}\n{flags}", q.verb)))];
            let copied = card::form(ui, |ui, f| {
                let (detail, widest) = detail_rows_of(ui, &asked);
                f.details(ui, "door-ask-details", t(Key::SetEvidence), &detail, widest)
            });
            tell_copied(ui.ctx(), copied);
            Self::sheet_keys(keys, t(Key::DoorAskDecline), Some((t(Key::DoorAskApprove), Role::Commit, card.ready() && !card.asked)));
            keys.note = warn.clone().unwrap_or_default();
        });
        if go {
            self.step(Step::DoorApprove, &[]);
        } else if back {
            self.step(Step::DoorDecline, &[]);
        }
    }
}

fn lines(action: &str, card: &Card) -> Vec<(String, kv::Val)> {
    let mut all = vec![(t(Key::DoorAskVerb).to_string(), kv::Val::text(action))];
    let Some(Shown { lines, .. }) = &card.shown else {
        all.push((t(Key::SetEvidence).to_string(), kv::Val::Quiet("\u{2026}".into())));
        return all;
    };
    let was = card.was.as_ref().map(|w| w.lines.as_slice()).unwrap_or_default();
    for (i, l) in lines.iter().enumerate() {
        let before = was.get(i).filter(|w| w.label == l.label && w.value != l.value);
        let value = before.map_or_else(|| l.value.clone(), |w| format!("{} \u{b7} {}", l.value, fill1(Key::DoorCardWas, &w.value)));
        all.push((l.label.clone(), if l.mono { kv::Val::Mono(value) } else { kv::Val::Text(value) }));
    }
    all
}
