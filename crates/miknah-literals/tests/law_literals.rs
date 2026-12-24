use miknah_literals::constants as k;
use miknah_literals::literals as lit;

fn base(rel: &str) -> String {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base").join(rel);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

fn spelled_types(doc: &str) -> Vec<String> {
    base(doc).lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.ends_with(')') && l.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && l.contains('(') && !l.contains(' ') | l.contains(',') | l.contains("claim)")).map(str::to_string).collect()
}

#[test]
fn the_fifteen_type_strings_are_the_ones_the_laws_spell() {
    let mut law = spelled_types("docs/miknah-terms-v1.md");
    law.extend(spelled_types("docs/miknah-amendment-v1.md"));
    let mut own: Vec<String> = lit::TYPE_STRINGS.iter().map(|s| s.to_string()).collect();
    law.sort();
    own.sort();
    assert_eq!(own, law, "victim: one whose signature the contract refuses because one type is spelled otherwise");
}

#[test]
fn each_encoded_type_hashes_to_the_value_a_signer_shows() {
    let want = [
        (lit::TYPE_RUNG, "0x180df131825f32b2d231f8779d932e340e559db061646037645b8d249cae0d3c"),
        (lit::TYPE_CLAIM_TYPE, "0x8e10f1d685174dd3b0802be014b03e291501d52025a4e1031d5e30a883faaf40"),
        (lit::TYPE_CANDIDATE, "0x8e885cf8494a66d3a35c3aa93a3c5b6fdb2f13ef5faeb063b0bc1fe14497d491"),
        (lit::TYPE_OFFER, "0xbf87b6b50143754cfc45767dd1fde88ad93940306d387bd66a43e57bb0c79f2e"),
        (lit::TYPE_CONTRACT_TERMS, "0xfb25e8d6c7de5ef53ef63432f5115938860bc3e917e83edd1289271dc679ee26"),
        (lit::TYPE_EIP712_DOMAIN, "0x8b73c3c69bb8fe3d512ecc4cf759cc79239f7b179b0ffacaa9a75d522b39400f"),
        (lit::TYPE_FILE_CLAIM, "0x0c654d309276240da4f4ed2cf656ce1d18be8fd43f66353074172bb28eb416b9"),
        (lit::TYPE_SETTLE, "0x28ea3a59b8ead7b745c208c8a18eba02b1d0443d820d3991b5d94e4df2b51b37"),
        (lit::TYPE_ITEM, "0xe2e0a7d03a4d3dcce77802923cdd5c2b7b564e194af21ff1d4e93fe7597f555c"),
        (lit::TYPE_AMENDMENT, "0x7dfd6e2674626b41d46693ce6ab3cee438d5ba19fbfe0aa12ae5d58b59a5adae"),
    ];
    for (own, hash) in want {
        assert_eq!(miknah::hexfmt::encode(&miknah::cryptox::keccak256(lit::encoded_type(own).as_bytes())), hash, "{}", lit::type_name(own));
    }
}

#[test]
fn the_quote_type_is_the_one_line_of_the_law_and_the_answer_of_the_contract() {
    let law = base("docs/miknah-terms-v1.md");
    let one_line: Vec<&str> = law.lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.starts_with("(address token,") && l.ends_with("autoAccept)")).collect();
    assert_eq!(one_line, vec![lit::QUOTE_TYPE], "victim: a judge whose published quote this product reads by another layout");
    let logic = base("miknah-standard/src/Miknah.sol");
    let answer = |f: &str| {
        let body = logic.split(&format!("function {f}()")).nth(1).and_then(|r| r.split_once('{')).and_then(|(_, r)| r.split_once('}')).map(|(b, _)| b.trim().to_string()).expect("the function's body");
        body.strip_prefix("return ").and_then(|r| r.strip_suffix(';')).expect("one return").to_string()
    };
    assert_eq!(answer("quoteType"), "QUOTE_TYPE");
    let stated = logic.split("constant QUOTE_TYPE =").nth(1).and_then(|r| r.split('"').nth(1)).expect("the constant the function returns");
    assert_eq!(stated, lit::QUOTE_TYPE, "quoteType() answers it byte for byte");
    assert_eq!(answer("extraType"), format!("\"{}\"", lit::EXTRA_TYPE));
    assert_eq!(answer("partyRoles"), format!("\"{}\"", lit::PARTY_ROLES));
    assert_eq!(lit::PARTIES.join(","), lit::PARTY_ROLES);
}

