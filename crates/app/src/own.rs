use std::path::Path;

pub fn home_follows(from: &Path, to: &Path) -> Result<(), crate::fault::Fault> {
    let _ = (from, to);
    Ok(())
}

pub fn door_cut(verb: &str, args: &[(String, String)]) -> crate::door::Cut {
    let Some((seat, bare)) = miknah_cli::verbwire::split(verb) else { return crate::door::Cut::default() };
    let given = |f: &str| args.iter().any(|(k, v)| k == f && !v.is_empty());
    let on = |f: &str| args.iter().any(|(k, v)| k == f && v == "true");
    let signs = miknah_cli::schema::signs(seat, bare, args);
    let reads = miknah_cli::schema::door_takes(seat, bare) && !signs && !miknah_cli::schema::writes(seat, bare) && !given("out");
    let look = on("send").then(|| crate::lang::both_of(|| crate::lang::fill1(crate::lang::Key::DoorLookWith, "direct-check")));
    crate::door::Cut { reads, look, tx: None }
}

pub use miknah_vault::chains::{index_by_hand, index_follows, index_prefilled};

pub type OwnStep = crate::nav::SeatStep;

pub const WALK: [crate::steps::Step; 6] = [
    crate::steps::Step::Pin,
    crate::steps::Step::Key,
    crate::steps::Step::Own(OwnStep::Network),
    crate::steps::Step::Own(OwnStep::Role),
    crate::steps::Step::Own(OwnStep::Tail),
    crate::steps::Step::Backup,
];

pub type OwnProgress = crate::nav::SeatDone;

pub const UPDATE_PAGE: &str = "https://api.github.com";

pub const UPDATE_REPO: &str = "kaptonia/miknah";

pub const UPDATE_PUBLISHER: &str = "0x3be672658efa08b9820bbebaf7c4f0e77433f878";

pub const UPDATE_DEPLOY: &str = "mainnet";

pub const UPDATE_REGISTRY: &str = registry_of(UPDATE_DEPLOY);

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn registry_of(name: &str) -> &'static str {
    let mut i = 0;
    while !same(crate::deploy::KNOWN[i].name, name) {
        i += 1;
    }
    crate::deploy::KNOWN[i].registry
}

pub fn update_host_taken() {
    if let Some(base) = miknah_literals::constants::update_host() {
        crate::update::set_source(Some(crate::update::Source { base, ..crate::update::source() }));
    }
}

pub const UPDATE_PACKAGES: [crate::update::Package; 7] = [
    update_row(crate::update::Form::Dmg, "macos", "aarch64", "MIKNAH-{v}-macos-arm64.dmg"),
    update_row(crate::update::Form::Pkg, "macos", "aarch64", "MIKNAH-{v}-macos-arm64.pkg"),
    update_row(crate::update::Form::Deb, "linux", "x86_64", "miknah-app_{v}_amd64.deb"),
    update_row(crate::update::Form::AppImage, "linux", "x86_64", "MIKNAH-{v}-x86_64.AppImage"),
    update_row(crate::update::Form::Zip, "windows", "x86_64", "MIKNAH-{v}-windows-x86_64.zip"),
    update_row(crate::update::Form::Msi, "windows", "x86_64", "MIKNAH-{v}-windows-x86_64.msi"),
    update_row(crate::update::Form::Source, "", "", "miknah-{v}-src.tar.gz"),
];

const fn update_row(form: crate::update::Form, os: &'static str, arch: &'static str, name: &'static str) -> crate::update::Package {
    crate::update::Package { form, os, arch, name }
}

pub fn machine_unread(e: miknah_os::machine::Unread) -> crate::fault::Fault {
    use crate::fault::{Fault, Known};
    use miknah_os::machine::Unread;
    match e {
        Unread::NoHome => Fault::known(Known::NoHomeDir, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail161).to_string())),
        Unread::PointerShape(p) => Fault::known(Known::MachineShape, p.display().to_string()),
        Unread::NotAbsolute(p) => Fault::known(Known::MachineShape, format!("{}={}", miknah_os::DATA_VAR, p.display())),
        Unread::Pointer(p, e) => crate::fault::classify(&e, &p.display().to_string()),
    }
}
