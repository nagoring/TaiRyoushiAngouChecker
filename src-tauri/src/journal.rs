//! GUI check journal: only fixed events and diagnostic states, never free text.
use crate::models::State;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::Mutex;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Ready,
    Diagnose,
    Schannel,
    Ssh,
    BrowserOpen,
    BrowserTest,
    BrowserImport,
    ReportCopy,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Started,
    Completed,
    Failed,
    Blocked,
}

#[derive(Serialize)]
struct Entry {
    schema: u8,
    unix_ms: u128,
    action: Action,
    outcome: Outcome,
    states: Vec<State>,
}

pub struct Journal(Mutex<std::fs::File>);

impl Journal {
    pub fn create(data: &std::path::Path) -> std::io::Result<Self> {
        let root = data.canonicalize()?;
        let directory = crate::portable::contained_directory(&root, "log")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(std::io::Error::other)?
            .as_nanos();
        // create_new rejects existing files, including links. Keep this handle open.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join(format!("gui-{stamp}-{}.jsonl", std::process::id())))?;
        Ok(Self(Mutex::new(file)))
    }

    pub fn record(
        &self,
        action: Action,
        outcome: Outcome,
        states: Vec<State>,
    ) -> Result<(), String> {
        let error = || "操作ログを保存できません。data/logを確認してください".to_string();
        if states.len() > 32 {
            return Err(error());
        }
        let entry = Entry {
            schema: 1,
            unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| error())?
                .as_millis(),
            action,
            outcome,
            states,
        };
        let mut line = serde_json::to_vec(&entry).map_err(|_| error())?;
        line.push(b'\n');
        let mut file = self.0.lock().map_err(|_| error())?;
        if file.metadata().map_err(|_| error())?.len() + line.len() as u64 > 1024 * 1024 {
            return Err(error());
        }
        file.write_all(&line).map_err(|_| error())?;
        file.sync_data().map_err(|_| error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_arbitrary_log_text() {
        assert!(serde_json::from_str::<Action>(r#""192.0.2.1""#).is_err());
        assert!(serde_json::from_str::<Outcome>(r#""secret""#).is_err());
        let line = serde_json::to_value(Entry {
            schema: 1,
            unix_ms: 0,
            action: Action::BrowserImport,
            outcome: Outcome::Completed,
            states: vec![State::Unknown],
        })
        .unwrap();
        assert_eq!(line["action"], "browserImport");
        assert_eq!(line["states"][0], "unknown");
        assert_eq!(line.as_object().unwrap().len(), 5);
    }

    #[test]
    fn writes_json_lines_and_enforces_limits() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("qc-journal-test-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let data = crate::portable::prepare_at(&root).unwrap();
        let journal = Journal::create(&data).unwrap();
        journal
            .record(Action::BrowserOpen, Outcome::Started, vec![])
            .unwrap();
        journal
            .record(Action::BrowserOpen, Outcome::Failed, vec![])
            .unwrap();
        let path = std::fs::read_dir(data.join("log"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let content = std::fs::read_to_string(path).unwrap();
        let entries: Vec<serde_json::Value> = content
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["outcome"], "started");
        assert_eq!(entries[1]["outcome"], "failed");
        assert!(journal
            .record(
                Action::Diagnose,
                Outcome::Completed,
                (0..33).map(|_| State::Unknown).collect(),
            )
            .is_err());
        journal.0.lock().unwrap().set_len(1024 * 1024).unwrap();
        assert!(journal
            .record(Action::Ready, Outcome::Completed, vec![])
            .is_err());
        drop(journal);
        std::fs::remove_dir_all(root).unwrap();
    }
}
