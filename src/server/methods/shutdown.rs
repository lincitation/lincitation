use tower_lsp::jsonrpc;

use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub const fn handle_shutdown(&self) -> jsonrpc::Result<()> {
        Ok(())
    }
}
