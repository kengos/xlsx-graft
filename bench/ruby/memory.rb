# frozen_string_literal: true

# The check of `make bench:memory`: reads the JSON compare.rb wrote (the shape
# is in report.rb's header) and checks the peak memory of the CLI and the
# engine's writer against two promises, for each of cli_read, cli_verify,
# engine_write and engine_write_verified, and checks the peak of the write
# session of the worst ops (engine_ops on ops-worst) against a third:
#
# 1. the peak on shared-1000000 is at most --peak-mib MiB (cli_read and
#    cli_verify) or --write-peak-mib MiB (engine_write and engine_write_verified);
# 2. the peak on shared-1000000 is at most the peak on shared-100000 plus
#    --growth-mib MiB.
# 3. the peak of engine_ops on ops-worst, a session of lines of nearly the most
#    bytes a line may take (1 MiB), is at most --ops-peak-mib MiB (measured: 14
#    to 15 MiB, the peak of the whole process).
#
#   ruby memory.rb <compare.json> --peak-mib N --write-peak-mib W --growth-mib M --ops-peak-mib O
#
# A reading that is missing, whose status is not "ok" or that has no
# rss_max_kib fails the check, naming the book, the reader and the status.
# One line per reader goes to stdout (MiB rounded for display, the comparisons
# in KiB). Exits 1 when any check fails, else 0.

require "json"

module Bench
  module Memory
    READERS = %w[cli_read cli_verify engine_write engine_write_verified].freeze
    # The same list as Plan::WRITERS in plan.rb (not required here): add a
    # write to both.
    WRITERS = %w[engine_write engine_write_verified].freeze
    SMALL = "shared-100000"
    LARGE = "shared-1000000"
    OPS = "ops-worst"
    USAGE = "usage: memory.rb <compare.json> --peak-mib N --write-peak-mib W --growth-mib M --ops-peak-mib O"
    OPTIONS = %w[--growth-mib --ops-peak-mib --peak-mib --write-peak-mib].freeze

    module_function

    def parse(argv)
      path, *rest = argv
      abort USAGE unless path && rest.size == 8 && rest.each_slice(2).to_h.keys.sort == OPTIONS
      limits = rest.each_slice(2).to_h
      values = limits.values_at("--peak-mib", "--write-peak-mib", "--growth-mib", "--ops-peak-mib")
      abort USAGE unless values.all? { |v| v.match?(/\A\d+\z/) }
      [path, *values.map { |v| Integer(v, 10) }]
    end

    def reading(results, book, reader)
      results.find { |r| r["book"] == book && r["reader"] == reader }
    end

    def mib(kib)
      (kib / 1024.0).round
    end

    # Why a reading has no figure to check.
    def why(result)
      return "missing" if result.nil?
      return "status #{result["status"].inspect}" if result["status"] != "ok"

      "no rss_max_kib"
    end

    # The line for a reader and whether it passed.
    def check(results, reader, peak_mib, growth_mib)
      small = reading(results, SMALL, reader)
      large = reading(results, LARGE, reader)
      bad = [[SMALL, small], [LARGE, large]].find { |_, r| r.nil? || r["status"] != "ok" || r["rss_max_kib"].nil? }
      return ["#{reader}: #{bad[0]} #{why(bad[1])}: FAIL", false] if bad

      small_kib = small["rss_max_kib"]
      large_kib = large["rss_max_kib"]
      peak_ok = large_kib <= peak_mib * 1024
      growth_ok = large_kib <= small_kib + growth_mib * 1024
      line = "#{reader}: #{SMALL} #{mib(small_kib)} MiB, #{LARGE} #{mib(large_kib)} MiB; " \
             "peak #{mib(large_kib)} <= #{peak_mib} MiB: #{peak_ok ? "ok" : "FAIL"}; " \
             "growth +#{mib(large_kib - small_kib)} <= +#{growth_mib} MiB: #{growth_ok ? "ok" : "FAIL"}"
      [line, peak_ok && growth_ok]
    end

    # The line for the session of the worst ops and whether it passed.
    def check_ops(results, ops_peak_mib)
      ops = reading(results, OPS, "engine_ops")
      return ["engine_ops: #{OPS} #{why(ops)}: FAIL", false] if ops.nil? || ops["status"] != "ok" || ops["rss_max_kib"].nil?

      kib = ops["rss_max_kib"]
      ok = kib <= ops_peak_mib * 1024
      ["engine_ops: #{OPS} #{mib(kib)} MiB; peak #{mib(kib)} <= #{ops_peak_mib} MiB: #{ok ? "ok" : "FAIL"}", ok]
    end

    def run(argv)
      path, peak_mib, write_peak_mib, growth_mib, ops_peak_mib = parse(argv)
      results = JSON.parse(File.read(path)).fetch("results")
      checks = READERS.map do |reader|
        check(results, reader, WRITERS.include?(reader) ? write_peak_mib : peak_mib, growth_mib)
      end
      checks << check_ops(results, ops_peak_mib)
      checks.each { |line, _| puts line }
      exit(1) unless checks.all? { |_, ok| ok }
    end
  end
end

Bench::Memory.run(ARGV) if $PROGRAM_NAME == __FILE__
