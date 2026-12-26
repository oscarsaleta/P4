//! Polynomial and parameter expression parser with byte-span errors.
//!
//! Supports integers, exact decimal literals (`0.1` -> `1/10`), scientific notation,
//! `+ - * /` (division by constants only), `^` and `**` with non-negative integer
//! exponents, parentheses, unary `+`/`-`, variables `x`/`y`, and user parameters.
//!
//! Parameter value expressions may additionally use `sqrt(...)`, `Pi`/`pi`, and
//! `exp(...)`, which promote the expression to arbitrary-precision numeric mode
//! ([`MpFloat`]) and set `used_numeric_constants = true`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::str::FromStr;

use dashu_int::{IBig, UBig};
use dashu_ratio::RBig;

use crate::{MpFloat, Poly2, PolyError, RealScalar, Span};

const MAX_DEPTH: usize = 64;
const MAX_EXPONENT: usize = 256;

/// Parsed polynomial expression result.
#[derive(Clone, Debug, PartialEq)]
pub enum ParsedPoly {
    /// Exact rational polynomial in `(x, y)`.
    Exact(Poly2<RBig>),
    /// Arbitrary-precision numeric polynomial (used when `sqrt`/`pi`/`exp` appear in parameters).
    Numeric {
        poly: Poly2<MpFloat>,
        used_numeric_constants: bool,
    },
}

impl ParsedPoly {
    /// Return `true` if the parsed polynomial is exact rational (`num_coeff` equivalent).
    pub fn is_rational(&self) -> bool {
        matches!(self, Self::Exact(_))
    }

    /// Return `true` if numeric constants (`sqrt`, `pi`, `exp`) triggered numeric mode.
    pub fn used_numeric_constants(&self) -> bool {
        matches!(
            self,
            Self::Numeric {
                used_numeric_constants: true,
                ..
            }
        )
    }

    /// Convert to `Poly2<MpFloat>` at `prec_digits`.
    pub fn to_mpf(&self, prec_digits: usize) -> Poly2<MpFloat> {
        match self {
            Self::Exact(p) => p.to_mpf(prec_digits),
            Self::Numeric { poly, .. } => poly.clone(),
        }
    }

    /// Convert to `Poly2<f64>`.
    pub fn to_f64(&self) -> Poly2<f64> {
        match self {
            Self::Exact(p) => p.to_f64(),
            Self::Numeric { poly, .. } => poly.to_f64(),
        }
    }
}

/// Scalar value of a parameter expression.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Exact(RBig),
    Numeric(MpFloat),
}

