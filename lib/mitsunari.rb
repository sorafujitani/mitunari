# frozen_string_literal: true

require_relative "mitsunari/version"

begin
  require "mitsunari/#{RUBY_VERSION.to_f}/mitsunari"
rescue LoadError
  require "mitsunari/mitsunari"
end

module Mitsunari
  PRETTY_OPTS = { indent: "  ", space: " ", object_nl: "\n", array_nl: "\n" }.freeze
  private_constant :PRETTY_OPTS

  def self.pretty_generate(obj, **opts)
    generate(obj, **PRETTY_OPTS.merge(opts))
  end
end
