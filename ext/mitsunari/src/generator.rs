use std::fmt::Write as _;

use magnus::{
    prelude::*, r_hash::ForEach, Error, Float, Integer, RArray, RHash, RString, Ruby, Symbol, Value,
};

use crate::errors::{generator_error, nesting_error};

struct Opts {
    indent: String,
    space: String,
    space_before: String,
    object_nl: String,
    array_nl: String,
    // None means unlimited nesting.
    max_nesting: Option<usize>,
    allow_nan: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            indent: String::new(),
            space: String::new(),
            space_before: String::new(),
            object_nl: String::new(),
            array_nl: String::new(),
            max_nesting: Some(100),
            allow_nan: false,
        }
    }
}

pub fn generate(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.is_empty() || args.len() > 2 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 1..2)",
                args.len()
            ),
        ));
    }
    let obj = args[0];

    let opts = match args.get(1) {
        None => Opts::default(),
        Some(v) if v.is_nil() => Opts::default(),
        Some(v) => {
            let hash =
                RHash::from_value(*v).ok_or_else(|| crate::opts::wrong_opts_type(ruby, *v))?;
            read_opts(ruby, hash)?
        }
    };

    let mut out = String::new();
    gen_value(ruby, &mut out, obj, &opts, 0)?;
    Ok(ruby.str_new(&out).as_value())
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
            "indent" => opts.indent = string_opt(ruby, value)?,
            "space" => opts.space = string_opt(ruby, value)?,
            "space_before" => opts.space_before = string_opt(ruby, value)?,
            "object_nl" => opts.object_nl = string_opt(ruby, value)?,
            "array_nl" => opts.array_nl = string_opt(ruby, value)?,
            "max_nesting" => {
                opts.max_nesting = match crate::opts::coerce_max_nesting(ruby, value) {
                    crate::opts::MaxNesting::Unlimited => None,
                    crate::opts::MaxNesting::Limit(n) => Some(n),
                    // json's generator ignores a non-numeric or out-of-range
                    // max_nesting; keeping the default avoids silently disabling it.
                    crate::opts::MaxNesting::NotNumeric
                    | crate::opts::MaxNesting::OutOfRange(_) => opts.max_nesting,
                };
            }
            "allow_nan" => opts.allow_nan = bool::try_convert(value).unwrap_or(false),
            _ => {}
        }
        Ok(ForEach::Continue)
    })?;
    Ok(opts)
}

// json's string options require a real String; a to_str object or other type is
// a TypeError rather than being coerced.
fn string_opt(ruby: &Ruby, value: Value) -> Result<String, Error> {
    if RString::from_value(value).is_none() {
        return Err(crate::opts::wrong_string_type(ruby, value));
    }
    Ok(String::try_convert(value).unwrap_or_default())
}

fn gen_value(
    ruby: &Ruby,
    out: &mut String,
    val: Value,
    opts: &Opts,
    depth: usize,
) -> Result<(), Error> {
    if val.is_nil() {
        out.push_str("null");
        return Ok(());
    }
    if val.equal(ruby.qtrue()).unwrap_or(false) {
        out.push_str("true");
        return Ok(());
    }
    if val.equal(ruby.qfalse()).unwrap_or(false) {
        out.push_str("false");
        return Ok(());
    }
    if let Some(int) = Integer::from_value(val) {
        return gen_integer(out, val, int);
    }
    if let Some(float) = Float::from_value(val) {
        return gen_float(ruby, out, val, float, opts);
    }
    if let Some(s) = RString::from_value(val) {
        let utf8 = ruby_string_to_utf8(ruby, s)?;
        write_json_string(out, &utf8);
        return Ok(());
    }
    if let Some(sym) = Symbol::from_value(val) {
        let s: String = sym.funcall("to_s", ())?;
        write_json_string(out, &s);
        return Ok(());
    }
    if let Some(arr) = RArray::from_value(val) {
        return gen_array(ruby, out, arr, opts, depth);
    }
    if let Some(hash) = RHash::from_value(val) {
        return gen_object(ruby, out, hash, opts, depth);
    }
    // Mirror json gem: honor a custom #to_json and splice its output verbatim.
    if val.respond_to("to_json", false)? {
        let json: String = val.funcall("to_json", ())?;
        out.push_str(&json);
        return Ok(());
    }
    let s: String = val.funcall("to_s", ())?;
    write_json_string(out, &s);
    Ok(())
}

fn gen_integer(out: &mut String, val: Value, int: Integer) -> Result<(), Error> {
    match int.to_i64() {
        Ok(n) => {
            let _ = write!(out, "{n}");
            Ok(())
        }
        // Bignum outside i64: defer to Ruby's decimal rendering.
        Err(_) => {
            let s: String = val.funcall("to_s", ())?;
            out.push_str(&s);
            Ok(())
        }
    }
}

