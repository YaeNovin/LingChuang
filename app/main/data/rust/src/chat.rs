use super::*;
#[derive(Clone, Debug)]
pub struct Attempt {
    pub id: String,
    pub message_id: String,
    pub user_message_id: String,
    pub retry_of: String,
    pub base_url: String,
    pub profile_id: String,
    pub protocol: String,
    pub parameters_json: String,
    pub stream: bool,
    pub context_id: String,
    pub model: String,
    pub status: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub started_ms: i64,
    pub updated_ms: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Branch {
    pub id: String,
    pub preview: String,
    pub status: String,
    pub generation_id: String,
    pub seq: i64,
    pub active: bool,
}
pub struct PreparedTurn {
    pub message_id: String,
    pub request: Vec<(String, String)>,
}
fn message_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        conversation_id: r.get(1)?,
        role: r.get(2)?,
        body: r.get(3)?,
        status: r.get(4)?,
        error: r.get(5)?,
        generation_id: r.get(6)?,
    })
}
impl Store {
    pub fn message_page(
        &self,
        conversation: &str,
        before_seq: i64,
        limit: usize,
    ) -> Result<Vec<(i64, Message)>> {
        let leaf: Option<String> = if before_seq == 0 {
            self.conn
                .query_row(
                    "SELECT leaf_id FROM conversations WHERE id=?1",
                    [conversation],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or(StoreError::NotFound)?
        } else {
            self.conn
                .query_row(
                    "SELECT parent_id FROM messages WHERE conversation_id=?1 AND seq=?2",
                    params![conversation, before_seq],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or(StoreError::NotFound)?
        };
        let mut statement=self.conn.prepare("WITH RECURSIVE path AS (SELECT *,0 AS depth FROM messages WHERE id=?1 AND conversation_id=?2 UNION ALL SELECT m.*,p.depth+1 FROM messages m JOIN path p ON m.id=p.parent_id WHERE m.conversation_id=?2 AND p.depth<?3) SELECT id,conversation_id,role,body,status,error,generation_id,seq FROM path ORDER BY seq DESC")?;
        let mut query =
            statement.query(params![leaf, conversation, limit.clamp(1, 100) as i64 - 1])?;
        let mut rows = Vec::new();
        let mut bytes = 0usize;
        while let Some(row) = query.next()? {
            let message = message_row(row)?;
            if !rows.is_empty() && bytes + message.body.len() > 4 * 1024 * 1024 {
                break;
            }
            bytes += message.body.len();
            rows.push((row.get(7)?, message));
        }
        rows.reverse();
        Ok(rows)
    }
    pub fn has_older_message(&self, conversation: &str, seq: i64) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT parent_id IS NOT NULL FROM messages WHERE conversation_id=?1 AND seq=?2",
                params![conversation, seq],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }
    pub fn messages(&self, conversation: &str) -> Result<Vec<Message>> {
        Ok(self
            .message_page(conversation, 0, 100)?
            .into_iter()
            .map(|(_, m)| m)
            .collect())
    }
    pub fn branches(&self, conversation: &str, before: i64) -> Result<Vec<Branch>> {
        Ok(self.conn.prepare("SELECT m.id,substr(m.body,1,80),m.status,m.generation_id,m.seq,m.id=c.leaf_id FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE m.conversation_id=?1 AND (?2=0 OR m.seq<?2) AND (m.id=c.leaf_id OR NOT EXISTS(SELECT 1 FROM messages child WHERE child.parent_id=m.id)) ORDER BY m.seq DESC LIMIT 100")?.query_map(params![conversation,before],|r|Ok(Branch{id:r.get(0)?,preview:r.get(1)?,status:r.get(2)?,generation_id:r.get(3)?,seq:r.get(4)?,active:r.get(5)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn select_branch(&mut self, conversation: &str, leaf: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?1 AND status IN ('queued','streaming'))",[conversation],|r|r.get(0))?;
        if pending {
            return Err(StoreError::Conflict);
        }
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?1 AND id=?2)",
            params![conversation, leaf],
            |r| r.get(0),
        )?;
        if !valid {
            return Err(StoreError::NotFound);
        }
        tx.execute(
            "UPDATE conversations SET leaf_id=?1 WHERE id=?2",
            params![leaf, conversation],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn attempt(&self, generation: &str) -> Result<Attempt> {
        self.conn.query_row("SELECT id,message_id,user_message_id,coalesce(retry_of,''),base_url,model,status,input_tokens,output_tokens,started_ms,updated_ms,profile_id,protocol,parameters_json,stream,coalesce(context_id,'') FROM generations WHERE id=?1",[generation],|r|Ok(Attempt{id:r.get(0)?,message_id:r.get(1)?,user_message_id:r.get(2)?,retry_of:r.get(3)?,base_url:r.get(4)?,model:r.get(5)?,status:r.get(6)?,input_tokens:r.get::<_,i64>(7)?.max(0) as u64,output_tokens:r.get::<_,i64>(8)?.max(0) as u64,started_ms:r.get(9)?,updated_ms:r.get(10)?,profile_id:r.get(11)?,protocol:r.get(12)?,parameters_json:r.get(13)?,stream:r.get(14)?,context_id:r.get(15)?})).optional()?.ok_or(StoreError::NotFound)
    }
    pub fn prepare_turn(
        &mut self,
        conversation: &str,
        prompt: Option<&str>,
        generation: &str,
        provider: &Provider,
    ) -> Result<PreparedTurn> {
        self.prepare_turn_at(conversation, prompt, generation, provider, None)
    }
    pub fn prepare_turn_at(
        &mut self,
        conversation: &str,
        prompt: Option<&str>,
        generation: &str,
        provider: &Provider,
        edit_message: Option<&str>,
    ) -> Result<PreparedTurn> {
        if prompt.is_some_and(|text| text.trim().is_empty() || text.len() > 64000) {
            return Err(StoreError::Invalid);
        }
        let context = self.conversation_context(conversation)?;
        let tx = self.conn.transaction()?;
        let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?1 AND status IN ('queued','streaming'))",[conversation],|r|r.get(0))?;
        if pending {
            return Err(StoreError::Conflict);
        }
        let leaf: Option<String> = tx
            .query_row(
                "SELECT leaf_id FROM conversations WHERE id=?1",
                [conversation],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let (user_id, retry_of) = if let Some(text) = prompt {
            let parent: Option<String> = if let Some(edit) = edit_message {
                tx.query_row("SELECT parent_id FROM messages WHERE id=?1 AND conversation_id=?2 AND role='user'",params![edit,conversation],|r|r.get(0)).optional()?.ok_or(StoreError::NotFound)?
            } else {
                leaf.clone()
            };
            let user = id();
            tx.execute("INSERT INTO messages(id,conversation_id,role,body,status,parent_id) VALUES(?1,?2,'user',?3,'complete',?4)",params![user,conversation,text,parent])?;
            (user, None)
        } else {
            let user:String=tx.query_row("WITH RECURSIVE path AS (SELECT id,parent_id,role,0 AS depth FROM messages WHERE id=?1 AND conversation_id=?2 UNION ALL SELECT m.id,m.parent_id,m.role,p.depth+1 FROM messages m JOIN path p ON m.id=p.parent_id WHERE m.conversation_id=?2 AND p.depth<64) SELECT id FROM path WHERE role='user' ORDER BY depth LIMIT 1",params![leaf,conversation],|r|r.get(0)).optional()?.ok_or(StoreError::NotFound)?;
            let retry:Option<String>=tx.query_row("SELECT g.id FROM generations g JOIN messages m ON m.id=g.message_id WHERE g.user_message_id=?1 AND m.id=coalesce((SELECT leaf_id FROM conversations WHERE id=m.conversation_id),m.id) ORDER BY g.rowid DESC LIMIT 1",[&user],|r|r.get(0)).optional()?;
            (user, retry)
        };
        let mut history = Vec::<(String, String)>::new();
        let mut bytes = 0usize;
        {
            let mut statement=tx.prepare("WITH RECURSIVE path AS (SELECT id,parent_id,role,body,status,0 AS depth FROM messages WHERE id=?1 AND conversation_id=?2 UNION ALL SELECT m.id,m.parent_id,m.role,m.body,m.status,p.depth+1 FROM messages m JOIN path p ON m.id=p.parent_id WHERE m.conversation_id=?2 AND p.depth<63) SELECT role,substr(CAST(body AS BLOB),1,256001) FROM path WHERE role='user' OR status='complete' ORDER BY depth DESC")?;
            let mut query = statement.query(params![user_id, conversation])?;
            while let Some(row) = query.next()? {
                let data: Vec<u8> = row.get(1)?;
                bytes += data.len();
                if bytes > 256000 {
                    return Err(StoreError::Invalid);
                }
                let body = String::from_utf8(data).map_err(|_| StoreError::Invalid)?;
                history.push((row.get(0)?, body));
            }
        }
        if history.first().is_some_and(|(role, _)| role == "assistant") {
            history.remove(0);
        }
        if let Some(bundle) = &context {
            let first = history
                .iter_mut()
                .find(|(role, _)| role == "user")
                .ok_or(StoreError::Invalid)?;
            first.1 = format!("{}{}", bundle.render(), first.1);
        }
        if history.iter().map(|(_, s)| s.len()).sum::<usize>() > 256000 {
            return Err(StoreError::Invalid);
        }
        let reply = id();
        tx.execute("INSERT INTO messages(id,conversation_id,role,body,status,generation_id,parent_id) VALUES(?1,?2,'assistant','','queued',?3,?4)",params![reply,conversation,generation,user_id])?;
        let request = serde_json::to_string(&history).map_err(|_| StoreError::Invalid)?;
        tx.execute("INSERT INTO generations(id,message_id,user_message_id,retry_of,base_url,model,request_json,status,started_ms,updated_ms,profile_id,protocol,parameters_json,context_id,stream) VALUES(?1,?2,?3,?4,?5,?6,?7,'queued',?8,?8,?9,?10,?11,?12,?13)",params![generation,reply,user_id,retry_of,provider.base_url,provider.model,request,now_ms(),provider.id,provider.protocol,provider.parameters_json,context.as_ref().map(|c|c.id.as_str()),provider.stream])?;
        tx.execute(
            "UPDATE conversations SET leaf_id=?1 WHERE id=?2",
            params![reply, conversation],
        )?;
        if let Some(text) = prompt {
            tx.execute(
                "UPDATE conversations SET title=?1 WHERE id=?2 AND title='新对话'",
                params![text.chars().take(24).collect::<String>(), conversation],
            )?;
        }
        tx.commit()?;
        Ok(PreparedTurn {
            message_id: reply,
            request: history,
        })
    }
    pub fn begin_turn(
        &mut self,
        conversation: &str,
        prompt: &str,
        generation: &str,
    ) -> Result<String> {
        let provider = self.provider()?;
        Ok(self
            .prepare_turn(conversation, Some(prompt), generation, &provider)?
            .message_id)
    }
    pub fn save_attempt(
        &mut self,
        id: &str,
        body: &str,
        status: &str,
        error: &str,
        input: u64,
        output: u64,
    ) -> Result<()> {
        if !matches!(
            status,
            "queued"
                | "streaming"
                | "complete"
                | "stopped"
                | "incomplete"
                | "failed"
                | "interrupted"
        ) || body.len() > 2_000_000
        {
            return Err(StoreError::Invalid);
        }
        let tx = self.conn.transaction()?;
        if tx.execute(
            "UPDATE messages SET body=?1,status=?2,error=?3 WHERE id=?4",
            params![body, status, error, id],
        )? != 1
        {
            return Err(StoreError::NotFound);
        }
        tx.execute("UPDATE generations SET status=?1,input_tokens=?2,output_tokens=?3,updated_ms=?4 WHERE message_id=?5",params![status,input.min(i64::MAX as u64) as i64,output.min(i64::MAX as u64) as i64,now_ms(),id])?;
        tx.commit()?;
        Ok(())
    }
    pub fn save_reply(&mut self, id: &str, body: &str, status: &str, error: &str) -> Result<()> {
        self.save_attempt(id, body, status, error, 0, 0)
    }
}
