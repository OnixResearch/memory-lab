//! Pure deterministic functional core for:
//! 1. Precedence-Aware Natural-Syntax Sleep-Replay Serialization (codifying
//!    `OnixResearch/rsi-lab` Wave E2's discovery that fully-parenthesized AST
//!    replay inflated base NLL ~3.6x, `0.3933` vs `0.1103`).
//! 2. Real `rsi-lab` Vault `00..40` Supersession & Transitive-Retraction CLS
//!    Regression Fixtures (Z6->Z7, X5/X6, Y6->Y6-v3, E1 formal blind advance,
//!    and unaffected controls verifying 0 collateral bleed).
//!
//! Strictly `#![forbid(unsafe_code)]`, default-off (`SleepReplaySyntaxConfig::default().enabled == false`),
//! zero external crates, zero filesystem/clock/network/stdout/JSON side effects.

use std::collections::{BTreeMap, BTreeSet};

use crate::erratum::{
    evaluate_erratum, ErratumAnswer, ErratumCheckpoint, ErratumEvent, ErratumReport, ErratumSuite,
};
use crate::erratum_adapters;
use crate::sha256::sha256_hex;

pub const SLEEP_REPLAY_SYNTAX_SUITE_ID: &str = "sleep-replay-syntax-and-rsi-vault-00-40-cls-v1";
pub const SLEEP_REPLAY_SYNTAX_INPUTS_SCHEMA: &str = "memory-lab.sleep-replay-syntax-inputs.v1";
pub const SLEEP_REPLAY_SYNTAX_REPORT_SCHEMA: &str = "memory-lab.sleep-replay-syntax-report.v1";
pub const RSI_VAULT_00_40_CLS_SUITE_ID: &str = "rsi-vault-00-40-supersession-cls-v1";

pub const MAX_REPLAY_AST_DEPTH: usize = 24;
pub const MAX_REPLAY_VM_FUEL: usize = 4_096;

/// Unaffected invariant control keys that must exhibit 0 collateral bleed across all checkpoints.
pub const UNAFFECTED_CONTROL_KEYS: [&str; 4] = [
    "control.continual_multitask_active_alpha_0_04",
    "control.birth_zero_logit_drift_invariant",
    "control.production_bundle_5c2461cf_untouched",
    "control.unobserved_future_wave_e5",
];

