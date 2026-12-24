//! Recoverable commits: two files for a subscription, every stored file for a restored backup.
use crate::engine::private_write;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const JOURNAL: &str = "subscription-transaction.json";
const FILES: [&str; 2] = ["profiles.json", "sources.json"];
/// What a restored backup replaces beside those two. The first one is encrypted as they are.
const SETTINGS: [&str; 4] = [
    "network.json",
    "routing-presets.json",
    "preferences.json",
    "virtual-device.json",
];
const LIMIT: usize = 32 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Journal {
    committed: bool,
    before: [Option<String>; 2],
    /// Former content of `SETTINGS`, in its order. Empty for a subscription.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    settings: Vec<Option<String>>,
}
fn encrypted(file: &str) -> bool {
    FILES.contains(&file) || file == SETTINGS[0]
}
/// The bytes on disk, encrypted or not, ready to be written back as they are.
fn snapshot(root: &Path, file: &str) -> io::Result<Option<String>> {
    let bytes = if encrypted(file) {
        crate::secure_store::snapshot(root, file, LIMIT)?.map(|bytes| bytes.to_vec())
    } else {
        match fs::read(root.join(file)) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        }
    };
    Ok(bytes.map(|bytes| STANDARD.encode(bytes)))
}
pub(crate) struct Transaction {
    root: PathBuf,
    journal: Journal,
}
fn write_journal(root: &Path, journal: &Journal) -> io::Result<()> {
    crate::secure_store::write(root, JOURNAL, &serde_json::to_vec(journal)?)
}
pub(crate) fn recover(root: &Path) -> io::Result<()> {
    let path = root.join(JOURNAL);
    let Some(record) = crate::secure_store::read(root, JOURNAL, 96 * 1024 * 1024)? else {
        return Ok(());
    };
    let journal: Journal = serde_json::from_slice(&record.bytes)?;
    if !journal.committed {
        // Validate every backup before modifying either destination. Encrypt an
        // old plaintext journal before the first replacement can be interrupted.
        if ![0, SETTINGS.len()].contains(&journal.settings.len()) {
            return Err(io::Error::other("unknown journal"));
        }
        let files: Vec<_> = FILES
            .iter()
            .zip(&journal.before)
            .chain(SETTINGS.iter().zip(&journal.settings))
            .collect();
        let replacements = files
            .iter()
            .map(|(file, before)| {
                before
                    .as_ref()
                    .map(|b| {
                        let bytes = STANDARD.decode(b).map_err(io::Error::other)?;
                        if bytes.len() > LIMIT + 36 {
                            return Err(io::Error::other("subscription backup too large"));
                        }
                        if encrypted(file) {
                            crate::secure_store::prepare_restore(root, file, &bytes)
                        } else {
                            Ok(bytes)
                        }
                    })
                    .transpose()
            })
            .collect::<io::Result<Vec<_>>>()?;
        crate::secure_store::migrate(root, JOURNAL, &record)?;
        for ((file, _), before) in files.into_iter().zip(replacements) {
            match before {
                Some(encoded) => private_write(&root.join(file), &encoded)?,
                None => match fs::remove_file(root.join(file)) {
                    Ok(()) => (),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                },
            }
        }
    }
    fs::remove_file(path)
}
impl Transaction {
    pub(crate) fn begin(root: &Path) -> io::Result<Self> {
        Self::over(root, &[])
    }
    /// Covers everything a backup replaces.
    pub(crate) fn begin_all(root: &Path) -> io::Result<Self> {
        Self::over(root, &SETTINGS)
    }
    fn over(root: &Path, settings: &[&str]) -> io::Result<Self> {
        recover(root)?;
        let journal = Journal {
            committed: false,
            before: [snapshot(root, FILES[0])?, snapshot(root, FILES[1])?],
            settings: settings
                .iter()
                .map(|file| snapshot(root, file))
                .collect::<io::Result<_>>()?,
        };
        write_journal(root, &journal)?;
        Ok(Self {
            root: root.into(),
            journal,
        })
    }
    pub(crate) fn commit(mut self) -> io::Result<()> {
        self.journal.committed = true;
        write_journal(&self.root, &self.journal)?;
        // The durable commit marker is authoritative. A leftover marker can be
        // removed at restart without rolling a successful operation backwards.
        let _ = fs::remove_file(self.root.join(JOURNAL));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_second_backup_cannot_partially_restore_the_first_file() {
        let p = root("invalid-backup");
        crate::secure_store::write(&p, FILES[0], b"current-profile").unwrap();
        crate::secure_store::write(&p, FILES[1], b"current-source").unwrap();
        let first = fs::read(p.join(FILES[0])).unwrap();
        let second = fs::read(p.join(FILES[1])).unwrap();
        write_journal(
            &p,
            &Journal {
                committed: false,
                before: [
                    Some(STANDARD.encode(b"old profile secret")),
                    Some("%%%invalid-base64".into()),
                ],
                settings: vec![],
            },
        )
        .unwrap();
        let journal = fs::read(p.join(JOURNAL)).unwrap();
        assert!(
            !journal
                .windows(b"old profile secret".len())
                .any(|w| w == b"old profile secret")
        );
        assert!(recover(&p).is_err());
        assert_eq!(fs::read(p.join(FILES[0])).unwrap(), first);
        assert_eq!(fs::read(p.join(FILES[1])).unwrap(), second);
        assert_eq!(fs::read(p.join(JOURNAL)).unwrap(), journal);
        fs::remove_dir_all(p).unwrap();
    }
    fn root(label: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "aifreevpn-transaction-{label}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn interrupted_between_files_restores_both_originals() {
        let p = root("rollback");
        private_write(&p.join(FILES[0]), b"old profiles").unwrap();
        private_write(&p.join(FILES[1]), b"old sources").unwrap();
        let _abandoned = Transaction::begin(&p).unwrap();
        private_write(&p.join(FILES[0]), b"new profiles").unwrap();
        recover(&p).unwrap();
        assert_eq!(
            crate::secure_store::read(&p, FILES[0], 1024)
                .unwrap()
                .unwrap()
                .bytes
                .as_slice(),
            b"old profiles"
        );
        assert_eq!(
            crate::secure_store::read(&p, FILES[1], 1024)
                .unwrap()
                .unwrap()
                .bytes
                .as_slice(),
            b"old sources"
        );
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn an_interrupted_restore_puts_every_file_back_and_removes_the_new_ones() {
        let p = root("restore");
        for file in [FILES[0], FILES[1], SETTINGS[0]] {
            crate::secure_store::write(&p, file, file.as_bytes()).unwrap();
        }
        private_write(&p.join(SETTINGS[2]), b"old language").unwrap();
        let before = |file: &str| fs::read(p.join(file)).ok();
        let all = || FILES.iter().chain(&SETTINGS).map(|file| before(file));
        let old: Vec<_> = all().collect();
        assert_eq!(old.iter().filter(|file| file.is_none()).count(), 2);
        // The interruption can come after any number of files.
        for written in 0..=6 {
            let _abandoned = Transaction::begin_all(&p).unwrap();
            for file in FILES.iter().chain(&SETTINGS).take(written) {
                private_write(&p.join(file), b"half of a restore").unwrap();
            }
            recover(&p).unwrap();
            assert_eq!(all().collect::<Vec<_>>(), old, "{written}");
            assert!(!p.join(JOURNAL).exists());
        }
        // A subscription update stays with its two files and the journal of older versions,
        // whatever the settings are by then.
        let _abandoned = Transaction::begin(&p).unwrap();
        let journal = crate::secure_store::read(&p, JOURNAL, LIMIT)
            .unwrap()
            .unwrap();
        assert!(!String::from_utf8_lossy(&journal.bytes).contains("settings"));
        for file in [FILES[0], SETTINGS[1], SETTINGS[2]] {
            private_write(&p.join(file), b"later").unwrap();
        }
        recover(&p).unwrap();
        assert_eq!(before(FILES[0]), old[0]);
        assert_eq!(before(SETTINGS[1]).unwrap(), b"later");
        assert_eq!(before(SETTINGS[2]).unwrap(), b"later");
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn committed_marker_preserves_new_files_after_restart() {
        let p = root("commit");
        let mut transaction = Transaction::begin(&p).unwrap();
        private_write(&p.join(FILES[0]), b"new profiles").unwrap();
        private_write(&p.join(FILES[1]), b"new sources").unwrap();
        transaction.journal.committed = true;
        write_journal(&p, &transaction.journal).unwrap();
        recover(&p).unwrap();
        assert_eq!(fs::read(p.join(FILES[0])).unwrap(), b"new profiles");
        assert_eq!(fs::read(p.join(FILES[1])).unwrap(), b"new sources");
        fs::remove_dir_all(p).unwrap();
    }
}
