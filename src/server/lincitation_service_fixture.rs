use anyhow::Result;
use tower_lsp::ClientSocket;
use tower_lsp::LanguageServer as _;
use tower_lsp::LspService;
use tower_lsp::lsp_types::DidOpenTextDocumentParams;
use tower_lsp::lsp_types::TextDocumentItem;
use tower_lsp::lsp_types::Url;

use crate::resolved_socket_addr::ResolvedSocketAddr;
use crate::server::lincitation_service::LincitationService;
use crate::server::lincitation_service_params::LincitationServiceParams;

pub const FIXTURE_DOCUMENT_URI: &str = "file:///workspace/main.go";
pub const FIXTURE_MODEL: &str = "fixture-model";
pub const FIXTURE_TEMPERATURE: f32 = 0.5;
pub const UNREACHABLE_API_BASE: &str = "http://127.0.0.1:1/v1";

pub struct LincitationServiceFixture {
    pub lincitation_lsp_service: LspService<LincitationService>,
    pub lsp_client_socket: ClientSocket,
}

impl LincitationServiceFixture {
    #[must_use]
    pub fn new(api_base: &str) -> Self {
        let (lincitation_lsp_service, lsp_client_socket) = LspService::new(|lsp_client| {
            LincitationService::new(lsp_client, Self::build_service_params(api_base))
        });

        Self {
            lincitation_lsp_service,
            lsp_client_socket,
        }
    }

    #[must_use]
    pub fn build_service_params(api_base: &str) -> LincitationServiceParams {
        LincitationServiceParams {
            inference_server_address: ResolvedSocketAddr {
                api_base: api_base.to_owned(),
            },
            model: FIXTURE_MODEL.to_owned(),
            temperature: FIXTURE_TEMPERATURE,
        }
    }

    pub fn document_uri() -> Result<Url> {
        Ok(Url::parse(FIXTURE_DOCUMENT_URI)?)
    }

    #[must_use]
    pub fn lincitation_service(&self) -> &LincitationService {
        self.lincitation_lsp_service.inner()
    }
}

impl LincitationService {
    pub async fn document_content(&self, document_uri: &Url) -> Option<String> {
        self.document_contents
            .lock()
            .await
            .get(document_uri)
            .cloned()
    }

    pub async fn open_document(&self, document_uri: Url, document_content: &str) {
        self.did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                document_uri,
                "go".to_owned(),
                1,
                document_content.to_owned(),
            ),
        })
        .await;
    }
}
