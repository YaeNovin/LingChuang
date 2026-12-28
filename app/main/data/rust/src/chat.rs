use super::*;
#[derive(Clone, Debug)]
pub struct Attempt {
    pub id: String,
    pub message_id: String,
    pub user_message_id: String,
    pub retry_of: String,
    pub base_url: String,
    pub model: String,
    pub status: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub started_ms: i64,
    pub updated_ms: i64,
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
        let mut rows=self.conn.prepare("SELECT id,conversation_id,role,body,status,error,generation_id,seq FROM messages WHERE conversation_id=?1 AND (?2=0 OR seq<?2) ORDER BY seq DESC LIMIT ?3")?
          .query_map(params![conversation,before_seq,limit.clamp(1,100) as i64],|r|Ok((r.get(7)?,message_row(r)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        Ok(rows)
    }
    pub fn messages(&self, conversation: &str) -> Result<Vec<Message>> {
        Ok(self
            .message_page(conversation, 0, 100)?
            .into_iter()
            .map(|(_, m)| m)
            .collect())
    }
    pub fn attempt(&self, generation: &str) -> Result<Attempt> {
        self.conn.query_row("SELECT id,message_id,user_message_id,coalesce(retry_of,''),base_url,model,status,input_tokens,output_tokens,started_ms,updated_ms FROM generations WHERE id=?1",[generation],|r|Ok(Attempt{id:r.get(0)?,message_id:r.get(1)?,user_message_id:r.get(2)?,retry_of:r.get(3)?,base_url:r.get(4)?,model:r.get(5)?,status:r.get(6)?,input_tokens:r.get::<_,i64>(7)?.max(0) as u64,output_tokens:r.get::<_,i64>(8)?.max(0) as u64,started_ms:r.get(9)?,updated_ms:r.get(10)?})).optional()?.ok_or(StoreError::NotFound)
    }
    pub fn prepare_turn(
        &mut self,
        conversation: &str,
        prompt: Option<&str>,
        generation: &str,
        provider: &Provider,
    ) -> Result<PreparedTurn> {
        if let Some(text) = prompt
            && (text.trim().is_empty() || text.len() > 64000)
        {
            return Err(StoreError::Invalid);
        }
        let pending:i64=self.conn.query_row("SELECT count(*) FROM messages WHERE conversation_id=?1 AND status IN ('queued','streaming')",[conversation],|r|r.get(0))?;
        if pending != 0 {
            return Err(StoreError::Conflict);
        }
        let tx = self.conn.transaction()?;
        let (user_id, user_seq, retry_of) = if let Some(text) = prompt {
            let user = id();
            tx.execute("INSERT INTO messages(id,conversation_id,role,body,status) VALUES(?1,?2,'user',?3,'complete')",params![user,conversation,text])?;
            (user, tx.last_insert_rowid(), None)
        } else {
            let (user,seq):(String,i64)=tx.query_row("SELECT id,seq FROM messages WHERE conversation_id=?1 AND role='user' ORDER BY seq DESC LIMIT 1",[conversation],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(StoreError::NotFound)?;
            let last:Option<String>=tx.query_row("SELECT generation_id FROM messages WHERE conversation_id=?1 AND seq>?2 AND role='assistant' ORDER BY seq DESC LIMIT 1",params![conversation,seq],|r|r.get(0)).optional()?;
            let retry = last.filter(|s| !s.is_empty()).filter(|s| {
                tx.query_row("SELECT 1 FROM generations WHERE id=?1", [s], |r| {
                    r.get::<_, i64>(0)
                })
                .optional()
                .ok()
                .flatten()
                .is_some()
            });
            (user, seq, retry)
        };
        let mut history=tx.prepare("SELECT role,body FROM messages m WHERE conversation_id=?1 AND seq<=?2 AND (role='user' OR (status='complete' AND seq=(SELECT max(a.seq) FROM messages a WHERE a.conversation_id=m.conversation_id AND a.role='assistant' AND a.seq>coalesce((SELECT max(u.seq) FROM messages u WHERE u.conversation_id=m.conversation_id AND u.role='user' AND u.seq<m.seq),0) AND a.seq<coalesce((SELECT min(u.seq) FROM messages u WHERE u.conversation_id=m.conversation_id AND u.role='user' AND u.seq>m.seq),9223372036854775807)))) ORDER BY seq DESC LIMIT 64")?
           .query_map(params![conversation,user_seq],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        history.reverse();
        if history.iter().map(|(_, s)| s.len()).sum::<usize>() > 256000 {
            return Err(StoreError::Invalid);
        }
        if history.first().is_some_and(|(role, _)| role == "assistant") {
            history.remove(0);
        }
        let reply = id();
        tx.execute("INSERT INTO messages(id,conversation_id,role,body,status,generation_id) VALUES(?1,?2,'assistant','','queued',?3)",params![reply,conversation,generation])?;
        let request = serde_json::to_string(&history).map_err(|_| StoreError::Invalid)?;
        tx.execute("INSERT INTO generations(id,message_id,user_message_id,retry_of,base_url,model,request_json,status,started_ms,updated_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,'queued',?8,?8)",params![generation,reply,user_id,retry_of,provider.base_url,provider.model,request,now_ms()])?;
        if let Some(text) = prompt {
            let title: String = text.chars().take(24).collect();
            tx.execute(
                "UPDATE conversations SET title=?1 WHERE id=?2 AND title='新对话'",
                params![title, conversation],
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
