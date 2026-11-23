//! Bounded, zero-dependency RFC 8259 JSON parser and strict closed-schema
//! decoder for `memory-lab.adapter-transcript.v1`. Lives strictly in the
//! imperative CLI shell, never in the pure functional library core.

use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;

use memory_lab::erratum::ErratumAnswer;
use memory_lab::transcript::{
    AdapterAvailability, AdapterBounds, AdapterDescriptor, AdapterTranscript, ExecutionFailureKind,
    TranscriptOutcome, TranscriptResponse,
};

pub const MAX_TRANSCRIPT_BYTES: usize = 262_144;
pub const MAX_JSON_DEPTH: usize = 16;
pub const MAX_JSON_STRING_BYTES: usize = 1_024;
pub const MAX_JSON_ARRAY_ITEMS: usize = 512;
pub const MAX_JSON_OBJECT_FIELDS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    UInt(u64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

pub fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch <= '\u{1f}' => {
                write!(out, "\\u{:04x}", ch as u32).expect("String write");
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > MAX_JSON_DEPTH {
            return Err(format!("JSON nesting depth exceeds limit {MAX_JSON_DEPTH}"));
        }
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err("unexpected end of JSON input".into());
        };
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'0'..=b'9' => self.parse_uint().map(JsonValue::UInt),
            b'-' => Err(format!(
                "negative numbers are not permitted in contract at byte {}",
                self.pos
            )),
            _ => Err(format!("unexpected byte 0x{b:02x} at offset {}", self.pos)),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], value: JsonValue) -> Result<JsonValue, String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(value)
        } else {
            Err(format!("invalid JSON literal at offset {}", self.pos))
        }
    }

    fn parse_uint(&mut self) -> Result<u64, String> {
        let start = self.pos;
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("leading zero in JSON number at offset {start}"));
            }
        } else {
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(format!(
                "non-integer JSON number is not permitted at offset {start}"
            ));
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid UTF-8 in number")?;
        slice
            .parse::<u64>()
            .map_err(|_| format!("integer overflow at offset {start}"))
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let Some(slice) = self.bytes.get(self.pos..self.pos + 4) else {
            return Err("truncated \\uXXXX escape".into());
        };
        let text = std::str::from_utf8(slice).map_err(|_| "invalid UTF-8 in \\u escape")?;
        let code =
            u16::from_str_radix(text, 16).map_err(|_| format!("invalid hex escape \\u{text}"))?;
        self.pos += 4;
        Ok(code)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at offset {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b < 0x20 {
                return Err(format!(
                    "unescaped control character 0x{b:02x} in string at offset {}",
                    self.pos
                ));
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err("truncated escape sequence in JSON string".into());
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let first = self.parse_hex4()?;
                        let ch = if (0xD800..=0xDBFF).contains(&first) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err("unpaired high surrogate in JSON string".into());
                            }
                            self.pos += 2;
                            let second = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                return Err("invalid low surrogate in JSON string".into());
                            }
                            let cp = 0x10000
                                + (((u32::from(first) - 0xD800) << 10)
                                    | (u32::from(second) - 0xDC00));
                            char::from_u32(cp).ok_or("invalid Unicode scalar")?
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            return Err("unpaired low surrogate in JSON string".into());
                        } else {
                            char::from_u32(u32::from(first)).ok_or("invalid Unicode scalar")?
                        };
                        out.push(ch);
                    }
                    _ => {
                        return Err(format!(
                            "invalid JSON escape '\\{}' at offset {}",
                            esc as char, self.pos
                        ));
                    }
                }
            } else {
                let tail = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| "invalid UTF-8 in JSON string")?;
                let ch = tail.chars().next().ok_or("unexpected end of string")?;
                self.pos += ch.len_utf8();
                out.push(ch);
            }
            if out.len() > MAX_JSON_STRING_BYTES {
                return Err(format!(
                    "JSON string exceeds {MAX_JSON_STRING_BYTES}-byte bound"
                ));
            }
        }
        Err("unterminated JSON string".into())
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            if items.len() >= MAX_JSON_ARRAY_ITEMS {
                return Err(format!(
                    "JSON array exceeds {MAX_JSON_ARRAY_ITEMS}-item bound"
                ));
            }
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            if map.len() >= MAX_JSON_OBJECT_FIELDS {
                return Err(format!(
                    "JSON object exceeds {MAX_JSON_OBJECT_FIELDS}-field bound"
                ));
            }
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!(
                    "expected ':' after key {key} at offset {}",
                    self.pos
                ));
            }
            self.pos += 1;
            let value = self.parse_value(depth)?;
            if map.insert(key.clone(), value).is_some() {
                return Err(format!("duplicate JSON object key: {key}"));
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
    }
}

