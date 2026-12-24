use miknah_galeed as k1;
use miknah_literals::registry::DERIVATION_PATHS;

use crate::vfault::{Fault, R};

fn project_segment() -> R<String> {
    let first = DERIVATION_PATHS
        .first()
        .ok_or_else(|| Fault::Path("派生表是空的".into()))?;
    first
        .path
        .split('/')
        .nth(3)
        .map(str::to_string)
        .ok_or_else(|| Fault::Path(format!("派生表上这一行不成形:{}", first.path)))
}

pub fn path_of(role: &str, i: u32) -> R<String> {
    let row = DERIVATION_PATHS
        .iter()
        .find(|r| r.role == role)
        .ok_or_else(|| Fault::Path(format!("派生表上没有角色 {role}")))?;
    Ok(row.path.replace("{i}", &i.to_string()))
}

pub const ROLE_SERVING: &str = miknah_literals::literals::PARTIES[0];
pub const ROLE_PAYING: &str = miknah_literals::literals::PARTIES[1];

pub(crate) fn at(seed: &[u8], path: &str) -> R<[u8; 32]> {
    guard(path)?;
    raw(path, seed)
}

fn guard(path: &str) -> R<()> {
    let want = project_segment()?;
    let got = path
        .split('/')
        .nth(3)
        .ok_or_else(|| Fault::Path(format!("这一条路径不成形:{path}")))?;
    if got != want {
        return Err(Fault::Path(format!(
            "本端只派项目号 {want} 那一支;{path} 的第三段是 {got},那一支不是本场所的(三钥互不混用)"
        )));
    }
    Ok(())
}

fn raw(path: &str, seed: &[u8]) -> R<[u8; 32]> {
    crate::mark::mark(crate::mark::FEATURE);
    if k1::words::parse_path(path).is_none() {
        return Err(Fault::Path(format!("这一条路径读不成:{path}")));
    }
    let ext = k1::words::derive_path(seed, path)
        .ok_or_else(|| Fault::Path(format!("按 {path} 派不出钥")))?;
    Ok(ext.key)
}

pub fn address(key: &[u8; 32]) -> R<String> {
    let k = k1::sign::Privkey::from_bytes(key)
        .ok_or_else(|| Fault::Path("这三十二字节不是一枚 secp256k1 私钥".into()))?;
    Ok(format!("0x{}", k1::hash::hex_encode(&k.address())[2..].to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHRASE: &str = "test test test test test test test test test test test junk";

    const HARD: u32 = 1 << 31;

    fn by_hand(seed: &[u8], path: [u32; 5]) -> String {
        use hmac::Mac;
        use k256::elliptic_curve::{ops::Reduce, sec1::ToEncodedPoint, PrimeField};
        use k256::{ProjectivePoint, Scalar, U256};
        let mac = |key: &[u8], data: &[u8]| -> ([u8; 32], [u8; 32]) {
            let mut m = hmac::Hmac::<sha2::Sha512>::new_from_slice(key).unwrap();
            m.update(data);
            let out = m.finalize().into_bytes();
            (out[..32].try_into().unwrap(), out[32..].try_into().unwrap())
        };
        let point = |k: &Scalar| (ProjectivePoint::GENERATOR * k).to_affine();
        let (mut k, mut chain) = mac(b"Bitcoin seed", seed);
        for i in path {
            let secret = Scalar::from_repr(k.into()).unwrap();
            let mut data = if i >= HARD { [&[0u8][..], &k].concat() } else { point(&secret).to_encoded_point(true).as_bytes().to_vec() };
            data.extend_from_slice(&i.to_be_bytes());
            let (left, right) = mac(&chain, &data);
            k = (<Scalar as Reduce<U256>>::reduce_bytes(&left.into()) + secret).to_repr().into();
            chain = right;
        }
        let open = point(&Scalar::from_repr(k.into()).unwrap()).to_encoded_point(false);
        miknah::hexfmt::encode(&miknah::cryptox::keccak256(&open.as_bytes()[1..])[12..])
    }

    fn seed() -> [u8; 64] {
        k1::words::seed(PHRASE, "").expect("参照助记词读得出种子")
    }

    #[test]
    fn each_seats_address_is_what_the_bare_curve_and_hash_give_on_its_path() {
        let s = seed();
        for (role, change) in [(ROLE_SERVING, 0u32), (ROLE_PAYING, 1)] {
            let path = path_of(role, 0).unwrap();
            assert_eq!(path, format!("m/44'/60'/4'/{change}/0"));
            assert_eq!(address(&at(&s, &path).unwrap()).unwrap(), by_hand(&s, [HARD | 44, HARD | 60, HARD | 4, change, 0]), "victim: one whose words open other keys in the next wallet that reads them: {role}");
        }
    }

    #[test]
    fn the_two_foreign_slots_are_refused_by_name() {
        let s = seed();
        let e = at(&s, "m/44'/60'/0'/0/0").unwrap_err();
        assert_eq!(e.name(), "E_VAULT_PATH");
        assert!(at(&s, "m/44'/60'/1'/0/0").is_err());
        assert!(at(&s, "m/44'/60'/1'/0/1").is_err());
        assert!(at(&s, "m/44'/60'/2'/0/0").is_err() && at(&s, "m/44'/60'/3'/0/0").is_err());
        assert!(at(&s, "m/44'/60'/4'/0/0").is_ok());
    }

    #[test]
    fn the_paths_come_from_the_register_not_from_here() {
        assert_eq!(path_of(ROLE_SERVING, 0).unwrap(), "m/44'/60'/4'/0/0");
        assert_eq!(path_of(ROLE_PAYING, 0).unwrap(), "m/44'/60'/4'/1/0");
        assert!(path_of("serving-case", 3).is_err(), "表上没有逐案钥那一行");
        assert!(path_of("judge", 0).is_err(), "表上没有的角色即拒");
    }
}
