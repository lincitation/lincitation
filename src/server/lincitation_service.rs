use std::collections::HashMap;

use async_openai::Client;
use async_openai::config::OpenAIConfig;
use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
use tokio::io::stdin;
use tokio::io::stdout;
use tokio::sync::Mutex;
use tower_lsp::Client as LspClient;
use tower_lsp::LanguageServer;
use tower_lsp::LspService;
use tower_lsp::Server;
use tower_lsp::jsonrpc;
use tower_lsp::lsp_types::DidChangeTextDocumentParams;
use tower_lsp::lsp_types::DidCloseTextDocumentParams;
use tower_lsp::lsp_types::DidOpenTextDocumentParams;
use tower_lsp::lsp_types::DocumentDiagnosticParams;
use tower_lsp::lsp_types::DocumentDiagnosticReportResult;
use tower_lsp::lsp_types::InitializeParams;
use tower_lsp::lsp_types::InitializeResult;
use tower_lsp::lsp_types::Url;

use crate::server::lincitation_service_params::LincitationServiceParams;

const DID_CHANGE_PROMPT_METHOD: &str = "experimental/didChangePrompt";

pub struct LincitationService {
    pub lsp_client: LspClient,
    pub inference_client: Client<OpenAIConfig>,
    pub model: String,
    pub temperature: f32,
    pub diagnostics_user_prompt: Mutex<Option<String>>,
    pub document_contents: Mutex<HashMap<Url, String>>,
}

impl LincitationService {
    #[must_use]
    pub fn new(
        lsp_client: LspClient,
        lincitation_service_params: LincitationServiceParams,
    ) -> Self {
        let inference_client_config = OpenAIConfig::new()
            .with_api_base(&lincitation_service_params.inference_server_address.api_base);

        Self {
            lsp_client,
            inference_client: Client::with_config(inference_client_config),
            model: lincitation_service_params.model,
            temperature: lincitation_service_params.temperature,
            diagnostics_user_prompt: Mutex::new(None),
            document_contents: Mutex::new(HashMap::new()),
        }
    }

    pub async fn serve<TInput, TOutput>(
        lincitation_service_params: LincitationServiceParams,
        lsp_input: TInput,
        lsp_output: TOutput,
    ) where
        TInput: AsyncRead + Unpin,
        TOutput: AsyncWrite,
    {
        let (lincitation_lsp_service, lsp_client_socket) =
            LspService::build(|lsp_client| Self::new(lsp_client, lincitation_service_params))
                .custom_method(DID_CHANGE_PROMPT_METHOD, Self::handle_did_change_prompt)
                .finish();

        Server::new(lsp_input, lsp_output, lsp_client_socket)
            .serve(lincitation_lsp_service)
            .await;
    }

    pub async fn start(lincitation_service_params: LincitationServiceParams) {
        Self::serve(lincitation_service_params, stdin(), stdout()).await;
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for LincitationService {
    async fn initialize(&self, _: InitializeParams) -> jsonrpc::Result<InitializeResult> {
        self.handle_initialize()
    }

    async fn shutdown(&self) -> jsonrpc::Result<()> {
        self.handle_shutdown()
    }

    async fn did_open(&self, did_open_params: DidOpenTextDocumentParams) {
        self.handle_did_open(did_open_params).await;
    }

    async fn did_change(&self, did_change_params: DidChangeTextDocumentParams) {
        self.handle_did_change(did_change_params).await;
    }

    async fn did_close(&self, did_close_params: DidCloseTextDocumentParams) {
        self.handle_did_close(did_close_params).await;
    }

    async fn diagnostic(
        &self,
        document_diagnostic_params: DocumentDiagnosticParams,
    ) -> jsonrpc::Result<DocumentDiagnosticReportResult> {
        self.handle_diagnostic(document_diagnostic_params).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use anyhow::anyhow;
    use serde_json::Value;
    use serde_json::json;
    use tokio::io::AsyncBufReadExt as _;
    use tokio::io::AsyncReadExt as _;
    use tokio::io::AsyncWriteExt as _;
    use tokio::io::BufReader;
    use tokio::io::DuplexStream;
    use tokio::io::duplex;
    use tokio::spawn;
    use wiremock::Mock;
    use wiremock::MockServer;
    use wiremock::ResponseTemplate;
    use wiremock::matchers::method;
    use wiremock::matchers::path;

    use super::*;
    use crate::server::lincitation_service_fixture::FIXTURE_DOCUMENT_URI;
    use crate::server::lincitation_service_fixture::FIXTURE_MODEL;
    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    const LSP_STREAM_BUFFER_SIZE: usize = 64 * 1024;
    const DIAGNOSTICS_USER_PROMPT: &str = "Flag every missing semicolon.";

    struct LspClientConnection {
        lsp_client_writer: DuplexStream,
        lsp_client_reader: BufReader<DuplexStream>,
    }

    impl LspClientConnection {
        async fn send_message(&mut self, lsp_message: &Value) -> Result<()> {
            let lsp_message_body = lsp_message.to_string();

            self.lsp_client_writer
                .write_all(
                    format!(
                        "Content-Length: {}\r\n\r\n{lsp_message_body}",
                        lsp_message_body.len()
                    )
                    .as_bytes(),
                )
                .await?;

            Ok(())
        }

        async fn receive_message(&mut self) -> Result<Value> {
            let mut content_length: Option<usize> = None;
            let mut header_line = String::new();

            loop {
                header_line.clear();
                self.lsp_client_reader.read_line(&mut header_line).await?;

                match header_line.trim_end() {
                    "" => break,
                    header => {
                        if let Some(content_length_value) = header.strip_prefix("Content-Length: ")
                        {
                            content_length = Some(content_length_value.parse()?);
                        }
                    }
                }
            }

            let mut lsp_message_body = vec![
                0;
                content_length.ok_or_else(|| anyhow!(
                    "LSP message has no Content-Length header"
                ))?
            ];

            self.lsp_client_reader
                .read_exact(&mut lsp_message_body)
                .await?;

            Ok(serde_json::from_slice(&lsp_message_body)?)
        }

        async fn initialize(&mut self) -> Result<()> {
            self.send_message(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "capabilities": {} },
            }))
            .await?;
            self.receive_message().await?;
            self.send_message(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }))
                .await?;