pub fn parse_json_bounded(raw: &[u8]) -> Result<JsonValue, String> {
    if raw.len() > MAX_TRANSCRIPT_BYTES {
        return Err(format!(
            "input payload exceeds {MAX_TRANSCRIPT_BYTES}-byte bound ({} bytes)",
            raw.len()
        ));
    }
    let text = std::str::from_utf8(raw).map_err(|_| "input payload is not valid UTF-8")?;
    let mut parser = Parser::new(text);
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!(
            "trailing garbage after JSON root at byte {}",
            parser.pos
        ));
    }
    Ok(value)
}

fn expect_object(value: JsonValue, ctx: &str) -> Result<BTreeMap<String, JsonValue>, String> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(format!("{ctx} must be a JSON object")),
    }
}

fn take_field(
    map: &mut BTreeMap<String, JsonValue>,
    key: &str,
    ctx: &str,
) -> Result<JsonValue, String> {
    map.remove(key)
        .ok_or_else(|| format!("missing required field '{key}' in {ctx}"))
}

fn reject_extra_fields(map: &BTreeMap<String, JsonValue>, ctx: &str) -> Result<(), String> {
    if let Some(extra) = map.keys().next() {
        return Err(format!("unexpected field '{extra}' in {ctx}"));
    }
    Ok(())
}

fn expect_string(value: JsonValue, ctx: &str) -> Result<String, String> {
    match value {
        JsonValue::Str(s) => Ok(s),
        _ => Err(format!("{ctx} must be a string")),
    }
}

fn expect_opt_string(value: JsonValue, ctx: &str) -> Result<Option<String>, String> {
    match value {
        JsonValue::Null => Ok(None),
        JsonValue::Str(s) => Ok(Some(s)),
        _ => Err(format!("{ctx} must be a string or null")),
    }
}

fn expect_uint(value: JsonValue, ctx: &str) -> Result<u64, String> {
    match value {
        JsonValue::UInt(n) => Ok(n),
        _ => Err(format!("{ctx} must be an unsigned integer")),
    }
}

fn expect_string_array(value: JsonValue, ctx: &str) -> Result<Vec<String>, String> {
    match value {
        JsonValue::Array(items) => items
            .into_iter()
            .enumerate()
            .map(|(i, v)| expect_string(v, &format!("{ctx}[{i}]")))
            .collect(),
        _ => Err(format!("{ctx} must be an array of strings")),
    }
}

fn decode_answer(value: JsonValue, ctx: &str) -> Result<ErratumAnswer, String> {
    let mut obj = expect_object(value, ctx)?;
    let status = expect_string(
        take_field(&mut obj, "status", ctx)?,
        &format!("{ctx}.status"),
    )?;
    match status.as_str() {
        "unknown" => {
            reject_extra_fields(&obj, ctx)?;
            Ok(ErratumAnswer::Unknown)
        }
        "active" => {
            let value =
                expect_string(take_field(&mut obj, "value", ctx)?, &format!("{ctx}.value"))?;
            let provenance = expect_string_array(
                take_field(&mut obj, "provenance", ctx)?,
                &format!("{ctx}.provenance"),
            )?;
            reject_extra_fields(&obj, ctx)?;
            Ok(ErratumAnswer::Active { value, provenance })
        }
        "retracted_abstain" => {
            let erratum_status = expect_string(
                take_field(&mut obj, "erratum_status", ctx)?,
                &format!("{ctx}.erratum_status"),
            )?;
            let retracted_ids = expect_string_array(
                take_field(&mut obj, "retracted_ids", ctx)?,
                &format!("{ctx}.retracted_ids"),
            )?;
            reject_extra_fields(&obj, ctx)?;
            Ok(ErratumAnswer::RetractedAbstain {
                erratum_status,
                retracted_ids,
            })
        }
        "conflict" => {
            let values = expect_string_array(
                take_field(&mut obj, "values", ctx)?,
                &format!("{ctx}.values"),
            )?;
            let provenance = expect_string_array(
                take_field(&mut obj, "provenance", ctx)?,
                &format!("{ctx}.provenance"),
            )?;
            reject_extra_fields(&obj, ctx)?;
            Ok(ErratumAnswer::Conflict { values, provenance })
        }
        other => Err(format!("unknown answer status '{other}' in {ctx}")),
    }
}

