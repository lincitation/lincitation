use anyhow::Result;
use anyhow::anyhow;
use jsonrepair_rs::jsonrepair;
use serde_json::Value;
use tower_lsp::lsp_types::Diagnostic;
use tower_lsp::lsp_types::Position;
use tower_lsp::lsp_types::Range;

use crate::server::inference_diagnostics_response::InferenceDiagnosticsResponse;

fn advance_position(current_position: Position, document_char: char) -> Result<Position> {
    match document_char {
        '\n' => Ok(Position::new(current_position.line.saturating_add(1), 0)),
        _ => Ok(Position::new(
            current_position.line,
            current_position
                .character
                .saturating_add(u32::try_from(document_char.len_utf16())?),
        )),
    }
}

fn parse_word_id(word_id_value: &Value) -> Result<u64> {
    word_id_value
        .as_u64()
        .ok_or_else(|| anyhow!("Word ID must be a positive integer, got: {word_id_value}"))
}

pub struct IndexedDocument {
    pub indexed_content: String,
    pub word_ranges: Vec<Range>,
}

impl IndexedDocument {
    pub fn new(document_content: &str) -> Result<Self> {
        let mut indexed_document = Self {
            indexed_content: String::with_capacity(document_content.len()),
            word_ranges: Vec::new(),
        };
        let mut word_start_position: Option<Position> = None;
        let mut current_position = Position::new(0, 0);

        for document_char in document_content.chars() {
            match (document_char.is_whitespace(), word_start_position) {
                (true, Some(start_position)) => {
                    indexed_document.numerate_word(start_position, current_position);
                    word_start_position = None;
                }
                (false, None) => word_start_position = Some(current_position),
                _ => {}
            }

            indexed_document.indexed_content.push(document_char);
            current_position = advance_position(current_position, document_char)?;
        }

        if let Some(start_position) = word_start_position {
            indexed_document.numerate_word(start_position, current_position);
        }

        Ok(indexed_document)
    }

    pub fn parse_diagnostics_completion_content(
        &self,
        diagnostics_completion_content: &str,
    ) -> Result<Vec<Diagnostic>> {
        let repaired_diagnostics_completion_content = jsonrepair(diagnostics_completion_content)?;
        let mut inference_response: Value =
            serde_json::from_str(&repaired_diagnostics_completion_content)?;
        let Some(inference_diagnostics) = inference_response
            .get_mut("diagnostics")
            .and_then(Value::as_array_mut)
        else {
            return Err(anyhow!(
                "Inference server response has no diagnostics array"
            ));
        };

        inference_diagnostics
            .iter_mut()
            .try_for_each(|inference_diagnostic| {
                self.resolve_diagnostic_word_ids(inference_diagnostic)
            })?;

        let inference_diagnostics_response: InferenceDiagnosticsResponse =
            serde_json::from_value(inference_response)?;

        Ok(inference_diagnostics_response.diagnostics)
    }

    fn find_word_range(&self, word_id: u64) -> Result<Range> {
        usize::try_from(word_id)?
            .checked_sub(1)
            .and_then(|word_index| self.word_ranges.get(word_index))
            .copied()
            .ok_or_else(|| anyhow!("Inference server returned unknown word ID: {word_id}"))
    }

    fn numerate_word(&mut self, start_position: Position, end_position: Position) {
        self.word_ranges
            .push(Range::new(start_position, end_position));
        self.indexed_content.push('[');
        self.indexed_content
            .push_str(&self.word_ranges.len().to_string());
        self.indexed_content.push(']');
    }

