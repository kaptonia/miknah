#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Root(String),
    Home(String),
    Name(String),
    Kind(String),
    Version { want: &'static str, got: String },
    Form(String),
    Missing(String),
    Exists(String),
    Io(String),
    Locked { holder: String },
    Archive(String),
    Mirror(String),
    Time(u64),
    Cap { what: &'static str, cap: usize },
    NoKey(String),
    Sealed(String),
    Unread(String),
    Stale(String),
    OtherMachine(String),
    Machine(String),
}

impl Fault {
    pub fn name(&self) -> &'static str {
        match self {
            Fault::Root(_) => "E_STORE_ROOT",
            Fault::Home(_) => "E_HOME_UNREACHABLE",
            Fault::Name(_) => "E_STORE_NAME",
            Fault::Kind(_) => "E_STORE_KIND",
            Fault::Version { .. } => "E_STORE_VERSION",
            Fault::Form(_) => "E_STORE_FORM",
            Fault::Missing(_) => "E_STORE_MISSING",
            Fault::Exists(_) => "E_STORE_EXISTS",
            Fault::Io(_) => "E_STORE_IO",
            Fault::Locked { .. } => "E_STORE_LOCKED",
            Fault::Archive(_) => "E_STORE_ARCHIVE",
            Fault::Mirror(_) => "E_STORE_MIRROR",
            Fault::Time(_) => "E_STORE_TIME",
            Fault::Cap { .. } => "E_STORE_CAP",
            Fault::NoKey(_) => "E_STORE_NO_KEY",
            Fault::Sealed(_) => "E_STORE_SEALED",
            Fault::Unread(_) => "E_STORE_UNREAD",
            Fault::Stale(_) => "E_STORE_STALE",
            Fault::OtherMachine(_) => "E_STORE_OTHER_MACHINE",
            Fault::Machine(_) => "E_STORE_MACHINE",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Root(s)
            | Fault::Home(s)
            | Fault::Name(s)
            | Fault::Kind(s)
            | Fault::Form(s)
            | Fault::Missing(s)
            | Fault::Exists(s)
            | Fault::Io(s)
            | Fault::Archive(s)
            | Fault::Mirror(s)
            | Fault::NoKey(s)
            | Fault::Sealed(s)
            | Fault::Unread(s)
            | Fault::Stale(s)
            | Fault::OtherMachine(s)
            | Fault::Machine(s) => s.clone(),
            Fault::Version { want, got } => format!("认得的版本是 {want},档上写的是 {got}"),
            Fault::Locked { holder } => held_by(holder),
            Fault::Time(t) => format!("{t} 超出正典整数界"),
            Fault::Cap { what, cap } => format!("{what}至多 {cap} 位"),
        }
    }
}

fn held_by(holder: &str) -> String {
    let read = miknah_literals::json::read(holder.as_bytes()).ok();
    let text = |k: &str| read.as_ref().and_then(|v| v.get(k)).and_then(miknah_literals::json::In::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let number = |k: &str| read.as_ref().and_then(|v| crate::doc::need_u64(v, k).ok()).filter(|n| *n > 0);
    let Some(who) = text("writer") else { return format!("另一处正在写这个数据文件夹,这里只能读{holder}") };
    let since = number("since").map_or(String::new(), |t| format!("从 {} 起", utc(t)));
    let pid = number("pid").map_or(String::new(), |p| format!("(进程 {p})"));
    format!("「{who}」{since}正在写这个数据文件夹,这里只能读{pid}")
}

fn utc(t: u64) -> String {
    let (days, secs) = (t / 86_400, t % 86_400);
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", secs / 3_600, secs % 3_600 / 60)
}

pub type R<T> = Result<T, Fault>;

pub fn classify(e: &std::io::Error, subject: &str) -> Fault {
    let said = format!("{subject}: {e}");
    match e.kind() {
        std::io::ErrorKind::NotFound => Fault::Missing(said),
        _ => Fault::Io(said),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Known {
    MachineShape,
    SettingsShape,
}

impl Fault {
    pub fn known(k: Known, subject: impl Into<String>) -> Fault {
        let subject = subject.into();
        match k {
            Known::MachineShape => Fault::Machine(format!("{subject} 在,但不是一枚本机标")),
            Known::SettingsShape => Fault::Form(format!("{subject} 不是一行本机标(三十二位小写十六进制)")),
        }
    }

    pub fn evidence(&self) -> String {
        self.detail()
    }
}

impl From<miknah_seal::Trouble> for Fault {
    fn from(t: miknah_seal::Trouble) -> Fault {
        use miknah_seal::Code as C;
        match t.code {
            C::FileMissing => Fault::Missing(t.tail),
            C::MachineShape => Fault::known(Known::MachineShape, t.tail),
            C::SettingsShape => Fault::known(Known::SettingsShape, t.tail),
            C::LocalSeal => Fault::Sealed(t.tail),
            C::Locked => Fault::NoKey(t.tail),
            C::Denied
            | C::NotAFolder
            | C::Unknown
            | C::LockedOut
            | C::KeyboxMissing
            | C::KeyboxShape
            | C::KeyboxSlot
            | C::KeyboxLocked
            | C::KeyboxNotEmpty
            | C::KdfBelowFloor
            | C::KeystoreParams
            | C::PinSet
            | C::PinShape
            | C::PinWrong
            | C::RecoveryNoMatch
            | C::RecoveryNotPrimary
            | C::IdentitiesShape
            | C::CredentialExpired
            | C::CredentialMissing
            | C::CredentialShape
            | C::CredentialPassMissing
            | C::CredentialPassUnknown
            | C::CredentialNote
            | C::CredentialFull
            | C::CredentialRowGone => Fault::Io(t.tail),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Fault;

    #[test]
    fn one_who_is_kept_from_writing_is_told_who_writes_and_since_when() {
        let holder = r#"{"pid":42,"since":1800000000,"v":"miknah.store.lock/1","writer":"窗口"}"#;
        let said = Fault::Locked { holder: holder.into() }.detail();
        assert_eq!(said, "「窗口」从 2027-01-15 08:00 UTC 起正在写这个数据文件夹,这里只能读(进程 42)");
        assert!(!said.contains('{'), "victim: one handed the lock file's own words: {said}");
        assert_eq!(Fault::Locked { holder: "(没取到锁)".into() }.detail(), "另一处正在写这个数据文件夹,这里只能读(没取到锁)");
    }
}
