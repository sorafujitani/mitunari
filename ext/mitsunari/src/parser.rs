use magnus::prelude::*;
use magnus::value::ReprValue;
use magnus::{r_hash::ForEach, Error, RHash, RString, Ruby, Symbol, Value};

use crate::errors;
use crate::lexer::{Lexer, ScanError};
use crate::opts::{
    coerce_max_nesting, not_integer_error, range_error, wrong_opts_type, MaxNesting,
};

const MAX_NESTING: usize = 100;

struct Opts {
    // None means unlimited nesting.
    max_nesting: Option<usize>,
    allow_nan: bool,
    symbolize_names: bool,
    freeze: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            max_nesting: Some(MAX_NESTING),
            allow_nan: false,
            symbolize_names: false,
            freeze: false,
        }
    }
}

pub fn parse(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.is_empty() || args.len() > 2 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 1..2)",
                args.len()
            ),
        ));
    }
    let source = RString::try_convert(args[0])?;
    let opts = match args.get(1) {
        None => Opts::default(),
        Some(v) if v.is_nil() => Opts::default(),
        Some(v) => {
            let hash = RHash::from_value(*v).ok_or_else(|| wrong_opts_type(ruby, *v))?;
            read_opts(ruby, hash)?
        }
    };
    // Copy out before allocating any Ruby object: GC compaction may otherwise
    // move or free the source buffer while we hold a borrow into it.
    let bytes = unsafe { source.as_slice() }.to_vec();
    let mut parser = Parser {
        ruby,
        lexer: Lexer::new(&bytes),
        depth: 0,
        opts,
    };
    parser.parse_document()
}

fn read_opts(ruby: &Ruby, hash: RHash) -> Result<Opts, Error> {
    let mut opts = Opts::default();
    hash.foreach(|key: Value, value: Value| {
        // json reads Symbol keys only; String keys are ignored.
        let Some(sym) = Symbol::from_value(key) else {
            return Ok(ForEach::Continue);
        };
        let name: String = sym.funcall("to_s", ())?;
        match name.as_str() {
            "max_nesting" => {
                opts.max_nesting = match coerce_max_nesting(ruby, value) {
                    MaxNesting::Unlimited => None,
                    MaxNesting::Limit(n) => Some(n),
                    // json's parser raises TypeError on a non-numeric max_nesting
                    // and RangeError on one that overflows a C long.
                    MaxNesting::NotNumeric => return Err(not_integer_error(ruby, value)),
                    MaxNesting::OutOfRange(msg) => return Err(range_error(ruby, msg)),
                };
            }
            "allow_nan" => opts.allow_nan = bool::try_convert(value).unwrap_or(false),
            "symbolize_names" => opts.symbolize_names = bool::try_convert(value).unwrap_or(false),
            "freeze" => opts.freeze = bool::try_convert(value).unwrap_or(false),
            _ => {}
        }
        Ok(ForEach::Continue)
    })?;
    Ok(opts)
}

struct Parser<'a> {
    ruby: &'a Ruby,
    lexer: Lexer<'a>,
    depth: usize,
    opts: Opts,
}

