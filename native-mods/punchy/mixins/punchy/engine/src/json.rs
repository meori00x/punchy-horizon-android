//! A JSON reader for the mod's data files.
//!
//! The animation clips, the item classes and the settings' defaults are JSON,
//! as they are for Punchy! on Java, so an author edits them with any text
//! editor and the game ships them inside the mod. Horizon's bundle crates may
//! only name registry crates that are already in its `Cargo.lock`, and a JSON
//! reader is a few hundred lines: this is that reader, with the errors an
//! author needs (`expected ':' at byte 41`) rather than a parser's internals.
//!
//! Only what the data files use is supported: objects, arrays, strings with
//! the usual escapes, numbers, `true`, `false` and `null`. Duplicate object
//! keys keep the last one, as a JSON parser should.

use std::fmt;

/// A parsed JSON document.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// Any number, as f64 (JSON has one number type).
    Num(f64),
    /// A string.
    Str(String),
    /// An array, in order.
    Arr(Vec<Json>),
    /// An object's fields, in the order they were written.
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// A field of an object, by name.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// A field of an object, by name, or `fallback`.
    pub fn or<'a>(&'a self, other: &'a Json) -> &'a Json {
        if matches!(self, Json::Null) { other } else { self }
    }

    /// The string this holds, if it is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The number this holds, if it is one.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// The number this holds as f32, if it is one.
    pub fn as_f32(&self) -> Option<f32> {
        self.as_f64().map(|n| n as f32)
    }

    /// The bool this holds, if it is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The array this holds, if it is one.
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    /// The object's fields, if this is one.
    pub fn as_obj(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(o) => Some(o),
            _ => None,
        }
    }

    /// Three numbers: a vector, one number used for all three axes, or a
    /// two-number array for x and z. `None` for anything else.
    pub fn as_vec3(&self) -> Option<[f32; 3]> {
        match self {
            Json::Num(n) => {
                let v = *n as f32;
                Some([v, v, v])
            }
            Json::Arr(items) if !items.is_empty() && items.len() <= 3 => {
                let mut out = [0.0f32; 3];
                for (i, item) in items.iter().enumerate() {
                    out[i] = item.as_f32()?;
                }
                if items.len() == 1 {
                    out = [out[0], out[0], out[0]];
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// What this is, in the words an error message uses.
    pub fn kind(&self) -> &'static str {
        match self {
            Json::Null => "null",
            Json::Bool(_) => "a boolean",
            Json::Num(_) => "a number",
            Json::Str(_) => "a string",
            Json::Arr(_) => "an array",
            Json::Obj(_) => "an object",
        }
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => write!(f, "null"),
            Json::Bool(b) => write!(f, "{b}"),
            Json::Num(n) => write!(f, "{n}"),
            Json::Str(s) => write!(f, "{s:?}"),
            Json::Arr(items) => write!(f, "an array of {}", items.len()),
            Json::Obj(fields) => write!(f, "an object of {}", fields.len()),
        }
    }
}

/// Parses a whole document.
pub fn parse(text: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        at: 0,
    };
    parser.skip_space();
    let value = parser.value()?;
    parser.skip_space();
    if parser.at != parser.bytes.len() {
        return Err(format!("trailing input at byte {}", parser.at));
    }
    Ok(value)
}

