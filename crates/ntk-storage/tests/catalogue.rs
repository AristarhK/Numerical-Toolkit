use ntk_roots::{Method, RootOptions};
use ntk_runtime::{ManualConfig, ManualExperiment};
use ntk_storage::{StorageError, Store};
use rusqlite::Connection;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

struct TempDirectory(PathBuf);

impl TempDirectory {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ntk-storage-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn database(&self) -> PathBuf {
        self.0.join("Переносной проект/Эксперименты.sqlite3")
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn experiment(config: ManualConfig) -> ManualExperiment {
    ManualExperiment::new(
        Method::Bisection,
        1.0,
        100.0,
        RootOptions::default(),
        config,
    )
    .unwrap()
}

#[test]
fn reopen_resumes_pending_requests_and_preserves_completed_history() {
    let tmp = TempDirectory::new();
    let path = tmp.database();
    let mut store = Store::open(&path).unwrap();
    let mut manual = experiment(ManualConfig::default());
    let first = manual.ask().unwrap().unwrap();
    let row = store.create("Расчёт №1", &manual).unwrap();
    drop(store);
    let mut reopened = Store::open(&path).unwrap();
    let (loaded, mut resumed) = reopened.load(row.id).unwrap();
    assert_eq!(row, loaded);
    assert_eq!(resumed.ask().unwrap().unwrap(), first);
    resumed
        .tell_value(first.parameters["P"].value, 500.0)
        .unwrap();
    let finished = reopened.update(row.id, row.revision, &resumed).unwrap();
    assert!(finished.finished);
    assert_eq!(finished.revision, 2);
    assert_eq!(finished.evaluations, 1);
    drop(reopened);
    let final_store = Store::open(path).unwrap();
    assert_eq!(final_store.list().unwrap(), vec![finished.clone()]);
    let (loaded, completed) = final_store.load(finished.id).unwrap();
    assert_eq!(loaded, finished);
    assert_eq!(completed.report(), resumed.report());
    assert_eq!(completed.results(), resumed.results());
}

#[test]
fn concurrent_editors_cannot_overwrite_a_newer_revision() {
    let tmp = TempDirectory::new();
    let path = tmp.database();
    let mut owner = Store::open(&path).unwrap();
    let mut other = Store::open(&path).unwrap();
    let mut original = experiment(ManualConfig::default());
    original.ask().unwrap();
    let row = owner.create("Run", &original).unwrap();
    let mut first = owner.load(row.id).unwrap().1;
    let mut second = other.load(row.id).unwrap().1;
    first.tell_value(1.0, 35.0).unwrap();
    second.tell_value(1.0, 75.0).unwrap();
    owner.update(row.id, row.revision, &first).unwrap();
    assert!(matches!(
        other.update(row.id, row.revision, &second),
        Err(StorageError::Conflict { .. })
    ));
    let (_, committed) = other.load(row.id).unwrap();
    assert_eq!(committed.results()[0].outputs["T"].value, 35.0);
}

#[test]
fn ordering_is_deterministic_and_changed_configuration_rolls_back() {
    let tmp = TempDirectory::new();
    let mut store = Store::open(tmp.database()).unwrap();
    let original = experiment(ManualConfig::default());
    let a = store.create(" same name ", &original).unwrap();
    let b = store.create("same name", &original).unwrap();
    assert_eq!(store.list().unwrap(), vec![b.clone(), a.clone()]);
    let alternate = experiment(ManualConfig {
        model_hash: "different".into(),
        ..ManualConfig::default()
    });
    assert!(matches!(
        store.update(a.id, a.revision, &alternate),
        Err(StorageError::ChangedConfiguration)
    ));
    assert_eq!(store.list().unwrap(), vec![b.clone(), a.clone()]);
    let changed = store.update(a.id, a.revision, &original).unwrap();
    assert_eq!(store.list().unwrap(), vec![changed, b]);
}

#[test]
fn corrupt_state_and_inconsistent_metadata_are_rejected_on_load() {
    let tmp = TempDirectory::new();
    let path = tmp.database();
    let mut store = Store::open(&path).unwrap();
    let original = experiment(ManualConfig::default());
    let first = store.create("json", &original).unwrap();
    let second = store.create("metadata", &original).unwrap();
    let third = store.create("replay", &original).unwrap();
    let raw = Connection::open(path).unwrap();
    raw.execute(
        "UPDATE experiments SET snapshot=x'7B' WHERE id=?1",
        [first.id],
    )
    .unwrap();
    raw.execute("UPDATE experiments SET finished=1 WHERE id=?1", [second.id])
        .unwrap();
    let mut json = serde_json::to_value(original).unwrap();
    json["session"]["evaluations"] = 1.into();
    raw.execute(
        "UPDATE experiments SET snapshot=?1 WHERE id=?2",
        rusqlite::params![serde_json::to_vec(&json).unwrap(), third.id],
    )
    .unwrap();
    assert!(matches!(store.load(first.id), Err(StorageError::Json(_))));
    assert!(matches!(
        store.load(second.id),
        Err(StorageError::InconsistentSnapshot)
    ));
    assert!(matches!(
        store.load(third.id),
        Err(StorageError::InvalidSnapshot(_))
    ));
}

#[test]
fn unrelated_database_and_newer_version_are_preserved_byte_for_byte() {
    let tmp = TempDirectory::new();
    let foreign = tmp.0.join("foreign.db");
    let conn = Connection::open(&foreign).unwrap();
    conn.execute_batch("CREATE TABLE notes (text); INSERT INTO notes VALUES ('private');")
        .unwrap();
    drop(conn);
    let original_bytes = fs::read(&foreign).unwrap();
    assert!(matches!(
        Store::open(&foreign),
        Err(StorageError::ForeignDatabase)
    ));
    assert_eq!(fs::read(&foreign).unwrap(), original_bytes);
    let newer = tmp.database();
    drop(Store::open(&newer).unwrap());
    let conn = Connection::open(&newer).unwrap();
    conn.pragma_update(None, "user_version", 2).unwrap();
    drop(conn);
    let newer_bytes = fs::read(&newer).unwrap();
    assert!(matches!(
        Store::open(&newer),
        Err(StorageError::UnsupportedVersion(2))
    ));
    assert_eq!(fs::read(&newer).unwrap(), newer_bytes);
}

#[test]
fn incomplete_schema_is_rejected_without_reinitializing_user_data() {
    let tmp = TempDirectory::new();
    let path = tmp.database();
    drop(Store::open(&path).unwrap());
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("ALTER TABLE experiments RENAME TO old_experiments")
        .unwrap();
    drop(conn);
    let bytes = fs::read(&path).unwrap();
    assert!(matches!(Store::open(&path), Err(StorageError::Database(_))));
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn invalid_names_paths_and_unknown_ids_fail_cleanly() {
    let tmp = TempDirectory::new();
    let mut store = Store::open(tmp.database()).unwrap();
    let manual = experiment(ManualConfig::default());
    for name in [" \t", "new\nexperiment"] {
        assert!(matches!(
            store.create(name, &manual),
            Err(StorageError::InvalidName)
        ));
    }
    assert!(store.list().unwrap().is_empty());
    assert!(matches!(store.load(100), Err(StorageError::NotFound(100))));
    assert!(matches!(
        store.update(100, 1, &manual),
        Err(StorageError::NotFound(100))
    ));
    let not_directory = tmp.0.join("my-file");
    fs::write(&not_directory, b"user file").unwrap();
    assert!(matches!(
        Store::open(not_directory.join("data.db")),
        Err(StorageError::Io(_))
    ));
    assert_eq!(fs::read(not_directory).unwrap(), b"user file");
}

#[test]
fn previously_used_empty_foreign_database_is_not_claimed() {
    let tmp = TempDirectory::new();
    let path = tmp.0.join("foreign.db");
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TABLE old_data(value); DROP TABLE old_data;")
        .unwrap();
    drop(raw);
    let bytes = fs::read(&path).unwrap();
    assert!(matches!(
        Store::open(&path),
        Err(StorageError::ForeignDatabase)
    ));
    assert_eq!(fs::read(path).unwrap(), bytes);
}
