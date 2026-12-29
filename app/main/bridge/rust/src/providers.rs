use super::*;
#[uniffi::export]
impl AppClient {
    pub fn provider_profiles(&self) -> Result<Vec<ProviderSettings>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .provider_profiles()
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn save_provider_settings(&self, p: ProviderSettings) -> Result<()> {
        let c = lingchuang_ai::Config {
            base_url: p.base_url.clone(),
            model: p.model.clone(),
            protocol: lingchuang_ai::Protocol::parse(&p.protocol).map_err(error)?,
            provider_id: p.id.clone(),
            parameters_json: p.parameters_json.clone(),
            stream: p.stream,
        };
        lingchuang_ai::validate_connection(&c).map_err(error)?;
        self.store
            .lock()
            .map_err(error)?
            .save_provider_profile(&db::Provider {
                id: p.id,
                base_url: p.base_url,
                model: p.model,
                protocol: p.protocol,
                parameters_json: p.parameters_json,
                stream: p.stream,
            })
            .map_err(error)
    }
    pub fn select_provider(&self, id: String) -> Result<ProviderSettings> {
        self.store
            .lock()
            .map_err(error)?
            .select_provider(&id)
            .map(Into::into)
            .map_err(error)
    }
}
