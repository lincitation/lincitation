use std::io::ErrorKind;
use std::path::Path;

use anyhow::Result;
use tokio::fs::read_to_string;

use crate::server::default_diagnostics_system_prompt::DEFAULT_DIAGNOSTICS_SYSTEM_PROMPT;

const DIAGNOSTICS_SYSTEM_PROMPT_PATH: &str = "./prompts/system_prompt.txt";

async fn read_diagnostics_system_prompt(diagnostics_system_prompt_path: &Path) -> Result<String> {
    match read_to_string(diagnostics_system_prompt_path).await {
        Ok(diagnostics_system_prompt) => Ok(diagnostics_system_prompt.trim_end().to_owned()),
        Err(read_error) if read_error.kind() == ErrorKind::NotFound => {
            Ok(DEFAULT_DIAGNOSTICS_SYSTEM_PROMPT.trim_end().to_owned())
        }
        Err(read_error) => Err(read_error.into()),
    }
}

pub async fn load_diagnostics_system_prompt() -> Result<String> {
    read_diagnostics_system_prompt(Path::new(DIAGNOSTICS_SYSTEM_PROMPT_PATH)).await
}