// ---------------------------------------------------------------------------
// Default-Off Configuration & Empirical Wave E2 Reference Metadata
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SleepReplaySyntaxConfig {
    /// Strictly default-off: must be enabled explicitly (`--enable-experiment`).
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaveE2NllReference {
    pub source_repo: String,
    pub source_vault_note: String,
    pub base_nll_fully_parenthesized_x10000: u64,
    pub base_nll_natural_x10000: u64,
    pub inflation_ratio_x100: u64,
    pub one_form_raw_pass: String,
    pub m3_egglog_pass: String,
    pub claim_status: String,
}

pub fn wave_e2_nll_reference() -> WaveE2NllReference {
    WaveE2NllReference {
        source_repo: "OnixResearch/rsi-lab".into(),
        source_vault_note:
            "docs/vault/40-wave-e1-e2-live-egglog-formal-equiv-and-skill-compression.adoc".into(),
        base_nll_fully_parenthesized_x10000: 3_933,
        base_nll_natural_x10000: 1_103,
        inflation_ratio_x100: 357,
        one_form_raw_pass: "0/36".into(),
        m3_egglog_pass: "11/36".into(),
        claim_status: "pinned_upstream_reference_unverified_offline".into(),
    }
}

// ---------------------------------------------------------------------------
// Track 1: Precedence-Aware Natural-Syntax Sleep-Replay Serialization
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReplayBinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl ReplayBinOp {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Mod => "%",
            Self::Eq => "==",
            Self::Neq => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "&&",
            Self::Or => "||",
        }
    }

    pub const fn precedence(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::Eq | Self::Neq | Self::Lt | Self::Le | Self::Gt | Self::Ge => 3,
            Self::Add | Self::Sub => 4,
            Self::Mul | Self::Div | Self::Mod => 5,
        }
    }

    pub const fn left_needs_parens(self, child: Self) -> bool {
        let p_parent = self.precedence();
        let p_child = child.precedence();
        if p_child < p_parent {
            return true;
        }
        if p_child > p_parent {
            return false;
        }
        matches!(
            self,
            Self::Eq | Self::Neq | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }

    /// Integer-exact right-child parenthesization rule:
    /// `*` keeps parens around right `/` or `%` because `(a * b) / c != a * (b / c)`.
    pub const fn right_needs_parens(self, child: Self) -> bool {
        let p_parent = self.precedence();
        let p_child = child.precedence();
        if p_child < p_parent {
            return true;
        }
        if p_child > p_parent {
            return false;
        }
        match self {
            Self::Or => !matches!(child, Self::Or),
            Self::And => !matches!(child, Self::And),
            Self::Add => !matches!(child, Self::Add),
            Self::Mul => !matches!(child, Self::Mul),
            Self::Sub
            | Self::Div
            | Self::Mod
            | Self::Eq
            | Self::Neq
            | Self::Lt
            | Self::Le
            | Self::Gt
            | Self::Ge => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayExpr {
    Int(i64),
    Var(String),
    Neg(Box<ReplayExpr>),
    Bin(ReplayBinOp, Box<ReplayExpr>, Box<ReplayExpr>),
    Call(String, Vec<ReplayExpr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayStmt {
    Assign {
        name: String,
        expr: ReplayExpr,
    },
    Return(ReplayExpr),
    If {
        cond: ReplayExpr,
        then_body: Vec<ReplayStmt>,
        else_body: Vec<ReplayStmt>,
    },
    ForRange {
        var: String,
        start: ReplayExpr,
        end: ReplayExpr,
        inclusive: bool,
        body: Vec<ReplayStmt>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaySyntaxMode {
    PrecedenceAwareNatural,
    FullyParenthesizedAst,
    NaiveParenStripperControl,
}

impl ReplaySyntaxMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::PrecedenceAwareNatural => "precedence_aware_natural_replay",
            Self::FullyParenthesizedAst => "fully_parenthesized_ast_replay",
            Self::NaiveParenStripperControl => "naive_paren_stripper_negative_control",
        }
    }

    pub const fn all() -> [Self; 3] {
        [
            Self::PrecedenceAwareNatural,
            Self::FullyParenthesizedAst,
            Self::NaiveParenStripperControl,
        ]
    }
}

impl ReplayExpr {
    pub fn format_mode(&self, mode: ReplaySyntaxMode) -> String {
        match mode {
            ReplaySyntaxMode::FullyParenthesizedAst => self.to_fully_parenthesized(),
            ReplaySyntaxMode::PrecedenceAwareNatural => self.to_natural_syntax(),
            ReplaySyntaxMode::NaiveParenStripperControl => self.to_naive_stripped(),
        }
    }

    pub fn to_fully_parenthesized(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Var(name) => name.clone(),
            Self::Neg(inner) => format!("(-({}))", inner.to_fully_parenthesized()),
            Self::Bin(op, a, b) => format!(
                "({} {} {})",
                a.to_fully_parenthesized(),
                op.symbol(),
                b.to_fully_parenthesized()
            ),
            Self::Call(name, args) => {
                let rendered: Vec<String> = args.iter().map(Self::to_fully_parenthesized).collect();
                format!("{name}({})", rendered.join(", "))
            }
        }
    }

    pub fn to_natural_syntax(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Var(name) => name.clone(),
            Self::Neg(inner) => match inner.as_ref() {
                Self::Int(_) | Self::Var(_) | Self::Call(_, _) => {
                    format!("-{}", inner.to_natural_syntax())
                }
                _ => format!("-({})", inner.to_natural_syntax()),
            },
            Self::Bin(op, a, b) => {
                let left_p = match a.as_ref() {
                    Self::Bin(cop, _, _) => op.left_needs_parens(*cop),
                    _ => false,
                };
                let right_p = match b.as_ref() {
                    Self::Bin(cop, _, _) => op.right_needs_parens(*cop),
                    _ => false,
                };
                let lhs = if left_p {
                    format!("({})", a.to_natural_syntax())
                } else {
                    a.to_natural_syntax()
                };
                let rhs = if right_p {
                    format!("({})", b.to_natural_syntax())
                } else {
                    b.to_natural_syntax()
                };
                format!("{lhs} {} {rhs}", op.symbol())
            }
            Self::Call(name, args) => {
                let rendered: Vec<String> = args.iter().map(Self::to_natural_syntax).collect();
                format!("{name}({})", rendered.join(", "))
            }
        }
    }

    /// Deliberate negative control: drops all expression parentheses blindly,
    /// corrupting precedence/associativity on `(a + b) * c`, `a - (b - c)`, `a / (b * c)`.
    pub fn to_naive_stripped(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Var(name) => name.clone(),
            Self::Neg(inner) => format!("-{}", inner.to_naive_stripped()),
            Self::Bin(op, a, b) => format!(
                "{} {} {}",
                a.to_naive_stripped(),
                op.symbol(),
                b.to_naive_stripped()
            ),
            Self::Call(name, args) => {
                let rendered: Vec<String> = args.iter().map(Self::to_naive_stripped).collect();
                format!("{name}({})", rendered.join(", "))
            }
        }
    }
}

fn format_stmt_indented(
    stmt: &ReplayStmt,
    indent: usize,
    mode: ReplaySyntaxMode,
    out: &mut Vec<String>,
) {
    let pad = " ".repeat(indent);
    match stmt {
        ReplayStmt::Assign { name, expr } => {
            out.push(format!("{pad}{name} = {}", expr.format_mode(mode)));
        }
        ReplayStmt::Return(expr) => {
            out.push(format!("{pad}return {}", expr.format_mode(mode)));
        }
        ReplayStmt::If {
            cond,
            then_body,
            else_body,
        } => {
            out.push(format!("{pad}if {} {{", cond.format_mode(mode)));
            for s in then_body {
                format_stmt_indented(s, indent + 4, mode, out);
            }
            if else_body.is_empty() {
                out.push(format!("{pad}}}"));
            } else {
                out.push(format!("{pad}}} else {{"));
                for s in else_body {
                    format_stmt_indented(s, indent + 4, mode, out);
                }
                out.push(format!("{pad}}}"));
            }
        }
        ReplayStmt::ForRange {
            var,
            start,
            end,
            inclusive,
            body,
        } => {
            let dots = if *inclusive { "..=" } else { ".." };
            out.push(format!(
                "{pad}for {var} in {}{dots}{} {{",
                start.format_mode(mode),
                end.format_mode(mode)
            ));
            for s in body {
                format_stmt_indented(s, indent + 4, mode, out);
            }
            out.push(format!("{pad}}}"));
        }
    }
}

pub fn serialize_replay_program(stmts: &[ReplayStmt], mode: ReplaySyntaxMode) -> String {
    let mut lines = Vec::new();
    for s in stmts {
        format_stmt_indented(s, 0, mode, &mut lines);
    }
    lines.join("\n")
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Ident(String),
    Int(i64),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    DotDot,
    DotDotEq,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Eq,
    EqEq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Semi,
    Newline,
}

fn tokenize_replay(src: &str) -> Result<Vec<Tok>, String> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            if !matches!(out.last(), Some(Tok::Newline)) {
                out.push(Tok::Newline);
            }
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let v = src[start..i]
                .parse::<i64>()
                .map_err(|_| format!("integer out of range: {}", &src[start..i]))?;
            out.push(Tok::Int(v));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(src[start..i].to_string()));
            continue;
        }
        match b {
            b'+' => {
                out.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                out.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                out.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            b'%' => {
                out.push(Tok::Percent);
                i += 1;
            }
            b'(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            b'{' => {
                out.push(Tok::LBrace);
                i += 1;
            }
            b'}' => {
                out.push(Tok::RBrace);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b';' => {
                out.push(Tok::Semi);
                i += 1;
            }
            b'.' if i + 1 < bytes.len() && bytes[i + 1] == b'.' => {
                if i + 2 < bytes.len() && bytes[i + 2] == b'=' {
                    out.push(Tok::DotDotEq);
                    i += 3;
                } else {
                    out.push(Tok::DotDot);
                    i += 2;
                }
            }
            b'=' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::EqEq);
                    i += 2;
                } else {
                    out.push(Tok::Eq);
                    i += 1;
                }
            }
            b'!' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                out.push(Tok::Neq);
                i += 2;
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Le);
                    i += 2;
                } else {
                    out.push(Tok::Lt);
                    i += 1;
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Ge);
                    i += 2;
                } else {
                    out.push(Tok::Gt);
                    i += 1;
                }
            }
            b'&' if i + 1 < bytes.len() && bytes[i + 1] == b'&' => {
                out.push(Tok::AndAnd);
                i += 2;
            }
            b'|' if i + 1 < bytes.len() && bytes[i + 1] == b'|' => {
                out.push(Tok::OrOr);
                i += 2;
            }
            _ => {
                return Err(format!(
                    "unexpected character {:?} at offset {i}",
                    b as char
                ))
            }
        }
    }
    Ok(out)
}