            Ok(())
        }

        async fn change_prompt(&mut self, diagnostics_user_prompt: &str) -> Result<Value> {
            self.send_message(&json!({
                "jsonrpc": "2.0",
                "method": "experimental/didChangePrompt",
                "params": { "prompt": diagnostics_user_prompt },
            }))
            .await?;

            self.receive_message().await
        }

        async fn change_document(&mut self, document_content: &str) -> Result<Value> {
            self.send_message(&json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didChange",
                "params": {
                    "textDocument": { "uri": FIXTURE_DOCUMENT_URI, "version": 2 },
                    "contentChanges": [{ "text": document_content }],
                },
            }))
            .await?;

            self.receive_message().await
        }
    }

    fn connect_lsp_client(api_base: &str) -> LspClientConnection {
        let (lsp_client_writer, lsp_server_input) = duplex(LSP_STREAM_BUFFER_SIZE);
        let (lsp_server_output, lsp_client_output) = duplex(LSP_STREAM_BUFFER_SIZE);

        spawn(LincitationService::serve(
            LincitationServiceFixture::build_service_params(api_base),
            lsp_server_input,
            lsp_server_output,
        ));

        LspClientConnection {
            lsp_client_writer,
            lsp_client_reader: BufReader::new(lsp_client_output),
        }
    }

    async fn start_inference_server() -> MockServer {
        let inference_server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "chatcmpl-fixture",
                "object": "chat.completion",
                "created": 0,
                "model": FIXTURE_MODEL,
                "choices": [{
                    "index": 0,
                    "message": { "role": "assistant", "content": r#"{"diagnostics": []}"# },
                    "finish_reason": "stop",
                }],
            })))
            .mount(&inference_server)
            .await;

        inference_server
    }

    async fn read_first_system_message_content(inference_server: &MockServer) -> Result<String> {
        let inference_requests = inference_server
            .received_requests()
            .await
            .ok_or_else(|| anyhow!("Inference server did not record requests"))?;
        let first_inference_request = inference_requests
            .first()
            .ok_or_else(|| anyhow!("Inference server received no request"))?;
        let chat_completion_request: Value = serde_json::from_slice(&first_inference_request.body)?;

        chat_completion_request["messages"][0]["content"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| anyhow!("System message has no text content"))
    }

    #[tokio::test]
    async fn requests_diagnostics_refresh_after_prompt_change() -> Result<()> {
        let mut lsp_client_connection = connect_lsp_client(UNREACHABLE_API_BASE);
        let expected_method = json!("workspace/diagnostic/refresh");

        lsp_client_connection.initialize().await?;

        let refresh_request = lsp_client_connection
            .change_prompt(DIAGNOSTICS_USER_PROMPT)
            .await?;
        let refresh_method = refresh_request["method"].clone();

        assert_eq!(refresh_method, expected_method);

        Ok(())
    }

    #[tokio::test]
    async fn requests_diagnostics_refresh_after_document_change() -> Result<()> {
        let mut lsp_client_connection = connect_lsp_client(UNREACHABLE_API_BASE);
        let expected_method = json!("workspace/diagnostic/refresh");

        lsp_client_connection.initialize().await?;

        let refresh_request = lsp_client_connection
            .change_document("counter.count(index);")
            .await?;
        let refresh_method = refresh_request["method"].clone();

        assert_eq!(refresh_method, expected_method);

        Ok(())
    }

    #[tokio::test]
    async fn sends_changed_prompt_to_inference_server() -> Result<()> {
        let inference_server = start_inference_server().await;
        let mut lsp_client_connection =
            connect_lsp_client(&format!("{}/v1", inference_server.uri()));
        let expected_system_message_suffix = format!("\n\n{DIAGNOSTICS_USER_PROMPT}");

        lsp_client_connection.initialize().await?;
        lsp_client_connection
            .send_message(&json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": FIXTURE_DOCUMENT_URI,
                        "languageId": "go",
                        "version": 1,
                        "text": "counter.count(index)",
                    },
                },
            }))
            .await?;

        let refresh_request = lsp_client_connection
            .change_prompt(DIAGNOSTICS_USER_PROMPT)
            .await?;

        lsp_client_connection
            .send_message(&json!({ "jsonrpc": "2.0", "id": refresh_request["id"], "result": null }))
            .await?;
        lsp_client_connection
            .send_message(&json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "textDocument/diagnostic",
                "params": { "textDocument": { "uri": FIXTURE_DOCUMENT_URI } },
            }))
            .await?;
        lsp_client_connection.receive_message().await?;

        let system_message_content = read_first_system_message_content(&inference_server).await?;

        assert!(system_message_content.ends_with(&expected_system_message_suffix));

        Ok(())
    }
}
