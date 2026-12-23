//! Opt-in local request store. Stable subject IDs remain independent of filenames.
use franken_people::{Error, Person, Request, Result};
use fsqlite::blocking::{self, Connection, OptionalExtension, params};
use std::{fs, path::Path};

const SCHEMA: &str = "frankenpeople.store/1";

fn db(error: blocking::Error) -> Error {
    Error::new(
        "database",
        format!("FrankenSQLite operation failed. {error}"),
        "Check that the file is a FrankenPeople database, writable and free of conflicting writers.",
    )
}
fn corrupt() -> Error {
    Error::new(
        "corrupt_record",
        "Incompatible store or altered record",
        "Use a database created with people save. Restore a known copy if the file was modified.",
    )
}
fn verify_id(id: &str) -> Result<()> {
    if id.len() != 68
        || !id.starts_with("fp1_")
        || !id.as_bytes()[4..]
            .iter()
            .all(|&v| v.is_ascii_hexdigit() && !v.is_ascii_uppercase())
    {
        return Err(Error::new(
            "invalid_id",
            "Expected a full fp1_ identifier",
            "Use people list --db PATH --json to see valid IDs.",
        ));
    }
    Ok(())
}
fn validate(id: &str, text: &str) -> Result<Person> {
    let r: Request = franken_people::read_json(text.as_bytes()).map_err(|_| corrupt())?;
    r.resolve_stored(id).map_err(|_| corrupt())
}

