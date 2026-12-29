use super::*;
/// Atlas JSON v1 is a bounded, closed tagged contract owned by Rust.
#[uniffi::export]
impl AppClient {
    pub fn world_view(&self, request: String) -> Result<String> {
        self.store
            .lock()
            .map_err(error)?
            .atlas_command(&request)
            .map_err(error)
    }
    pub fn import_world_map(&self, world: String, title: String, path: String) -> Result<String> {
        self.store
            .lock()
            .map_err(error)?
            .atlas_import_map(&world, &title, Path::new(&path))
            .map_err(error)
    }
    pub fn export_world_map(&self, world: String, id: String, path: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .atlas_export_map(&world, &id, Path::new(&path))
            .map_err(error)
    }
}
