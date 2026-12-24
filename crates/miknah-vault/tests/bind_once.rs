mod common;

#[test]
fn the_data_root_binds_once_and_another_root_is_refused_by_name() {
    let base = common::scratch("bind-once");
    let (a, b) = (base.join("a"), base.join("b"));
    std::fs::create_dir_all(&a).expect("a");
    std::fs::create_dir_all(&b).expect("b");
    let (a_s, b_s) = (a.display().to_string(), b.display().to_string());
    let first = miknah_vault::records::bind(&a_s).expect("the first root binds");
    assert!(miknah_store::writer::same_place(&first, &a), "bound where asked");
    assert!(miknah_vault::records::bind(&a_s).is_ok(), "the same root again is the same binding");
    let other = miknah_vault::records::bind(&b_s).expect_err("another root is refused");
    assert_eq!(other.which(), Some(miknah_vault::fault::Known::HomeUnreachable), "refused by name");
    assert!(miknah_store::writer::same_place(&miknah_vault::home::machine_dir().expect("still bound"), &a), "the binding stays");
}
