use serde::Deserialize;

#[derive(Deserialize)]
pub struct InferenceWordRange {
    pub start: u64,
    pub end: u64,
}
