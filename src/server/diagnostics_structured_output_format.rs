pub const DIAGNOSTICS_STRUCTURED_OUTPUT_FORMAT: &str = r#"{
    "type": "object",
    "properties": {
        "diagnostics": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "range": {
                        "type": "object",
                        "properties": {
                            "start": { "type": "integer" },
                            "end": { "type": "integer" }
                        },
                        "required": ["start", "end"],
                        "additionalProperties": false
                    },
                    "feedback": { "type": "string" },
                    "fix": { "type": "string" },
                    "severity": { "type": "integer", "enum": [1, 2, 3, 4] }
                },
                "required": ["range", "feedback", "fix", "severity"],
                "additionalProperties": false
            }
        }
    },
    "required": ["diagnostics"],
    "additionalProperties": false
}"#;
