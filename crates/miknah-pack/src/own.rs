use crate::windows::Own;

pub const WINDOWS: Own = Own {
    product: "Miknah",
    publisher: "Kaptonia",
    folder: "Miknah",
    menu: "Miknah",
    registry: r"Software\Kaptonia\Miknah",
    upgrade: "B3649673-DE71-4EA9-84ED-D272126CDF97",
    menu_id: "9DA5F042-14D5-4ED1-858F-692FF2820D14",
    desktop_id: "5DC72E90-AF55-40E4-BDEA-C3D2397AAE38",
    machine_path_id: "16F55AC8-0C97-4CFE-BE37-0D8B654F1DE5",
    user_path_id: "7858D63D-39E2-4EBE-BF05-1ECB684282F9",
    url: "https://github.com/kaptonia/miknah",
    stem: "MIKNAH",
    window_exe: "miknah-app.exe",
    cli_exe: "miknah-cli.exe",
    data: "MIKNAH",
    licences: LICENCES,
};

pub const LICENCES: &[&str] = &["LICENSE-NOTICE", "LICENSE", "LICENSE-CC0"];

pub const RELEASE_FEATURES: &str = "app/real-notify";

#[cfg(test)]
mod tests {
    use super::RELEASE_FEATURES;

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn every_release_line_builds_with_the_one_release_feature_set_windows_included() {
        for script in ["packaging/macos/build.sh", "packaging/linux/build.sh", "packaging/linux/cross-build.sh"] {
            let text = std::fs::read_to_string(root().join(script)).unwrap_or_else(|e| panic!("{script}: {e}"));
            assert!(text.lines().any(|l| l.trim() == format!("FEATURES={RELEASE_FEATURES}")), "{script} builds with the release features");
        }
        let windows = std::fs::read_to_string(root().join("crates/miknah-pack/src/windows.rs")).expect("windows.rs");
        let build = windows.lines().find(|l| l.contains(r#"["build", "--release", "--locked", "--target", target"#)).expect("the Windows build command");
        assert!(build.contains(r#""--features", crate::own::RELEASE_FEATURES"#), "victim: one who installed the Windows package, gets no system notification and finds each notice written in plain text into the data folder: {build}");
    }
}

