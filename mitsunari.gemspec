# frozen_string_literal: true

require_relative "lib/mitsunari/version"

Gem::Specification.new do |spec|
  spec.name = "mitsunari"
  spec.version = Mitsunari::VERSION
  spec.authors = ["fujitani sora"]
  spec.email = ["fujitanisora0414@gmail.com"]

  spec.summary = "JSON parser and generator written in Rust, compatible with Ruby's json gem"
  spec.description = "A JSON parsing and generating library implemented as a Rust extension, " \
                     "aiming for behavioral compatibility with Ruby's bundled json gem."
  spec.homepage = "https://github.com/sorafujitani/mitsunari"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 3.1"

  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = spec.homepage

  spec.files = Dir[
    "lib/**/*.rb",
    "ext/**/*.{rs,rb,toml}",
    "Cargo.toml",
    "Cargo.lock",
    "LICENSE",
    "README.md"
  ]
  spec.require_paths = ["lib"]
  spec.extensions = ["ext/mitsunari/extconf.rb"]

  spec.add_dependency "rb_sys", "~> 0.9"
end
