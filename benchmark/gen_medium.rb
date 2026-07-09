# frozen_string_literal: true

# Generates benchmark/data/medium.json: a ~10KB mix of a top-level list and
# nested objects resembling a paginated API response. Deterministic (seeded) so
# the committed file is stable across regenerations.

require "json"

srand(42)

FIRST = %w[Ada Alan Grace Linus Edsger Barbara Donald Ken Dennis Margaret].freeze
LAST  = %w[Lovelace Turing Hopper Torvalds Dijkstra Liskov Knuth Thompson Ritchie Hamilton].freeze
CITY  = %w[Tokyo London Berlin Austin Kyoto Oslo Lisbon Toronto Seoul Nairobi].freeze
TAGS  = %w[ruby rust json parser benchmark systems web infra data async].freeze

def user(i)
  {
    "id" => 1000 + i,
    "name" => "#{FIRST.sample} #{LAST.sample}",
    "email" => "user#{i}@example.com",
    "active" => [true, false].sample,
    "score" => (rand * 100).round(2),
    "address" => {
      "city" => CITY.sample,
      "zip" => format("%05d", rand(100_000)),
      "geo" => { "lat" => (rand * 180 - 90).round(4), "lng" => (rand * 360 - 180).round(4) }
    },
    "tags" => TAGS.sample(rand(1..4)),
    "history" => Array.new(rand(1..3)) do |j|
      { "event" => %w[login logout purchase view].sample, "at" => "2024-0#{j + 1}-15T09:30:00Z" }
    end
  }
end

count = 18
doc = {
  "page" => 1,
  "per_page" => count,
  "total" => count,
  "generated_at" => "2024-01-15T00:00:00Z",
  "users" => Array.new(count) { |i| user(i) }
}

out = File.expand_path("data/medium.json", __dir__)
File.write(out, "#{JSON.pretty_generate(doc)}\n")
puts "wrote #{out} (#{File.size(out)} bytes)"
