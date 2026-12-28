use super::*;
use std::{
    fs::File,
    io::{Read, Write},
};
pub const MAX_ASSET_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: i64 = 128 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Asset {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub media_type: String,
    pub byte_count: u64,
}

impl Store {
    pub fn assets(&self, owner: &str) -> Result<Vec<Asset>> {
        Ok(self.conn.prepare("SELECT id,owner_id,name,media_type,length(bytes) FROM assets WHERE owner_id=?1 ORDER BY rowid DESC")?
           .query_map([owner],|r|Ok(Asset{id:r.get(0)?,owner_id:r.get(1)?,name:r.get(2)?,media_type:r.get(3)?,byte_count:r.get::<_,i64>(4)? as u64}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn import_asset(
        &mut self,
        owner: &str,
        name: &str,
        media_type: &str,
        path: &Path,
    ) -> Result<Asset> {
        valid_title(name)?;
        if name.contains(['/', '\\', '\0']) {
            return Err(StoreError::Invalid);
        }
        if !matches!(
            media_type,
            "image/png" | "image/jpeg" | "image/webp" | "text/plain" | "application/pdf"
        ) {
            return Err(StoreError::Invalid);
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take((MAX_ASSET_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.is_empty() || bytes.len() > MAX_ASSET_BYTES {
            return Err(StoreError::Invalid);
        }
        let valid = match media_type {
            "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "image/jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
            "image/webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
            "application/pdf" => bytes.starts_with(b"%PDF-"),
            _ => std::str::from_utf8(&bytes).is_ok(),
        };
        if !valid {
            return Err(StoreError::Invalid);
        }
        let tx = self.conn.transaction()?;
        let used: i64 = tx.query_row(
            "SELECT coalesce(sum(length(bytes)),0) FROM assets",
            [],
            |r| r.get(0),
        )?;
        if used + bytes.len() as i64 > MAX_TOTAL_BYTES {
            return Err(StoreError::Invalid);
        }
        let asset = Asset {
            id: id(),
            owner_id: owner.into(),
            name: name.into(),
            media_type: media_type.into(),
            byte_count: bytes.len() as u64,
        };
        tx.execute(
            "INSERT INTO assets VALUES(?1,?2,?3,?4,?5)",
            params![asset.id, owner, name, media_type, bytes],
        )?;
        tx.commit()?;
        Ok(asset)
    }
    pub fn export_asset(&self, asset: &str, path: &Path) -> Result<()> {
        let bytes: Vec<u8> = self
            .conn
            .query_row("SELECT bytes FROM assets WHERE id=?1", [asset], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let mut file = File::create(path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    }
    pub fn remove_asset(&mut self, asset: &str) -> Result<()> {
        if self
            .conn
            .execute("DELETE FROM assets WHERE id=?1", [asset])?
            != 1
        {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }
}
