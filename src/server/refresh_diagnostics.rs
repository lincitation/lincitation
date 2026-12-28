use log::error;

use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn refresh_diagnostics(&self) {
        if let Err(refresh_error) = self.lsp_client.workspace_diagnostic_refresh().await {
            error!("Failed to refresh diagnostics: {refresh_error}");
        }
    }
}
