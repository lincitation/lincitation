use tower_lsp::lsp_types::DidOpenTextDocumentParams;

use crate::server::lincitation_service::LincitationService;

impl LincitationService {
    pub async fn handle_did_open(&self, did_open_params: DidOpenTextDocumentParams) {
        self.document_contents.lock().await.insert(
            did_open_params.text_document.uri,
            did_open_params.text_document.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use anyhow::Result;
    use tower_lsp::lsp_types::Url;

    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    #[tokio::test]
    async fn stores_opened_document_content() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let document_uri = LincitationServiceFixture::document_uri()?;
        let opened_document_content = "package main";
        let expected_document_content = Some(opened_document_content.to_owned());

        lincitation_service
            .open_document(document_uri.clone(), opened_document_content)
            .await;

        let document_content = lincitation_service.document_content(&document_uri).await;

        assert_eq!(document_content, expected_document_content);

        Ok(())
    }

    #[tokio::test]
    async fn stores_another_opened_document_in_server_state() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let first_document_uri = LincitationServiceFixture::document_uri()?;
        let second_document_uri = Url::parse("file:///workspace/util.go")?;
        let first_document_content = "package main";
        let second_document_content = "package util";
        let expected_document_contents = HashMap::from([
            (
                first_document_uri.clone(),
                first_document_content.to_owned(),
            ),
            (
                second_document_uri.clone(),
                second_document_content.to_owned(),
            ),
        ]);

        lincitation_service
            .open_document(first_document_uri, first_document_content)
            .await;
        lincitation_service
            .open_document(second_document_uri, second_document_content)
            .await;

        let document_contents = lincitation_service.document_contents.lock().await.clone();

        assert_eq!(document_contents, expected_document_contents);

        Ok(())
    }
}