impl Parser<'_> {
    fn parse_document(&mut self) -> Result<Value, Error> {
        self.lexer.skip_ws();
        let value = self.parse_value(None)?;
        self.lexer.skip_ws();
        if self.lexer.peek().is_some() {
            return Err(self.unexpected(self.lexer.pos));
        }
        Ok(value)
    }

    // `chain` carries the position json reports for "unexpected token" errors
    // arising at this value: `Some(p)` when nested inside an object (json blames
    // the enclosing object's `{`), `None` at top level or inside an array (json
    // blames the offending token itself).
    fn parse_value(&mut self, chain: Option<usize>) -> Result<Value, Error> {
        self.lexer.skip_ws();
        let err_pos = chain.unwrap_or(self.lexer.pos);
        match self.lexer.peek() {
            Some(b'{') => self.parse_object(chain),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.scan_string(chain),
            Some(b't') => self.parse_lit(b"true", self.ruby.qtrue().as_value(), err_pos),
            Some(b'f') => self.parse_lit(b"false", self.ruby.qfalse().as_value(), err_pos),
            Some(b'n') => self.parse_lit(b"null", self.ruby.qnil().as_value(), err_pos),
            Some(b'N') if self.opts.allow_nan => {
                self.parse_lit(b"NaN", self.float(f64::NAN), err_pos)
            }
            Some(b'I') if self.opts.allow_nan => {
                self.parse_lit(b"Infinity", self.float(f64::INFINITY), err_pos)
            }
            Some(b'-')
                if self.opts.allow_nan && self.lexer.remaining().starts_with(b"-Infinity") =>
            {
                self.parse_lit(b"-Infinity", self.float(f64::NEG_INFINITY), err_pos)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(chain),
            _ => Err(self.unexpected(err_pos)),
        }
    }

    fn parse_object(&mut self, chain: Option<usize>) -> Result<Value, Error> {
        let eff = chain.unwrap_or(self.lexer.pos);
        self.enter()?;
        self.lexer.pos += 1; // '{'
        let hash = self.ruby.hash_new();
        self.lexer.skip_ws();
        if self.lexer.peek() == Some(b'}') {
            self.lexer.pos += 1;
            self.leave();
            return Ok(self.freeze(hash));
        }
        loop {
            self.lexer.skip_ws();
            if self.lexer.peek() != Some(b'"') {
                return Err(self.unexpected(eff));
            }
            let key = self.scan_string_bytes(Some(eff))?;
            let key_val = self.object_key(&key);
            self.lexer.skip_ws();
            if self.lexer.peek() != Some(b':') {
                return Err(self.unexpected(eff));
            }
            self.lexer.pos += 1;
            let val = self.parse_value(Some(eff))?;
            hash.aset(key_val, val)?;
            self.lexer.skip_ws();
            match self.lexer.peek() {
                Some(b',') => self.lexer.pos += 1,
                Some(b'}') => {
                    self.lexer.pos += 1;
                    break;
                }
                _ => return Err(self.unexpected(eff)),
            }
        }
        self.leave();
        Ok(self.freeze(hash))
    }

    fn parse_array(&mut self) -> Result<Value, Error> {
        self.enter()?;
        self.lexer.pos += 1; // '['
        let array = self.ruby.ary_new();
        self.lexer.skip_ws();
        if self.lexer.peek() == Some(b']') {
            self.lexer.pos += 1;
            self.leave();
            return Ok(self.freeze(array));
        }
        loop {
            let val = self.parse_value(None)?;
            array.push(val)?;
            self.lexer.skip_ws();
            match self.lexer.peek() {
                Some(b',') => self.lexer.pos += 1,
                Some(b']') => {
                    self.lexer.pos += 1;
                    break;
                }
                _ => return Err(self.unexpected(self.lexer.pos)),
            }
        }
        self.leave();
        Ok(self.freeze(array))
    }

    fn parse_number(&mut self, chain: Option<usize>) -> Result<Value, Error> {
        let span = self
            .lexer
            .scan_number()
            .map_err(|e| self.scan_err(e, chain))?;
        // The span is ASCII digits, sign, dot, and exponent markers only.
        let text = std::str::from_utf8(span.bytes).expect("number span is ASCII");
        if span.is_float {
            // scan_number guarantees valid float syntax; overflow yields ±inf, not
            // an error, so the parse is infallible.
            let f: f64 = text.parse().expect("scan_number guarantees a valid float");
            Ok(self.float(f))
        } else {
            match text.parse::<i64>() {
                Ok(n) => Ok(self.ruby.integer_from_i64(n).as_value()),
                Err(_) => self.big_integer(span.bytes),
            }
        }
    }

    fn parse_lit(&mut self, lit: &[u8], value: Value, err_pos: usize) -> Result<Value, Error> {
        if self.lexer.remaining().starts_with(lit) {
            self.lexer.pos += lit.len();
            Ok(value)
        } else {
            Err(self.unexpected(err_pos))
        }
    }

    fn scan_string(&mut self, chain: Option<usize>) -> Result<Value, Error> {
        let bytes = self.scan_string_bytes(chain)?;
        Ok(self.new_string(&bytes))
    }

    fn scan_string_bytes(&mut self, chain: Option<usize>) -> Result<Vec<u8>, Error> {
        self.lexer
            .scan_string()
            .map_err(|e| self.scan_err(e, chain))
    }

    fn object_key(&self, bytes: &[u8]) -> Value {
        if self.opts.symbolize_names {
            self.ruby
                .to_symbol(String::from_utf8_lossy(bytes))
                .as_value()
        } else {
            self.new_string(bytes)
        }
    }

    fn new_string(&self, bytes: &[u8]) -> Value {
        // json tags strings UTF-8 without validating the bytes.
        let s = self.ruby.enc_str_new(bytes, self.ruby.utf8_encoding());
        if self.opts.freeze {
            s.freeze();
        }
        s.as_value()
    }

    fn float(&self, f: f64) -> Value {
        self.ruby.float_from_f64(f).as_value()
    }

    fn freeze<T: ReprValue>(&self, value: T) -> Value {
        if self.opts.freeze {
            value.freeze();
        }
        value.as_value()
    }

    // Arbitrary-precision fallback once the value overflows i64.
    fn big_integer(&self, bytes: &[u8]) -> Result<Value, Error> {
        self.ruby.str_from_slice(bytes).funcall("to_i", ())
    }

    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if let Some(max) = self.opts.max_nesting {
            if self.depth > max {
                return Err(errors::nesting_error(
                    self.ruby,
                    format!("nesting of {} is too deep", self.depth),
                ));
            }
        }
        // Guard the native stack when max_nesting is disabled. ruby_stack_check
        // reads the running thread's remaining stack, so it fires on a 1MB Thread
        // too, where a fixed frame cap would let recursive descent SIGILL.
        if unsafe { rb_sys::ruby_stack_check() } != 0 {
            return Err(Error::new(
                self.ruby.exception_sys_stack_error(),
                "stack level too deep",
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn scan_err(&self, err: ScanError, chain: Option<usize>) -> Error {
        match err {
            ScanError::UnexpectedToken(pos) => self.unexpected(chain.unwrap_or(pos)),
            // json reports string-internal surrogate faults at the escape itself,
            // never at the enclosing object, so `chain` does not apply here.
            ScanError::IncompleteSurrogate(pos) => errors::parser_error(
                self.ruby,
                format!("incomplete surrogate pair at '{}'", self.rest(pos)),
            ),
        }
    }

    fn unexpected(&self, pos: usize) -> Error {
        errors::parser_error(
            self.ruby,
            format!("unexpected token at '{}'", self.rest(pos)),
        )
    }

    fn rest(&self, pos: usize) -> String {
        String::from_utf8_lossy(&self.lexer.input[pos..]).into_owned()
    }
}
