use super::*;
pub(super) const VERSION: i64 = 5;

pub(super) fn schema(conn: &Connection) -> Result<Vec<(String, String, String)>> {
    Ok(conn.prepare("SELECT name,type,sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' AND name NOT GLOB 'search_fts_*' ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let app_id: i64 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
    if version == 0 && app_id == 0 {
        let count: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if count != 0 {
            return Err(StoreError::WrongDatabase);
        }
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.execute_batch(include_str!("migration-2.sql"))?;
        tx.execute_batch(include_str!("migration-3.sql"))?;
        world::initialize_migrated(&tx)?;
        tx.execute_batch(include_str!("migration-4.sql"))?;
        tx.execute_batch(include_str!("migration-5.sql"))?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
    } else {
        if app_id != APPLICATION_ID || !(1..=VERSION).contains(&version) {
            return Err(StoreError::WrongDatabase);
        }
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(include_str!("schema.sql"))?;
        if version >= 2 {
            expected.execute_batch(include_str!("migration-2.sql"))?;
        }
        if version >= 3 {
            expected.execute_batch(include_str!("migration-3.sql"))?;
        }
        if version >= 4 {
            expected.execute_batch(include_str!("migration-4.sql"))?;
        }
        if version >= 5 {
            expected.execute_batch(include_str!("migration-5.sql"))?;
        }
        if schema(conn)? != schema(&expected)? {
            return Err(StoreError::WrongDatabase);
        }
        if version < VERSION {
            let tx = conn.transaction()?;
            if version < 2 {
                tx.execute_batch(include_str!("migration-2.sql"))?;
            }
            if version < 3 {
                tx.execute_batch(include_str!("migration-3.sql"))?;
                world::initialize_migrated(&tx)?;
            }
            if version < 4 {
                tx.execute_batch(include_str!("migration-4.sql"))?;
            }
            if version < 5 {
                tx.execute_batch(include_str!("migration-5.sql"))?;
            }
            tx.pragma_update(None, "user_version", VERSION)?;
            tx.commit()?;
        }
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE messages SET status='interrupted',error='上次生成被中断，可手动重试' WHERE status IN ('queued','streaming')",[])?;
    tx.execute("UPDATE generations SET status='interrupted',updated_ms=?1 WHERE status IN ('queued','streaming')",[now_ms()])?;
    tx.execute("UPDATE writing_jobs SET generation_id=(SELECT g.id FROM generations g JOIN messages m ON m.id=g.message_id WHERE m.conversation_id=writing_jobs.conversation_id ORDER BY g.rowid DESC LIMIT 1),state=CASE WHEN EXISTS(SELECT 1 FROM messages m JOIN generations g ON g.message_id=m.id WHERE m.conversation_id=writing_jobs.conversation_id) THEN 'generated' ELSE 'prepared' END WHERE state='starting'",[])?;
    tx.commit()?;
    Ok(())
}
