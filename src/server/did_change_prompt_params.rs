use serde::Deserialize;

#[derive(Deserialize)]
pub struct DidChangePromptParams {
    pub prompt: String,
}