/// Parses a whole document from bytes, as a file the game compiled in.
pub fn parse_bytes(bytes: &[u8]) -> Result<Json, String> {
    match std::str::from_utf8(bytes) {
        Ok(text) => parse(text),
        Err(_) => Err("the file is not UTF-8 text".to_owned()),
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Parser<'a> {
    fn skip_space(&mut self) {
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b' ' | b'\t' | b'\n' | b'\r' => self.at += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip_space();
        match self.peek() {
            None => Err("unexpected end of input".to_owned()),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') => {
                self.word("true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.word("false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.word("null")?;
                Ok(Json::Null)
            }
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(format!("unexpected `{}` at byte {}", c as char, self.at)),
        }
    }

    fn word(&mut self, word: &str) -> Result<(), String> {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(())
        } else {
            Err(format!("expected `{word}` at byte {}", self.at))
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut fields: Vec<(String, Json)> = Vec::new();
        self.skip_space();
        if self.eat(b'}') {
            return Ok(Json::Obj(fields));
        }
        loop {
            self.skip_space();
            let key = self.string()?;
            self.skip_space();
            if !self.eat(b':') {
                return Err(format!("expected `:` at byte {}", self.at));
            }
            let value = self.value()?;
            match fields.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => fields.push((key, value)),
            }
            self.skip_space();
            if self.eat(b',') {
                continue;
            }
            if self.eat(b'}') {
                return Ok(Json::Obj(fields));
            }
            return Err(format!("expected `,` or `}}` at byte {}", self.at));
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut items: Vec<Json> = Vec::new();
        self.skip_space();
        if self.eat(b']') {
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_space();
            if self.eat(b',') {
                continue;
            }
            if self.eat(b']') {
                return Ok(Json::Arr(items));
            }
            return Err(format!("expected `,` or `]` at byte {}", self.at));
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if !self.eat(b'"') {
            return Err(format!("expected a string at byte {}", self.at));
        }
        let mut raw: Vec<u8> = Vec::new();
        let mut buffer = [0u8; 4];
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return Err("unterminated string".to_owned()),
            };
            self.at += 1;
            match byte {
                b'"' => return Ok(String::from_utf8_lossy(&raw).into_owned()),
                b'\\' => {
                    let escape = match self.peek() {
                        Some(escape) => escape,
                        None => return Err("unterminated escape".to_owned()),
                    };
                    self.at += 1;
                    match escape {
                        b'"' => raw.push(b'"'),
                        b'\\' => raw.push(b'\\'),
                        b'/' => raw.push(b'/'),
                        b'b' => raw.push(8),
                        b'f' => raw.push(12),
                        b'n' => raw.push(b'\n'),
                        b'r' => raw.push(b'\r'),
                        b't' => raw.push(b'\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            let ch = char::from_u32(code).unwrap_or('\u{fffd}');
                            raw.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
                        }
                        other => {
                            return Err(format!(
                                "unknown escape `\\{}` at byte {}",
                                other as char, self.at
                            ))
                        }
                    }
                }
                other => raw.push(other),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return Err("unterminated \\u escape".to_owned()),
            };
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u32,
                b'a'..=b'f' => (byte - b'a' + 10) as u32,
                b'A'..=b'F' => (byte - b'A' + 10) as u32,
                _ => return Err(format!("not a hex digit at byte {}", self.at)),
            };
            value = value * 16 + digit;
            self.at += 1;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        self.eat(b'-');
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.at += 1;
            } else {
                break;
            }
        }
        if self.eat(b'.') {
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.at += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.at += 1;
            }
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.at += 1;
                } else {
                    break;
                }
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| "a number is not ASCII".to_owned())?;
        if text.is_empty() || text == "-" {
            return Err(format!("expected a number at byte {start}"));
        }
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|e| format!("bad number `{text}`: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_shapes_a_data_file_uses() {
        let doc = parse(
            r#"{
                "id": "punchy.attack.sword.1",
                "length": 0.35,
                "loop": false,
                "channels": {
                    "offset": {"0.0": [0, 0, 0], "0.15": [0.02, -0.05, -0.18]},
                    "pitch": {"0.0": 0, "0.15": -35.5}
                }
            }"#,
        )
        .unwrap();
        assert_eq!(doc.get("id").and_then(Json::as_str), Some("punchy.attack.sword.1"));
        assert_eq!(doc.get("length").and_then(Json::as_f32), Some(0.35));
        assert_eq!(doc.get("loop").and_then(Json::as_bool), Some(false));
        let channels = doc.get("channels").unwrap();
        assert_eq!(
            channels.get("offset").unwrap().get("0.15").unwrap().as_vec3(),
            Some([0.02, -0.05, -0.18])
        );
        assert_eq!(channels.get("pitch").unwrap().get("0.15").unwrap().as_f32(), Some(-35.5));
    }

    #[test]
    fn reads_a_number_as_one_value_on_every_axis() {
        let one = Json::Arr(vec![Json::Num(1.0)]);
        let two = Json::Arr(vec![Json::Num(1.0), Json::Num(2.0)]);
        let four = Json::Arr(vec![Json::Num(1.0); 4]);
        assert_eq!(Json::Num(2.0).as_vec3(), Some([2.0, 2.0, 2.0]));
        assert_eq!(one.as_vec3(), Some([1.0, 1.0, 1.0]));
        assert_eq!(two.as_vec3(), Some([1.0, 2.0, 0.0]));
        assert_eq!(four.as_vec3(), None);
    }

    #[test]
    fn reads_escapes_and_unicode() {
        let doc = parse("\"a\\nb\\u00e9c\\\"\"").unwrap();
        assert_eq!(doc.as_str(), Some("a\nbé\""));
    }

    #[test]
    fn keeps_the_last_of_duplicate_keys() {
        let doc = parse(r#"{"a": 1, "a": 2}"#).unwrap();
        assert_eq!(doc.get("a").and_then(Json::as_f64), Some(2.0));
    }

    #[test]
    fn reports_where_a_file_went_wrong() {
        let err = parse(r#"{"a" 1}"#).unwrap_err();
        assert!(err.contains("expected `:`"), "{err}");
        // A trailing comma is read as a value, so the error names the `}`
        // that isn't one.
        let err = parse(r#"{"a": [1,}"#).unwrap_err();
        assert!(err.contains("`}`"), "{err}");
        assert!(parse_bytes(b"\xff\xfe").is_err());
    }

    #[test]
    fn reads_negative_and_exponent_numbers() {
        assert_eq!(parse("-1.5e2").unwrap().as_f64(), Some(-150.0));
        assert_eq!(parse("0.25").unwrap().as_f64(), Some(0.25));
    }
}
