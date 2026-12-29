use super::*;
impl Store {
    fn reject_live_path(&self, path: &Path) -> Result<()> {
        if let (Some(current), Ok(destination)) = (self.conn.path(), path.canonicalize())
            && std::fs::canonicalize(current).is_ok_and(|p| p == destination)
        {
            return Err(StoreError::Invalid);
        }
        Ok(())
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        self.reject_live_path(path)?;
        let mut destination = Connection::open(path)?;
        rusqlite::backup::Backup::new(&self.conn, &mut destination)?.run_to_completion(
            256,
            Duration::from_millis(1),
            None,
        )?;
        Ok(())
    }
    pub fn restore(&mut self, path: &Path) -> Result<()> {
        self.reject_live_path(path)?;
        if std::fs::metadata(path)?.len() > 512 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let source = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: i64 = source.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let app_id: i64 = source.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if app_id != APPLICATION_ID || !(1..=migration::VERSION).contains(&version) {
            return Err(StoreError::WrongDatabase);
        }
        let integrity: String = source.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        let fk = source
            .prepare("PRAGMA foreign_key_check")?
            .query([])?
            .next()?
            .is_some();
        if integrity != "ok" || fk {
            return Err(StoreError::WrongDatabase);
        }
        // Stage on disk so a backup with 128 MiB of attachments does not require
        // holding another complete database in the Android process heap.
        let parent = self
            .conn
            .path()
            .and_then(|p| Path::new(p).parent())
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let temporary = tempfile::NamedTempFile::new_in(parent)?;
        let mut staged = Connection::open(temporary.path())?;
        staged.execute_batch("PRAGMA foreign_keys=ON;")?;
        rusqlite::backup::Backup::new(&source, &mut staged)?.run_to_completion(
            256,
            Duration::from_millis(1),
            None,
        )?;
        migration::migrate(&mut staged)?;
        world::validate_restored(&staged)?;
        writing::validate_restored(&staged)?;
        atlas::validate_restored(&staged)?;
        let bad: i64 = staged.query_row(
            "SELECT count(*) FROM assets WHERE length(bytes)<1 OR length(bytes)>8388608",
            [],
            |r| r.get(0),
        )?;
        let total: i64 = staged.query_row(
            "SELECT coalesce(sum(length(bytes)),0) FROM assets",
            [],
            |r| r.get(0),
        )?;
        if bad != 0 || total > 128 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        rusqlite::backup::Backup::new(&staged, &mut self.conn)?.run_to_completion(
            256,
            Duration::from_millis(1),
            None,
        )?;
        Ok(())
    }
}
