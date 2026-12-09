//! Bounded, zero-dependency RFC 8259 JSON parser and strict closed-schema
//! decoder for `memory-lab.adapter-transcript.v1`. Lives strictly in the
//! imperative CLI shell, never in the pure functional library core.

use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;

use memory_lab::erratum::ErratumAnswer;
use memory_lab::run_binding::{
    ArmSummaryClaim, ArtifactBinding, ComponentIdentity, CostAccounting, ExecutionStatus,
    IdentityStatus, PolicyConfigBinding, PreparationState, RetainedObservationRow, RunBounds,
    RunManifest, SourceRevisionBinding, SourceRevisionStatus, StageCost, TelemetryValue,
};
use memory_lab::transcript::{
    AdapterAvailability, AdapterBounds, AdapterDescriptor, AdapterTranscript, ExecutionFailureKind,
    TranscriptOutcome, TranscriptResponse,
};
use memory_lab::Count;

pub const MAX_TRANSCRIPT_BYTES: usize = 262_144;
pub const MAX_REPAIR_MEMORY_INPUT_BYTES: usize = 1_048_576;
pub const MAX_JSON_DEPTH: usize = 16;
pub const MAX_JSON_STRING_BYTES: usize = 1_024;
pub const MAX_JSON_ARRAY_ITEMS: usize = 512;
pub const MAX_REPAIR_JSON_ARRAY_ITEMS: usize = 2_048;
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

pub fn count_json(count: &Count) -> String {
    format!("{{\"hits\":{},\"total\":{}}}", count.hits, count.total)
}

pub fn opt_f64_json(opt: Option<f64>, decimals: usize) -> String {
    match opt {
        Some(v) if v.is_finite() => {
            let clean = if v == 0.0 { 0.0 } else { v };
            format!("{clean:.decimals$}")
        }
        _ => "null".into(),
    }
}

pub fn count_with_rate_json(c: &Count) -> String {
    format!(
        "{{\"hits\":{},\"total\":{},\"rate\":{}}}",
        c.hits,
        c.total,
        opt_f64_json(
            memory_lab::memt_latent_state::safe_ratio(c.hits, c.total),
            6
        )
    )
}

pub fn fraction(c: &Count) -> String {
    if c.total == 0 {
        "n/a (0 eligible)".into()
    } else {
        format!("{}/{}", c.hits, c.total)
    }
}

pub fn str_array(items: &[String]) -> String {
    let encoded: Vec<_> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", encoded.join(","))
}

pub fn provenance_json(p: &memory_lab::memt_latent_state::ProvenanceCitation) -> String {
    match p {
        memory_lab::memt_latent_state::ProvenanceCitation::Supported {
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"supported\",\"assertion_ids\":{},\"source_ids\":{}}}",
            str_array(assertion_ids),
            str_array(source_ids)
        ),
        memory_lab::memt_latent_state::ProvenanceCitation::Unsupported { reason } => format!(
            "{{\"status\":\"unsupported\",\"reason\":{}}}",
            quoted(reason)
        ),
    }
}

pub fn outcome_json(o: &memory_lab::memt_latent_state::ArmQueryOutcome) -> String {
    match o {
        memory_lab::memt_latent_state::ArmQueryOutcome::Answered(ans) => {
            let body = match ans {
                memory_lab::memt_latent_state::SemanticAnswer::Unknown => {
                    "{\"status\":\"unknown\"}".into()
                }
                memory_lab::memt_latent_state::SemanticAnswer::Value { value, provenance } => {
                    format!(
                        "{{\"status\":\"value\",\"value\":{},\"provenance\":{}}}",
                        quoted(value),
                        provenance_json(provenance)
                    )
                }
                memory_lab::memt_latent_state::SemanticAnswer::RetractedAbstain {
                    erratum_status,
                    provenance,
                } => format!(
                    "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"provenance\":{}}}",
                    quoted(erratum_status),
                    provenance_json(provenance)
                ),
                memory_lab::memt_latent_state::SemanticAnswer::Conflict { values, provenance } => {
                    format!(
                        "{{\"status\":\"conflict\",\"values\":{},\"provenance\":{}}}",
                        str_array(values),
                        provenance_json(provenance)
                    )
                }
            };
            format!("{{\"outcome\":\"answered\",\"answer\":{body}}}")
        }
        memory_lab::memt_latent_state::ArmQueryOutcome::UnsupportedHistory { detail } => format!(
            "{{\"outcome\":\"unsupported_history\",\"detail\":{}}}",
            quoted(detail)
        ),
        memory_lab::memt_latent_state::ArmQueryOutcome::UnavailableExternalRuntime { detail } => {
            format!(
                "{{\"outcome\":\"unavailable_external_runtime\",\"detail\":{}}}",
                quoted(detail)
            )
        }
    }
}

