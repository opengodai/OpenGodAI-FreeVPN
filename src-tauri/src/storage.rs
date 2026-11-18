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
    private_write(&root.join(JOURNAL), &serde_json::to_vec(journal)?)
}
pub(crate) fn recover(root: &Path) -> io::Result<()> {
    let path = root.join(JOURNAL);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if bytes.len() > 96 * 1024 * 1024 {
        return Err(io::Error::other("subscription transaction too large"));
    }
    let journal: Journal = serde_json::from_slice(&bytes)?;
    if !journal.committed {
        for (file, before) in FILES.iter().zip(journal.before) {
            match before {
                Some(encoded) => private_write(
                    &root.join(file),
                    &STANDARD.decode(encoded).map_err(io::Error::other)?,
                )?,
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
            before[index] = match fs::read(root.join(file)) {
                Ok(b) => {
                    if b.len() > 32 * 1024 * 1024 {
                        return Err(io::Error::other("subscription store too large"));
                    }
                    Some(STANDARD.encode(b))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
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
        assert_eq!(fs::read(p.join(FILES[0])).unwrap(), b"old profiles");
        assert_eq!(fs::read(p.join(FILES[1])).unwrap(), b"old sources");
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
