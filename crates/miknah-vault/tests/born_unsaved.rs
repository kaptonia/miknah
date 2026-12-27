mod common;
use common::*;

use miknah_store::vault::Seat;

#[test]
fn a_vault_made_with_words_nobody_has_yet_copied_is_not_called_backed_up() {
    let d = scratch("made").join("data");
    std::fs::create_dir_all(&d).expect("the machine directory");
    let data = d.display().to_string();
    miknah_store::writer::machine_at(Some(d.with_extension("machine")));
    miknah_vault::kdf::set_light(None);
    let mut born = miknah_vault::vault::create(PIN, Seat::Serving, "主钥", None, NOW).expect("a vault in hand");
    born.write(&data).expect("a vault on disk");
    let mut s = miknah_vault::session::Session::locked(&data);
    s.unlock(PIN).expect("opens");
    let row = miknah_vault::records::seat_of(&born.address).expect("filed").0;
    assert!(!row.backed_words, "victim: one told his identity is backed up when its words were never shown to him, who then deletes it");
}