#[test]
fn each_documents_version_is_the_one_its_law_names() {
    for (doc, versions) in [
        ("docs/miknah-terms-v1.md", &[lit::DOC_TERMS][..]),
        ("docs/miknah-link-v1.md", &[lit::DOC_LINK, lit::DOC_RECEIPT, lit::DOC_PACK, lit::DOC_SETTLE, lit::DOC_RELEASE][..]),
        ("docs/miknah-amendment-v1.md", &[lit::DOC_AMENDMENT, lit::DOC_ENVELOPE][..]),
        ("docs/miknah-dossier-v1.md", &[lit::DOC_DOSSIER][..]),
    ] {
        let named: Vec<String> = base(doc).lines().filter(|l| l.starts_with("| `v` |")).filter_map(|l| l.split("byte-equal to `").nth(1)).filter_map(|r| r.split('`').next()).map(str::to_string).collect();
        assert_eq!(named, versions, "{doc}: victim: one whose document the other side's program refuses by its first member");
    }
}

#[test]
fn the_five_text_prefixes_are_the_rows_of_the_link_law() {
    let law = base("docs/miknah-link-v1.md");
    let rows: Vec<&str> = law.lines().filter_map(|l| l.strip_prefix("| `miknah")).filter_map(|r| r.split('`').next()).collect();
    let own: Vec<&str> = lit::TRANSPORT_PREFIXES.iter().map(|p| p.trim_start_matches("miknah")).collect();
    assert_eq!(rows, own);
    assert!(!lit::TRANSPORT_PREFIXES.contains(&lit::PREFIX_CONTRACT), "a contract link only leads somewhere; it carries no document");
}

#[test]
fn the_dossiers_words_are_the_laws() {
    let law = base("docs/miknah-dossier-v1.md");
    let outcomes = lit::CLAIM_OUTCOMES.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", ");
    assert!(law.contains(&format!("one of {outcomes}")), "{outcomes}");
    let squeezed = law.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(squeezed.contains(&format!("one of `{}`, `{}`, `{}`", lit::TERMINAL_NAMES[0], lit::TERMINAL_NAMES[1], lit::TERMINAL_NAMES[2])));
    let standard = base("docs/miknah-standard-v1.md");
    let mut listed: Vec<String> = Vec::new();
    let mut inside = false;
    for l in standard.lines() {
        if l.starts_with("| `kind` |") {
            inside = true;
        } else if inside && !l.starts_with('|') {
            break;
        } else if inside && l.starts_with("| `") {
            let cell = l.trim_start_matches("| ").split(" |").next().unwrap_or("");
            listed.extend(cell.split(", ").map(|w| w.trim_matches('`').to_string()));
        }
    }
    listed.sort();
    let mut own: Vec<String> = lit::TRANSACTION_KINDS[..21].iter().map(|s| s.to_string()).collect();
    own.sort();
    assert_eq!(own, listed, "the kinds the standard lists");
}

#[test]
fn the_domain_the_salts_and_the_fences_are_the_standards_and_the_laws() {
    assert_eq!((lit::DOMAIN_NAME, lit::DOMAIN_VERSION), ("MIKNAH", "1"));
    let terms = base("docs/miknah-terms-v1.md");
    let flat = terms.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("keccak256(\"MIKNAH\") ‖ keccak256(\"1\")"));
    let sources: String = ["Miknah.sol", "MiknahStore.sol"].iter().map(|f| base(&format!("miknah-standard/src/{f}"))).collect();
    for salt in [lit::SALT_VERIFIER, lit::SALT_PANEL_BOOK, lit::SALT_TERM, lit::SALT_BENCH] {
        assert!(salt.starts_with(&format!("{}/", lit::SALT_LOGIC)) && sources.contains(&format!("keccak256(\"{salt}\")")), "{salt}: the salt the logic itself looks under");
    }
    assert_eq!(lit::SALT_LOGIC, "miknah/1");
    for part in [lit::PROXY_INITCODE_PREFIX, lit::PROXY_INITCODE_SUFFIX, &k::PUBLIC_DEPLOYER.to_ascii_lowercase()] {
        assert!(terms.contains(part), "{part}: the bytes §1 fixes");
    }
    assert_eq!(lit::TERMS_FENCE_OPEN, format!("{}{}", lit::TERMS_FENCE_CLOSE, lit::DOC_TERMS));
    assert_eq!(lit::AMENDMENT_FENCE_OPEN, format!("{}{}", lit::TERMS_FENCE_CLOSE, lit::DOC_AMENDMENT));
}