pub fn correction_gold_json(g: &memory_lab::memt_latent_state::CorrectionGold) -> String {
    match g {
        memory_lab::memt_latent_state::CorrectionGold::Unknown => "{\"status\":\"unknown\"}".into(),
        memory_lab::memt_latent_state::CorrectionGold::Value {
            value,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            quoted(value),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
        memory_lab::memt_latent_state::CorrectionGold::RetractedAbstain {
            erratum_status,
            retracted_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"retracted_ids\":{},\"source_ids\":{}}}",
            quoted(erratum_status),
            str_array(retracted_ids),
            str_array(source_ids)
        ),
        memory_lab::memt_latent_state::CorrectionGold::Conflict {
            values,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            str_array(values),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    max_array_items: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str, max_array_items: usize) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            max_array_items,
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
            if items.len() >= self.max_array_items {
                return Err(format!(
                    "JSON array exceeds {}-item bound",
                    self.max_array_items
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
    parse_json_with_limits(raw, MAX_TRANSCRIPT_BYTES, MAX_JSON_ARRAY_ITEMS)
}

pub fn parse_json_with_limits(
    raw: &[u8],
    max_bytes: usize,
    max_array_items: usize,
) -> Result<JsonValue, String> {
    if raw.len() > max_bytes {
        return Err(format!(
            "input payload exceeds {max_bytes}-byte bound ({} bytes)",
            raw.len()
        ));
    }
    let text = std::str::from_utf8(raw).map_err(|_| "input payload is not valid UTF-8")?;
    let mut parser = Parser::new(text, max_array_items);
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

pub(crate) fn expect_object(
    value: JsonValue,
    ctx: &str,
) -> Result<BTreeMap<String, JsonValue>, String> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(format!("{ctx} must be a JSON object")),
    }
}

pub(crate) fn take_field(
    map: &mut BTreeMap<String, JsonValue>,
    key: &str,
    ctx: &str,
) -> Result<JsonValue, String> {
    map.remove(key)
        .ok_or_else(|| format!("missing required field '{key}' in {ctx}"))
}

pub(crate) fn reject_extra_fields(
    map: &BTreeMap<String, JsonValue>,
    ctx: &str,
) -> Result<(), String> {
    if let Some(extra) = map.keys().next() {
        return Err(format!("unexpected field '{extra}' in {ctx}"));
    }
    Ok(())
}

pub(crate) fn expect_string(value: JsonValue, ctx: &str) -> Result<String, String> {
    match value {
        JsonValue::Str(s) => Ok(s),
        _ => Err(format!("{ctx} must be a string")),
    }
}

pub(crate) fn expect_opt_string(value: JsonValue, ctx: &str) -> Result<Option<String>, String> {
    match value {
        JsonValue::Null => Ok(None),
        JsonValue::Str(s) => Ok(Some(s)),
        _ => Err(format!("{ctx} must be a string or null")),
    }
}

pub(crate) fn expect_uint(value: JsonValue, ctx: &str) -> Result<u64, String> {
    match value {
        JsonValue::UInt(n) => Ok(n),
        _ => Err(format!("{ctx} must be an unsigned integer")),
    }
}

pub(crate) fn expect_bool(value: JsonValue, ctx: &str) -> Result<bool, String> {
    match value {
        JsonValue::Bool(b) => Ok(b),
        _ => Err(format!("{ctx} must be a boolean")),
    }
}

pub(crate) fn expect_array(value: JsonValue, ctx: &str) -> Result<Vec<JsonValue>, String> {
    match value {
        JsonValue::Array(items) => Ok(items),
        _ => Err(format!("{ctx} must be a JSON array")),
    }
}

pub(crate) fn expect_string_array(value: JsonValue, ctx: &str) -> Result<Vec<String>, String> {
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

fn expect_opt_bool(value: JsonValue, ctx: &str) -> Result<Option<bool>, String> {
    match value {
        JsonValue::Null => Ok(None),
        JsonValue::Bool(b) => Ok(Some(b)),
        _ => Err(format!("{ctx} must be a boolean or null")),
    }
}

fn decode_component_identity(value: JsonValue, ctx: &str) -> Result<ComponentIdentity, String> {
    let mut obj = expect_object(value, ctx)?;
    let name = expect_string(take_field(&mut obj, "name", ctx)?, &format!("{ctx}.name"))?;
    let revision = expect_opt_string(
        take_field(&mut obj, "revision", ctx)?,
        &format!("{ctx}.revision"),
    )?;
    let status_s = expect_string(
        take_field(&mut obj, "status", ctx)?,
        &format!("{ctx}.status"),
    )?;
    let status = match status_s.as_str() {
        "pinned" => IdentityStatus::Pinned,
        "unknown" => IdentityStatus::Unknown,
        other => return Err(format!("invalid {ctx}.status '{other}'")),
    };
    reject_extra_fields(&obj, ctx)?;
    Ok(ComponentIdentity {
        name,
        revision,
        status,
    })
}

fn decode_telemetry_value(value: JsonValue, ctx: &str) -> Result<TelemetryValue, String> {
    let mut obj = expect_object(value, ctx)?;
    let status = expect_string(
        take_field(&mut obj, "status", ctx)?,
        &format!("{ctx}.status"),
    )?;
    match status.as_str() {
        "observed" => {
            let value = expect_uint(take_field(&mut obj, "value", ctx)?, &format!("{ctx}.value"))?;
            let unit = expect_string(take_field(&mut obj, "unit", ctx)?, &format!("{ctx}.unit"))?;
            let method = expect_string(
                take_field(&mut obj, "method", ctx)?,
                &format!("{ctx}.method"),
            )?;
            reject_extra_fields(&obj, ctx)?;
            Ok(TelemetryValue::Observed {
                value,
                unit,
                method,
            })
        }
        "unavailable" => {
            let reason = expect_string(
                take_field(&mut obj, "reason", ctx)?,
                &format!("{ctx}.reason"),
            )?;
            reject_extra_fields(&obj, ctx)?;
            Ok(TelemetryValue::Unavailable { reason })
        }
        other => Err(format!("invalid telemetry status '{other}' in {ctx}")),
    }
}

pub fn parse_run_manifest(raw: &[u8]) -> Result<RunManifest, String> {
    let root_val = parse_json_bounded(raw)?;
    let mut root = expect_object(root_val, "run_manifest")?;

    let schema = expect_string(
        take_field(&mut root, "schema", "run_manifest")?,
        "run_manifest.schema",
    )?;
    let run_id = expect_string(
        take_field(&mut root, "run_id", "run_manifest")?,
        "run_manifest.run_id",
    )?;
    let suite_id = expect_string(
        take_field(&mut root, "suite_id", "run_manifest")?,
        "run_manifest.suite_id",
    )?;
    let suite_digest_sha256 = expect_string(
        take_field(&mut root, "suite_digest_sha256", "run_manifest")?,
        "run_manifest.suite_digest_sha256",
    )?;
    let input_digest_sha256 = expect_string(
        take_field(&mut root, "input_digest_sha256", "run_manifest")?,
        "run_manifest.input_digest_sha256",
    )?;

    let scorer = decode_component_identity(
        take_field(&mut root, "scorer", "run_manifest")?,
        "run_manifest.scorer",
    )?;
    let adapter = decode_component_identity(
        take_field(&mut root, "adapter", "run_manifest")?,
        "run_manifest.adapter",
    )?;
    let backend = decode_component_identity(
        take_field(&mut root, "backend", "run_manifest")?,
        "run_manifest.backend",
    )?;

    let mut cfg_obj = expect_object(
        take_field(&mut root, "policy_config", "run_manifest")?,
        "run_manifest.policy_config",
    )?;
    let policy_config = PolicyConfigBinding {
        policy_id: expect_string(
            take_field(&mut cfg_obj, "policy_id", "policy_config")?,
            "policy_config.policy_id",
        )?,
        canonical_payload: expect_string(
            take_field(&mut cfg_obj, "canonical_payload", "policy_config")?,
            "policy_config.canonical_payload",
        )?,
        config_digest_sha256: expect_string(
            take_field(&mut cfg_obj, "config_digest_sha256", "policy_config")?,
            "policy_config.config_digest_sha256",
        )?,
    };
    reject_extra_fields(&cfg_obj, "policy_config")?;

    let mut rev_obj = expect_object(
        take_field(&mut root, "source_revision", "run_manifest")?,
        "run_manifest.source_revision",
    )?;
    let rev_status_s = expect_string(
        take_field(&mut rev_obj, "status", "source_revision")?,
        "source_revision.status",
    )?;
    let source_revision = SourceRevisionBinding {
        commit: expect_opt_string(
            take_field(&mut rev_obj, "commit", "source_revision")?,
            "source_revision.commit",
        )?,
        dirty_worktree: expect_opt_bool(
            take_field(&mut rev_obj, "dirty_worktree", "source_revision")?,
            "source_revision.dirty_worktree",
        )?,
        status: match rev_status_s.as_str() {
            "clean_pinned" => SourceRevisionStatus::CleanPinned,
            "dirty_worktree" => SourceRevisionStatus::DirtyWorktree,
            "unknown" => SourceRevisionStatus::Unknown,
            other => return Err(format!("invalid source_revision.status '{other}'")),
        },
    };
    reject_extra_fields(&rev_obj, "source_revision")?;

    let src_files_obj = expect_object(
        take_field(&mut root, "source_files", "run_manifest")?,
        "run_manifest.source_files",
    )?;
    let mut source_files = BTreeMap::new();
    for (k, v) in src_files_obj {
        let sha = expect_string(v, &format!("source_files.{k}"))?;
        source_files.insert(k, sha);
    }

    let prep_s = expect_string(
        take_field(&mut root, "preparation_state", "run_manifest")?,
        "run_manifest.preparation_state",
    )?;
    let preparation_state = match prep_s.as_str() {
        "cold" => PreparationState::Cold,
        "warm" => PreparationState::Warm,
        other => return Err(format!("invalid preparation_state '{other}'")),
    };
    let measurement_boundary = expect_string(
        take_field(&mut root, "measurement_boundary", "run_manifest")?,
        "run_manifest.measurement_boundary",
    )?;

    let mut bounds_obj = expect_object(
        take_field(&mut root, "requested_bounds", "run_manifest")?,
        "run_manifest.requested_bounds",
    )?;
    let requested_bounds = RunBounds {
        max_items: expect_uint(
            take_field(&mut bounds_obj, "max_items", "requested_bounds")?,
            "requested_bounds.max_items",
        )?,
        max_context_bytes: expect_uint(
            take_field(&mut bounds_obj, "max_context_bytes", "requested_bounds")?,
            "requested_bounds.max_context_bytes",
        )?,
        max_time_ms: expect_uint(
            take_field(&mut bounds_obj, "max_time_ms", "requested_bounds")?,
            "requested_bounds.max_time_ms",
        )?,
    };
    reject_extra_fields(&bounds_obj, "requested_bounds")?;

    let exec_s = expect_string(
        take_field(&mut root, "execution_status", "run_manifest")?,
        "run_manifest.execution_status",
    )?;
    let execution_status = match exec_s.as_str() {
        "complete" => ExecutionStatus::Complete,
        "partial" => ExecutionStatus::Partial,
        "failed" => ExecutionStatus::Failed,
        "unavailable" => ExecutionStatus::Unavailable,
        "timed_out" => ExecutionStatus::TimedOut,
        other => return Err(format!("invalid execution_status '{other}'")),
    };

    let expected_observation_count = expect_uint(
        take_field(&mut root, "expected_observation_count", "run_manifest")?,
        "run_manifest.expected_observation_count",
    )? as usize;

    let claimed_items = match take_field(&mut root, "claimed_summaries", "run_manifest")? {
        JsonValue::Array(items) => items,
        _ => return Err("run_manifest.claimed_summaries must be an array".into()),
    };
    let mut claimed_summaries = Vec::with_capacity(claimed_items.len());
    for (i, item) in claimed_items.into_iter().enumerate() {
        let ctx = format!("claimed_summaries[{i}]");
        let mut obj = expect_object(item, &ctx)?;
        let arm_name = expect_string(
            take_field(&mut obj, "arm_name", &ctx)?,
            &format!("{ctx}.arm_name"),
        )?;
        let hits =
            expect_uint(take_field(&mut obj, "hits", &ctx)?, &format!("{ctx}.hits"))? as usize;
        let total = expect_uint(
            take_field(&mut obj, "total", &ctx)?,
            &format!("{ctx}.total"),
        )? as usize;
        reject_extra_fields(&obj, &ctx)?;
        claimed_summaries.push(ArmSummaryClaim {
            arm_name,
            accuracy: Count { hits, total },
        });
    }

    let mut cost_obj = expect_object(
        take_field(&mut root, "cost_accounting", "run_manifest")?,
        "run_manifest.cost_accounting",
    )?;
    let stage_items = match take_field(&mut cost_obj, "stages", "cost_accounting")? {
        JsonValue::Array(items) => items,
        _ => return Err("cost_accounting.stages must be an array".into()),
    };
    let mut stages = Vec::with_capacity(stage_items.len());
    for (i, item) in stage_items.into_iter().enumerate() {
        let ctx = format!("cost_accounting.stages[{i}]");
        let mut obj = expect_object(item, &ctx)?;
        let stage = StageCost {
            stage: expect_string(
                take_field(&mut obj, "stage", &ctx)?,
                &format!("{ctx}.stage"),
            )?,
            logical_ops: decode_telemetry_value(
                take_field(&mut obj, "logical_ops", &ctx)?,
                &format!("{ctx}.logical_ops"),
            )?,
            serialized_bytes: decode_telemetry_value(
                take_field(&mut obj, "serialized_bytes", &ctx)?,
                &format!("{ctx}.serialized_bytes"),
            )?,
            physical_storage_write_bytes: decode_telemetry_value(
                take_field(&mut obj, "physical_storage_write_bytes", &ctx)?,
                &format!("{ctx}.physical_storage_write_bytes"),
            )?,
            resident_memory_bytes: decode_telemetry_value(
                take_field(&mut obj, "resident_memory_bytes", &ctx)?,
                &format!("{ctx}.resident_memory_bytes"),
            )?,
            model_tokens_in: decode_telemetry_value(
                take_field(&mut obj, "model_tokens_in", &ctx)?,
                &format!("{ctx}.model_tokens_in"),
            )?,
            model_tokens_out: decode_telemetry_value(
                take_field(&mut obj, "model_tokens_out", &ctx)?,
                &format!("{ctx}.model_tokens_out"),
            )?,
            energy_millijoules: decode_telemetry_value(
                take_field(&mut obj, "energy_millijoules", &ctx)?,
                &format!("{ctx}.energy_millijoules"),
            )?,
            elapsed_micros: decode_telemetry_value(
                take_field(&mut obj, "elapsed_micros", &ctx)?,
                &format!("{ctx}.elapsed_micros"),
            )?,
        };
        reject_extra_fields(&obj, &ctx)?;
        stages.push(stage);
    }
    let cost_accounting = CostAccounting {
        stages,
        total_attempts: expect_uint(
            take_field(&mut cost_obj, "total_attempts", "cost_accounting")?,
            "cost_accounting.total_attempts",
        )?,
        failed_attempts: expect_uint(
            take_field(&mut cost_obj, "failed_attempts", "cost_accounting")?,
            "cost_accounting.failed_attempts",
        )?,
        timed_out_attempts: expect_uint(
            take_field(&mut cost_obj, "timed_out_attempts", "cost_accounting")?,
            "cost_accounting.timed_out_attempts",
        )?,
        rejected_attempts: expect_uint(
            take_field(&mut cost_obj, "rejected_attempts", "cost_accounting")?,
            "cost_accounting.rejected_attempts",
        )?,
        accepted_outcomes: expect_uint(
            take_field(&mut cost_obj, "accepted_outcomes", "cost_accounting")?,
            "cost_accounting.accepted_outcomes",
        )?,
        total_logical_ops_including_failures: expect_uint(
            take_field(
                &mut cost_obj,
                "total_logical_ops_including_failures",
                "cost_accounting",
            )?,
            "cost_accounting.total_logical_ops_including_failures",
        )?,
        failed_logical_ops: expect_uint(
            take_field(&mut cost_obj, "failed_logical_ops", "cost_accounting")?,
            "cost_accounting.failed_logical_ops",
        )?,
        total_elapsed_micros_including_failures: decode_telemetry_value(
            take_field(
                &mut cost_obj,
                "total_elapsed_micros_including_failures",
                "cost_accounting",
            )?,
            "cost_accounting.total_elapsed_micros_including_failures",
        )?,
    };
    reject_extra_fields(&cost_obj, "cost_accounting")?;

    let art_items = match take_field(&mut root, "artifacts", "run_manifest")? {
        JsonValue::Array(items) => items,
        _ => return Err("run_manifest.artifacts must be an array".into()),
    };
    let mut artifacts = Vec::with_capacity(art_items.len());
    for (i, item) in art_items.into_iter().enumerate() {
        let ctx = format!("artifacts[{i}]");
        let mut obj = expect_object(item, &ctx)?;
        let art = ArtifactBinding {
            relative_path: expect_string(
                take_field(&mut obj, "relative_path", &ctx)?,
                &format!("{ctx}.relative_path"),
            )?,
            sha256: expect_string(
                take_field(&mut obj, "sha256", &ctx)?,
                &format!("{ctx}.sha256"),
            )?,
            bytes: expect_uint(
                take_field(&mut obj, "bytes", &ctx)?,
                &format!("{ctx}.bytes"),
            )?,
        };
        reject_extra_fields(&obj, &ctx)?;
        artifacts.push(art);
    }

    reject_extra_fields(&root, "run_manifest")?;

    Ok(RunManifest {
        schema,
        run_id,
        suite_id,
        suite_digest_sha256,
        input_digest_sha256,
        scorer,
        adapter,
        backend,
        policy_config,
        source_revision,
        source_files,
        preparation_state,
        measurement_boundary,
        requested_bounds,
        execution_status,
        expected_observation_count,
        claimed_summaries,
        cost_accounting,
        artifacts,
    })
}

pub fn parse_retained_observations(raw: &[u8]) -> Result<Vec<RetainedObservationRow>, String> {
    let val = parse_json_bounded(raw)?;
    let mut root = expect_object(val, "observations")?;
    let rows_val = take_field(&mut root, "observations", "observations")?;
    reject_extra_fields(&root, "observations")?;
    let items = match rows_val {
        JsonValue::Array(items) => items,
        _ => return Err("observations.observations must be an array".into()),
    };
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        let ctx = format!("observations[{i}]");
        let mut obj = expect_object(item, &ctx)?;
        let arm_name = expect_string(
            take_field(&mut obj, "arm_name", &ctx)?,
            &format!("{ctx}.arm_name"),
        )?;
        let checkpoint_id = expect_string(
            take_field(&mut obj, "checkpoint_id", &ctx)?,
            &format!("{ctx}.checkpoint_id"),
        )?;
        let query_id = expect_string(
            take_field(&mut obj, "query_id", &ctx)?,
            &format!("{ctx}.query_id"),
        )?;
        let correct = expect_bool(
            take_field(&mut obj, "correct", &ctx)?,
            &format!("{ctx}.correct"),
        )?;
        reject_extra_fields(&obj, &ctx)?;
        out.push(RetainedObservationRow {
            arm_name,
            checkpoint_id,
            query_id,
            correct,
        });
    }
    Ok(out)
}
