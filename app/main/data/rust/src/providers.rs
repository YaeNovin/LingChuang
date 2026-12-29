use super::*;
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Provider> {
    Ok(Provider {
        id: r.get(0)?,
        base_url: r.get(1)?,
        model: r.get(2)?,
        protocol: r.get(3)?,
        parameters_json: r.get(4)?,
        stream: r.get(5)?,
    })
}
impl Store {
    pub fn provider(&self) -> Result<Provider> {
        self.conn.query_row("SELECT profile_id,base_url,model,protocol,parameters_json,stream FROM provider WHERE id=1",[],row).map_err(Into::into)
    }
    pub fn provider_profiles(&self) -> Result<Vec<Provider>> {
        Ok(self.conn.prepare("SELECT id,base_url,model,protocol,parameters_json,stream FROM provider_profiles ORDER BY CASE id WHEN 'openai' THEN 0 WHEN 'claude' THEN 1 WHEN 'gemini' THEN 2 WHEN 'deepseek' THEN 3 WHEN 'qwen' THEN 4 ELSE 5 END")?.query_map([],row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn save_provider_profile(&mut self, p: &Provider) -> Result<()> {
        if !matches!(
            p.id.as_str(),
            "openai" | "claude" | "gemini" | "deepseek" | "qwen" | "legacy"
        ) || !matches!(
            p.protocol.as_str(),
            "openai_chat" | "openai_responses" | "anthropic" | "google"
        ) || p.model.len() > 512
            || p.base_url.len() > 4096
            || p.parameters_json.len() > 16384
        {
            return Err(StoreError::Invalid);
        }
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO provider_profiles(id,base_url,model,protocol,parameters_json,stream) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET base_url=excluded.base_url,model=excluded.model,protocol=excluded.protocol,parameters_json=excluded.parameters_json,stream=excluded.stream",params![p.id,p.base_url,p.model,p.protocol,p.parameters_json,p.stream])?;
        tx.execute("UPDATE provider SET profile_id=?1,base_url=?2,model=?3,protocol=?4,parameters_json=?5,stream=?6 WHERE id=1",params![p.id,p.base_url,p.model,p.protocol,p.parameters_json,p.stream])?;
        tx.commit()?;
        Ok(())
    }
    pub fn select_provider(&mut self, id: &str) -> Result<Provider> {
        let p=self.conn.query_row("SELECT id,base_url,model,protocol,parameters_json,stream FROM provider_profiles WHERE id=?1",[id],row).optional()?.ok_or(StoreError::NotFound)?;
        self.save_provider_profile(&p)?;
        Ok(p)
    }
    pub fn save_provider(&mut self, base_url: &str, model: &str) -> Result<()> {
        self.save_provider_profile(&Provider {
            base_url: base_url.into(),
            model: model.into(),
            ..Provider::default()
        })
    }
}
