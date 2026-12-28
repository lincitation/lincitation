use anyhow::Result;
use anyhow::anyhow;
use async_openai::types::chat::ChatCompletionRequestSystemMessage;
use async_openai::types::chat::ChatCompletionRequestUserMessage;
use async_openai::types::chat::CreateChatCompletionRequest;
use async_openai::types::chat::CreateChatCompletionRequestArgs;
use async_openai::types::chat::ResponseFormat;
use async_openai::types::chat::ResponseFormatJsonSchema;
use tower_lsp::jsonrpc;
use tower_lsp::jsonrpc::ErrorCode;
use tower_lsp::lsp_types::Diagnostic;
use tower_lsp::lsp_types::DocumentDiagnosticParams;
use tower_lsp::lsp_types::DocumentDiagnosticReport;
use tower_lsp::lsp_types::DocumentDiagnosticReportResult;
use tower_lsp::lsp_types::FullDocumentDiagnosticReport;
use tower_lsp::lsp_types::RelatedFullDocumentDiagnosticReport;

use crate::server::diagnostics_structured_output_format::DIAGNOSTICS_STRUCTURED_OUTPUT_FORMAT;
use crate::server::indexed_document::IndexedDocument;
use crate::server::lincitation_service::LincitationService;
use crate::server::load_diagnostics_system_prompt::load_diagnostics_system_prompt;

const DIAGNOSTICS_RESPONSE_FORMAT_NAME: &str = "lincitation_diagnostics";

fn build_diagnostics_response_format() -> Result<ResponseFormat> {
    Ok(ResponseFormat::JsonSchema {
        json_schema: ResponseFormatJsonSchema {
            description: None,
            name: DIAGNOSTICS_RESPONSE_FORMAT_NAME.to_owned(),
            schema: serde_json::from_str(DIAGNOSTICS_STRUCTURED_OUTPUT_FORMAT)?,
            strict: Some(true),
        },
    })
}

const fn build_full_document_diagnostic_report(
    diagnostics: Vec<Diagnostic>,
) -> DocumentDiagnosticReportResult {
    DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Full(
        RelatedFullDocumentDiagnosticReport {
            related_documents: None,
            full_document_diagnostic_report: FullDocumentDiagnosticReport {
                result_id: None,
                items: diagnostics,
            },
        },
    ))
}

impl LincitationService {
    pub async fn handle_diagnostic(
        &self,
        document_diagnostic_params: DocumentDiagnosticParams,
    ) -> jsonrpc::Result<DocumentDiagnosticReportResult> {
        let Some(diagnostics_user_prompt) = self.diagnostics_user_prompt.lock().await.clone()
        else {
            return Ok(build_full_document_diagnostic_report(Vec::new()));
        };
        let Some(document_content) = self
            .document_contents
            .lock()
            .await
            .get(&document_diagnostic_params.text_document.uri)
            .cloned()
        else {
            return Err(jsonrpc::Error::invalid_params(
                "Diagnostics were requested for a document that is not open",
            ));
        };
        let diagnostics = self
            .request_inference_server(&diagnostics_user_prompt, &document_content)
            .await
            .map_err(|inference_error| jsonrpc::Error {
                code: ErrorCode::InternalError,
                message: format!("{inference_error:#}").into(),
                data: None,
            })?;

        Ok(build_full_document_diagnostic_report(diagnostics))
    }

    fn build_diagnostics_completion_request(
        &self,
        diagnostics_system_prompt: &str,
        diagnostics_user_prompt: &str,
        indexed_document_content: &str,
    ) -> Result<CreateChatCompletionRequest> {
        let diagnostics_prompt_message = ChatCompletionRequestSystemMessage::from(format!(
            "{diagnostics_system_prompt}\n\n{diagnostics_user_prompt}"
        ));
        let document_content_message =
            ChatCompletionRequestUserMessage::from(indexed_document_content);

        Ok(CreateChatCompletionRequestArgs::default()
            .model(&self.model)
            .messages([
                diagnostics_prompt_message.into(),
                document_content_message.into(),
            ])
            .response_format(build_diagnostics_response_format()?)
            .temperature(self.temperature)
            .build()?)
    }

