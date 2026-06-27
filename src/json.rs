use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufRead};

/// A parsed JSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => f.write_str("null"),
            Json::Bool(value) => write!(f, "{}", value),
            Json::Number(value) => write!(f, "{}", value),
            Json::String(text) => write_escaped(f, text),
            Json::Array(items) => {
                f.write_str("[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 { f.write_str(",")?; }
                    write!(f, "{}", item)?;
                }
                f.write_str("]")
            }
            Json::Object(map) => {
                f.write_str("{")?;
                for (index, (key, value)) in map.iter().enumerate() {
                    if index > 0 { f.write_str(",")?; }
                    write_escaped(f, key)?;
                    write!(f, ":{}", value)?;
                }
                f.write_str("}")
            }
        }
    }
}

fn write_escaped(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    f.write_str("\"")?;
    for ch in text.chars() {
        match ch {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            other if (other as u32) < 0x20 => write!(f, "\\u{:04x}", other as u32)?,
            other => write!(f, "{}", other)?,
        }
    }
    f.write_str("\"")
}

/// Error raised when a document cannot be parsed.
#[derive(Debug)]
pub struct ParseError {
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

impl From<io::Error> for ParseError {
    fn from(err: io::Error) -> Self {
        ParseError { message: err.to_string() }
    }
}

/// Streaming parser that pulls chunks from any `BufRead` source.
pub struct Parser<R: BufRead> {
    reader: R,
    buf: Vec<u8>,
    pos: usize,
    len: usize,
}

impl<R: BufRead> Parser<R> {
    pub fn new(reader: R) -> Self {
        Parser { reader, buf: Vec::new(), pos: 0, len: 0 }
    }

    /// Parse one complete document and reject trailing bytes.
    pub fn parse_document(&mut self) -> Result<Json, ParseError> {
        let value = self.parse_value()?;
        self.skip_whitespace()?;
        match self.peek()? {
            Some(byte) => Err(self.error(format!("trailing data near '{}'", byte as char))),
            None => Ok(value),
        }
    }

    fn refill(&mut self) -> Result<bool, ParseError> {
        self.buf.clear();
        self.pos = 0;
        self.len = self.reader.read_until(b'\n', &mut self.buf)?;
        Ok(self.len > 0)
    }

    fn peek(&mut self) -> Result<Option<u8>, ParseError> {
        if self.pos >= self.len && !self.refill()? {
            return Ok(None);
        }
        Ok(Some(self.buf[self.pos]))
    }

    fn bump(&mut self) -> Result<Option<u8>, ParseError> {
        let byte = self.peek()?;
        if byte.is_some() {
            self.pos += 1;
        }
        Ok(byte)
    }

    fn error(&self, message: String) -> ParseError {
        ParseError { message }
    }

    fn skip_whitespace(&mut self) -> Result<(), ParseError> {
        while let Some(byte) = self.peek()? {
            match byte {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.bump()?;
                }
                _ => return Ok(()),
            }
        }
        Ok(())
    }

    fn parse_value(&mut self) -> Result<Json, ParseError> {
        self.skip_whitespace()?;
        match self.peek()? {
            None => Err(self.error("unexpected end of input".to_string())),
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Json::String(self.parse_string()?)),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(byte) if byte == b'-' || byte.is_ascii_digit() => self.parse_number(),
            Some(byte) => Err(self.error(format!("unexpected character '{}'", byte as char))),
        }
    }

    fn parse_literal(&mut self, word: &str, value: Json) -> Result<Json, ParseError> {
        for expected in word.bytes() {
            match self.bump()? {
                Some(byte) if byte == expected => {}
                _ => return Err(self.error(format!("expected `{}`", word))),
            }
        }
        Ok(value)
    }

    fn parse_object(&mut self) -> Result<Json, ParseError> {
        self.bump()?;
        let mut map = BTreeMap::new();
        self.skip_whitespace()?;
        if self.peek()? == Some(b'}') {
            self.bump()?;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_whitespace()?;
            if self.peek()? != Some(b'"') {
                return Err(self.error("expected object key".to_string()));
            }
            let key = self.parse_string()?;
            self.skip_whitespace()?;
            if self.bump()? != Some(b':') {
                return Err(self.error("expected ':' after key".to_string()));
            }
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_whitespace()?;
            match self.bump()? {
                Some(b',') => continue,
                Some(b'}') => return Ok(Json::Object(map)),
                _ => return Err(self.error("expected ',' or '}'".to_string())),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, ParseError> {
        self.bump()?;
        let mut items = Vec::new();
        self.skip_whitespace()?;
        if self.peek()? == Some(b']') {
            self.bump()?;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace()?;
            match self.bump()? {
                Some(b',') => continue,
                Some(b']') => return Ok(Json::Array(items)),
                _ => return Err(self.error("expected ',' or ']'".to_string())),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ParseError> {
        self.bump()?;
        let mut bytes = Vec::new();
        loop {
            match self.bump()? {
                None => return Err(self.error("unterminated string".to_string())),
                Some(b'"') => break,
                Some(b'\\') => match self.bump()? {
                    Some(b'"') => bytes.push(b'"'),
                    Some(b'\\') => bytes.push(b'\\'),
                    Some(b'/') => bytes.push(b'/'),
                    Some(b'b') => bytes.push(0x08),
                    Some(b'f') => bytes.push(0x0c),
                    Some(b'n') => bytes.push(b'\n'),
                    Some(b'r') => bytes.push(b'\r'),
                    Some(b't') => bytes.push(b'\t'),
                    Some(b'u') => {
                        let code = self.parse_hex4()?;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| self.error("invalid unicode escape".to_string()))?;
                        let mut scratch = [0u8; 4];
                        bytes.extend_from_slice(ch.encode_utf8(&mut scratch).as_bytes());
                    }
                    _ => return Err(self.error("unknown escape sequence".to_string())),
                },
                Some(byte) if byte < 0x20 => {
                    return Err(self.error("control character in string".to_string()))
                }
                Some(byte) => bytes.push(byte),
            }
        }
        String::from_utf8(bytes).map_err(|_| self.error("invalid utf-8 in string".to_string()))
    }

    fn parse_hex4(&mut self) -> Result<u32, ParseError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = match self.bump()? {
                Some(byte) => (byte as char).to_digit(16),
                None => None,
            };
            match digit {
                Some(digit) => value = value * 16 + digit,
                None => return Err(self.error("expected four hex digits".to_string())),
            }
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, ParseError> {
        let mut text = String::new();
        while let Some(byte) = self.peek()? {
            match byte {
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9' => {
                    text.push(byte as char);
                    self.bump()?;
                }
                _ => break,
            }
        }
        text.parse::<f64>()
            .map(Json::Number)
            .map_err(|_| self.error(format!("invalid number `{}`", text)))
    }
}
