use tower_lsp::lsp_types::DidChangeTextDocumentParams;

use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn handle_did_change(&self, did_change_params: DidChangeTextDocumentParams) {
        let Some(full_document_change) = did_change_params.content_changes.into_iter().last()
        else {
            return;
        };

        self.document_contents.lock().await.insert(
            did_change_params.text_document.uri,
            full_document_change.text,
        );

        self.refresh_diagnostics().await;
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use tower_lsp::LanguageServer as _;
    use tower_lsp::lsp_types::DidChangeTextDocumentParams;
    use tower_lsp::lsp_types::TextDocumentContentChangeEvent;
    use tower_lsp::lsp_types::Url;
    use tower_lsp::lsp_types::VersionedTextDocumentIdentifier;

    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    fn build_did_change_params(
        document_uri: Url,
        full_document_contents: &[&str],
    ) -> DidChangeTextDocumentParams {
        DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier::new(document_uri, 2),
            content_changes: full_document_contents
                .iter()
                .map(|full_document_content| TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: (*full_document_content).to_owned(),
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn keeps_last_full_document_change() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let document_uri = LincitationServiceFixture::document_uri()?;
        let last_document_content = "package final";
        let expected_document_content = Some(last_document_content.to_owned());

        lincitation_service
            .open_document(document_uri.clone(), "package main")
            .await;
        lincitation_service
            .did_change(build_did_change_params(
                document_uri.clone(),
                &["package draft", last_document_content],
            ))
            .await;

        let document_content = lincitation_service.document_content(&document_uri).await;

        assert_eq!(document_content, expected_document_content);

        Ok(())
    }

    #[tokio::test]
    async fn ignores_change_without_content() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let document_uri = LincitationServiceFixture::document_uri()?;
        let opened_document_content = "package main";
        let expected_document_content = Some(opened_document_content.to_owned());

        lincitation_service
            .open_document(document_uri.clone(), opened_document_content)
            .await;
        lincitation_service
            .did_change(build_did_change_params(document_uri.clone(), &[]))
            .await;

        let document_content = lincitation_service.document_content(&document_uri).await;

        assert_eq!(document_content, expected_document_content);

        Ok(())
    }
}
