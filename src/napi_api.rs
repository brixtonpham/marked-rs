use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::core::{self, MarkedOptions};

fn parse_opts(opts_json: Option<String>) -> Result<MarkedOptions> {
    match opts_json {
        Some(s) if !s.is_empty() => serde_json::from_str(&s)
            .map_err(|e| Error::new(Status::InvalidArg, format!("Invalid options: {e}"))),
        _ => Ok(MarkedOptions::default()),
    }
}

#[napi]
pub fn parse_html_native(src: String, opts_json: Option<String>) -> Result<String> {
    let opts = parse_opts(opts_json)?;
    Ok(core::parse_html(&src, &opts))
}

#[napi]
pub fn parse_inline_html_native(src: String, opts_json: Option<String>) -> Result<String> {
    let opts = parse_opts(opts_json)?;
    Ok(core::parse_inline_html(&src, &opts))
}

#[napi]
pub fn parse_batch_html_native(
    inputs: Vec<String>,
    opts_json: Option<String>,
) -> Result<Vec<String>> {
    let opts = parse_opts(opts_json)?;
    Ok(core::parse_batch_html(&inputs, &opts))
}

#[napi]
pub fn lex_to_json_native(src: String, opts_json: Option<String>) -> Result<String> {
    let opts = parse_opts(opts_json)?;
    core::lex_to_json(&src, &opts).map_err(|e| Error::new(Status::GenericFailure, e))
}
