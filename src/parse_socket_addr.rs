use anyhow::Result;
use anyhow::anyhow;
use tower_lsp::lsp_types::Url;

use crate::resolved_socket_addr::ResolvedSocketAddr;

const DEFAULT_API_PATH: &str = "/v1";

fn parse_input_url(input_addr: &str) -> Result<Url> {
    let input_url = match input_addr.contains("://") {
        true => Url::parse(input_addr)?,
        false => Url::parse(&format!("http://{input_addr}"))?,
    };

    match input_url.scheme() {
        "http" | "https" => Ok(input_url),
        unsupported_scheme => Err(anyhow!("Unsupported URL scheme: {unsupported_scheme}")),
    }
}

fn build_api_base(input_url: &Url) -> String {
    let api_origin = input_url.origin().ascii_serialization();

    match input_url.path().trim_end_matches('/') {
        "" => format!("{api_origin}{DEFAULT_API_PATH}"),
        api_path => format!("{api_origin}{api_path}"),
    }
}

pub fn parse_socket_addr(input_addr: &str) -> Result<ResolvedSocketAddr> {
    let input_url = parse_input_url(input_addr)?;

    Ok(ResolvedSocketAddr {
        api_base: build_api_base(&input_url),
    })
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn assumes_http_for_address_without_scheme() -> Result<()> {
        let expected_api_base = "http://127.0.0.1:8080/v1";

        let resolved_socket_addr = parse_socket_addr("127.0.0.1:8080")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn keeps_https_scheme() -> Result<()> {
        let expected_api_base = "https://api.openai.com/v1";

        let resolved_socket_addr = parse_socket_addr("https://api.openai.com/v1")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn keeps_custom_api_path() -> Result<()> {
        let expected_api_base = "http://localhost:8080/openai";

        let resolved_socket_addr = parse_socket_addr("http://localhost:8080/openai")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn removes_trailing_slash_from_api_path() -> Result<()> {
        let expected_api_base = "http://localhost:8080/v1";

        let resolved_socket_addr = parse_socket_addr("http://localhost:8080/v1/")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn appends_default_api_path_to_bare_origin() -> Result<()> {
        let expected_api_base = "http://localhost:8080/v1";

        let resolved_socket_addr = parse_socket_addr("http://localhost:8080/")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn drops_query_from_api_base() -> Result<()> {
        let expected_api_base = "http://localhost:8080/openai";

        let resolved_socket_addr = parse_socket_addr("http://localhost:8080/openai?key=secret")?;

        assert_eq!(resolved_socket_addr.api_base, expected_api_base);

        Ok(())
    }

    #[test]
    fn rejects_parsing_unsupported_scheme() {
        let parse_result = parse_socket_addr("ftp://127.0.0.1:8080");

        assert!(parse_result.is_err());
    }

    #[test]
    fn rejects_parsing_invalid_address() {
        let parse_result = parse_socket_addr("http://");

        assert!(parse_result.is_err());
    }
}
