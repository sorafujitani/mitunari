# frozen_string_literal: true

# Generate benchmark: JSON.generate vs Mitsunari.generate, per dataset.
# Objects are parsed once up front so only generation is measured.

$LOAD_PATH.unshift File.expand_path("../lib", __dir__)

require "benchmark/ips"
require "json"
require "mitsunari"
require_relative "datasets"

puts "== generate: JSON.generate vs Mitsunari.generate =="

Datasets.all.each do |ds|
  name = ds[:name]
  json = ds[:json]

  unless json
    puts "\n-- #{name}: SKIP (not fetched; run `rake benchmark:fetch`) --"
    next
  end

  obj = JSON.parse(json)
  puts "\n-- #{name} (#{JSON.generate(obj).bytesize} bytes) --"
  Benchmark.ips do |x|
    x.report("JSON.generate")      { JSON.generate(obj) }
    x.report("Mitsunari.generate") { Mitsunari.generate(obj) }
    x.compare!
  end
end
