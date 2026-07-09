# frozen_string_literal: true

require_relative "test_helper"

# Pins Mitsunari's parse errors to the json gem's, both class and message, so a
# json version bump that reworded a message shows up here rather than silently
# drifting. Expected values are computed from JSON.parse at runtime.
class TestErrors < Minitest::Test
  # Maps a json error class to its Mitsunari counterpart. NestingError must be
  # checked before ParserError since it is a subclass of it.
  CLASS_MAP = {
    "JSON::NestingError" => Mitsunari::NestingError,
    "JSON::ParserError" => Mitsunari::ParserError
  }.freeze

  CASES = {
    "empty input" => ["", {}],
    "blank input" => ["   ", {}],
    "trailing garbage" => ["[1,2] trailing", {}],
    "object missing value" => ['{"a":}', {}],
    "object missing colon" => ['{"a"}', {}],
    "object trailing comma" => ['{"a":1,}', {}],
    "unterminated string" => ['"abc', {}],
    "leading zero" => ["01", {}],
    "leading plus" => ["+1", {}],
    "bare fraction" => [".5", {}],
    "trailing dot" => ["1.", {}],
    "NaN without allow_nan" => ["NaN", {}],
    "Infinity without allow_nan" => ["Infinity", {}],
    "-Infinity without allow_nan" => ["-Infinity", {}],
    "lone surrogate" => ['"\\ud800"', {}],
    "nesting 101" => ["[" * 101, {}]
  }.freeze

  CASES.each do |label, (source, opts)|
    define_method(:"test_#{label.gsub(/\W+/, '_')}") do
      assert_matches_json(source, **opts)
    end
  end

  private

  def assert_matches_json(source, **opts)
    json_error = capture_error { JSON.parse(source, **opts) }
    refute_nil json_error, "expected json gem to reject #{source.inspect}"

    expected_class = CLASS_MAP.fetch(json_error.class.name)
    mit_error = capture_error { Mitsunari.parse(source, **opts) }
    refute_nil mit_error, "expected Mitsunari to reject #{source.inspect}"

    assert_instance_of expected_class, mit_error,
                       "class mismatch for #{source.inspect}"
    assert_equal json_error.message, mit_error.message,
                 "message mismatch for #{source.inspect}"
  end

  def capture_error
    yield
    nil
  rescue StandardError => e
    e
  end
end