    fn resolve_diagnostic_word_ids(&self, inference_diagnostic: &mut Value) -> Result<()> {
        let Some(diagnostic_range) = inference_diagnostic.get_mut("range") else {
            return Err(anyhow!("Inference diagnostic has no range"));
        };
        let start_word_id = parse_word_id(&diagnostic_range["start"])?;
        let end_word_id = parse_word_id(&diagnostic_range["end"])?;
        let first_word_range = self.find_word_range(start_word_id.min(end_word_id))?;
        let last_word_range = self.find_word_range(start_word_id.max(end_word_id))?;

        *diagnostic_range =
            serde_json::to_value(Range::new(first_word_range.start, last_word_range.end))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use serde_json::json;
    use tower_lsp::lsp_types::DiagnosticSeverity;

    use super::*;

    fn build_range(start_position: (u32, u32), end_position: (u32, u32)) -> Range {
        Range::new(
            Position::new(start_position.0, start_position.1),
            Position::new(end_position.0, end_position.1),
        )
    }

    #[test]
    fn numbers_each_char_sequence_after_its_last_character() -> Result<()> {
        let expected_indexed_content = "let[1]  x[2] =[3] 1;[4]";

        let indexed_document = IndexedDocument::new("let  x = 1;")?;

        assert_eq!(indexed_document.indexed_content, expected_indexed_content);

        Ok(())
    }

    #[test]
    fn records_char_ranges_across_lines() -> Result<()> {
        let expected_char_ranges = vec![
            build_range((0, 0), (0, 2)),
            build_range((0, 3), (0, 7)),
            build_range((1, 2), (1, 8)),
        ];

        let indexed_document = IndexedDocument::new("fn main\n  stop()\n")?;

        assert_eq!(indexed_document.word_ranges, expected_char_ranges);

        Ok(())
    }

    #[test]
    fn measures_columns_in_utf16_code_units() -> Result<()> {
        let expected_char_ranges = vec![build_range((0, 0), (0, 2)), build_range((0, 3), (0, 7))];

        let indexed_document = IndexedDocument::new("🦀 crab")?;

        assert_eq!(indexed_document.word_ranges, expected_char_ranges);

        Ok(())
    }

    #[test]
    fn indexes_no_chars_in_whitespace_only_document() -> Result<()> {
        let indexed_document = IndexedDocument::new(" \n\t ")?;

        assert!(indexed_document.word_ranges.is_empty());

        Ok(())
    }

    #[test]
    fn advances_to_next_line_on_newline() -> Result<()> {
        let expected_position = Position::new(4, 0);

        let position = advance_position(Position::new(3, 9), '\n')?;

        assert_eq!(position, expected_position);

        Ok(())
    }

    #[test]
    fn rejects_parsing_negative_char_id() {
        let char_id = json!(-1);

        let parse_result = parse_word_id(&char_id);

        assert!(parse_result.is_err());
    }

    #[test]
    fn rejects_parsing_non_integer_char_id() {
        let char_id = json!("3");

        let parse_result = parse_word_id(&char_id);

        assert!(parse_result.is_err());
    }

    #[test]
    fn finds_char_range_by_one_based_id() -> Result<()> {
        let indexed_document = IndexedDocument::new("first second")?;
        let expected_char_range = build_range((0, 6), (0, 12));

        let char_range = indexed_document.find_word_range(2)?;

        assert_eq!(char_range, expected_char_range);

        Ok(())
    }

    #[test]
    fn rejects_finding_char_id_zero() -> Result<()> {
        let indexed_document = IndexedDocument::new("first second")?;

        let find_result = indexed_document.find_word_range(0);

        assert!(find_result.is_err());

        Ok(())
    }

    #[test]
    fn rejects_finding_char_id_past_last_char_sequence() -> Result<()> {
        let indexed_document = IndexedDocument::new("first second")?;

        let find_result = indexed_document.find_word_range(3);

        assert!(find_result.is_err());

        Ok(())
    }

    #[test]
    fn resolves_char_ids_into_range_from_first_to_last_char_sequence() -> Result<()> {
        let indexed_document = IndexedDocument::new("one two\nthree four")?;
        let mut inference_diagnostic = json!({ "range": { "start": 2, "end": 3 } });
        let expected_range = serde_json::to_value(build_range((0, 4), (1, 5)))?;

        indexed_document.resolve_diagnostic_word_ids(&mut inference_diagnostic)?;

        let range = inference_diagnostic["range"].clone();

        assert_eq!(range, expected_range);

        Ok(())
    }

    #[test]
    fn resolves_reversed_char_ids_in_document_order() -> Result<()> {
        let indexed_document = IndexedDocument::new("one two three")?;
        let mut inference_diagnostic = json!({ "range": { "start": 3, "end": 1 } });
        let expected_range = serde_json::to_value(build_range((0, 0), (0, 13)))?;

        indexed_document.resolve_diagnostic_word_ids(&mut inference_diagnostic)?;

        let range = inference_diagnostic["range"].clone();

        assert_eq!(range, expected_range);

        Ok(())
    }

    #[test]
    fn rejects_parsing_diagnostic_without_range() -> Result<()> {
        let indexed_document = IndexedDocument::new("one")?;
        let mut inference_diagnostic = json!({ "message": "Typo." });

        let resolve_result =
            indexed_document.resolve_diagnostic_word_ids(&mut inference_diagnostic);

        assert!(resolve_result.is_err());

        Ok(())
    }

    #[test]
    fn parses_completion_into_lsp_diagnostics() -> Result<()> {
        let indexed_document = IndexedDocument::new("counter.count(index)")?;
        let completion_content = r#"{"diagnostics": [{"range": {"start": 1, "end": 1}, "message": "Missing semicolon. Fix: add ;", "severity": 1}]}"#;
        let expected_diagnostics = vec![Diagnostic {
            range: build_range((0, 0), (0, 20)),
            severity: Some(DiagnosticSeverity::ERROR),
            message: "Missing semicolon. Fix: add ;".to_owned(),
            ..Diagnostic::default()
        }];

        let diagnostics =
            indexed_document.parse_diagnostics_completion_content(completion_content)?;

        assert_eq!(diagnostics, expected_diagnostics);

        Ok(())
    }

    #[test]
    fn repairs_truncated_completion_before_parsing() -> Result<()> {
        let indexed_document = IndexedDocument::new("one two")?;
        let completion_content = r#"{"diagnostics": [{"range": {"start": 2, "end": 2}, "message": "Typo.", "severity": 2},"#;
        let expected_diagnostics = vec![Diagnostic {
            range: build_range((0, 4), (0, 7)),
            severity: Some(DiagnosticSeverity::WARNING),
            message: "Typo.".to_owned(),
            ..Diagnostic::default()
        }];

        let diagnostics =
            indexed_document.parse_diagnostics_completion_content(completion_content)?;

        assert_eq!(diagnostics, expected_diagnostics);

        Ok(())
    }

    #[test]
    fn rejects_parsing_without_diagnostics_array() -> Result<()> {
        let indexed_document = IndexedDocument::new("one")?;
        let completion_content = r#"{"diagnostics": null}"#;

        let parse_result =
            indexed_document.parse_diagnostics_completion_content(completion_content);

        assert!(parse_result.is_err());

        Ok(())
    }

    #[test]
    fn rejects_parsing_with_unknown_char_id() -> Result<()> {
        let indexed_document = IndexedDocument::new("one")?;
        let completion_content = r#"{"diagnostics": [{"range": {"start": 1, "end": 2}, "message": "Typo.", "severity": 2}]}"#;

        let parse_result =
            indexed_document.parse_diagnostics_completion_content(completion_content);

        assert!(parse_result.is_err());

        Ok(())
    }
}
