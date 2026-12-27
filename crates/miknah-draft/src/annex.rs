use miknah_literals::constants::ANNEXES_MAX;
use miknah_terms::compose::{self, Cells};
use miknah_terms::form;

use crate::bad::Bad;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    Full,
    Held,
    ClassDocument,
    TooLarge,
}

pub fn rows(cells: &Cells) -> Vec<(String, String)> {
    let rows = compose::cell(cells, "annexes").and_then(form::as_arr).unwrap_or(&[]);
    rows.iter()
        .filter_map(form::as_obj)
        .map(|m| {
            let of = |k: &str| m.iter().find(|(n, _)| n == k).and_then(|(_, v)| form::as_str(v)).unwrap_or_default().to_string();
            (of("name_md"), of("sha256"))
        })
        .collect()
}

pub fn lay(cells: &mut Cells, rows: &[(String, String)]) {
    use miknah_galeed::Value as V;
    let row = |(n, h): &(String, String)| V::Obj(vec![("name_md".into(), V::Str(n.clone())), ("sha256".into(), V::Str(h.clone()))]);
    compose::lay(cells, "annexes", V::Arr(rows.iter().map(row).collect()));
}

pub fn admit(held: &[(String, String)], classes: &[String], sha: &str, bytes_then: u64) -> Result<(), No> {
    if held.len() >= ANNEXES_MAX {
        return Err(No::Full);
    }
    if held.iter().any(|(_, h)| h.eq_ignore_ascii_case(sha)) {
        return Err(No::Held);
    }
    if classes.iter().any(|h| h.eq_ignore_ascii_case(sha)) {
        return Err(No::ClassDocument);
    }
    if bytes_then > miknah_literals::constants::FILE_MAX_BYTES {
        return Err(No::TooLarge);
    }
    Ok(())
}

pub fn name_of(file: &str) -> String {
    let stem = std::path::Path::new(file).file_stem().map(|s| s.to_string_lossy().trim().to_string()).unwrap_or_default();
    if stem.is_empty() { file.trim().to_string() } else { stem }
}

pub fn checked(cells: &Cells) -> Result<(), Bad> {
    let blank = rows(cells).iter().position(|(n, _)| n.trim().is_empty());
    match blank {
        Some(i) => Err(Bad { cell: "annexes".into(), token: Some("E_ANNEX_NAME".into()), kind: None, rung: None, why: format!("E_ANNEX_NAME({i})") }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_taken_once_never_as_a_class_document_and_never_past_what_travels() {
        let held = [("清单".to_string(), "0xaa".to_string())];
        let classes = ["0xCC".to_string()];
        let of = |sha: &str, bytes: u64| admit(&held, &classes, sha, bytes);
        assert_eq!((of("0xbb", 9), of("0xAA", 9), of("0xcc", 9)), (Ok(()), Err(No::Held), Err(No::ClassDocument)));
        let most = miknah_literals::constants::FILE_MAX_BYTES;
        assert_eq!((of("0xbb", most), of("0xbb", most + 1)), (Ok(()), Err(No::TooLarge)));
        let full: Vec<(String, String)> = (0..ANNEXES_MAX).map(|i| (i.to_string(), format!("{i}"))).collect();
        assert_eq!(admit(&full, &[], "0xbb", 9), Err(No::Full));
    }

    #[test]
    fn an_annex_takes_its_files_name_and_a_blank_one_is_refused() {
        assert_eq!((name_of("设备 清单.pdf").as_str(), name_of(".gitignore").as_str(), name_of("a.b.c").as_str()), ("设备 清单", ".gitignore", "a.b"));
        let mut c = Cells::new();
        lay(&mut c, &[("一".into(), "0xaa".into()), ("  ".into(), "0xbb".into())]);
        assert_eq!(checked(&c).err().map(|b| b.why).as_deref(), Some("E_ANNEX_NAME(1)"), "victim: a payer shown an annex with no name to tell it by");
        lay(&mut c, &[("一".into(), "0xaa".into())]);
        assert!(checked(&c).is_ok() && rows(&c).len() == 1);
    }
}