    async fn request_inference_server(
        &self,
        diagnostics_user_prompt: &str,
        document_content: &str,
    ) -> Result<Vec<Diagnostic>> {
        let indexed_document = IndexedDocument::new(document_content)?;
        let diagnostics_system_prompt = load_diagnostics_system_prompt().await?;
        let diagnostics_completion_request = self.build_diagnostics_completion_request(
            &diagnostics_system_prompt,
            diagnostics_user_prompt,
            &indexed_document.indexed_content,
        )?;

        let diagnostics_completion_response = self
            .inference_client
            .chat()
            .create(diagnostics_completion_request)
            .await?;
        let diagnostics_completion_content = diagnostics_completion_response
            .choices
            .into_iter()
            .next()
            .and_then(|diagnostics_completion_choice| diagnostics_completion_choice.message.content)
            .ok_or_else(|| anyhow!("Inference server response has no completion content"))?;

        indexed_document.parse_diagnostics_completion_content(&diagnostics_completion_content)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use anyhow::anyhow;
    use async_openai::types::chat::ResponseFormatJsonSchema;
    use serde_json::Value;
    use serde_json::json;
    use tower_lsp::LanguageServer as _;
    use tower_lsp::lsp_types::DiagnosticSeverity;
    use tower_lsp::lsp_types::PartialResultParams;
    use tower_lsp::lsp_types::Position;
    use tower_lsp::lsp_types::Range;
    use tower_lsp::lsp_types::TextDocumentIdentifier;
    use tower_lsp::lsp_types::WorkDoneProgressParams;
    use wiremock::Mock;
    use wiremock::MockServer;
    use wiremock::ResponseTemplate;
    use wiremock::matchers::method;
    use wiremock::matchers::path;

    use super::*;
    use crate::server::lincitation_service_fixture::FIXTURE_MODEL;
    use crate::server::lincitation_service_fixture::LincitationServiceFixture;
    use crate::server::lincitation_service_fixture::UNREACHABLE_API_BASE;

    fn build_document_diagnostic_params() -> Result<DocumentDiagnosticParams> {
        Ok(DocumentDiagnosticParams {
            text_document: TextDocumentIdentifier::new(LincitationServiceFixture::document_uri()?),
            identifier: None,
            previous_result_id: None,
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
    }

    fn build_chat_completion_response(completion_choices: &Value) -> Value {
        json!({
            "id": "chatcmpl-fixture",
            "object": "chat.completion",
            "created": 0,
            "model": FIXTURE_MODEL,
            "choices": completion_choices,
        })
    }

    fn build_completion_choice(completion_content: &str) -> Value {
        json!([{
            "index": 0,
            "message": { "role": "assistant", "content": completion_content },
            "finish_reason": "stop",
        }])
    }

    async fn start_inference_server(chat_completion_response: Value) -> MockServer {
        let inference_server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(chat_completion_response))
            .mount(&inference_server)
            .await;

        inference_server
    }

    async fn set_diagnostics_user_prompt(
        lincitation_service: &LincitationService,
        diagnostics_user_prompt: &str,
    ) {
        *lincitation_service.diagnostics_user_prompt.lock().await =
            Some(diagnostics_user_prompt.to_owned());
    }

    async fn build_prompted_fixture_with_open_document(
        inference_server: &MockServer,
    ) -> Result<LincitationServiceFixture> {
        let lincitation_service_fixture =
            LincitationServiceFixture::new(&format!("{}/v1", inference_server.uri()));
        let lincitation_service = lincitation_service_fixture.lincitation_service();

        lincitation_service
            .open_document(
                LincitationServiceFixture::document_uri()?,
                "counter.count(index)\nreturn",
            )
            .await;
        set_diagnostics_user_prompt(lincitation_service, "Flag every missing semicolon.").await;

        Ok(lincitation_service_fixture)
    }

    fn extract_report_items(
        document_diagnostic_report_result: DocumentDiagnosticReportResult,
    ) -> Result<Vec<Diagnostic>> {
        match document_diagnostic_report_result {
            DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Full(
                related_full_document_diagnostic_report,
            )) => Ok(related_full_document_diagnostic_report
                .full_document_diagnostic_report
                .items),
            unexpected_report => Err(anyhow!(
                "Expected a full report, got: {unexpected_report:?}"
            )),
        }
    }

    #[test]
    fn builds_strict_json_schema_response_format() -> Result<()> {
        let expected_response_format = ResponseFormat::JsonSchema {
            json_schema: ResponseFormatJsonSchema {
                description: None,
                name: "lincitation_diagnostics".to_owned(),
                schema: serde_json::from_str(DIAGNOSTICS_STRUCTURED_OUTPUT_FORMAT)?,
                strict: Some(true),
            },
        };

        let response_format = build_diagnostics_response_format()?;

        assert_eq!(response_format, expected_response_format);

        Ok(())
    }

    #[test]
    fn wraps_diagnostics_in_full_report() -> Result<()> {
        let diagnostic = Diagnostic {
            message: "Typo.".to_owned(),
            ..Diagnostic::default()
        };
        let expected_report_items = vec![diagnostic.clone()];

        let report_items =
            extract_report_items(build_full_document_diagnostic_report(vec![diagnostic]))?;

        assert_eq!(report_items, expected_report_items);

        Ok(())
    }

    #[tokio::test]
    async fn returns_empty_report_before_any_prompt() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);

