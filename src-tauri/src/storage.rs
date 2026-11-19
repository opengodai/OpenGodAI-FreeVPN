//! Recoverable two-file commits for subscription metadata and profile associations.
use crate::engine::private_write;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const JOURNAL: &str = "subscription-transaction.json";
const FILES: [&str; 2] = ["profiles.json", "sources.json"];
#[derive(Serialize, Deserialize)]
struct Journal {
    committed: bool,
    before: [Option<String>; 2],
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
        let replacements = FILES
            .iter()
            .zip(&journal.before)
            .map(|(file, before)| {
                before
                    .as_ref()
                    .map(|b| {
                        let bytes = STANDARD.decode(b).map_err(io::Error::other)?;
                        if bytes.len() > 32 * 1024 * 1024 + 36 {
                            return Err(io::Error::other("subscription backup too large"));
                        }
                        crate::secure_store::prepare_restore(root, file, &bytes)
                    })
                    .transpose()
            })
            .collect::<io::Result<Vec<_>>>()?;
        crate::secure_store::migrate(root, JOURNAL, &record)?;
        for (file, before) in FILES.iter().zip(replacements) {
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
        recover(root)?;
        let mut before = [None, None];
        for (index, file) in FILES.iter().enumerate() {
            before[index] = crate::secure_store::snapshot(root, file, 32 * 1024 * 1024)?
                .map(|b| STANDARD.encode(&*b));
        }
        let journal = Journal {
            committed: false,
            before,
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
