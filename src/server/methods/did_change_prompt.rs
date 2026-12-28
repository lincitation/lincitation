use crate::server::did_change_prompt_params::DidChangePromptParams;
use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn handle_did_change_prompt(&self, did_change_prompt_params: DidChangePromptParams) {
        *self.diagnostics_user_prompt.lock().await = Some(did_change_prompt_params.prompt);

        self.refresh_diagnostics().await;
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
        let diagnostics_user_prompt = "Flag every missing semicolon.".to_owned();
        let expected_diagnostics_user_prompt = Some(diagnostics_user_prompt.clone());

        lincitation_service
            .handle_did_change_prompt(DidChangePromptParams {
                prompt: diagnostics_user_prompt,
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