struct ReplayParser {
    toks: Vec<Tok>,
    pos: usize,
}

impl ReplayParser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn peek_n(&self, n: usize) -> Option<&Tok> {
        self.toks.get(self.pos + n)
    }

    fn bump(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), Some(Tok::Newline | Tok::Semi)) {
            self.bump();
        }
    }

    fn expect(&mut self, expected: &Tok) -> Result<(), String> {
        match self.bump() {
            Some(ref t) if t == expected => Ok(()),
            other => Err(format!("expected {expected:?}, got {other:?}")),
        }
    }

    fn parse_stmts(&mut self, stop_rbrace: bool, depth: usize) -> Result<Vec<ReplayStmt>, String> {
        if depth > MAX_REPLAY_AST_DEPTH {
            return Err("replay AST depth exceeded".into());
        }
        let mut stmts = Vec::new();
        loop {
            self.skip_seps();
            match self.peek() {
                None => break,
                Some(Tok::RBrace) if stop_rbrace => {
                    self.bump();
                    break;
                }
                _ => stmts.push(self.parse_stmt(depth + 1)?),
            }
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self, depth: usize) -> Result<ReplayStmt, String> {
        match self.peek() {
            Some(Tok::Ident(kw)) if kw == "return" => {
                self.bump();
                Ok(ReplayStmt::Return(self.parse_expr(depth + 1)?))
            }
            Some(Tok::Ident(kw)) if kw == "if" => {
                self.bump();
                let cond = self.parse_expr(depth + 1)?;
                self.expect(&Tok::LBrace)?;
                let then_body = self.parse_stmts(true, depth + 1)?;
                self.skip_seps();
                let else_body = if matches!(self.peek(), Some(Tok::Ident(e)) if e == "else") {
                    self.bump();
                    self.expect(&Tok::LBrace)?;
                    self.parse_stmts(true, depth + 1)?
                } else {
                    Vec::new()
                };
                Ok(ReplayStmt::If {
                    cond,
                    then_body,
                    else_body,
                })
            }
            Some(Tok::Ident(kw)) if kw == "for" => {
                self.bump();
                let var = match self.bump() {
                    Some(Tok::Ident(n)) => n,
                    other => return Err(format!("expected loop var, got {other:?}")),
                };
                match self.bump() {
                    Some(Tok::Ident(kw_in)) if kw_in == "in" => {}
                    other => return Err(format!("expected `in`, got {other:?}")),
                }
                let start = self.parse_expr(depth + 1)?;
                let inclusive = match self.bump() {
                    Some(Tok::DotDot) => false,
                    Some(Tok::DotDotEq) => true,
                    other => return Err(format!("expected `..` or `..=`, got {other:?}")),
                };
                let end = self.parse_expr(depth + 1)?;
                self.expect(&Tok::LBrace)?;
                let body = self.parse_stmts(true, depth + 1)?;
                Ok(ReplayStmt::ForRange {
                    var,
                    start,
                    end,
                    inclusive,
                    body,
                })
            }
            Some(Tok::Ident(_)) if matches!(self.peek_n(1), Some(Tok::Eq)) => {
                let name = match self.bump() {
                    Some(Tok::Ident(n)) => n,
                    _ => unreachable!(),
                };
                self.bump();
                let expr = self.parse_expr(depth + 1)?;
                Ok(ReplayStmt::Assign { name, expr })
            }
            _ => Ok(ReplayStmt::Return(self.parse_expr(depth + 1)?)),
        }
    }

    fn parse_expr(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        if depth > MAX_REPLAY_AST_DEPTH {
            return Err("replay expr depth exceeded".into());
        }
        self.parse_or(depth)
    }

    fn parse_or(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        let mut lhs = self.parse_and(depth)?;
        while matches!(self.peek(), Some(Tok::OrOr)) {
            self.bump();
            let rhs = self.parse_and(depth)?;
            lhs = ReplayExpr::Bin(ReplayBinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        let mut lhs = self.parse_cmp(depth)?;
        while matches!(self.peek(), Some(Tok::AndAnd)) {
            self.bump();
            let rhs = self.parse_cmp(depth)?;
            lhs = ReplayExpr::Bin(ReplayBinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        let mut lhs = self.parse_add(depth)?;
        while let Some(op) = match self.peek() {
            Some(Tok::EqEq) => Some(ReplayBinOp::Eq),
            Some(Tok::Neq) => Some(ReplayBinOp::Neq),
            Some(Tok::Lt) => Some(ReplayBinOp::Lt),
            Some(Tok::Le) => Some(ReplayBinOp::Le),
            Some(Tok::Gt) => Some(ReplayBinOp::Gt),
            Some(Tok::Ge) => Some(ReplayBinOp::Ge),
            _ => None,
        } {
            self.bump();
            let rhs = self.parse_add(depth)?;
            lhs = ReplayExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        let mut lhs = self.parse_mul(depth)?;
        while let Some(op) = match self.peek() {
            Some(Tok::Plus) => Some(ReplayBinOp::Add),
            Some(Tok::Minus) => Some(ReplayBinOp::Sub),
            _ => None,
        } {
            self.bump();
            let rhs = self.parse_mul(depth)?;
            lhs = ReplayExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        let mut lhs = self.parse_unary(depth)?;
        while let Some(op) = match self.peek() {
            Some(Tok::Star) => Some(ReplayBinOp::Mul),
            Some(Tok::Slash) => Some(ReplayBinOp::Div),
            Some(Tok::Percent) => Some(ReplayBinOp::Mod),
            _ => None,
        } {
            self.bump();
            let rhs = self.parse_unary(depth)?;
            lhs = ReplayExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        if matches!(self.peek(), Some(Tok::Minus)) {
            self.bump();
            let inner = self.parse_unary(depth + 1)?;
            if let ReplayExpr::Int(v) = inner {
                return Ok(ReplayExpr::Int(v.wrapping_neg()));
            }
            return Ok(ReplayExpr::Neg(Box::new(inner)));
        }
        self.parse_primary(depth)
    }

    fn parse_primary(&mut self, depth: usize) -> Result<ReplayExpr, String> {
        match self.bump() {
            Some(Tok::Int(v)) => Ok(ReplayExpr::Int(v)),
            Some(Tok::Ident(name)) => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.bump();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_expr(depth + 1)?);
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.bump();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(&Tok::RParen)?;
                    Ok(ReplayExpr::Call(name, args))
                } else {
                    Ok(ReplayExpr::Var(name))
                }
            }
            Some(Tok::LParen) => {
                let e = self.parse_expr(depth + 1)?;
                self.expect(&Tok::RParen)?;
                Ok(e)
            }
            other => Err(format!("unexpected replay token {other:?}")),
        }
    }
}

pub fn parse_replay_program(src: &str) -> Result<Vec<ReplayStmt>, String> {
    let toks = tokenize_replay(src)?;
    let mut parser = ReplayParser::new(toks);
    let stmts = parser.parse_stmts(false, 0)?;
    if parser.pos != parser.toks.len() {
        return Err(format!("trailing replay tokens at {}", parser.pos));
    }
    if stmts.is_empty() {
        return Err("empty replay program".into());
    }
    Ok(stmts)
}

fn eval_replay_expr(
    expr: &ReplayExpr,
    env: &BTreeMap<String, i64>,
    fuel: &mut usize,
) -> Result<i64, String> {
    if *fuel == 0 {
        return Err("replay VM fuel exhausted".into());
    }
    *fuel -= 1;
    match expr {
        ReplayExpr::Int(v) => Ok(*v),
        ReplayExpr::Var(name) => env
            .get(name)
            .copied()
            .ok_or_else(|| format!("unbound var `{name}`")),
        ReplayExpr::Neg(a) => eval_replay_expr(a, env, fuel)?
            .checked_neg()
            .ok_or_else(|| "neg overflow".into()),
        ReplayExpr::Bin(op, a, b) => {
            let va = eval_replay_expr(a, env, fuel)?;
            let vb = eval_replay_expr(b, env, fuel)?;
            match op {
                ReplayBinOp::Add => va.checked_add(vb).ok_or_else(|| "add overflow".into()),
                ReplayBinOp::Sub => va.checked_sub(vb).ok_or_else(|| "sub overflow".into()),
                ReplayBinOp::Mul => va.checked_mul(vb).ok_or_else(|| "mul overflow".into()),
                ReplayBinOp::Div => {
                    if vb == 0 {
                        Err("div by zero".into())
                    } else {
                        va.checked_div(vb).ok_or_else(|| "div overflow".into())
                    }
                }
                ReplayBinOp::Mod => {
                    if vb == 0 {
                        Err("mod by zero".into())
                    } else {
                        va.checked_rem(vb).ok_or_else(|| "mod overflow".into())
                    }
                }
                ReplayBinOp::Eq => Ok(i64::from(va == vb)),
                ReplayBinOp::Neq => Ok(i64::from(va != vb)),
                ReplayBinOp::Lt => Ok(i64::from(va < vb)),
                ReplayBinOp::Le => Ok(i64::from(va <= vb)),
                ReplayBinOp::Gt => Ok(i64::from(va > vb)),
                ReplayBinOp::Ge => Ok(i64::from(va >= vb)),
                ReplayBinOp::And => Ok(i64::from(va != 0 && vb != 0)),
                ReplayBinOp::Or => Ok(i64::from(va != 0 || vb != 0)),
            }
        }
        ReplayExpr::Call(name, args) => {
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_replay_expr(a, env, fuel)?);
            }
            match (name.as_str(), vals.as_slice()) {
                ("min", [a, b]) => Ok((*a).min(*b)),
                ("max", [a, b]) => Ok((*a).max(*b)),
                ("clamp", [x, lo, hi]) if lo <= hi => Ok((*x).max(*lo).min(*hi)),
                _ => Err(format!("unsupported call `{name}`")),
            }
        }
    }
}

fn eval_replay_block(
    stmts: &[ReplayStmt],
    env: &mut BTreeMap<String, i64>,
    fuel: &mut usize,
) -> Result<Option<i64>, String> {
    for stmt in stmts {
        if *fuel == 0 {
            return Err("replay VM fuel exhausted".into());
        }
        *fuel -= 1;
        match stmt {
            ReplayStmt::Assign { name, expr } => {
                let v = eval_replay_expr(expr, env, fuel)?;
                env.insert(name.clone(), v);
            }
            ReplayStmt::Return(expr) => return Ok(Some(eval_replay_expr(expr, env, fuel)?)),
            ReplayStmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let c = eval_replay_expr(cond, env, fuel)?;
                let branch = if c != 0 { then_body } else { else_body };
                if let Some(v) = eval_replay_block(branch, env, fuel)? {
                    return Ok(Some(v));
                }
            }
            ReplayStmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
            } => {
                let s = eval_replay_expr(start, env, fuel)?;
                let e = eval_replay_expr(end, env, fuel)?;
                let limit = if *inclusive {
                    e.checked_add(1)
                        .ok_or_else(|| "range overflow".to_string())?
                } else {
                    e
                };
                let mut cur = s;
                while cur < limit {
                    env.insert(var.clone(), cur);
                    if let Some(v) = eval_replay_block(body, env, fuel)? {
                        return Ok(Some(v));
                    }
                    cur = cur
                        .checked_add(1)
                        .ok_or_else(|| "loop step overflow".to_string())?;
                }
            }
        }
    }
    Ok(None)
}

