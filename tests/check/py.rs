//! Python's own ways of writing a value, which the records in tests/golden/ were written in (the checkers were
//! Python scripts first): `json.dumps(x, ensure_ascii=False)` and `repr(x)`. A record is compared byte for byte
//! with what these write, so they follow CPython exactly where the records can reach.
#![allow(dead_code)]

use serde_json::Value;
use std::sync::OnceLock;

/// `json.dumps(value, ensure_ascii=False)`: `", "` and `": "` between items, non-ASCII as it is, a control character
/// as `\uXXXX` unless it has a short escape (`\n \r \t \b \f`), a float as Python's `repr` writes it.
pub fn dumps(value: &Value) -> String {
    let mut out = String::new();
    dump(value, &mut out, None, 0);
    out
}

/// `json.dumps(value)`: the same, every character beyond printable ASCII as `\uXXXX` (a pair of them beyond the BMP).
pub fn dumps_ascii(value: &Value) -> String {
    let mut out = String::new();
    for ch in dumps(value).chars() {
        let n = ch as u32;
        if (0x20..0x7f).contains(&n) || ch == '\n' {
            out.push(ch);
        } else if n <= 0xffff {
            out.push_str(&format!("\\u{n:04x}"));
        } else {
            let m = n - 0x10000;
            out.push_str(&format!("\\u{:04x}\\u{:04x}", 0xd800 + (m >> 10), 0xdc00 + (m & 0x3ff)));
        }
    }
    out
}

/// `json.dumps(value, ensure_ascii=False, indent=n)`: one item a line, `,` at its end, `": "` after a key.
pub fn dumps_indent(value: &Value, indent: usize) -> String {
    let mut out = String::new();
    dump(value, &mut out, Some(indent), 0);
    out
}

fn dump(value: &Value, out: &mut String, indent: Option<usize>, depth: usize) {
    let newline = |out: &mut String, depth: usize| {
        if let Some(n) = indent {
            out.push('\n');
            out.push_str(&" ".repeat(n * depth));
        }
    };
    let between = if indent.is_some() { "," } else { ", " };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => out.push_str(&i.to_string()),
            (_, Some(u)) => out.push_str(&u.to_string()),
            _ => out.push_str(&float_json(n.as_f64().unwrap_or(f64::NAN))),
        },
        Value::String(s) => dump_str(s, out),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    out.push_str(between);
                }
                newline(out, depth + 1);
                dump(item, out, indent, depth + 1);
            }
            newline(out, depth);
            out.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (k, (key, item)) in map.iter().enumerate() {
                if k > 0 {
                    out.push_str(between);
                }
                newline(out, depth + 1);
                dump_str(key, out);
                out.push_str(": ");
                dump(item, out, indent, depth + 1);
            }
            newline(out, depth);
            out.push('}');
        }
    }
}

fn dump_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A float as `json.dumps` writes it: `NaN`, `Infinity`, `-Infinity`, else as `repr`.
fn float_json(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else {
        float_repr(f)
    }
}

/// `repr(f)` of a finite float: the shortest digits that read back the same, written plainly when the exponent is
/// from -4 to 15 (`1000000000000000.0`, `0.0001`), else as `1e+16`, `1e-05`.
pub fn float_repr(f: f64) -> String {
    let e = format!("{:e}", f); // shortest digits: "-1.2345e8", "1e16", "0e0"
    let (mantissa, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => ("-", m),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if (-4..16).contains(&exp) {
        if exp >= 0 {
            let point = exp as usize + 1;
            let (whole, frac) = if digits.len() > point {
                (digits[..point].to_string(), digits[point..].to_string())
            } else {
                (format!("{digits}{}", "0".repeat(point - digits.len())), "0".to_string())
            };
            format!("{sign}{whole}.{frac}")
        } else {
            format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
        }
    } else {
        let rest = if digits.len() > 1 { format!(".{}", &digits[1..]) } else { String::new() };
        format!("{sign}{}{rest}e{}{:02}", &digits[..1], if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// A Python value as far as the records hold one: what `repr()` is taken of.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Obj {
    None,
    Str(String),
    Bytes(Vec<u8>),
    Tuple(Vec<Obj>),
    List(Vec<Obj>),
}

/// `repr(obj)`.
pub fn repr(obj: &Obj) -> String {
    match obj {
        Obj::None => "None".into(),
        Obj::Str(s) => str_repr(s),
        Obj::Bytes(b) => bytes_repr(b),
        Obj::List(items) => format!("[{}]", items.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Obj::Tuple(items) if items.len() == 1 => format!("({},)", repr(&items[0])),
        Obj::Tuple(items) => format!("({})", items.iter().map(repr).collect::<Vec<_>>().join(", ")),
    }
}

/// Whether Python's `str.isprintable()` holds of a character beyond ASCII: not of the categories Other (Cc, Cf,
/// Cs, Co, Cn) and Separator (Zs, Zl, Zp).
fn printable(ch: char) -> bool {
    static UNPRINTABLE: OnceLock<regex::Regex> = OnceLock::new();
    static BMP: OnceLock<Vec<bool>> = OnceLock::new();
    let re = UNPRINTABLE.get_or_init(|| regex::Regex::new(r"^[\p{C}\p{Z}]$").unwrap());
    let test = |ch: char| {
        let mut buf = [0u8; 4];
        !re.is_match(ch.encode_utf8(&mut buf))
    };
    let bmp = BMP.get_or_init(|| (0..0x10000u32).map(|n| char::from_u32(n).is_some_and(test)).collect());
    bmp.get(ch as usize).copied().unwrap_or_else(|| test(ch))
}

/// `repr(s)` of a str: in `'…'`, or in `"…"` when it holds a `'` and no `"`; `\\`, the quote, `\t \n \r`, `\xNN`
/// for other ASCII controls, and `\xNN`, `\uNNNN`, `\UNNNNNNNN` for what Python does not print.
pub fn str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for ch in s.chars() {
        let n = ch as u32;
        match ch {
            c if c == quote || c == '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if n < 0x20 || n == 0x7f => out.push_str(&format!("\\x{n:02x}")),
            c if n < 0x7f => out.push(c),
            c if printable(c) => out.push(c),
            _ if n <= 0xff => out.push_str(&format!("\\x{n:02x}")),
            _ if n <= 0xffff => out.push_str(&format!("\\u{n:04x}")),
            _ => out.push_str(&format!("\\U{n:08x}")),
        }
    }
    out.push(quote);
    out
}

/// `repr(b)` of bytes: `b'…'` (or `b"…"` as for a str), every byte outside printable ASCII as `\xNN`.
pub fn bytes_repr(b: &[u8]) -> String {
    let quote = if b.contains(&b'\'') && !b.contains(&b'"') { b'"' } else { b'\'' };
    let mut out = String::from("b");
    out.push(quote as char);
    for &c in b {
        match c {
            c if c == quote || c == b'\\' => {
                out.push('\\');
                out.push(c as char);
            }
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            c if !(0x20..0x7f).contains(&c) => out.push_str(&format!("\\x{c:02x}")),
            c => out.push(c as char),
        }
    }
    out.push(quote as char);
    out
}

/// Bytes read as text the way `subprocess.run(…, text=True, errors="replace")` and `Path.read_text` read them: a
/// bad byte as U+FFFD, every line end (`\r\n`, `\r`) as `\n`.
pub fn text(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).replace("\r\n", "\n").replace('\r', "\n")
}
