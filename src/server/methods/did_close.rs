use tower_lsp::lsp_types::DidCloseTextDocumentParams;

use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn handle_did_close(&self, did_close_params: DidCloseTextDocumentParams) {
        self.document_contents
            .lock()
            .await
            .remove(&did_close_params.text_document.uri);
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use tower_lsp::LanguageServer as _;
    use tower_lsp::lsp_types::DidCloseTextDocumentParams;
    use tower_lsp::lsp_types::TextDocumentIdentifier;

    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    #[tokio::test]
    async fn forgets_closed_document() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let document_uri = LincitationServiceFixture::document_uri()?;

        lincitation_service
            .open_document(document_uri.clone(), "package main")
            .await;
        lincitation_service
            .did_close(DidCloseTextDocumentParams {
                text_document: TextDocumentIdentifier::new(document_uri.clone()),
            })
            .await;

        let document_content = lincitation_service.document_content(&document_uri).await;

        assert!(document_content.is_none());

        Ok(())
    }
}