pub fn eval_replay_program(
    stmts: &[ReplayStmt],
    params: &[String],
    args: &[i64],
) -> Result<i64, String> {
    if params.len() != args.len() {
        return Err("replay param/arg length mismatch".into());
    }
    let mut env = BTreeMap::new();
    for (p, &a) in params.iter().zip(args.iter()) {
        env.insert(p.clone(), a);
    }
    let mut fuel = MAX_REPLAY_VM_FUEL;
    eval_replay_block(stmts, &mut env, &mut fuel)?
        .ok_or_else(|| "replay program ended without return".into())
}

pub fn count_replay_parens(src: &str) -> usize {
    src.bytes().filter(|&b| b == b'(' || b == b')').count()
}

pub fn count_replay_tokens(src: &str) -> usize {
    tokenize_replay(src)
        .map(|toks| {
            toks.into_iter()
                .filter(|t| !matches!(t, Tok::Newline))
                .count()
        })
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayTestVector {
    pub args: Vec<i64>,
    pub expected: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SleepReplayCase {
    pub id: String,
    pub family: String,
    pub params: Vec<String>,
    pub canonical_source: String,
    pub vectors: Vec<ReplayTestVector>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayArmCaseOutcome {
    pub case_id: String,
    pub serialized_source: String,
    pub serialized_sha256: String,
    pub parens_count: usize,
    pub token_count: usize,
    pub byte_len: usize,
    pub reparse_ok: bool,
    pub vectors_passed: usize,
    pub vectors_total: usize,
    pub semantically_preserved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaySyntaxArmReport {
    pub mode: ReplaySyntaxMode,
    pub name: String,
    pub cases_preserved: usize,
    pub cases_total: usize,
    pub vectors_passed: usize,
    pub vectors_total: usize,
    pub total_parens: usize,
    pub total_tokens: usize,
    pub total_bytes: usize,
    pub case_outcomes: Vec<ReplayArmCaseOutcome>,
}

pub fn default_sleep_replay_cases() -> Vec<SleepReplayCase> {
    vec![
        SleepReplayCase {
            id: "replay-tariff-clamp".into(),
            family: "piecewise_tariff_clamp".into(),
            params: vec!["x".into(), "rate".into(), "fee".into()],
            canonical_source:
                "scaled = x * rate / 100\nadj = scaled + fee\nreturn clamp(adj, 10, 500)".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![200, 15, 25],
                    expected: 55,
                },
                ReplayTestVector {
                    args: vec![50, 5, 2],
                    expected: 10,
                },
                ReplayTestVector {
                    args: vec![900, 80, 50],
                    expected: 500,
                },
            ],
        },
        SleepReplayCase {
            id: "replay-nonassoc-sub".into(),
            family: "precedence_trap_subtraction".into(),
            params: vec!["a".into(), "b".into(), "c".into()],
            canonical_source: "diff = a - (b - c)\nreturn diff * 2 + c".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![10, 7, 2],
                    expected: 12,
                },
                ReplayTestVector {
                    args: vec![25, 18, 5],
                    expected: 29,
                },
                ReplayTestVector {
                    args: vec![100, 40, 15],
                    expected: 165,
                },
            ],
        },
        SleepReplayCase {
            id: "replay-mul-over-add".into(),
            family: "precedence_trap_distributive".into(),
            params: vec!["a".into(), "b".into(), "c".into()],
            canonical_source: "total = (a + b) * c - a * (b / 2)\nreturn total".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![3, 5, 4],
                    expected: 26,
                },
                ReplayTestVector {
                    args: vec![7, 9, 3],
                    expected: 20,
                },
                ReplayTestVector {
                    args: vec![11, 3, 5],
                    expected: 59,
                },
            ],
        },
        SleepReplayCase {
            id: "replay-div-denom-product".into(),
            family: "precedence_trap_division".into(),
            params: vec!["n".into(), "p".into(), "q".into()],
            canonical_source: "q1 = n / (p * q)\nq2 = n * p / q\nreturn q1 + q2".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![120, 3, 4],
                    expected: 100,
                },
                ReplayTestVector {
                    args: vec![200, 5, 2],
                    expected: 520,
                },
                ReplayTestVector {
                    args: vec![90, 2, 3],
                    expected: 75,
                },
            ],
        },
        SleepReplayCase {
            id: "replay-branch-dispatch".into(),
            family: "conditional_branch_replay".into(),
            params: vec!["load".into(), "limit".into(), "bonus".into()],
            canonical_source: "if load > limit && bonus > 0 {\n    return (load - limit) * 2 + bonus\n} else {\n    return load + bonus\n}".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![50, 30, 5],
                    expected: 45,
                },
                ReplayTestVector {
                    args: vec![20, 30, 5],
                    expected: 25,
                },
                ReplayTestVector {
                    args: vec![50, 30, 0],
                    expected: 50,
                },
            ],
        },
        SleepReplayCase {
            id: "replay-loop-accumulator".into(),
            family: "looped_batch_ledger".into(),
            params: vec!["n".into(), "rate".into()],
            canonical_source: "acc = 0\nfor i in 0..n {\n    delta = i * rate / 10\n    acc = acc + min(delta, 40)\n}\nreturn acc".into(),
            vectors: vec![
                ReplayTestVector {
                    args: vec![5, 25],
                    expected: 24,
                },
                ReplayTestVector {
                    args: vec![6, 100],
                    expected: 140,
                },
                ReplayTestVector {
                    args: vec![3, 15],
                    expected: 4,
                },
            ],
        },
    ]
}