impl ParamValue {
    fn as_constant_poly(&self, prec: usize) -> ParsedPoly {
        match self {
            Self::Exact(r) => ParsedPoly::Exact(Poly2::from_scalar(r.clone())),
            Self::Numeric(m) => {
                let val = if m.prec_digits() >= prec {
                    m.clone()
                } else {
                    MpFloat::parse_decimal(&m.to_scientific_string(), prec)
                        .unwrap_or_else(|_| m.clone())
                };
                ParsedPoly::Numeric {
                    poly: Poly2::from_scalar(val),
                    used_numeric_constants: true,
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum TokenKind {
    Number(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    span: Span,
}

fn tokenize(src: &str) -> Result<Vec<Token>, PolyError> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        match b {
            b'+' => {
                tokens.push(Token {
                    kind: TokenKind::Plus,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b'-' => {
                tokens.push(Token {
                    kind: TokenKind::Minus,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b'*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    tokens.push(Token {
                        kind: TokenKind::Caret,
                        span: Span::new(start, i + 2),
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Star,
                        span: Span::new(start, i + 1),
                    });
                    i += 1;
                }
            }
            b'/' => {
                tokens.push(Token {
                    kind: TokenKind::Slash,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b'^' => {
                tokens.push(Token {
                    kind: TokenKind::Caret,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b'(' => {
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b')' => {
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    span: Span::new(start, i + 1),
                });
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let mut seen_dot = b == b'.';
                i += 1;
                while i < bytes.len() {
                    let ch = bytes[i];
                    if ch.is_ascii_digit() {
                        i += 1;
                    } else if ch == b'.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                    let exp_mark = i;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                        i += 1;
                    }
                    let digits_start = i;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i == digits_start {
                        return Err(PolyError::ExprParse {
                            message: "expected digits in scientific exponent".into(),
                            span: Span::new(exp_mark, i),
                        });
                    }
                }
                let s = &src[start..i];
                if s == "." {
                    return Err(PolyError::ExprParse {
                        message: "unexpected standalone '.'".into(),
                        span: Span::new(start, i),
                    });
                }
                tokens.push(Token {
                    kind: TokenKind::Number(s.to_owned()),
                    span: Span::new(start, i),
                });
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                i += 1;
                while i < bytes.len() {
                    let ch = bytes[i];
                    if ch.is_ascii_alphanumeric() || ch == b'_' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::Ident(src[start..i].to_owned()),
                    span: Span::new(start, i),
                });
            }
            _ => {
                let ch_end = src[i..].chars().next().map_or(i + 1, |c| i + c.len_utf8());
                return Err(PolyError::ExprParse {
                    message: format!("unexpected character '{}'", &src[i..ch_end]),
                    span: Span::new(start, ch_end),
                });
            }
        }
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(src.len(), src.len()),
    });
    Ok(tokens)
}

/// Parse an exact decimal/integer/scientific literal string into an [`RBig`].
pub fn parse_decimal_exact(lit: &str) -> Result<RBig, String> {
    let s = lit.trim();
    if s.is_empty() {
        return Err("empty number literal".into());
    }
    let (mantissa, exp10): (&str, i64) = if let Some(idx) = s.find(['e', 'E']) {
        let e: i64 = s[idx + 1..]
            .parse()
            .map_err(|_| format!("invalid exponent in '{s}'"))?;
        if e.unsigned_abs() > 10_000 {
            return Err(format!("exponent {e} exceeds safe rational limit"));
        }
        (&s[..idx], e)
    } else {
        (s, 0)
    };
    let (digits, frac_len): (String, i64) = if let Some(dot) = mantissa.find('.') {
        let int_part = &mantissa[..dot];
        let frac_part = &mantissa[dot + 1..];
        let mut combined = String::with_capacity(int_part.len() + frac_part.len());
        combined.push_str(int_part);
        combined.push_str(frac_part);
        (combined, frac_part.len() as i64)
    } else {
        (mantissa.to_owned(), 0)
    };
    let num = IBig::from_str(&digits).map_err(|_| format!("invalid digits in '{s}'"))?;
    let total_exp = exp10 - frac_len;
    if total_exp >= 0 {
        let pow = UBig::from(10u8).pow(total_exp as usize);
        Ok(RBig::from(num * IBig::from(pow)))
    } else {
        let den = UBig::from(10u8).pow((-total_exp) as usize);
        Ok(RBig::from_parts(num, den))
    }
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    params: &'a BTreeMap<String, ParamValue>,
    allow_vars: bool,
    allow_numeric_funcs: bool,
    prec_digits: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn bump(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Result<ParsedPoly, PolyError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(PolyError::ExprParse {
                message: "expression nesting depth exceeded".into(),
                span: self.peek().span,
            });
        }
        let mut lhs = self.parse_term()?;
        loop {
            match self.peek().kind {
                TokenKind::Plus => {
                    self.bump();
                    let rhs = self.parse_term()?;
                    lhs = self.combine_add(lhs, rhs, false);
                }
                TokenKind::Minus => {
                    self.bump();
                    let rhs = self.parse_term()?;
                    lhs = self.combine_add(lhs, rhs, true);
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<ParsedPoly, PolyError> {
        let mut lhs = self.parse_unary()?;
        loop {
            match self.peek().kind {
                TokenKind::Star => {
                    self.bump();
                    let rhs = self.parse_unary()?;
                    lhs = self.combine_mul(lhs, rhs);
                }
                TokenKind::Slash => {
                    let slash_span = self.bump().span;
                    let rhs = self.parse_unary()?;
                    lhs = self.combine_div(lhs, rhs, slash_span)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<ParsedPoly, PolyError> {
        let mut unary_depth = 0usize;
        let mut negate = false;
        loop {
            match self.peek().kind {
                TokenKind::Plus => {
                    let span = self.bump().span;
                    unary_depth += 1;
                    if self.depth + unary_depth > MAX_DEPTH {
                        return Err(PolyError::ExprParse {
                            message: "expression nesting depth exceeded".into(),
                            span,
                        });
                    }
                }
                TokenKind::Minus => {
                    let span = self.bump().span;
                    unary_depth += 1;
                    if self.depth + unary_depth > MAX_DEPTH {
                        return Err(PolyError::ExprParse {
                            message: "expression nesting depth exceeded".into(),
                            span,
                        });
                    }
                    negate = !negate;
                }
                _ => break,
            }
        }
        let inner = self.parse_power()?;
        if !negate {
            return Ok(inner);
        }
        Ok(match inner {
            ParsedPoly::Exact(p) => ParsedPoly::Exact(p.neg_val()),
            ParsedPoly::Numeric {
                poly,
                used_numeric_constants,
            } => ParsedPoly::Numeric {
                poly: poly.neg_val(),
                used_numeric_constants,
            },
        })
    }

    fn parse_power(&mut self) -> Result<ParsedPoly, PolyError> {
        let base = self.parse_primary()?;
        if matches!(self.peek().kind, TokenKind::Caret) {
            let caret_span = self.bump().span;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                self.depth -= 1;
                return Err(PolyError::ExprParse {
                    message: "expression nesting depth exceeded".into(),
                    span: caret_span,
                });
            }
            let exp_val = self.parse_unary();
            self.depth -= 1;
            let exp_val = exp_val?;
            let exp_int = self.extract_nonneg_int(&exp_val, caret_span)?;
            if exp_int > MAX_EXPONENT {
                return Err(PolyError::ExprParse {
                    message: format!("exponent {exp_int} exceeds maximum {MAX_EXPONENT}"),
                    span: caret_span,
                });
            }
            return Ok(match base {
                ParsedPoly::Exact(p) => ParsedPoly::Exact(p.pow(exp_int, &RBig::ZERO)),
                ParsedPoly::Numeric {
                    poly,
                    used_numeric_constants,
                } => ParsedPoly::Numeric {
                    poly: poly.pow(exp_int, &MpFloat::zero(self.prec_digits)),
                    used_numeric_constants,
                },
            });
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<ParsedPoly, PolyError> {
        let tok = self.bump();
        match tok.kind {
            TokenKind::Number(lit) => {
                let r = parse_decimal_exact(&lit).map_err(|msg| PolyError::ExprParse {
                    message: msg,
                    span: tok.span,
                })?;
                Ok(ParsedPoly::Exact(Poly2::from_scalar(r)))
            }
            TokenKind::Ident(name) => {
                // Function call?
                if matches!(self.peek().kind, TokenKind::LParen) {
                    if !self.allow_numeric_funcs {
                        return Err(PolyError::ExprParse {
                            message: format!(
                                "function '{name}(...)' is only allowed in parameter value expressions"
                            ),
                            span: tok.span,
                        });
                    }
                    self.bump(); // '('
                    let arg = self.parse_expr()?;
                    let close = self.bump();
                    if !matches!(close.kind, TokenKind::RParen) {
                        return Err(PolyError::ExprParse {
                            message: "expected ')' after function argument".into(),
                            span: close.span,
                        });
                    }
                    let arg_m = self.extract_const_mpf(&arg, tok.span)?;
                    let val = match name.as_str() {
                        "sqrt" => arg_m.sqrt().map_err(|e| PolyError::ExprParse {
                            message: e.to_string(),
                            span: tok.span,
                        })?,
                        "exp" => arg_m.exp().map_err(|e| PolyError::ExprParse {
                            message: e.to_string(),
                            span: tok.span,
                        })?,
                        _ => {
                            return Err(PolyError::ExprParse {
                                message: format!("unknown function '{name}'"),
                                span: tok.span,
                            });
                        }
                    };
                    return Ok(ParsedPoly::Numeric {
                        poly: Poly2::from_scalar(val),
                        used_numeric_constants: true,
                    });
                }

                // Variables x, y
                if self.allow_vars && name == "x" {
                    return Ok(ParsedPoly::Exact(Poly2::var_x(&RBig::ZERO)));
                }
                if self.allow_vars && name == "y" {
                    return Ok(ParsedPoly::Exact(Poly2::var_y(&RBig::ZERO)));
                }
                // Pi constant (parameter values only)
                if name == "Pi" || name == "pi" {
                    if !self.allow_numeric_funcs {
                        return Err(PolyError::ExprParse {
                            message: "constant 'Pi' is only allowed in parameter value expressions"
                                .into(),
                            span: tok.span,
                        });
                    }
                    return Ok(ParsedPoly::Numeric {
                        poly: Poly2::from_scalar(MpFloat::pi(self.prec_digits)),
                        used_numeric_constants: true,
                    });
                }
                // User parameter lookup
                if let Some(val) = self.params.get(&name) {
                    return Ok(val.as_constant_poly(self.prec_digits));
                }
                Err(PolyError::ExprParse {
                    message: format!("unknown identifier '{name}'"),
                    span: tok.span,
                })
            }
            TokenKind::LParen => {
                let inner = self.parse_expr()?;
                let close = self.bump();
                if !matches!(close.kind, TokenKind::RParen) {
                    return Err(PolyError::ExprParse {
                        message: "expected closing ')'".into(),
                        span: close.span,
                    });
                }
                Ok(inner)
            }
            _ => Err(PolyError::ExprParse {
                message: "expected number, variable, parameter, or '('".into(),
                span: tok.span,
            }),
        }
    }

    fn combine_add(&self, lhs: ParsedPoly, rhs: ParsedPoly, sub: bool) -> ParsedPoly {
        match (lhs, rhs) {
            (ParsedPoly::Exact(a), ParsedPoly::Exact(b)) => {
                ParsedPoly::Exact(if sub { a.sub_ref(&b) } else { a.add_ref(&b) })
            }
            (a, b) => {
                let used = a.used_numeric_constants() || b.used_numeric_constants();
                let am = a.to_mpf(self.prec_digits);
                let bm = b.to_mpf(self.prec_digits);
                ParsedPoly::Numeric {
                    poly: if sub {
                        am.sub_ref(&bm)
                    } else {
                        am.add_ref(&bm)
                    },
                    used_numeric_constants: used,
                }
            }
        }
    }

    fn combine_mul(&self, lhs: ParsedPoly, rhs: ParsedPoly) -> ParsedPoly {
        match (lhs, rhs) {
            (ParsedPoly::Exact(a), ParsedPoly::Exact(b)) => ParsedPoly::Exact(a.mul_ref(&b)),
            (a, b) => {
                let used = a.used_numeric_constants() || b.used_numeric_constants();
                let am = a.to_mpf(self.prec_digits);
                let bm = b.to_mpf(self.prec_digits);
                ParsedPoly::Numeric {
                    poly: am.mul_ref(&bm),
                    used_numeric_constants: used,
                }
            }
        }
    }

    fn combine_div(
        &self,
        lhs: ParsedPoly,
        rhs: ParsedPoly,
        span: Span,
    ) -> Result<ParsedPoly, PolyError> {
        match rhs {
            ParsedPoly::Exact(b) => {
                if b.is_zero() {
                    return Err(PolyError::ExprParse {
                        message: "division by zero".into(),
                        span,
                    });
                }
                if b.degree().unwrap_or(0) != 0 {
                    return Err(PolyError::ExprParse {
                        message: "division is only allowed by nonzero constants".into(),
                        span,
                    });
                }
                let denom = b.constant_term(&RBig::ZERO);
                let inv = RBig::ONE.div_ref(&denom);
                Ok(match lhs {
                    ParsedPoly::Exact(a) => ParsedPoly::Exact(a.scale(&inv)),
                    ParsedPoly::Numeric {
                        poly,
                        used_numeric_constants,
                    } => {
                        let inv_m = MpFloat::from_rbig(&inv, self.prec_digits);
                        ParsedPoly::Numeric {
                            poly: poly.scale(&inv_m),
                            used_numeric_constants,
                        }
                    }
                })
            }
            ParsedPoly::Numeric {
                poly: b,
                used_numeric_constants: used_b,
            } => {
                if b.is_zero() {
                    return Err(PolyError::ExprParse {
                        message: "division by zero".into(),
                        span,
                    });
                }
                if b.degree().unwrap_or(0) != 0 {
                    return Err(PolyError::ExprParse {
                        message: "division is only allowed by nonzero constants".into(),
                        span,
                    });
                }
                let denom = b.constant_term(&MpFloat::zero(self.prec_digits));
                let used_a = lhs.used_numeric_constants();
                let am = lhs.to_mpf(self.prec_digits);
                let inv = MpFloat::from_i64(1, self.prec_digits).div_ref(&denom);
                Ok(ParsedPoly::Numeric {
                    poly: am.scale(&inv),
                    used_numeric_constants: used_a || used_b,
                })
            }
        }
    }

    fn extract_nonneg_int(&self, val: &ParsedPoly, span: Span) -> Result<usize, PolyError> {
        let ParsedPoly::Exact(p) = val else {
            return Err(PolyError::ExprParse {
                message: "exponent must be a non-negative integer".into(),
                span,
            });
        };
        if p.is_zero() {
            return Ok(0);
        }
        if p.degree().unwrap_or(0) != 0 {
            return Err(PolyError::ExprParse {
                message: "exponent must be a non-negative integer constant".into(),
                span,
            });
        }
        let r = p.constant_term(&RBig::ZERO);
        if !r.denominator().is_one() || r < RBig::ZERO {
            return Err(PolyError::ExprParse {
                message: format!("exponent '{r}' must be a non-negative integer"),
                span,
            });
        }
        let n_str = r.numerator().to_string();
        n_str.parse::<usize>().map_err(|_| PolyError::ExprParse {
            message: format!("exponent '{n_str}' is out of range"),
            span,
        })
    }

    fn extract_const_mpf(&self, val: &ParsedPoly, span: Span) -> Result<MpFloat, PolyError> {
        match val {
            ParsedPoly::Exact(p) => {
                if p.degree().unwrap_or(0) != 0 {
                    return Err(PolyError::ExprParse {
                        message: "function argument must be constant".into(),
                        span,
                    });
                }
                Ok(MpFloat::from_rbig(
                    &p.constant_term(&RBig::ZERO),
                    self.prec_digits,
                ))
            }
            ParsedPoly::Numeric { poly, .. } => {
                if poly.degree().unwrap_or(0) != 0 {
                    return Err(PolyError::ExprParse {
                        message: "function argument must be constant".into(),
                        span,
                    });
                }
                Ok(poly.constant_term(&MpFloat::zero(self.prec_digits)))
            }
        }
    }
}

/// Parse a parameter value expression (no `x`/`y` variables; allows `sqrt`, `Pi`/`pi`, `exp`).
pub fn parse_param_value(
    src: &str,
    existing_params: &BTreeMap<String, ParamValue>,
    prec_digits: usize,
) -> Result<(ParamValue, bool), PolyError> {
    let tokens = tokenize(src)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        params: existing_params,
        allow_vars: false,
        allow_numeric_funcs: true,
        prec_digits: prec_digits.max(16),
        depth: 0,
    };
    let parsed = parser.parse_expr()?;
    if !matches!(parser.peek().kind, TokenKind::Eof) {
        return Err(PolyError::ExprParse {
            message: "unexpected trailing tokens".into(),
            span: parser.peek().span,
        });
    }
    match parsed {
        ParsedPoly::Exact(p) => Ok((ParamValue::Exact(p.constant_term(&RBig::ZERO)), false)),
        ParsedPoly::Numeric {
            poly,
            used_numeric_constants,
        } => Ok((
            ParamValue::Numeric(poly.constant_term(&MpFloat::zero(prec_digits.max(16)))),
            used_numeric_constants,
        )),
    }
}

/// Parse and evaluate a list of `(label, value_expr)` parameter definitions,
/// resolving forward references via topological sort (Kahn's algorithm).
///
/// Empty/whitespace-only labels are ignored. If a label appears more than once,
/// the last definition wins (matching sequential insertion into a `BTreeMap`).
/// Returns the resolved parameter map and whether any numeric constant/function
/// (`sqrt`, `Pi`/`pi`, `exp`) triggered arbitrary-precision numeric mode.
///
/// Circular parameter dependencies return [`PolyError::ExprParse`].
pub fn resolve_params<L, V>(
    defs: &[(L, V)],
    prec_digits: usize,
) -> Result<(BTreeMap<String, ParamValue>, bool), PolyError>
where
    L: AsRef<str>,
    V: AsRef<str>,
{
    let mut entries: Vec<(String, &str)> = Vec::with_capacity(defs.len());
    let mut name_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for (label, value) in defs {
        let name = label.as_ref().trim();
        if name.is_empty() {
            continue;
        }
        let expr = value.as_ref();
        if let Some(&idx) = name_to_idx.get(name) {
            entries[idx].1 = expr;
        } else {
            let idx = entries.len();
            name_to_idx.insert(name.to_owned(), idx);
            entries.push((name.to_owned(), expr));
        }
    }

    let n = entries.len();
    let mut deps: Vec<Vec<usize>> = Vec::with_capacity(n);
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_degree: Vec<usize> = vec![0; n];

    for (idx, (_, expr)) in entries.iter().enumerate() {
        let tokens = tokenize(expr)?;
        let mut unique_deps = BTreeSet::new();
        for (k, tok) in tokens.iter().enumerate() {
            if let TokenKind::Ident(ident) = &tok.kind {
                // Skip function calls like `sqrt(...)` / `exp(...)`.
                if matches!(tokens.get(k + 1).map(|t| &t.kind), Some(TokenKind::LParen)) {
                    continue;
                }
                if ident == "Pi" || ident == "pi" {
                    continue;
                }
                if let Some(&dep_idx) = name_to_idx.get(ident) {
                    unique_deps.insert(dep_idx);
                }
            }
        }
        let dep_list: Vec<usize> = unique_deps.into_iter().collect();
        for &dep_idx in &dep_list {
            dependents[dep_idx].push(idx);
        }
        in_degree[idx] = dep_list.len();
        deps.push(dep_list);
    }

    let mut queue: VecDeque<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
    let mut resolved: BTreeMap<String, ParamValue> = BTreeMap::new();
    let mut used_num = false;
    let mut resolved_count = 0usize;

    while let Some(idx) = queue.pop_front() {
        let (val, num) = parse_param_value(entries[idx].1, &resolved, prec_digits)?;
        used_num |= num;
        resolved.insert(entries[idx].0.clone(), val);
        resolved_count += 1;
        for &dep in &dependents[idx] {
            in_degree[dep] -= 1;
            if in_degree[dep] == 0 {
                queue.push_back(dep);
            }
        }
    }

    if resolved_count < n {
        let start_node = (0..n)
            .find(|&i| in_degree[i] > 0)
            .expect("unresolved node must exist when resolved_count < n");
        let mut path: Vec<usize> = Vec::new();
        let mut pos_in_path: BTreeMap<usize, usize> = BTreeMap::new();
        let mut curr = start_node;
        for _ in 0..=n {
            pos_in_path.insert(curr, path.len());
            path.push(curr);
            let next = deps[curr]
                .iter()
                .copied()
                .find(|&d| in_degree[d] > 0)
                .expect("every unresolved node has at least one unresolved dependency");
            if let Some(&start) = pos_in_path.get(&next) {
                let mut cycle_names: Vec<&str> = path[start..]
                    .iter()
                    .map(|&i| entries[i].0.as_str())
                    .collect();
                cycle_names.push(entries[next].0.as_str());
                return Err(PolyError::ExprParse {
                    message: format!(
                        "circular parameter dependency: {}",
                        cycle_names.join(" -> ")
                    ),
                    span: Span::new(0, entries[next].1.len()),
                });
            }
            curr = next;
        }
        unreachable!("cycle must be found within n + 1 steps");
    }

    Ok((resolved, used_num))
}

/// Parse a bivariate polynomial expression in `(x, y)` with parameter substitution.
pub fn parse_poly2_expr(
    src: &str,
    params: &BTreeMap<String, ParamValue>,
    prec_digits: usize,
) -> Result<ParsedPoly, PolyError> {
    let tokens = tokenize(src)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        params,
        allow_vars: true,
        allow_numeric_funcs: false,
        prec_digits: prec_digits.max(16),
        depth: 0,
    };
    let parsed = parser.parse_expr()?;
    if !matches!(parser.peek().kind, TokenKind::Eof) {
        return Err(PolyError::ExprParse {
            message: "unexpected trailing tokens".into(),
            span: parser.peek().span,
        });
    }
    Ok(parsed)
}

/// Parse a bivariate polynomial expression with no parameters and require exact rational output.
pub fn parse_poly2_exact(src: &str) -> Result<Poly2<RBig>, PolyError> {
    let params = BTreeMap::new();
    match parse_poly2_expr(src, &params, 40)? {
        ParsedPoly::Exact(p) => Ok(p),
        ParsedPoly::Numeric { .. } => Err(PolyError::ExprParse {
            message: "expression requires numeric mode".into(),
            span: Span::new(0, src.len()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_enforces_depth_limit_on_unary_and_power_chains() {
        let deep_neg = format!("{}1", "-".repeat(MAX_DEPTH + 1));
        assert!(matches!(
            parse_poly2_exact(&deep_neg),
            Err(PolyError::ExprParse { .. })
        ));

        let deep_pos = format!("{}x", "+".repeat(200));
        assert!(matches!(
            parse_poly2_exact(&deep_pos),
            Err(PolyError::ExprParse { .. })
        ));

        let deep_pow = format!("{}1", "2^".repeat(MAX_DEPTH + 6));
        assert!(matches!(
            parse_poly2_exact(&deep_pow),
            Err(PolyError::ExprParse { .. })
        ));

        assert_eq!(
            parse_poly2_exact("--x").unwrap(),
            parse_poly2_exact("x").unwrap()
        );
        assert_eq!(
            parse_poly2_exact("+-3").unwrap(),
            parse_poly2_exact("-3").unwrap()
        );
        assert_eq!(
            parse_poly2_exact("-x^2").unwrap(),
            parse_poly2_exact("0 - x^2").unwrap()
        );
    }
}
