use std::path::{Path, PathBuf};

use miknah_literals::literals as lit;

pub const APP_DIR: &str = "Miknah.app";
pub const CONTENTS: &str = miknah_os::BUNDLE_CONTENTS;
pub const MACOS: &str = miknah_os::BUNDLE_CODE;
pub const RESOURCES: &str = miknah_os::BUNDLE_RESOURCES;
pub const INFO_PLIST: &str = "Info.plist";
pub const EXECUTABLE: &str = crate::house::WRITER;

pub const CLI: &str = miknah_os::cli_path::NAME;
pub const BUNDLE_NAME: &str = crate::app_name::APP_NAME;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub app: String,
    pub plist: String,
    pub exe: String,
    pub cli: String,
}

pub const PLIST_TEMPLATE: &str = include_str!("../../../../packaging/macos/Info.plist");

pub fn info_plist() -> String {
    let own = format!(
        concat!(
            "  <key>CFBundleURLTypes</key>\n",
            "  <array>\n",
            "    <dict>\n",
            "      <key>CFBundleURLName</key>\n      <string>{id}</string>\n",
            "      <key>CFBundleURLSchemes</key>\n",
            "      <array>\n        <string>{scheme}</string>\n      </array>\n",
            "    </dict>\n",
            "  </array>\n",
            "  <key>UTExportedTypeDeclarations</key>\n",
            "  <array>\n",
            "    <dict>\n",
            "      <key>UTTypeIdentifier</key>\n      <string>{uti}</string>\n",
            "      <key>UTTypeDescription</key>\n      <string>{name} document</string>\n",
            "      <key>UTTypeConformsTo</key>\n",
            "      <array>\n        <string>public.data</string>\n      </array>\n",
            "      <key>UTTypeTagSpecification</key>\n",
            "      <dict>\n",
            "        <key>public.filename-extension</key>\n",
            "        <array>\n          <string>{ext}</string>\n        </array>\n",
            "        <key>public.mime-type</key>\n        <string>{mime}</string>\n",
            "      </dict>\n",
            "    </dict>\n",
            "  </array>\n",
            "  <key>CFBundleDocumentTypes</key>\n",
            "  <array>\n",
            "    <dict>\n",
            "      <key>CFBundleTypeName</key>\n      <string>{name} document</string>\n",
            "      <key>CFBundleTypeRole</key>\n      <string>Editor</string>\n",
            "      <key>LSHandlerRank</key>\n      <string>Owner</string>\n",
            "      <key>LSItemContentTypes</key>\n",
            "      <array>\n        <string>{uti}</string>\n      </array>\n",
            "    </dict>\n",
            "  </array>\n",
            "  <key>LSEnvironment</key>\n",
            "  <dict>\n",
            "    <key>{envkey}</key>\n    <string>{envval}</string>\n",
            "  </dict>\n",
            "</dict>\n</plist>"
        ),
        id = lit::BUNDLE_ID,
        scheme = lit::URL_SCHEME,
        uti = lit::DOCUMENT_UTI,
        name = BUNDLE_NAME,
        ext = lit::DOCUMENT_EXT,
        mime = lit::DOCUMENT_MIME,
        envkey = crate::house::seam::ENV_LAUNCH,
        envval = crate::house::seam::V_WINDOW,
    );
    PLIST_TEMPLATE.replace("@VERSION@", crate::about::version()).replacen("</dict>\n</plist>", &own, 1)
}

fn copied(from: &Path, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    std::fs::copy(from, to).map_err(|e| format!("拷不进 {}:{e}", to.display()))?;
    miknah_os::make_executable(to).map_err(|e| format!("{}:{e}", to.display()))
}

pub fn lay_out(at: &str, from: &Path) -> Result<Laid, String> {
    let app = PathBuf::from(at).join(APP_DIR);
    let contents = app.join(CONTENTS);
    let macos = contents.join(MACOS);
    let cli_from = from.with_file_name(CLI);
    if !cli_from.is_file() {
        return Err(format!("{} 旁边没有 {CLI}:命令行进不了包", from.display()));
    }
    for d in [&macos, &contents.join(RESOURCES)] {
        std::fs::create_dir_all(d).map_err(|e| format!("建不出 {}:{e}", d.display()))?;
    }
    let plist = contents.join(INFO_PLIST);
    std::fs::write(&plist, info_plist()).map_err(|e| format!("写不下 {}:{e}", plist.display()))?;
    let (exe, cli) = (macos.join(EXECUTABLE), macos.join(CLI));
    copied(from, &exe)?;
    copied(&cli_from, &cli)?;
    let said = |p: &Path| p.display().to_string();
    Ok(Laid { app: said(&app), plist: said(&plist), exe: said(&exe), cli: said(&cli) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plist_names_the_product_its_links_and_its_documents() {
        let x = info_plist();
        let pair = |k: &str, v: &str| x.contains(&format!("<key>{k}</key>\n  <string>{v}</string>"));
        assert!(pair("CFBundleIdentifier", lit::BUNDLE_ID) && pair("CFBundleName", BUNDLE_NAME) && pair("CFBundleExecutable", EXECUTABLE) && pair("CFBundleShortVersionString", crate::about::version()), "{x}");
        assert!(!x.contains('@') && x.trim_end().ends_with("</dict>\n</plist>") && x.matches("<plist ").count() == 1);
        assert!(x.contains("<key>CFBundleURLSchemes</key>\n      <array>\n        <string>miknah</string>"), "victim: one who clicks a contract link and nothing opens");
        assert_eq!(x.matches(&format!("<string>{}</string>", lit::DOCUMENT_UTI)).count(), 2, "victim: one who double-clicks an offer and is asked which program to use");
        assert!(x.contains("<key>public.filename-extension</key>\n        <array>\n          <string>miknah</string>") && x.contains(&format!("<string>{}</string>", lit::DOCUMENT_MIME)));
        assert!(x.contains(&format!("<key>{}</key>\n    <string>{}</string>", crate::house::seam::ENV_LAUNCH, crate::house::seam::V_WINDOW)));
    }

    #[test]
    fn a_bundle_is_laid_with_both_programs_and_none_without_the_command_line() {
        let d = std::env::temp_dir().join(format!("miknah-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("from")).expect("a folder");
        let from = d.join("from").join(EXECUTABLE);
        std::fs::write(&from, b"window").expect("written");
        let at = d.join("at").display().to_string();
        assert!(lay_out(&at, &from).is_err_and(|e| e.contains(CLI)) && !d.join("at").exists());
        std::fs::write(from.with_file_name(CLI), b"line").expect("written");
        let laid = lay_out(&at, &from).expect("laid");
        assert_eq!((std::fs::read(&laid.exe).expect("reads"), std::fs::read(&laid.cli).expect("reads")), (b"window".to_vec(), b"line".to_vec()));
        assert!(Path::new(&laid.plist).ends_with("Miknah.app/Contents/Info.plist") && std::fs::read_to_string(&laid.plist).is_ok_and(|x| x == info_plist()));
        let _ = std::fs::remove_dir_all(&d);
    }
}
