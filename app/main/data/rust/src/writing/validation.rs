use super::*;
pub(crate) fn validate_restored(conn: &Connection) -> Result<()> {
    let invalid:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM chapters c JOIN volumes v ON v.id=c.volume_id WHERE c.book_id<>v.book_id UNION ALL SELECT 1 FROM text_entity_refs r JOIN chapters c ON c.id=r.document_id JOIN books b ON b.id=c.book_id JOIN entries e ON e.id=r.entity_id WHERE e.world_id IS NOT b.world_id OR e.continuity_id IS NOT b.continuity_id OR e.trashed<>0 OR r.revision<>c.revision OR r.start_utf16<0 OR r.end_utf16<=r.start_utf16 UNION ALL SELECT 1 FROM messages m JOIN messages p ON p.id=m.parent_id WHERE m.conversation_id<>p.conversation_id OR m.seq<=p.seq UNION ALL SELECT 1 FROM conversations c JOIN messages m ON m.id=c.leaf_id WHERE c.id<>m.conversation_id UNION ALL SELECT 1 FROM conversations c JOIN context_bundles x ON x.id=c.context_id WHERE c.world_scope IS NOT x.world_id UNION ALL SELECT 1 FROM generations g JOIN messages m ON m.id=g.message_id JOIN messages u ON u.id=g.user_message_id WHERE m.conversation_id<>u.conversation_id OR m.role<>'assistant' OR u.role<>'user' OR m.generation_id<>g.id UNION ALL SELECT 1 FROM writing_jobs j JOIN generations g ON g.id=j.generation_id JOIN messages m ON m.id=g.message_id WHERE m.conversation_id<>j.conversation_id UNION ALL SELECT 1 FROM chapters WHERE length(CAST(body AS BLOB))>2000000 UNION ALL SELECT 1 FROM writing_notes WHERE length(CAST(body AS BLOB))>2000000)",[],|r|r.get(0))?;
    if invalid {
        return Err(StoreError::WrongDatabase);
    }
    for row in conn.prepare("SELECT c.body,r.start_utf16,r.end_utf16 FROM text_entity_refs r JOIN chapters c ON c.id=r.document_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?)))?{
        let(body,start,end)=row?;if lingchuang_text::replace(&body,start as usize,end as usize,"").is_err(){return Err(StoreError::WrongDatabase)}
    }
    for row in conn
        .prepare("SELECT id,world_id,json FROM context_bundles")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
    {
        let (id, world, raw) = row?;
        let b: ContextBundle = serde_json::from_str(&raw).map_err(|_| StoreError::WrongDatabase)?;
        if !b.valid() || b.id != id || b.world_id != world {
            return Err(StoreError::WrongDatabase);
        }
    }
    let(total,bad):(i64,i64)=conn.query_row("SELECT coalesce(sum(length(bytes)),0),coalesce(sum(length(bytes)<3 OR length(bytes)>524288 OR hex(substr(bytes,1,3))<>'FFD8FF'),0) FROM book_covers",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if total > 32 * 1024 * 1024 || bad != 0 {
        return Err(StoreError::Invalid);
    }
    Ok(())
}