        let document_diagnostic_report_result = lincitation_service_fixture
            .lincitation_service()
            .diagnostic(build_document_diagnostic_params()?)
            .await?;
        let report_items = extract_report_items(document_diagnostic_report_result)?;

        assert!(report_items.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn rejects_diagnostics_for_document_that_is_not_open() -> Result<()> {
        let lincitation_service_fixture = LincitationServiceFixture::new(UNREACHABLE_API_BASE);
        let lincitation_service = lincitation_service_fixture.lincitation_service();
        let expected_error_code = ErrorCode::InvalidParams;

        set_diagnostics_user_prompt(lincitation_service, "Flag every typo.").await;

        let diagnostic_error = lincitation_service
            .diagnostic(build_document_diagnostic_params()?)
            .await
            .err()
            .ok_or_else(|| anyhow!("Expected an error for a document that is not open"))?;

        assert_eq!(diagnostic_error.code, expected_error_code);

        Ok(())
    }

    #[tokio::test]
    async fn converts_inference_char_ids_into_document_ranges() -> Result<()> {
        let diagnostic_feedback = "Missing semicolon.";
        let diagnostic_fix = "Add ;";
        let completion_content = json!({
            "diagnostics": [{
                "range": { "start": 1, "end": 1 },
                "feedback": diagnostic_feedback,
                "fix": diagnostic_fix,
                "severity": 1,
            }],
        })
        .to_string();
        let inference_server = start_inference_server(build_chat_completion_response(
            &build_completion_choice(&completion_content),
        ))
        .await;
        let lincitation_service_fixture =
            build_prompted_fixture_with_open_document(&inference_server).await?;
        let expected_diagnostics = vec![Diagnostic {
            range: Range::new(Position::new(0, 0), Position::new(0, 20)),
            severity: Some(DiagnosticSeverity::ERROR),
            message: format!("{diagnostic_feedback}\nFix: {diagnostic_fix}"),
            ..Diagnostic::default()
        }];

        let document_diagnostic_report_result = lincitation_service_fixture
            .lincitation_service()
            .diagnostic(build_document_diagnostic_params()?)
            .await?;
        let diagnostics = extract_report_items(document_diagnostic_report_result)?;

        assert_eq!(diagnostics, expected_diagnostics);

        Ok(())
    }

    #[tokio::test]
    async fn reports_internal_error_when_completion_has_no_content() -> Result<()> {
        let inference_server =
            start_inference_server(build_chat_completion_response(&json!([]))).await;
        let lincitation_service_fixture =
            build_prompted_fixture_with_open_document(&inference_server).await?;
        let expected_diagnostic_error = jsonrpc::Error {
            code: ErrorCode::InternalError,
            message: "Inference server response has no completion content".into(),
            data: None,
        };

        let diagnostic_error = lincitation_service_fixture
            .lincitation_service()
            .diagnostic(build_document_diagnostic_params()?)
            .await
            .err()
            .ok_or_else(|| anyhow!("Expected an error for a completion without content"))?;

        assert_eq!(diagnostic_error, expected_diagnostic_error);

        Ok(())
    }

    #[tokio::test]
    async fn reports_internal_error_when_inference_server_fails() -> Result<()> {
        let inference_server = MockServer::start().await;
        let lincitation_service_fixture =
            build_prompted_fixture_with_open_document(&inference_server).await?;
        let expected_error_code = ErrorCode::InternalError;

        let diagnostic_error = lincitation_service_fixture
            .lincitation_service()
            .diagnostic(build_document_diagnostic_params()?)
            .await
            .err()
            .ok_or_else(|| anyhow!("Expected an error for a failing inference server"))?;

        assert_eq!(diagnostic_error.code, expected_error_code);

        Ok(())
    }
}
