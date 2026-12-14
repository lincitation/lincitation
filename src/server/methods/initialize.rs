use serde_json::json;
use tower_lsp::jsonrpc;
use tower_lsp::lsp_types::DiagnosticOptions;
use tower_lsp::lsp_types::DiagnosticServerCapabilities;
use tower_lsp::lsp_types::InitializeResult;
use tower_lsp::lsp_types::ServerCapabilities;
use tower_lsp::lsp_types::TextDocumentSyncCapability;
use tower_lsp::lsp_types::TextDocumentSyncKind;

use crate::server::lincitation_service::LincitationService;

const LINCITATION_DIAGNOSTICS_IDENTIFIER: &str = "lincitation";

impl LincitationService {
    pub fn handle_initialize(&self) -> jsonrpc::Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                diagnostic_provider: Some(DiagnosticServerCapabilities::Options(
                    DiagnosticOptions {
                        identifier: Some(LINCITATION_DIAGNOSTICS_IDENTIFIER.to_owned()),
                        inter_file_dependencies: false,
                        workspace_diagnostics: false,
                        ..DiagnosticOptions::default()
                    },
                )),
                experimental: Some(json!({ "didChangePrompt": true })),
                ..ServerCapabilities::default()
            },
            ..InitializeResult::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use serde_json::Value;
    use serde_json::json;
    use tower_lsp::LanguageServer as _;
    use tower_lsp::lsp_types::DiagnosticOptions;
    use tower_lsp::lsp_types::DiagnosticServerCapabilities;
    use tower_lsp::lsp_types::InitializeParams;
    use tower_lsp::lsp_types::ServerCapabilities;
    use tower_lsp::lsp_types::TextDocumentSyncCapability;
    use tower_lsp::lsp_types::TextDocumentSyncKind;

    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    async fn initialize_server_capabilities() -> Result<ServerCapabilities> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let initialize_result = lincitation_service_fixture
            .lincitation_service()
            .initialize(InitializeParams::default())
            .await?;

        Ok(initialize_result.capabilities)
    }

    #[tokio::test]
    async fn advertises_full_document_sync() -> Result<()> {
        let expected_text_document_sync =
            Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL));

        let server_capabilities = initialize_server_capabilities().await?;

        assert_eq!(
            server_capabilities.text_document_sync,
            expected_text_document_sync
        );

        Ok(())
    }

    #[tokio::test]
    async fn advertises_document_pull_diagnostics() -> Result<()> {
        let expected_diagnostic_provider =
            Some(DiagnosticServerCapabilities::Options(DiagnosticOptions {
                identifier: Some("lincitation".to_owned()),
                inter_file_dependencies: false,
                workspace_diagnostics: false,
                ..DiagnosticOptions::default()
            }));

        let server_capabilities = initialize_server_capabilities().await?;

        assert_eq!(
            server_capabilities.diagnostic_provider,
            expected_diagnostic_provider
        );

        Ok(())
    }

    #[tokio::test]
    async fn advertises_did_change_prompt_notification() -> Result<()> {
        let expected_experimental_capabilities: Option<Value> =
            Some(json!({ "didChangePrompt": true }));

        let server_capabilities = initialize_server_capabilities().await?;

        assert_eq!(
            server_capabilities.experimental,
            expected_experimental_capabilities
        );

        Ok(())
    }
}
