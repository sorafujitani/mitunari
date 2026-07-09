# frozen_string_literal: true

# Dataset registry shared by parse.rb and generate.rb.
#
# Each entry is { name:, json: } where json is the raw JSON string, or nil when
# the dataset is a large file that has not been fetched yet (see rake
# benchmark:fetch). File-backed small/medium datasets are committed; the
# string-heavy / number-heavy synthetic sets are generated in-process.

require "json"

module Datasets
  DATA_DIR = File.expand_path("data", __dir__)

  # Large datasets from nativejson-benchmark; fetched on demand, git-ignored.
  LARGE = %w[twitter canada citm_catalog].freeze

  module_function

  def all
    file_sets + synthetic_sets + large_sets
  end

  def file_sets
    %w[small medium].map do |name|
      path = File.join(DATA_DIR, "#{name}.json")
      { name: name, json: File.exist?(path) ? File.read(path) : nil }
    end
  end

  def large_sets
    LARGE.map do |name|
      path = File.join(DATA_DIR, "#{name}.json")
      { name: name, json: File.exist?(path) ? File.read(path) : nil }
    end
  end

  # Deterministic synthetic sets so runs are comparable. string-heavy stresses
  # escape/UTF-8 handling; number-heavy stresses integer/float conversion.
  def synthetic_sets
    [
      { name: "string-heavy", json: JSON.generate(string_heavy) },
      { name: "number-heavy", json: JSON.generate(number_heavy) }
    ]
  end

  def string_heavy
    r = Random.new(7)
    words = %w[café 日本語 quote\" back\\slash tab\there newline emoji😀 plain path/slash]
    Array.new(400) do
      Array.new(r.rand(3..6)) { words.sample(random: r) }.join(" ")
    end
  end

  def number_heavy
    r = Random.new(11)
    Array.new(1500) do
      r.rand(2).zero? ? r.rand(-1_000_000..1_000_000) : (r.rand * 1e6 - 5e5).round(6)
    end
  end
end