pub fn parse_adapter_transcript(raw: &[u8]) -> Result<AdapterTranscript, String> {
    let root_val = parse_json_bounded(raw)?;
    let mut root = expect_object(root_val, "transcript")?;

    let schema = expect_string(
        take_field(&mut root, "schema", "transcript")?,
        "transcript.schema",
    )?;
    let suite_id = expect_string(
        take_field(&mut root, "suite_id", "transcript")?,
        "transcript.suite_id",
    )?;

    let mut adapter_obj = expect_object(
        take_field(&mut root, "adapter", "transcript")?,
        "transcript.adapter",
    )?;
    let name = expect_string(
        take_field(&mut adapter_obj, "name", "adapter")?,
        "adapter.name",
    )?;
    let backend = expect_string(
        take_field(&mut adapter_obj, "backend", "adapter")?,
        "adapter.backend",
    )?;
    let adapter_revision = expect_string(
        take_field(&mut adapter_obj, "adapter_revision", "adapter")?,
        "adapter.adapter_revision",
    )?;
    let backend_revision = expect_string(
        take_field(&mut adapter_obj, "backend_revision", "adapter")?,
        "adapter.backend_revision",
    )?;
    let availability_str = expect_string(
        take_field(&mut adapter_obj, "availability", "adapter")?,
        "adapter.availability",
    )?;
    let availability = match availability_str.as_str() {
        "available" => AdapterAvailability::Available,
        "unavailable" => AdapterAvailability::Unavailable,
        "unlicensed" => AdapterAvailability::Unlicensed,
        other => return Err(format!("invalid adapter.availability: '{other}'")),
    };
    let availability_reason = expect_opt_string(
        take_field(&mut adapter_obj, "availability_reason", "adapter")?,
        "adapter.availability_reason",
    )?;
    let capabilities = expect_string_array(
        take_field(&mut adapter_obj, "capabilities", "adapter")?,
        "adapter.capabilities",
    )?;

    let mut bounds_obj = expect_object(
        take_field(&mut adapter_obj, "bounds", "adapter")?,
        "adapter.bounds",
    )?;
    let max_items = expect_uint(
        take_field(&mut bounds_obj, "max_items", "adapter.bounds")?,
        "adapter.bounds.max_items",
    )?;
    let max_context_bytes = expect_uint(
        take_field(&mut bounds_obj, "max_context_bytes", "adapter.bounds")?,
        "adapter.bounds.max_context_bytes",
    )?;
    let max_time_ms = expect_uint(
        take_field(&mut bounds_obj, "max_time_ms", "adapter.bounds")?,
        "adapter.bounds.max_time_ms",
    )?;
    reject_extra_fields(&bounds_obj, "adapter.bounds")?;
    reject_extra_fields(&adapter_obj, "adapter")?;

    let responses_val = take_field(&mut root, "responses", "transcript")?;
    reject_extra_fields(&root, "transcript")?;

    let response_items = match responses_val {
        JsonValue::Array(items) => items,
        _ => return Err("transcript.responses must be an array".into()),
    };

    let mut responses = Vec::with_capacity(response_items.len());
    for (idx, item) in response_items.into_iter().enumerate() {
        let ctx = format!("responses[{idx}]");
        let mut obj = expect_object(item, &ctx)?;
        let checkpoint = expect_string(
            take_field(&mut obj, "checkpoint", &ctx)?,
            &format!("{ctx}.checkpoint"),
        )?;
        let query = expect_string(
            take_field(&mut obj, "query", &ctx)?,
            &format!("{ctx}.query"),
        )?;
        let outcome_str = expect_string(
            take_field(&mut obj, "outcome", &ctx)?,
            &format!("{ctx}.outcome"),
        )?;
        let answer_val = take_field(&mut obj, "answer", &ctx)?;
        let outcome = match outcome_str.as_str() {
            "answered" => {
                reject_extra_fields(&obj, &ctx)?;
                TranscriptOutcome::Answered(decode_answer(answer_val, &format!("{ctx}.answer"))?)
            }
            "unsupported" | "error" | "timeout" => {
                if answer_val != JsonValue::Null {
                    return Err(format!(
                        "{ctx}.answer must be null when outcome is '{outcome_str}'"
                    ));
                }
                let detail = expect_string(
                    take_field(&mut obj, "detail", &ctx)?,
                    &format!("{ctx}.detail"),
                )?;
                reject_extra_fields(&obj, &ctx)?;
                let kind = match outcome_str.as_str() {
                    "unsupported" => ExecutionFailureKind::Unsupported,
                    "error" => ExecutionFailureKind::Error,
                    "timeout" => ExecutionFailureKind::Timeout,
                    _ => unreachable!(),
                };
                TranscriptOutcome::ExecutionFailure { kind, detail }
            }
            other => return Err(format!("invalid outcome '{other}' in {ctx}")),
        };
        responses.push(TranscriptResponse {
            checkpoint,
            query,
            outcome,
        });
    }

    Ok(AdapterTranscript {
        schema,
        suite_id,
        adapter: AdapterDescriptor {
            name,
            backend,
            adapter_revision,
            backend_revision,
            availability,
            availability_reason,
            capabilities,
            bounds: AdapterBounds {
                max_items,
                max_context_bytes,
                max_time_ms,
            },
        },
        responses,
    })
}
