# frozen_string_literal: true

require_relative "test_helper"

class TestParse < Minitest::Test
  FIXTURE_DIR = File.expand_path("fixtures", __dir__)

  def test_scalars
    assert_equal 1, Mitsunari.parse("1")
    assert_equal(-42, Mitsunari.parse("-42"))
    assert_equal 0, Mitsunari.parse("0")
    assert_in_delta 3.14, Mitsunari.parse("3.14")
    assert_equal true, Mitsunari.parse("true")
    assert_equal false, Mitsunari.parse("false")
    assert_nil Mitsunari.parse("null")
    assert_equal "hello", Mitsunari.parse('"hello"')
  end

  def test_leading_and_trailing_whitespace
    assert_equal [1, 2], Mitsunari.parse("  \n\t [1, 2] \r\n ")
  end

  def test_arrays_and_objects
    assert_equal [], Mitsunari.parse("[]")
    assert_equal({}, Mitsunari.parse("{}"))
    assert_equal [1, [2, 3], {}], Mitsunari.parse("[1,[2,3],{}]")
    assert_equal({ "a" => 1, "b" => [true, false, nil] },
                 Mitsunari.parse('{"a":1,"b":[true,false,null]}'))
  end

  def test_string_escapes
    assert_equal "\"\\/\b\f\n\r\t", Mitsunari.parse('"\\"\\\\\\/\\b\\f\\n\\r\\t"')
    assert_equal "A", Mitsunari.parse('"\\u0041"')
    assert_equal "é", Mitsunari.parse('"\\u00e9"')
  end

  def test_surrogate_pair
    assert_equal "😀", Mitsunari.parse('"\\ud83d\\ude00"')
  end

  def test_lone_surrogate_is_error
    assert_raises(Mitsunari::ParserError) { Mitsunari.parse('"\\ud800"') }
  end

  def test_utf8_multibyte_passthrough
    assert_equal "café — 日本語 😀", Mitsunari.parse('"café — 日本語 😀"')
  end

  def test_invalid_utf8_bytes_pass_through
    result = Mitsunari.parse("\"\xff\"".dup)
    assert_equal "UTF-8", result.encoding.to_s
    refute result.valid_encoding?
    assert_equal [0xff], result.bytes
  end

  def test_integer_i64_fast_path
    assert_equal 9_223_372_036_854_775_807, Mitsunari.parse("9223372036854775807")
    assert_equal(-9_223_372_036_854_775_808, Mitsunari.parse("-9223372036854775808"))
  end

  def test_bignum_roundtrip
    big = "123456789012345678901234567890"
    parsed = Mitsunari.parse(big)
    assert_kind_of Integer, parsed
    assert_equal big.to_i, parsed
    assert_equal big, parsed.to_s
  end

  def test_float_edges
    assert_in_delta 0.5, Mitsunari.parse("0.5")
    assert_in_delta 1.0e-12, Mitsunari.parse("1e-12")
    assert_equal Float::INFINITY, Mitsunari.parse("1e400")
    assert_equal 0.0, Mitsunari.parse("-0.0")
  end

  def test_duplicate_keys_last_wins
    assert_equal({ "a" => 2 }, Mitsunari.parse('{"a":1,"a":2}'))
  end

  def test_invalid_numbers_are_errors
    ["01", "+1", ".5", "1.", "1.e3", "-", "1e", "00"].each do |src|
      assert_raises(Mitsunari::ParserError, "expected #{src.inspect} to fail") do
        Mitsunari.parse(src)
      end
    end
  end

  def test_nan_and_infinity_are_errors
    ["NaN", "Infinity", "-Infinity", "[NaN]"].each do |src|
      assert_raises(Mitsunari::ParserError) { Mitsunari.parse(src) }
    end
  end

  def test_structural_errors
    ["", "   ", "[1,2] trailing", "[1,", "{\"a\"}", "{\"a\":1,}", "[1 2]"].each do |src|
      assert_raises(Mitsunari::ParserError) { Mitsunari.parse(src) }
    end
  end

  def test_nesting_limit
    deep100 = "#{"[" * 100}#{"]" * 100}"
    assert_kind_of Array, Mitsunari.parse(deep100)

    deep101 = "[" * 101
    error = assert_raises(Mitsunari::NestingError) { Mitsunari.parse(deep101) }
    assert_equal "nesting of 101 is too deep", error.message
  end

  def test_accepts_to_str_object
    convertible = Object.new
    def convertible.to_str = "[1, 2, 3]"
    assert_equal [1, 2, 3], Mitsunari.parse(convertible)
  end

  def test_matches_json_gem
    docs = [
      "1",
      "-42",
      "3.14",
      "true",
      "false",
      '"a string with \\u00e9 and \\ud83d\\ude00"',
      "[1, 2, 3, [4, [5]]]",
      '{"nested":{"a":[1,2,{"b":true}]},"list":[null,false,"x"]}',
      "123456789012345678901234567890",
      "1e400"
    ]
    docs.each do |doc|
      assert_equal JSON.parse(doc), Mitsunari.parse(doc), "mismatch on #{doc.inspect}"
    end
  end

  def test_fixture_pass_files_match_json_gem
    Dir[File.join(FIXTURE_DIR, "pass*.json")].sort.each do |path|
      source = File.read(path)
      assert_equal JSON.parse(source), Mitsunari.parse(source), "mismatch on #{path}"
    end
  end

  def test_fixture_fail_files_raise
    Dir[File.join(FIXTURE_DIR, "fail*.json")].sort.each do |path|
      source = File.read(path)
      assert_raises(Mitsunari::ParserError, "expected #{path} to fail") do
        Mitsunari.parse(source)
      end
    end
  end

  # json 2.9.1 drops the backslash of an unknown escape and keeps the next byte.
  def test_unknown_escapes_pass_through
    ['"\\x"', '"\\a"', '"\\0"', '"a\\qb"', '"\\\'"'].each do |doc|
      assert_equal JSON.parse(doc), Mitsunari.parse(doc), "mismatch on #{doc.inspect}"
    end
  end

  def test_max_nesting_custom_limit
    ok = "#{"[" * 5}#{"]" * 5}"
    assert_kind_of Array, Mitsunari.parse(ok, max_nesting: 5)

    error = assert_raises(Mitsunari::NestingError) do
      Mitsunari.parse("#{"[" * 6}#{"]" * 6}", max_nesting: 5)
    end
    assert_equal "nesting of 6 is too deep", error.message
  end

  def test_max_nesting_unlimited
    deep = "#{"[" * 500}#{"]" * 500}"
    [false, nil, 0].each do |val|
      assert_kind_of Array, Mitsunari.parse(deep, max_nesting: val)
    end
  end

  # Unbounded recursion must not overflow the native stack (SIGILL); it degrades
  # to SystemStackError like Ruby's own deep recursion guard, on both the main
  # thread's large stack and a Thread's small one.
  def test_recursion_hard_cap_main_thread
    op = 'Mitsunari.parse("[" * 100_000, max_nesting: false)'
    assert_stack_error_no_crash(op, threaded: false)
  end

  def test_recursion_hard_cap_small_stack_thread
    op = 'Mitsunari.parse("[" * 10_000, max_nesting: false)'
    assert_stack_error_no_crash(op, threaded: true)
  end

  def test_allow_nan
    assert_raises(Mitsunari::ParserError) { Mitsunari.parse("NaN") }

    assert Mitsunari.parse("NaN", allow_nan: true).nan?
    assert_equal Float::INFINITY, Mitsunari.parse("Infinity", allow_nan: true)
    assert_equal(-Float::INFINITY, Mitsunari.parse("-Infinity", allow_nan: true))

    parsed = Mitsunari.parse("[NaN, Infinity, -Infinity]", allow_nan: true)
    assert parsed[0].nan?
    assert_equal [Float::INFINITY, -Float::INFINITY], parsed[1, 2]
  end

  def test_allow_nan_rejects_non_tokens
    ["nan", "-NaN", "Infi", "[NaN]"].each do |src|
      assert_raises(Mitsunari::ParserError, "expected #{src.inspect} to fail") do
        Mitsunari.parse(src, allow_nan: false)
      end
    end
    # Even with allow_nan, only NaN / Infinity / -Infinity are recognised.
    ["nan", "-NaN", "Infi"].each do |src|
      assert_raises(Mitsunari::ParserError, "expected #{src.inspect} to fail") do
        Mitsunari.parse(src, allow_nan: true)
      end
    end
  end

  def test_symbolize_names
    assert_equal({ a: 1, b: { c: 2 } },
                 Mitsunari.parse('{"a":1,"b":{"c":2}}', symbolize_names: true))
    assert_equal [{ a: 1 }], Mitsunari.parse('[{"a":1}]', symbolize_names: true)
  end

  def test_freeze
    parsed = Mitsunari.parse('{"a":[1,"x"],"b":"y"}', freeze: true)
    assert parsed.frozen?
    assert parsed.keys.first.frozen?
    assert parsed["a"].frozen?
    assert parsed["a"][1].frozen?
    assert parsed["b"].frozen?
  end

  def test_freeze_off_by_default
    parsed = Mitsunari.parse('{"a":"x"}')
    refute parsed.frozen?
    refute parsed["a"].frozen?
  end

  def test_unknown_option_ignored
    assert_equal [1], Mitsunari.parse("[1]", not_a_real_option: 42)
  end

  def test_max_nesting_coercion_matches_json
    [-1, 1, 2, 3, 1.9, 2.9, 3.9].each do |mn|
      expected = capture { JSON.parse("[[[1]]]", max_nesting: mn) }
      actual = capture { Mitsunari.parse("[[[1]]]", max_nesting: mn) }
      assert_equal expected, actual, "mismatch for max_nesting: #{mn.inspect}"
    end
  end

  def test_negative_max_nesting_enforces_not_unlimited
    err = assert_raises(Mitsunari::NestingError) { Mitsunari.parse("[[[1]]]", max_nesting: -1) }
    assert_equal "nesting of 1 is too deep", err.message
  end

  def test_float_max_nesting_truncates
    err = assert_raises(Mitsunari::NestingError) { Mitsunari.parse("[[[1]]]", max_nesting: 1.9) }
    assert_equal "nesting of 2 is too deep", err.message
  end

  def test_string_max_nesting_raises_type_error
    err = assert_raises(TypeError) { Mitsunari.parse("[[[1]]]", max_nesting: "2") }
    assert_equal "no implicit conversion of String into Integer", err.message
  end

  # A max_nesting that cannot become a C long must not silently disable the limit;
  # json raises RangeError for NaN, ±Infinity, and bignums of either sign.
  def test_out_of_range_max_nesting_raises_range_error
    {
      Float::NAN => "float NaN out of range of integer",
      Float::INFINITY => "float Inf out of range of integer",
      -Float::INFINITY => "float -Inf out of range of integer",
      10**30 => "bignum too big to convert into 'long'",
      -(10**30) => "bignum too big to convert into 'long'"
    }.each do |value, message|
      err = assert_raises(RangeError) { Mitsunari.parse("[[[1]]]", max_nesting: value) }
      assert_equal message, err.message, "mismatch for #{value.inspect}"
    end
  end

  def test_non_hash_opts_raises_type_error
    err = assert_raises(TypeError) { Mitsunari.parse("[1]", 42) }
    assert_equal "wrong argument type Integer (expected Hash)", err.message
    assert_equal [1], Mitsunari.parse("[1]", nil)
  end

  def test_string_option_keys_ignored
    # json reads Symbol keys only; a String "max_nesting" key is ignored.
    assert_equal [[[1]]], Mitsunari.parse("[[[1]]]", { "max_nesting" => 1 })
  end

  def test_options_match_json_gem
    [
      ['{"a":1,"b":[2,3]}', { symbolize_names: true }],
      ["[NaN, Infinity, -Infinity, 1.5]", { allow_nan: true }],
      ['{"a":{"b":{"c":1}}}', { max_nesting: 10 }]
    ].each do |doc, opts|
      expected = JSON.parse(doc, **opts)
      actual = Mitsunari.parse(doc, **opts)
      # NaN != NaN, so compare via inspect for the allow_nan document.
      assert_equal expected.inspect, actual.inspect, "mismatch on #{doc.inspect} #{opts.inspect}"
    end
  end

  private

  # Result on success, message-only on error (JSON:: and Mitsunari:: error classes
  # differ, so only messages compare).
  def capture
    yield.inspect
  rescue StandardError => e
    "error: #{e.message}"
  end
end
