use log::error;

use crate::server::did_change_prompt_params::DidChangePromptParams;
use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn handle_did_change_prompt(&self, did_change_prompt_params: DidChangePromptParams) {
        *self.diagnostics_user_prompt.lock().await = Some(did_change_prompt_params.prompt);

        if let Err(refresh_error) = self.lsp_client.workspace_diagnostic_refresh().await {
            error!("Failed to refresh diagnostics: {refresh_error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::server::did_change_prompt_params::DidChangePromptParams;
    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    #[tokio::test]
    async fn stores_prompt_even_when_refresh_fails() {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let expected_diagnostics_user_prompt = Some("Flag every missing semicolon.".to_owned());

        lincitation_service
            .handle_did_change_prompt(DidChangePromptParams {
                prompt: "Flag every missing semicolon.".to_owned(),
            })
            .await;

        let diagnostics_user_prompt = lincitation_service
            .diagnostics_user_prompt
            .lock()
            .await
            .clone();

        assert_eq!(diagnostics_user_prompt, expected_diagnostics_user_prompt);
    }
}