fn gen_float(
    ruby: &Ruby,
    out: &mut String,
    val: Value,
    float: Float,
    opts: &Opts,
) -> Result<(), Error> {
    let f = float.to_f64();
    if f.is_finite() {
        // Ruby's Float#to_s already yields shortest round-trip form.
        let s: String = val.funcall("to_s", ())?;
        out.push_str(&s);
        return Ok(());
    }
    let token = if f.is_nan() {
        "NaN"
    } else if f > 0.0 {
        "Infinity"
    } else {
        "-Infinity"
    };
    if opts.allow_nan {
        out.push_str(token);
        Ok(())
    } else {
        Err(generator_error(
            ruby,
            format!("{token} not allowed in JSON"),
        ))
    }
}

fn gen_array(
    ruby: &Ruby,
    out: &mut String,
    arr: RArray,
    opts: &Opts,
    depth: usize,
) -> Result<(), Error> {
    let level = check_nesting(ruby, opts, depth)?;
    if arr.is_empty() {
        out.push_str("[]");
        return Ok(());
    }
    let child_indent = opts.indent.repeat(level);
    out.push('[');
    out.push_str(&opts.array_nl);
    for i in 0..arr.len() {
        if i > 0 {
            out.push(',');
            out.push_str(&opts.array_nl);
        }
        out.push_str(&child_indent);
        let elem: Value = arr.entry(i as isize)?;
        gen_value(ruby, out, elem, opts, level)?;
    }
    // json emits the closing newline + indent only when array_nl is non-empty;
    // element-prefix indent above stays unconditional (json's asymmetric spec).
    if !opts.array_nl.is_empty() {
        out.push_str(&opts.array_nl);
        out.push_str(&opts.indent.repeat(depth));
    }
    out.push(']');
    Ok(())
}

fn gen_object(
    ruby: &Ruby,
    out: &mut String,
    hash: RHash,
    opts: &Opts,
    depth: usize,
) -> Result<(), Error> {
    let level = check_nesting(ruby, opts, depth)?;
    if hash.is_empty() {
        out.push_str("{}");
        return Ok(());
    }
    let child_indent = opts.indent.repeat(level);
    out.push('{');
    out.push_str(&opts.object_nl);
    let mut idx = 0usize;
    hash.foreach(|key: Value, value: Value| {
        if idx > 0 {
            out.push(',');
            out.push_str(&opts.object_nl);
        }
        out.push_str(&child_indent);
        let key_str = key_to_string(ruby, key)?;
        write_json_string(out, &key_str);
        out.push_str(&opts.space_before);
        out.push(':');
        out.push_str(&opts.space);
        gen_value(ruby, out, value, opts, level)?;
        idx += 1;
        Ok(ForEach::Continue)
    })?;
    if !opts.object_nl.is_empty() {
        out.push_str(&opts.object_nl);
        out.push_str(&opts.indent.repeat(depth));
    }
    out.push('}');
    Ok(())
}

fn check_nesting(ruby: &Ruby, opts: &Opts, depth: usize) -> Result<usize, Error> {
    let level = depth + 1;
    // Guard native stack exhaustion even when max_nesting is disabled. A fixed
    // frame cap assumes the main thread's 8MB stack; ruby_stack_check reads the
    // running thread's actual remaining stack, so it fires on a 1MB Thread too
    // instead of letting the C stack overflow and crash the VM (SIGILL).
    if unsafe { rb_sys::ruby_stack_check() } != 0 {
        return Err(Error::new(
            ruby.exception_sys_stack_error(),
            "stack level too deep",
        ));
    }
    if let Some(max) = opts.max_nesting {
        if level > max {
            return Err(nesting_error(ruby, format!("nesting of {max} is too deep")));
        }
    }
    Ok(level)
}

fn key_to_string(ruby: &Ruby, key: Value) -> Result<String, Error> {
    if let Some(s) = RString::from_value(key) {
        ruby_string_to_utf8(ruby, s)
    } else {
        Ok(key.funcall("to_s", ())?)
    }
}

fn ruby_string_to_utf8(ruby: &Ruby, s: RString) -> Result<String, Error> {
    if let Some(valid) = utf8_fast_path(s) {
        return Ok(valid);
    }
    // Non-UTF-8 encoding: let Ruby transcode, surfacing its error as GeneratorError.
    let encoded: RString = s
        .funcall("encode", ("UTF-8",))
        .map_err(|e| generator_error(ruby, e.to_string()))?;
    // SAFETY: `encoded` is freshly transcoded and unaliased; its bytes are copied
    // out before this function returns, so no later Ruby call can invalidate them.
    let encoded_bytes = unsafe { encoded.as_slice() };
    std::str::from_utf8(encoded_bytes)
        .map(str::to_owned)
        .map_err(|_| generator_error(ruby, "source sequence is illegal/malformed utf-8"))
}

// Confines the unsafe byte borrow to a scope with no Ruby calls, so it cannot be
// reused across a `funcall` that might move or free the string buffer.
fn utf8_fast_path(s: RString) -> Option<String> {
    // SAFETY: the borrow ends when this function returns; no Ruby call runs while held.
    let bytes = unsafe { s.as_slice() };
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

fn write_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