pub(crate) struct Store(Connection);
impl Store {
    pub(crate) fn open(path: &Path, create: bool) -> Result<Self> {
        if path.as_os_str().is_empty()
            || path == Path::new(":memory:")
            || path.to_string_lossy().starts_with("file:")
        {
            return Err(Error::new(
                "invalid_path",
                "The database must be an explicit local file",
                "Try --db ./people.db.",
            ));
        }
        let fresh = match fs::symlink_metadata(path) {
            Ok(m) if m.is_file() => false,
            Ok(_) => {
                return Err(Error::new(
                    "invalid_path",
                    "The store must be a regular file",
                    "Use a direct database path.",
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Err(Error::new(
                        "not_found",
                        "The requested store does not exist",
                        "Use people save --db PATH first.",
                    ));
                }
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                options.open(path).map_err(super::io_error)?;
                true
            }
            Err(e) => return Err(super::io_error(e)),
        };
        let mut conn = Connection::open(path).map_err(db)?;
        if fresh {
            let tx = conn.transaction().map_err(db)?;
            tx.execute_batch(
                "CREATE TABLE fp_format (schema_id TEXT PRIMARY KEY);
                CREATE TABLE fp_requests (id TEXT PRIMARY KEY, request_json TEXT NOT NULL);",
            )
            .map_err(db)?;
            tx.execute("INSERT INTO fp_format (schema_id) VALUES (?1)", [SCHEMA])
                .map_err(db)?;
            tx.commit().map_err(db)?;
        }
        let version: String = conn
            .query_row("SELECT schema_id FROM fp_format", [], |r| r.get(0))
            .map_err(|_| corrupt())?;
        if version != SCHEMA {
            return Err(corrupt());
        }
        Ok(Self(conn))
    }
    pub(crate) fn get(&self, id: &str) -> Result<Person> {
        verify_id(id)?;
        let text: Option<String> = self
            .0
            .query_row(
                "SELECT request_json FROM fp_requests WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db)?;
        validate(
            id,
            &text.ok_or_else(|| {
                Error::new(
                    "not_found",
                    "No subject has this ID in the selected store",
                    "Use people list --db PATH --json.",
                )
            })?,
        )
    }
    pub(crate) fn save(&mut self, person: &Person) -> Result<bool> {
        let text = serde_json::to_string(&person.request).map_err(Error::json)?;
        // A compatible read of a legacy key never authorizes a new
        // write under it. Compare before opening the transaction.
        if validate(&person.id, &text)? != *person {
            return Err(corrupt());
        }
        let transaction = self.0.transaction().map_err(db)?;
        let existing: Option<String> = transaction
            .query_row(
                "SELECT request_json FROM fp_requests WHERE id = ?1",
                [person.id.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        if let Some(old) = existing {
            if validate(&person.id, &old)? != *person {
                return Err(corrupt());
            }
            transaction.commit().map_err(db)?;
            return Ok(false);
        }
        transaction
            .execute(
                "INSERT INTO fp_requests (id,request_json) VALUES (?1,?2)",
                params![person.id.as_str(), text.as_str()],
            )
            .map_err(db)?;
        transaction.commit().map_err(db)?;
        if self.get(&person.id)? != *person {
            return Err(corrupt());
        }
        Ok(true)
    }
    pub(crate) fn list(&self, limit: usize) -> Result<Vec<String>> {
        let mut st = self
            .0
            .prepare("SELECT id FROM fp_requests ORDER BY id LIMIT ?1")
            .map_err(db)?;
        let rows = st
            .query_map([limit as i64], |r| r.get::<_, String>(0))
            .map_err(db)?;
        let mut ids = Vec::new();
        for row in rows {
            let id = row.map_err(db)?;
            verify_id(&id)?;
            ids.push(id);
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use franken_people::{EXAMPLE_ADULT, EXAMPLE_CHILD, parse};
    #[test]
    fn local_roundtrip_and_corruption() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("records.db");
        assert!(Store::open(&path, false).is_err());
        assert!(!path.exists());
        let a = parse(EXAMPLE_ADULT).unwrap().resolve().unwrap();
        let b = parse(EXAMPLE_CHILD).unwrap().resolve().unwrap();
        {
            let mut s = Store::open(&path, true).unwrap();
            assert!(s.list(10).unwrap().is_empty());
            assert!(s.save(&a).unwrap());
            assert!(!s.save(&a).unwrap());
            assert!(s.save(&b).unwrap());
        }
        let s = Store::open(&path, false).unwrap();
        assert_eq!(s.list(10).unwrap().len(), 2);
        assert_eq!(s.get(&a.id).unwrap(), a);
        assert_eq!(s.get(&b.id).unwrap(), b);
        assert!(s.get("x' OR 1=1 --").is_err());
        s.0.execute(
            "UPDATE fp_requests SET request_json = ?1 WHERE id = ?2",
            params!["{}", a.id.as_str()],
        )
        .unwrap();
        assert_eq!(s.get(&a.id).unwrap_err().code, "corrupt_record");
        assert_eq!(s.get(&b.id).unwrap(), b);
    }

    #[test]
    fn read_both_keys_after_zero_normalization_without_rewriting_either() {
        let folder = tempfile::tempdir().unwrap();
        let mut db = Store::open(&folder.path().join("records.db"), true).unwrap();
        let person = parse("32y man 178cm 74kg").unwrap().resolve().unwrap();
        let mut legacy = person.request.clone();
        legacy.build.arms = -0.;
        let old = "fp1_77631057c4158a5a0418ba73285896df0d859851be8ddb5a4bd169ad4e5134ae";
        let text = serde_json::to_string(&legacy).unwrap();
        db.0.execute(
            "INSERT INTO fp_requests (id,request_json) VALUES (?1,?2)",
            params![old, text.as_str()],
        )
        .unwrap();
        assert_eq!(db.get(old).unwrap(), person);
        assert_eq!(db.list(5).unwrap(), [old]);
        assert!(db.save(&person).unwrap());
        assert!(!db.save(&person).unwrap());
        assert_eq!(db.list(5).unwrap().len(), 2);
        assert_eq!(db.get(&person.id).unwrap(), db.get(old).unwrap());
        let saved: String =
            db.0.query_row(
                "SELECT request_json FROM fp_requests WHERE id = ?1",
                [old],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(saved, text);
        let damaged = text.replacen('{', r#"{"mass_kg":74,"#, 1);
        assert_eq!(validate(old, &damaged).unwrap_err().code, "corrupt_record");
        let mut wrong = person.clone();
        wrong.id = old.to_owned();
        wrong.request = legacy;
        assert_eq!(db.save(&wrong).unwrap_err().code, "corrupt_record");
        assert_eq!(db.list(5).unwrap().len(), 2);
    }

    #[test]
    fn refuse_unrelated_file() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("other.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE other (id INTEGER);")
            .unwrap();
        assert!(Store::open(&path, true).is_err());
    }
}