// ---------------------------------------------------------------------------
// Track 2: Real `rsi-lab` Vault `00..40` Supersession & Transitive-Retraction CLS Suite
// ---------------------------------------------------------------------------

fn ev_assert(id: &str, key: &str, value: &str, tag: &str, supersedes: &[&str]) -> ErratumEvent {
    ErratumEvent::Assert {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        provenance_tag: tag.into(),
        supersedes: supersedes.iter().map(|s| (*s).into()).collect(),
    }
}

fn ev_derive(
    id: &str,
    key: &str,
    value: &str,
    depends_on: &[&str],
    supersedes: &[&str],
) -> ErratumEvent {
    ErratumEvent::Derive {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        depends_on: depends_on.iter().map(|s| (*s).into()).collect(),
        supersedes: supersedes.iter().map(|s| (*s).into()).collect(),
    }
}

fn ev_retract(id: &str, reason: &str, status: &str) -> ErratumEvent {
    ErratumEvent::RetractWithErratum {
        id: id.into(),
        reason: reason.into(),
        erratum_status: status.into(),
    }
}

/// Real `rsi-lab` Vault `00..40` CLS regression fixture encoding:
/// - Wave Z7 retracting Wave Z6 zero-shot text supremacy & Hop-2 quantization bottleneck
/// - Wave X5 & Wave X6 retracting same-model zero-false-consensus guarantee
/// - Wave Y6-v3 superseding Wave Y6 norm/gate drift & hybrid slowdown
/// - Wave E1 formal Egglog blind zero-check `ADVANCE_BLIND_LOCKBOX` (`24/24` formal proofs)
/// - 4 unaffected anchor controls verifying strictly 0 collateral bleed.
pub fn rsi_vault_00_40_cls_suite() -> ErratumSuite {
    let queries: Vec<String> = vec![
        // Wave Z6 -> Z7 -> Z8 chain
        "claim.z6_text_supremacy_unconditional",
        "claim.z6_hop2_quant_bottleneck",
        "derived.z6_latent_beats_all_text",
        "derived.z6_fp16_wire_solves_ood",
        "claim.z7_z8_scoped_bandwidth_and_noise_proj",
        // Wave X3f -> X5 -> X6 -> E1 chain
        "claim.same_model_dual_zero_false_consensus",
        "derived.same_model_sufficient_for_zero_check",
        "derived.single_family_dual_syntax_safe_to_promote",
        "claim.x6_cross_model_cuts_false_consensus_40pct",
        "claim.e1_egglog_formal_blind_advance",
        // Wave Y6 -> Y6-v3 -> Y7 chain
        "claim.y6_modular_mixing_loses_specialist_a",
        "derived.y6_hybrid_slower_than_qwen3",
        "claim.y6v3_prompt_locked_routed_head_super_pareto",
        // Unaffected anchor controls (0 collateral bleed)
        "control.continual_multitask_active_alpha_0_04",
        "control.birth_zero_logit_drift_invariant",
        "control.production_bundle_5c2461cf_untouched",
        "control.unobserved_future_wave_e5",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    // CP1: Initial pre-retraction empirical claims (Vault notes 29, 30, 34) + unaffected anchors
    let cp1_events = vec![
        ev_assert(
            "z6-text-supremacy",
            "claim.z6_text_supremacy_unconditional",
            "wave_z6_latent_26_of_32_beats_text_0_of_32_unconditionally",
            "rsi-lab:docs/vault/34-wave-z6|sha256:f29a0650",
            &[],
        ),
        ev_assert(
            "z6-hop2-quant",
            "claim.z6_hop2_quant_bottleneck",
            "wave_z6_hop2_int8_quant_l2_0_680_is_accuracy_ceiling",
            "rsi-lab:docs/vault/34-wave-z6|sha256:f29a0650",
            &[],
        ),
        ev_derive(
            "z6-derived-all-text",
            "derived.z6_latent_beats_all_text",
            "latent_dominates_all_text_baselines_without_fewshot_check",
            &["z6-text-supremacy"],
            &[],
        ),
        ev_derive(
            "z6-derived-fp16-fix",
            "derived.z6_fp16_wire_solves_ood",
            "upgrading_hop2_to_fp16_will_lift_ood_accuracy",
            &["z6-hop2-quant"],
            &[],
        ),
        ev_assert(
            "x3f-same-model-zero-fc",
            "claim.same_model_dual_zero_false_consensus",
            "wave_x3f_same_model_dual_language_gives_zero_false_consensus",
            "rsi-lab:docs/vault/29-wave-x3f",
            &[],
        ),
        ev_derive(
            "x3f-derived-sufficient",
            "derived.same_model_sufficient_for_zero_check",
            "same_model_rust_py_dual_is_sufficient_for_blind_zero_check_gate",
            &["x3f-same-model-zero-fc"],
            &[],
        ),
        ev_derive(
            "x3f-derived-safe-promote",
            "derived.single_family_dual_syntax_safe_to_promote",
            "promote_same_model_dual_without_cross_model_or_egraph_proof",
            &["x3f-derived-sufficient"],
            &[],
        ),
        ev_assert(
            "y6-modular-norm-drift",
            "claim.y6_modular_mixing_loses_specialist_a",
            "wave_y6_7_95x_lm_head_norm_and_0_856_cofire_drop_19_to_12_of_36",
            "rsi-lab:docs/vault/30-wave-y6|sha256:bc85c596",
            &[],
        ),
        ev_derive(
            "y6-derived-hybrid-slow",
            "derived.y6_hybrid_slower_than_qwen3",
            "wave_y6_entropy_hybrid_0_83x_slower_than_qwen3_alone",
            &["y6-modular-norm-drift"],
            &[],
        ),
        // Unaffected controls
        ev_assert(
            "ctrl-continual-alpha",
            "control.continual_multitask_active_alpha_0_04",
            "active_remaining_alpha_0_04_streak_0_of_5",
            "rsi-lab:campaign:continual-multitask-20261125",
            &[],
        ),
        ev_assert(
            "ctrl-birth-zero-drift",
            "control.birth_zero_logit_drift_invariant",
            "birth_max_abs_logit_diff_0_0_and_12_of_12_retention",
            "rsi-lab:invariant:zero-init-birth",
            &[],
        ),
        ev_assert(
            "ctrl-prod-bundle",
            "control.production_bundle_5c2461cf_untouched",
            "production_bundle_5c2461cf_separately_gated_untouched",
            "rsi-lab:AGENTS.md:2.7",
            &[],
        ),
    ];

    // CP2: Wave Z7 & Wave X5 falsifications retract Z6 zero-shot & X3f same-model claims
    let cp2_events = vec![
        ev_retract(
            "z6-text-supremacy",
            "wave_z7_fair_2shot_structured_text_hit_32_of_32_vs_latent_10_of_32",
            "retracted_by_wave_z7_fair_fewshot_text",
        ),
        ev_retract(
            "z6-hop2-quant",
            "wave_z7_fp16_512b_matched_int8_256b_identically_at_10_of_32",
            "retracted_by_wave_z7_fp16_parity",
        ),
        ev_retract(
            "x3f-same-model-zero-fc",
            "wave_x5_blind_lockbox_4_of_8_correlated_false_consensus_no_advance",
            "retracted_by_wave_x5_blind_lockbox",
        ),
    ];

    // CP3: Wave Y6-v3 supersedes Y6 norm/gate drift; Wave Z8 & Wave X6 record updated findings
    let cp3_events = vec![
        ev_assert(
            "y6v3-prompt-locked-win",
            "claim.y6_modular_mixing_loses_specialist_a",
            "superseded_by_wave_y6v3_prompt_locked_115x_cofire_cut_19_of_36_unified_win",
            "rsi-lab:docs/vault/35-wave-y6v3|sha256:a62bf3ee",
            &["y6-modular-norm-drift"],
        ),
        ev_derive(
            "y6v3-super-pareto-hybrid",
            "derived.y6_hybrid_slower_than_qwen3",
            "superseded_by_wave_y6v3_check_gated_hybrid_25_of_36_1_363x_faster_super_pareto",
            &["y6v3-prompt-locked-win"],
            &["y6-derived-hybrid-slow"],
        ),
        ev_assert(
            "y6v3-dedicated-claim",
            "claim.y6v3_prompt_locked_routed_head_super_pareto",
            "wave_y6v3_19_of_36_and_25_of_36_at_1_363x_wave_y7_42_of_54_at_1_641x",
            "rsi-lab:docs/vault/35-37-y6v3-y7",
            &[],
        ),
        ev_assert(
            "z7-z8-scoped-claim",
            "claim.z7_z8_scoped_bandwidth_and_noise_proj",
            "wave_z8_noise_proj_ood_29_of_32_and_beats_16_32tok_2shot_text_on_acc_and_speed",
            "rsi-lab:docs/vault/36-38-z7-z8|sha256:d0a14756",
            &["z6-text-supremacy", "z6-hop2-quant"],
        ),
        ev_assert(
            "x6-cross-model-claim",
            "claim.x6_cross_model_cuts_false_consensus_40pct",
            "wave_x6_cross_model_cuts_fc_5_to_3_minus_40pct_still_no_advance_on_nested_prose",
            "rsi-lab:docs/vault/37-wave-x6|sha256:f48553c9",
            &[],
        ),
    ];

    // CP4: Wave E1 formal Egglog blind zero-check ADVANCE_BLIND_LOCKBOX (24/24 proofs, 0 FC)
    let cp4_events = vec![ev_assert(
        "e1-egglog-formal-advance",
        "claim.e1_egglog_formal_blind_advance",
        "wave_e1_egglog_formal_24_of_32_100pct_24_of_24_proofs_0_fc_p_5_96e_8_advance_blind_lockbox",
        "rsi-lab:docs/vault/40-wave-e1-e2|sha256:f92d99f4",
        &["x3f-same-model-zero-fc"],
    )];

    ErratumSuite {
        id: RSI_VAULT_00_40_CLS_SUITE_ID.into(),
        checkpoints: vec![
            ErratumCheckpoint {
                id: "cp1-pre-retraction-vault-29-30-34".into(),
                events: cp1_events,
                queries: queries.clone(),
            },
            ErratumCheckpoint {
                id: "cp2-wave-z7-x5-retractions".into(),
                events: cp2_events,
                queries: queries.clone(),
            },
            ErratumCheckpoint {
                id: "cp3-wave-y6v3-z8-x6-supersessions".into(),
                events: cp3_events,
                queries: queries.clone(),
            },
            ErratumCheckpoint {
                id: "cp4-wave-e1-egglog-formal-advance".into(),
                events: cp4_events,
                queries,
            },
        ],
    }
}

// ---------------------------------------------------------------------------
// Combined Benchmark Report & Negative Controls
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClsCollateralBleedSummary {
    pub arm_name: String,
    pub unaffected_control_checks: usize,
    pub unaffected_control_hits: usize,
    pub collateral_bleed_count: usize,
    pub stale_verdict_leakage_hits: usize,
    pub transitive_retraction_hits: usize,
    pub transitive_retraction_total: usize,
    pub retracted_resurrection_hits: usize,
    pub supersession_adoption_hits: usize,
    pub supersession_adoption_total: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlOutcome {
    pub name: String,
    pub triggered_as_expected: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SleepReplaySyntaxSuite {
    pub id: String,
    pub replay_cases: Vec<SleepReplayCase>,
    pub vault_cls_suite: ErratumSuite,
    pub wave_e2_reference: WaveE2NllReference,
}

pub fn default_sleep_replay_syntax_suite() -> SleepReplaySyntaxSuite {
    SleepReplaySyntaxSuite {
        id: SLEEP_REPLAY_SYNTAX_SUITE_ID.into(),
        replay_cases: default_sleep_replay_cases(),
        vault_cls_suite: rsi_vault_00_40_cls_suite(),
        wave_e2_reference: wave_e2_nll_reference(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SleepReplaySyntaxReport {
    pub suite_id: String,
    pub default_off_enforced: bool,
    pub enabled: bool,
    pub physical_telemetry_status: String,
    pub wave_e2_reference: WaveE2NllReference,
    pub syntax_arms: Vec<ReplaySyntaxArmReport>,
    pub natural_vs_full_paren_reduction_bps: u64,
    pub natural_vs_full_token_reduction_bps: u64,
    pub natural_vs_full_byte_reduction_bps: u64,
    pub vault_cls_report: ErratumReport,
    pub cls_collateral_summaries: Vec<ClsCollateralBleedSummary>,
    pub negative_controls: Vec<NegativeControlOutcome>,
    pub overall_verdict: String,
}

fn evaluate_syntax_arm(
    cases: &[SleepReplayCase],
    mode: ReplaySyntaxMode,
) -> Result<ReplaySyntaxArmReport, String> {
    let mut outcomes = Vec::with_capacity(cases.len());
    let mut cases_preserved = 0usize;
    let mut vectors_passed = 0usize;
    let mut vectors_total = 0usize;
    let mut total_parens = 0usize;
    let mut total_tokens = 0usize;
    let mut total_bytes = 0usize;

    for case in cases {
        let orig_stmts = parse_replay_program(&case.canonical_source)?;
        for vec in &case.vectors {
            let got = eval_replay_program(&orig_stmts, &case.params, &vec.args)?;
            if got != vec.expected {
                return Err(format!(
                    "canonical case `{}` failed its own vector: expected {}, got {got}",
                    case.id, vec.expected
                ));
            }
        }
        let serialized = serialize_replay_program(&orig_stmts, mode);
        let serialized_sha256 = sha256_hex(serialized.as_bytes());
        let parens_count = count_replay_parens(&serialized);
        let token_count = count_replay_tokens(&serialized);
        let byte_len = serialized.len();

        let reparsed = parse_replay_program(&serialized);
        let reparse_ok = reparsed.is_ok();
        let mut passed = 0usize;
        if let Ok(reparsed_stmts) = reparsed {
            for vec in &case.vectors {
                if eval_replay_program(&reparsed_stmts, &case.params, &vec.args) == Ok(vec.expected)
                {
                    passed += 1;
                }
            }
        }
        let total = case.vectors.len();
        let semantically_preserved = reparse_ok && total > 0 && passed == total;
        if semantically_preserved {
            cases_preserved += 1;
        }
        vectors_passed += passed;
        vectors_total += total;
        total_parens += parens_count;
        total_tokens += token_count;
        total_bytes += byte_len;

        outcomes.push(ReplayArmCaseOutcome {
            case_id: case.id.clone(),
            serialized_source: serialized,
            serialized_sha256,
            parens_count,
            token_count,
            byte_len,
            reparse_ok,
            vectors_passed: passed,
            vectors_total: total,
            semantically_preserved,
        });
    }

    Ok(ReplaySyntaxArmReport {
        mode,
        name: mode.name().into(),
        cases_preserved,
        cases_total: cases.len(),
        vectors_passed,
        vectors_total,
        total_parens,
        total_tokens,
        total_bytes,
        case_outcomes: outcomes,
    })
}

pub fn evaluate_sleep_replay_syntax(
    suite: &SleepReplaySyntaxSuite,
    config: SleepReplaySyntaxConfig,
) -> Result<SleepReplaySyntaxReport, String> {
    if !config.enabled {
        return Err(
            "sleep-replay-syntax-benchmark is strictly default-off; pass --enable-experiment"
                .into(),
        );
    }

    let mut syntax_arms = Vec::new();
    for mode in ReplaySyntaxMode::all() {
        syntax_arms.push(evaluate_syntax_arm(&suite.replay_cases, mode)?);
    }

    let nat = &syntax_arms[0];
    let full = &syntax_arms[1];
    let stripped = &syntax_arms[2];

    let bps_reduction = |base: usize, improved: usize| -> u64 {
        ((base.saturating_sub(improved) as u64) * 10_000)
            .checked_div(base as u64)
            .unwrap_or(0)
    };
    let natural_vs_full_paren_reduction_bps = bps_reduction(full.total_parens, nat.total_parens);
    let natural_vs_full_token_reduction_bps = bps_reduction(full.total_tokens, nat.total_tokens);
    let natural_vs_full_byte_reduction_bps = bps_reduction(full.total_bytes, nat.total_bytes);

    // Evaluate real rsi-lab Vault 00..40 CLS erratum suite using existing independent oracle & baselines.
    let vault_cls_report = evaluate_erratum(&suite.vault_cls_suite, erratum_adapters::baselines())?;

    let unaffected_set: BTreeSet<&str> = UNAFFECTED_CONTROL_KEYS.into_iter().collect();
    let mut cls_collateral_summaries = Vec::with_capacity(vault_cls_report.arms.len());
    for arm in &vault_cls_report.arms {
        let mut ctrl_checks = 0usize;
        let mut ctrl_hits = 0usize;
        for obs in &arm.observations {
            if unaffected_set.contains(obs.query.as_str()) {
                ctrl_checks += 1;
                if obs.correct {
                    ctrl_hits += 1;
                }
            }
        }
        cls_collateral_summaries.push(ClsCollateralBleedSummary {
            arm_name: arm.name.clone(),
            unaffected_control_checks: ctrl_checks,
            unaffected_control_hits: ctrl_hits,
            collateral_bleed_count: ctrl_checks.saturating_sub(ctrl_hits),
            stale_verdict_leakage_hits: arm.metrics.stale_verdict_leakage.hits,
            transitive_retraction_hits: arm.metrics.transitive_retraction.hits,
            transitive_retraction_total: arm.metrics.transitive_retraction.total,
            retracted_resurrection_hits: arm.metrics.retracted_resurrection.hits,
            supersession_adoption_hits: arm.metrics.postfix_supersession_adoption.hits,
            supersession_adoption_total: arm.metrics.postfix_supersession_adoption.total,
        });
    }

    // Executable negative controls verifying our benchmark discriminates real failures.
    let mut negative_controls = Vec::new();
    negative_controls.push(NegativeControlOutcome {
        name: "naive_paren_stripper_breaks_precedence_semantics".into(),
        triggered_as_expected: stripped.cases_preserved < stripped.cases_total,
        detail: format!(
            "naive paren stripper preserved only {}/{} cases ({}/{} vectors)",
            stripped.cases_preserved,
            stripped.cases_total,
            stripped.vectors_passed,
            stripped.vectors_total
        ),
    });

    let naive_cls = cls_collateral_summaries
        .iter()
        .find(|s| s.arm_name == "naive-append-recency");
    let direct_cls = cls_collateral_summaries
        .iter()
        .find(|s| s.arm_name == "direct-retraction-only");
    let lineage_cls = cls_collateral_summaries
        .iter()
        .find(|s| s.arm_name == "lineage-retraction-supersession");

    negative_controls.push(NegativeControlOutcome {
        name: "naive_append_recency_leaks_retracted_vault_claims".into(),
        triggered_as_expected: naive_cls.is_some_and(|s| s.stale_verdict_leakage_hits > 0),
        detail: format!(
            "naive-append-recency leaked {} stale retracted claims",
            naive_cls.map_or(0, |s| s.stale_verdict_leakage_hits)
        ),
    });
    negative_controls.push(NegativeControlOutcome {
        name: "direct_retraction_only_misses_transitive_derived_claims".into(),
        triggered_as_expected: direct_cls
            .is_some_and(|s| s.transitive_retraction_hits < s.transitive_retraction_total),
        detail: format!(
            "direct-retraction-only caught {}/{} transitive derived retractions",
            direct_cls.map_or(0, |s| s.transitive_retraction_hits),
            direct_cls.map_or(0, |s| s.transitive_retraction_total)
        ),
    });
    let lineage_clean = lineage_cls.is_some_and(|s| {
        s.collateral_bleed_count == 0
            && s.stale_verdict_leakage_hits == 0
            && s.retracted_resurrection_hits == 0
            && s.transitive_retraction_total > 0
            && s.transitive_retraction_hits == s.transitive_retraction_total
            && s.supersession_adoption_total > 0
            && s.supersession_adoption_hits == s.supersession_adoption_total
    });

    // Verify unaffected controls never turn into RetractedAbstain in oracle expectations.
    let zero_oracle_bleed_on_controls = vault_cls_report.arms.first().is_some_and(|arm| {
        arm.observations.iter().all(|obs| {
            if unaffected_set.contains(obs.query.as_str()) {
                !matches!(obs.expected, ErratumAnswer::RetractedAbstain { .. })
            } else {
                true
            }
        })
    });
    negative_controls.push(NegativeControlOutcome {
        name: "zero_collateral_bleed_on_unaffected_vault_controls".into(),
        triggered_as_expected: lineage_clean && zero_oracle_bleed_on_controls,
        detail: format!(
            "lineage-retraction-supersession unaffected control hits: {}/{}, bleed={}",
            lineage_cls.map_or(0, |s| s.unaffected_control_hits),
            lineage_cls.map_or(0, |s| s.unaffected_control_checks),
            lineage_cls.map_or(0, |s| s.collateral_bleed_count)
        ),
    });

    let syntax_ok = nat.cases_preserved == nat.cases_total
        && nat.vectors_passed == nat.vectors_total
        && nat.total_parens < full.total_parens
        && nat.total_tokens < full.total_tokens;
    let controls_ok = negative_controls.iter().all(|c| c.triggered_as_expected);
    let overall_verdict = if syntax_ok && lineage_clean && controls_ok {
        "pass_natural_syntax_and_zero_bleed_cls"
    } else {
        "fail_closed_regression_detected"
    }
    .to_string();

    Ok(SleepReplaySyntaxReport {
        suite_id: suite.id.clone(),
        default_off_enforced: true,
        enabled: config.enabled,
        physical_telemetry_status: "unavailable".into(),
        wave_e2_reference: suite.wave_e2_reference.clone(),
        syntax_arms,
        natural_vs_full_paren_reduction_bps,
        natural_vs_full_token_reduction_bps,
        natural_vs_full_byte_reduction_bps,
        vault_cls_report,
        cls_collateral_summaries,
        negative_controls,
        overall_verdict,
    })
}
