use serde::Deserialize;
use tower_lsp::lsp_types::Diagnostic;

#[derive(Deserialize)]
pub struct InferenceDiagnosticsResponse {
    pub diagnostics: Vec<Diagnostic>,
}
