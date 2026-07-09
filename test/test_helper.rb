# frozen_string_literal: true

$LOAD_PATH.unshift File.expand_path("../lib", __dir__)

require "mitsunari"
require "json"
require "open3"
require "minitest/autorun"

LIB_DIR = File.expand_path("../lib", __dir__)

# Runs a deep-nesting operation in a child process and asserts it degrades to a
# rescuable SystemStackError rather than overflowing the native stack and killing
# the VM with a signal (SIGILL). A crash shows up as a non-success exit status.
def assert_stack_error_no_crash(operation, threaded:)
  inner = <<~RUBY
    begin
      #{operation}
      puts "NO_ERROR"
    rescue SystemStackError => e
      puts "SSE:\#{e.message}"
    rescue => e
      puts "OTHER:\#{e.class}"
    end
  RUBY
  inner = "Thread.new do\n#{inner}\nend.join" if threaded
  script = "$LOAD_PATH.unshift(#{LIB_DIR.inspect}); require \"mitsunari\"\n#{inner}"
  out, status = Open3.capture2e(RbConfig.ruby, "-e", script)
  assert status.success?, "child crashed (#{status.inspect}): #{out}"
  assert_includes out, "SSE:stack level too deep",
                  "expected rescuable SystemStackError, got: #{out}"
end
