use magnus::{function, prelude::*, Error, Ruby};

mod errors;
mod generator;
mod lexer;
mod opts;
mod parser;

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("Mitsunari")?;
    errors::init(ruby, module)?;
    module.define_singleton_method("parse", function!(parser::parse, -1))?;
    module.define_singleton_method("generate", function!(generator::generate, -1))?;
    Ok(())
}
