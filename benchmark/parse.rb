# frozen_string_literal: true

# Parse benchmark: JSON.parse vs Mitsunari.parse, per dataset.
# Run via `rake benchmark` (compiles first) or directly with the built extension.

$LOAD_PATH.unshift File.expand_path("../lib", __dir__)

require "benchmark/ips"
require "json"
require "mitsunari"
require_relative "datasets"

puts "== parse: JSON.parse vs Mitsunari.parse =="

Datasets.all.each do |ds|
  name = ds[:name]
  json = ds[:json]

  unless json
    puts "\n-- #{name}: SKIP (not fetched; run `rake benchmark:fetch`) --"
    next
  end

  puts "\n-- #{name} (#{json.bytesize} bytes) --"
  Benchmark.ips do |x|
    x.report("JSON.parse")      { JSON.parse(json) }
    x.report("Mitsunari.parse") { Mitsunari.parse(json) }
    x.compare!
  end
end
