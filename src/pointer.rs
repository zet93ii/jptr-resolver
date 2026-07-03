use std::fmt;

use crate::json::Json;

/// Problems found while reading a pointer or walking a document.
#[derive(Debug, PartialEq)]
pub enum PointerError {
    MissingSlash,
    BadEscape(String),
    BadIndex(String),
    NotFound(String),
    NotAnObject(String),
    AppendToken,
}

impl fmt::Display for PointerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PointerError::MissingSlash => f.write_str("pointer must be empty or start with '/'"),
            PointerError::BadEscape(token) => write!(f, "invalid escape in `{}`", token),
            PointerError::BadIndex(token) => write!(f, "`{}` is not an array index", token),
            PointerError::NotFound(token) => write!(f, "nothing at `{}`", token),
            PointerError::NotAnObject(token) => write!(f, "cannot look up `{}` on a scalar", token),
            PointerError::AppendToken => f.write_str("`-` only applies to writes"),
        }
    }
}

impl std::error::Error for PointerError {}

/// Split a pointer into unescaped reference tokens.
pub fn parse_pointer(input: &str) -> Result<Vec<String>, PointerError> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    if !input.starts_with('/') {
        return Err(PointerError::MissingSlash);
    }
    input[1..].split('/').map(unescape).collect()
}

fn unescape(token: &str) -> Result<String, PointerError> {
    if !token.contains('~') {
        return Ok(token.to_string());
    }
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars();
    while let Some(ch) = chars.next() {
        if ch != '~' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('0') => out.push('~'),
            Some('1') => out.push('/'),
            _ => return Err(PointerError::BadEscape(token.to_string())),
        }
    }
    Ok(out)
}

/// Walk `tokens` from `root` and borrow the selected value.
pub fn resolve<'a>(root: &'a Json, tokens: &[String]) -> Result<&'a Json, PointerError> {
    let mut current = root;
    for token in tokens {
        current = match current {
            Json::Object(map) => map
                .get(token)
                .ok_or_else(|| PointerError::NotFound(token.clone()))?,
            Json::Array(items) => {
                if token == "-" {
                    return Err(PointerError::AppendToken);
                }
                let index: usize = token
                    .parse()
                    .map_err(|_| PointerError::BadIndex(token.clone()))?;
                items
                    .get(index)
                    .ok_or_else(|| PointerError::NotFound(token.clone()))?
            }
            _ => return Err(PointerError::NotAnObject(token.clone())),
        };
    }
    Ok(current)
}
