use magnus::{prelude::*, value::Lazy, Error, ExceptionClass, RModule, Ruby};

pub fn init(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let base = module.define_error("Error", ruby.exception_standard_error())?;
    let parser_error = module.define_error("ParserError", base)?;
    module.define_error("NestingError", parser_error)?;
    module.define_error("GeneratorError", base)?;
    Ok(())
}

static PARSER_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| lookup(ruby, "ParserError"));
static NESTING_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| lookup(ruby, "NestingError"));
static GENERATOR_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| lookup(ruby, "GeneratorError"));

fn lookup(ruby: &Ruby, name: &str) -> ExceptionClass {
    ruby.define_module("Mitsunari")
        .expect("Mitsunari module")
        .const_get(name)
        .expect("error class defined in init")
}

pub fn parser_error(ruby: &Ruby, msg: impl Into<String>) -> Error {
    Error::new(ruby.get_inner(&PARSER_ERROR), msg.into())
}

pub fn nesting_error(ruby: &Ruby, msg: impl Into<String>) -> Error {
    Error::new(ruby.get_inner(&NESTING_ERROR), msg.into())
}

pub fn generator_error(ruby: &Ruby, msg: impl Into<String>) -> Error {
    Error::new(ruby.get_inner(&GENERATOR_ERROR), msg.into())
}
