use serde::Deserialize;

use crate::server::inference_diagnostic::InferenceDiagnostic;

#[derive(Deserialize)]
pub struct InferenceDiagnosticsResponse {
    pub diagnostics: Vec<InferenceDiagnostic>,
}
