use magnus::{prelude::*, Error, Float, Integer, Ruby, Value};

pub enum MaxNesting {
    Unlimited,
    Limit(usize),
    NotNumeric,
    // json rejects the value with a RangeError carrying this message.
    OutOfRange(String),
}

// Mirrors json 2.9.1's max_nesting coercion. nil, false, and 0 disable the limit.
// Negative values enforce immediately (mapped to a 0 threshold, so depth 1 is
// already too deep) rather than silently becoming unlimited. Finite floats
// truncate toward zero, matching json's parser. Values that cannot become a C
// long (NaN, ±Infinity, bignum of either sign) are out of range, so no input
// silently disables the limit. Non-numeric values are reported so each entry
// point can match json (parse raises TypeError, generate ignores them).
pub fn coerce_max_nesting(ruby: &Ruby, value: Value) -> MaxNesting {
    if value.is_nil() || value.equal(ruby.qfalse()).unwrap_or(false) {
        return MaxNesting::Unlimited;
    }
    if let Some(int) = Integer::from_value(value) {
        return match int.to_i64() {
            Ok(n) => from_i64(n),
            Err(_) => MaxNesting::OutOfRange("bignum too big to convert into 'long'".to_owned()),
        };
    }
    if let Some(float) = Float::from_value(value) {
        let f = float.to_f64();
        if !f.is_finite() {
            let token = if f.is_nan() {
                "NaN"
            } else if f > 0.0 {
                "Inf"
            } else {
                "-Inf"
            };
            return MaxNesting::OutOfRange(format!("float {token} out of range of integer"));
        }
        return from_i64(f as i64);
    }
    MaxNesting::NotNumeric
}

fn from_i64(n: i64) -> MaxNesting {
    if n == 0 {
        MaxNesting::Unlimited
    } else if n < 0 {
        MaxNesting::Limit(0)
    } else {
        MaxNesting::Limit(n as usize)
    }
}

pub fn not_integer_error(ruby: &Ruby, value: Value) -> Error {
    Error::new(
        ruby.exception_type_error(),
        format!(
            "no implicit conversion of {} into Integer",
            value_label(ruby, value)
        ),
    )
}

pub fn range_error(ruby: &Ruby, msg: String) -> Error {
    Error::new(ruby.exception_range_error(), msg)
}

pub fn wrong_opts_type(ruby: &Ruby, value: Value) -> Error {
    Error::new(
        ruby.exception_type_error(),
        format!("wrong argument type {} (expected Hash)", class_name(value)),
    )
}

pub fn wrong_string_type(ruby: &Ruby, value: Value) -> Error {
    Error::new(
        ruby.exception_type_error(),
        format!(
            "wrong argument type {} (expected String)",
            class_name(value)
        ),
    )
}

// Ruby names true/false/nil by their literal in coercion errors, everything else
// by class. Only `true` can reach here; nil and false are unlimited limits.
fn value_label(ruby: &Ruby, value: Value) -> String {
    if value.equal(ruby.qtrue()).unwrap_or(false) {
        "true".to_owned()
    } else {
        class_name(value)
    }
}

fn class_name(value: Value) -> String {
    value
        .class()
        .funcall("name", ())
        .unwrap_or_else(|_: Error| "Object".to_owned())
}
