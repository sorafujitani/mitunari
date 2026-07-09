//! Byte-level JSON scanner. No UTF-8 validation: string bytes are copied
//! verbatim so that invalid sequences survive as json gem's behaviour.

pub enum ScanError {
    /// Offending token position; message shows the remaining input from here.
    UnexpectedToken(usize),
    /// Position of the escape backslash for a lone/incomplete surrogate.
    IncompleteSurrogate(usize),
}

pub struct NumberSpan<'a> {
    pub bytes: &'a [u8],
    pub is_float: bool,
}

pub struct Lexer<'a> {
    pub input: &'a [u8],
    pub pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }

    pub fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    pub fn remaining(&self) -> &'a [u8] {
        &self.input[self.pos..]
    }

    pub fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    /// Scans a string starting at the opening quote, returning decoded bytes.
    pub fn scan_string(&mut self) -> Result<Vec<u8>, ScanError> {
        let start = self.pos;
        self.pos += 1; // opening quote
        let mut out = Vec::new();
        loop {
            match self.input.get(self.pos) {
                None => return Err(ScanError::UnexpectedToken(start)),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => self.scan_escape(&mut out)?,
                Some(&b) if b < 0x20 => return Err(ScanError::UnexpectedToken(start)),
                Some(&b) => {
                    out.push(b);
                    self.pos += 1;
                }
            }
        }
    }

    fn scan_escape(&mut self, out: &mut Vec<u8>) -> Result<(), ScanError> {
        let esc_start = self.pos;
        self.pos += 1; // backslash
        match self.input.get(self.pos) {
            None => return Err(ScanError::UnexpectedToken(esc_start)),
            Some(&e) => {
                let mapped = match e {
                    b'"' => b'"',
                    b'\\' => b'\\',
                    b'/' => b'/',
                    b'b' => 0x08,
                    b'f' => 0x0c,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'u' => {
                        self.pos += 1; // 'u'
                        return self.scan_unicode(out, esc_start);
                    }
                    // json drops the backslash and passes the next byte through;
                    // a multibyte lead byte's continuation bytes are copied by the
                    // normal string loop.
                    other => other,
                };
                out.push(mapped);
                self.pos += 1;
            }
        }
        Ok(())
    }

    fn scan_unicode(&mut self, out: &mut Vec<u8>, esc_start: usize) -> Result<(), ScanError> {
        let hi = self.read_hex4(esc_start)?;
        let cp = if (0xD800..=0xDBFF).contains(&hi) {
            if self.input.get(self.pos) == Some(&b'\\')
                && self.input.get(self.pos + 1) == Some(&b'u')
            {
                self.pos += 2;
                let lo = self.read_hex4(esc_start)?;
                if !(0xDC00..=0xDFFF).contains(&lo) {
                    return Err(ScanError::IncompleteSurrogate(esc_start));
                }
                0x10000 + ((u32::from(hi - 0xD800)) << 10) + u32::from(lo - 0xDC00)
            } else {
                return Err(ScanError::IncompleteSurrogate(esc_start));
            }
        } else if (0xDC00..=0xDFFF).contains(&hi) {
            return Err(ScanError::IncompleteSurrogate(esc_start));
        } else {
            u32::from(hi)
        };
        let ch = char::from_u32(cp).ok_or(ScanError::IncompleteSurrogate(esc_start))?;
        let mut buf = [0u8; 4];
        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        Ok(())
    }

    fn read_hex4(&mut self, esc_start: usize) -> Result<u16, ScanError> {
        let mut v: u16 = 0;
        for _ in 0..4 {
            let d = match self.input.get(self.pos) {
                Some(&c) => c,
                None => return Err(ScanError::UnexpectedToken(esc_start)),
            };
            let n = match d {
                b'0'..=b'9' => u16::from(d - b'0'),
                b'a'..=b'f' => u16::from(d - b'a' + 10),
                b'A'..=b'F' => u16::from(d - b'A' + 10),
                _ => return Err(ScanError::UnexpectedToken(esc_start)),
            };
            v = (v << 4) | n;
            self.pos += 1;
        }
        Ok(v)
    }

    /// Scans a JSON number starting at `-` or a digit. Enforces the JSON
    /// grammar: no leading zeros, no bare `.`, mandatory exponent digits.
    pub fn scan_number(&mut self) -> Result<NumberSpan<'a>, ScanError> {
        let start = self.pos;
        let mut is_float = false;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(ScanError::UnexpectedToken(start));
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                self.consume_digits();
            }
            _ => return Err(ScanError::UnexpectedToken(start)),
        }
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(ScanError::UnexpectedToken(start));
            }
            self.consume_digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(ScanError::UnexpectedToken(start));
            }
            self.consume_digits();
        }
        Ok(NumberSpan {
            bytes: &self.input[start..self.pos],
            is_float,
        })
    }

    fn consume_digits(&mut self) {
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
    }
}
