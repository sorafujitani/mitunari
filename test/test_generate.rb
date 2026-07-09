# frozen_string_literal: true

require "test_helper"

class TestGenerate < Minitest::Test
  def test_scalars
    assert_equal "null", Mitsunari.generate(nil)
    assert_equal "true", Mitsunari.generate(true)
    assert_equal "false", Mitsunari.generate(false)
    assert_equal "42", Mitsunari.generate(42)
    assert_equal "-7", Mitsunari.generate(-7)
    assert_equal "1.0", Mitsunari.generate(1.0)
    assert_equal "-0.0", Mitsunari.generate(-0.0)
    assert_equal "3.14", Mitsunari.generate(3.14)
  end

  def test_bignum
    big = 10**40
    assert_equal big.to_s, Mitsunari.generate(big)
  end

  def test_string_basic
    assert_equal "\"foo\"", Mitsunari.generate("foo")
    assert_equal "\"\"", Mitsunari.generate("")
  end

  def test_string_escaping
    assert_equal "\"a\\\"b\"", Mitsunari.generate("a\"b")
    assert_equal "\"a\\\\b\"", Mitsunari.generate("a\\b")
    assert_equal "\"\\b\\f\\n\\r\\t\"", Mitsunari.generate("\b\f\n\r\t")
    assert_equal "\"\\u0000\\u001f\"", Mitsunari.generate("\x00\x1f")
  end

  def test_string_passthrough
    # slash and non-ASCII are not escaped
    assert_equal "\"a/b\"", Mitsunari.generate("a/b")
    assert_equal "\"あ\"", Mitsunari.generate("あ")
  end

  def test_symbol
    assert_equal "\"sym\"", Mitsunari.generate(:sym)
  end

  def test_generic_object
    obj = Object.new
    def obj.to_s = "custom"
    assert_equal "\"custom\"", Mitsunari.generate(obj)
  end

  def test_array
    assert_equal "[]", Mitsunari.generate([])
    assert_equal "[1,2,3]", Mitsunari.generate([1, 2, 3])
    assert_equal "[[1],[2]]", Mitsunari.generate([[1], [2]])
  end

  def test_hash
    assert_equal "{}", Mitsunari.generate({})
    assert_equal "{\"a\":1,\"b\":2}", Mitsunari.generate({ "a" => 1, "b" => 2 })
  end

  def test_hash_key_coercion
    assert_equal "{\"a\":1}", Mitsunari.generate({ a: 1 })
    assert_equal "{\"1\":2}", Mitsunari.generate({ 1 => 2 })
  end

  def test_whitespace_opts
    result = Mitsunari.generate({ "a" => 1 }, space: " ", space_before: " ")
    assert_equal "{\"a\" : 1}", result
    result = Mitsunari.generate([1, 2], array_nl: "\n", indent: "  ")
    assert_equal "[\n  1,\n  2\n]", result
  end

  def test_allow_nan
    assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate(Float::NAN) }
    assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate(Float::INFINITY) }
    assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate(-Float::INFINITY) }

    assert_equal "NaN", Mitsunari.generate(Float::NAN, allow_nan: true)
    assert_equal "Infinity", Mitsunari.generate(Float::INFINITY, allow_nan: true)
    assert_equal "-Infinity", Mitsunari.generate(-Float::INFINITY, allow_nan: true)
  end

  def test_nan_message
    err = assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate(Float::NAN) }
    assert_equal "NaN not allowed in JSON", err.message
    err = assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate(Float::INFINITY) }
    assert_equal "Infinity not allowed in JSON", err.message
  end

  def test_max_nesting
    nested = []
    a = nested
    99.times { a = [a] }
    assert Mitsunari.generate(a) # depth 100 is fine

    b = []
    100.times { b = [b] }
    err = assert_raises(Mitsunari::NestingError) { Mitsunari.generate(b) }
    assert_equal "nesting of 100 is too deep", err.message
  end

  def test_max_nesting_unlimited
    b = []
    150.times { b = [b] }
    assert Mitsunari.generate(b, max_nesting: false)
    assert Mitsunari.generate(b, max_nesting: nil)
  end

  def test_max_nesting_custom
    assert_raises(Mitsunari::NestingError) do
      Mitsunari.generate([[[1]]], max_nesting: 2)
    end
  end

  def test_native_recursion_cap_main_thread
    op = "a = 1; 100_000.times { a = [a] }; Mitsunari.generate(a, max_nesting: false)"
    assert_stack_error_no_crash(op, threaded: false)
  end

  # A 1MB-stack Thread overflows far sooner than the main thread's 8MB; the guard
  # must fire there too rather than SIGILL.
  def test_native_recursion_cap_small_stack_thread
    op = "a = 1; 10_000.times { a = [a] }; Mitsunari.generate(a, max_nesting: false)"
    assert_stack_error_no_crash(op, threaded: true)
  end

  def test_indent_and_nl_combinations_match_json
    values = [[1, [2, 3]], { "a" => 1, "b" => { "c" => 2 } }, [1, { "x" => [2] }]]
    opt_sets = [
      { indent: ".." },                        # indent only, no newlines
      { array_nl: "\n", object_nl: "\n" },     # newlines only, no indent
      { indent: "  ", array_nl: "\n", object_nl: "\n" }, # both
      { space: " ", space_before: " " }
    ]
    values.each do |v|
      opt_sets.each do |opts|
        assert_equal JSON.generate(v, **opts), Mitsunari.generate(v, **opts),
                     "mismatch for #{v.inspect} #{opts.inspect}"
      end
    end
  end

  def test_max_nesting_coercion_matches_json
    deep = [[[1]]]
    [-1, 0, 1, 2, 3, nil, false].each do |mn|
      expected = capture { JSON.generate(deep, max_nesting: mn) }
      actual = capture { Mitsunari.generate(deep, max_nesting: mn) }
      assert_equal expected, actual, "mismatch for max_nesting: #{mn.inspect}"
    end
  end

  def test_negative_max_nesting_enforces_not_unlimited
    err = assert_raises(Mitsunari::NestingError) { Mitsunari.generate([[[1]]], max_nesting: -1) }
    assert_equal "nesting of 0 is too deep", err.message
  end

  def test_non_numeric_max_nesting_ignored
    # json's generator ignores a non-numeric max_nesting (keeps the default 100).
    assert_equal "[[[1]]]", Mitsunari.generate([[[1]]], max_nesting: "abc")
  end

  def test_non_hash_opts_raises_type_error
    err = assert_raises(TypeError) { Mitsunari.generate([1], 42) }
    assert_equal "wrong argument type Integer (expected Hash)", err.message
    assert_equal "[1]", Mitsunari.generate([1], nil)
  end

  def test_string_option_keys_ignored
    # json reads Symbol keys only; a String "max_nesting" key is ignored.
    assert_equal "[[[1]]]", Mitsunari.generate([[[1]]], { "max_nesting" => 1 })
  end

  def test_non_string_option_raises_type_error
    err = assert_raises(TypeError) { Mitsunari.generate({ "a" => 1 }, space: 1) }
    assert_equal "wrong argument type Integer (expected String)", err.message

    to_str = Object.new
    def to_str.to_str = "X"
    err = assert_raises(TypeError) { Mitsunari.generate({ "a" => 1 }, indent: to_str) }
    assert_equal "wrong argument type Object (expected String)", err.message
  end

  def test_wrong_arity_raises_argument_error
    err = assert_raises(ArgumentError) { Mitsunari.generate }
    assert_equal "wrong number of arguments (given 0, expected 1..2)", err.message
    err = assert_raises(ArgumentError) { Mitsunari.generate([1], {}, 99) }
    assert_equal "wrong number of arguments (given 3, expected 1..2)", err.message
  end

  # An out-of-range max_nesting must not silently disable the limit; the default
  # (100) still applies, unlike a value that reads as unlimited.
  def test_out_of_range_max_nesting_keeps_default
    assert_equal "[[[1]]]", Mitsunari.generate([[[1]]], max_nesting: -(10**30))
    deep = (1..101).reduce([]) { |acc, _| [acc] }
    assert_raises(Mitsunari::NestingError) { Mitsunari.generate(deep, max_nesting: Float::NAN) }
  end

  def test_to_json_dispatch
    widget = Object.new
    def widget.to_json(*) = '{"widget":true}'
    assert_equal '{"widget":true}', Mitsunari.generate(widget)
    assert_equal JSON.generate(widget), Mitsunari.generate(widget)
  end

  def test_generic_object_without_custom_to_json
    # json is required, so Object#to_json exists and equals to_s JSON-stringified;
    # that matches the pre-to_json fallback, so generic objects keep their behavior.
    obj = Object.new
    def obj.to_s = "custom"
    assert_equal "\"custom\"", Mitsunari.generate(obj)
    assert_equal JSON.generate(obj), Mitsunari.generate(obj)

    point = Struct.new(:x, :y).new(1, 2)
    assert_equal JSON.generate(point), Mitsunari.generate(point)
  end

  def test_invalid_utf8
    assert_raises(Mitsunari::GeneratorError) { Mitsunari.generate("\xff".b) }
  end

  def test_matches_json_generate
    cases = [
      nil, true, false, 42, -7, 1.5, "foo", :sym,
      [1, 2, 3], { "a" => 1, "b" => [2, 3] },
      { "nested" => { "x" => [true, nil, "s"] } },
      "unicode あ and slash /",
      [],
      {},
    ]
    cases.each do |obj|
      assert_equal JSON.generate(obj), Mitsunari.generate(obj), "mismatch for #{obj.inspect}"
    end
  end

  def test_matches_pretty_generate
    cases = [
      { "a" => 1, "b" => [2, 3] },
      { "nested" => { "x" => [true, nil, "s"] }, "arr" => [1, 2] },
      [1, [2, [3]]],
      {},
      [],
      { "empty_hash" => {}, "empty_arr" => [] },
    ]
    cases.each do |obj|
      assert_equal JSON.pretty_generate(obj), Mitsunari.pretty_generate(obj), "mismatch for #{obj.inspect}"
    end
  end

  private

  # Normalizes a call to its result or, on error, the message alone. Error classes
  # live in different namespaces (JSON:: vs Mitsunari::), so only messages compare.
  def capture
    yield.inspect
  rescue StandardError => e
    "error: #{e.message}"
  end
end
