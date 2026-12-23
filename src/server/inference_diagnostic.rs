use serde::Deserialize;
use tower_lsp::lsp_types::DiagnosticSeverity;

use crate::server::inference_word_range::InferenceWordRange;

#[derive(Deserialize)]
pub struct InferenceDiagnostic {
    pub range: InferenceWordRange,
    pub feedback: String,
    pub fix: String,
    pub severity: DiagnosticSeverity,
}

impl InferenceDiagnostic {
    #[must_use]
    pub fn message(&self) -> String {
        format!("{}\nFix: {}", self.feedback, self.fix)
    }
}
