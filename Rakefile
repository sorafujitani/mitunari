# frozen_string_literal: true

require "bundler/gem_tasks"
require "rake/testtask"
require "rb_sys/extensiontask"

task build: :compile

GEMSPEC = Gem::Specification.load("mitsunari.gemspec")

RbSys::ExtensionTask.new("mitsunari", GEMSPEC) do |ext|
  ext.lib_dir = "lib/mitsunari"
end

Rake::TestTask.new(:test) do |t|
  t.libs << "test" << "lib"
  t.test_files = FileList["test/**/test_*.rb"]
end

task default: %i[compile test]

namespace :benchmark do
  desc "Download large datasets (twitter/canada/citm_catalog) from nativejson-benchmark"
  task :fetch do
    require "open-uri"
    base = "https://raw.githubusercontent.com/miloyip/nativejson-benchmark/master/data"
    dir = File.expand_path("benchmark/data", __dir__)
    %w[twitter canada citm_catalog].each do |name|
      dest = File.join(dir, "#{name}.json")
      if File.exist?(dest)
        puts "skip #{name}.json (already fetched)"
        next
      end
      puts "fetching #{name}.json ..."
      URI.parse("#{base}/#{name}.json").open { |io| File.write(dest, io.read) }
      puts "  wrote #{dest} (#{File.size(dest)} bytes)"
    end
  end
end

desc "Run parse + generate benchmarks (JSON vs Mitsunari)"
task benchmark: :compile do
  ruby "benchmark/parse.rb"
  ruby "benchmark/generate.rb"
end
