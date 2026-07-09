# Mitsunari

A JSON parser and generator for Ruby, implemented as a Rust extension with
[magnus](https://github.com/matsadler/magnus) and
[rb-sys](https://github.com/oxidize-rb/rb-sys). It aims for behavioral
compatibility with Ruby's bundled `json` gem: same return values, same option
handling, and the same error classes and messages.

This is an experimental project. The `json` gem is faster today (see the
benchmark below). Mitsunari's focus is correctness and json compatibility.

## Usage

```ruby
require "mitsunari"

Mitsunari.parse('{"a":1,"b":[2,3]}')
# => {"a" => 1, "b" => [2, 3]}

Mitsunari.generate({ "a" => 1, "b" => [2, 3] })
# => "{\"a\":1,\"b\":[2,3]}"
```

### Parse options

`max_nesting`, `allow_nan`, `symbolize_names`, and `freeze` behave as in the
`json` gem.

```ruby
Mitsunari.parse('{"a":1}', symbolize_names: true)  # => {a: 1}
Mitsunari.parse("[1]", max_nesting: false)         # disables the nesting limit
Mitsunari.parse("NaN", allow_nan: true)            # => NaN
```

### Generate options

`indent`, `space`, `space_before`, `object_nl`, `array_nl`, `max_nesting`, and
`allow_nan` are supported.

```ruby
Mitsunari.generate([1, [2, 3]], indent: "  ", array_nl: "\n")
```

## Compatibility

Behavior is pinned to the `json` gem shipped with Ruby (json 2.9.1 at the time
of writing). The test suite compares Mitsunari against `JSON` directly, so
error classes, error messages, option coercion, and output formatting are held
to the gem's actual behavior.

Deeply nested input raises a rescuable `SystemStackError` instead of crashing
the VM, on both the main thread and small-stack `Thread`s.

## Benchmark

The `json` gem is a mature, highly optimized C extension and is generally
faster than Mitsunari, especially for generation. Parsing is closer, and on
float-heavy input Mitsunari is faster (see `canada` below).

`rate` is Mitsunari's throughput relative to the `json` gem: below 1.0 means
Mitsunari is slower, above 1.0 means faster.

Measured on Apple Silicon (arm64-darwin23), Ruby 3.4.5, json 2.9.1.

Parse (iterations/second):

| Dataset      |     size | json gem | Mitsunari | rate |
| ------------ | -------: | -------: | --------: | ---: |
| small        |    195 B |   1.46M  |    823k   | 0.57 |
| medium       |    11 KB |   41.6k  |    19.8k  | 0.48 |
| twitter      |   632 KB |    954   |     368   | 0.39 |
| canada       |   2.3 MB |    34.8  |     144   | 4.14 |
| citm_catalog |   1.7 MB |    446   |     226   | 0.51 |

Generate (iterations/second):

| Dataset      |     size | json gem | Mitsunari | rate |
| ------------ | -------: | -------: | --------: | ---: |
| small        |    160 B |   1.81M  |    471k   | 0.26 |
| medium       |   5.9 KB |   37.4k  |    10.6k  | 0.28 |
| twitter      |   467 KB |   2.03k  |     388   | 0.19 |
| canada       |   2.1 MB |    19.9  |     11.8  | 0.59 |
| citm_catalog |   500 KB |   1.30k  |     157   | 0.12 |

Reproduce:

```sh
bundle exec rake benchmark            # small, medium, and synthetic datasets
bundle exec rake benchmark:fetch      # add the large twitter/canada/citm sets
```

Numbers vary by machine and payload; treat them as indicative.

## Development

```sh
bundle install
bundle exec rake compile
bundle exec rake test
```

## License

MIT. See [LICENSE](LICENSE).
