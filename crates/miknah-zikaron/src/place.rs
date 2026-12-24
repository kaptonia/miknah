use std::ffi::OsString;
use std::path::{Path, PathBuf};

use miknah_literals::literals as k7;

use crate::fault::{Fault, R};

pub fn base() -> R<String> {
    base_from(std::env::var_os(k7::ZIKARON_DATA_VAR), miknah_os::user_home()).map(|p| p.to_string_lossy().into_owned()).ok_or_else(|| Fault::Io("系统没给出家目录,找不到 ZIKARON 的数据夹".into()))
}

fn base_from(named: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    named.map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.map(|h| default_of(&h)))
}

#[cfg(not(windows))]
fn default_of(home: &Path) -> PathBuf {
    home.to_path_buf()
}

#[cfg(windows)]
fn default_of(home: &Path) -> PathBuf {
    miknah_os::app_data_dir(home).with_file_name(k7::ZIKARON_APP_FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zikarons_folder_is_the_one_its_variable_names_or_its_own_default() {
        let (home, named) = (std::env::temp_dir().join("someone"), std::env::temp_dir().join("elsewhere"));
        let of = |v: Option<&str>| base_from(v.map(OsString::from), Some(home.clone()));
        assert_eq!(of(named.to_str()), Some(named));
        let own = if cfg!(windows) { home.join("AppData").join("Local").join("ZIKARON") } else { home.clone() };
        for v in [None, Some(""), Some("relative/place")] {
            assert_eq!(of(v), Some(own.clone()), "victim: one whose kits are looked for beside whatever folder the command was run in: {v:?}");
        }
        assert_eq!(base_from(None, None), None, "no home: said, not guessed");
    }
}
