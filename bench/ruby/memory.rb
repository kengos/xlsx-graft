# frozen_string_literal: true

# The check of `make bench:memory`: reads the JSON compare.rb wrote (the shape
# is in report.rb's header) and checks the peak memory of the CLI against two
# promises, for each of cli_read, cli_verify, cli_write and cli_edit, and checks
# the peak of the CLI's write sessions (cli_ops on ops-worst, cli_links on
# links-worst and cli_notes on notes-worst) against a third:
#
# 1. the peak on shared-1000000 is at most --peak-mib MiB (cli_read and
#    cli_verify), --write-peak-mib MiB (cli_write) or --edit-peak-mib MiB
#    (cli_edit);
# 2. the peak on shared-1000000 is at most the peak on shared-100000 plus
#    --growth-mib MiB.
# 3. the peak of cli_ops on ops-worst, a session of lines of nearly the most
#    bytes a line may take (1 MiB), is at most --ops-peak-mib MiB,
#    that of cli_links on links-worst, a session of the most links a session
#    holds until it saves, at most --links-peak-mib MiB, and that of cli_notes
#    on notes-worst, one of the most notes, at most --notes-peak-mib MiB.
#
#   ruby memory.rb <compare.json> --peak-mib N --write-peak-mib W --edit-peak-mib E --growth-mib M --ops-peak-mib O --links-peak-mib L --notes-peak-mib T
#
# A reading that is missing, whose status is not "ok" or that has no
# rss_max_kib fails the check, naming the book, the reader and the status.
# One line per reader goes to stdout (MiB rounded for display, the comparisons
# in KiB). Exits 1 when any check fails, else 0.

require "json"

module Bench
  module Memory
    # reader => the option that names its limit on shared-1000000
    PEAKS = {
      "cli_read" => "--peak-mib", "cli_verify" => "--peak-mib",
      "cli_write" => "--write-peak-mib", "cli_edit" => "--edit-peak-mib"
    }.freeze
    # reader => [the book it runs on, the option that names its limit]
    SESSIONS = {
      "cli_ops" => ["ops-worst", "--ops-peak-mib"], "cli_links" => ["links-worst", "--links-peak-mib"],
      "cli_notes" => ["notes-worst", "--notes-peak-mib"]
    }.freeze
    SMALL = "shared-100000"
    LARGE = "shared-1000000"
    USAGE = "usage: memory.rb <compare.json> --peak-mib N --write-peak-mib W --edit-peak-mib E --growth-mib M --ops-peak-mib O --links-peak-mib L --notes-peak-mib T"
    OPTIONS = %w[--edit-peak-mib --growth-mib --links-peak-mib --notes-peak-mib --ops-peak-mib --peak-mib --write-peak-mib].freeze

    module_function

    # [path, limits]: limits maps each option to its number of MiB.
    def parse(argv)
      path, *rest = argv
      abort USAGE unless path && rest.size == 2 * OPTIONS.size && rest.each_slice(2).to_h.keys.sort == OPTIONS
      limits = rest.each_slice(2).to_h
      abort USAGE unless limits.values.all? { |v| v.match?(/\A\d+\z/) }
      [path, limits.transform_values { |v| Integer(v, 10) }]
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

    # The line for a write session and whether it passed.
    def check_session(results, reader, book, peak_mib)
      session = reading(results, book, reader)
      return ["#{reader}: #{book} #{why(session)}: FAIL", false] if session.nil? || session["status"] != "ok" || session["rss_max_kib"].nil?

      kib = session["rss_max_kib"]
      ok = kib <= peak_mib * 1024
      ["#{reader}: #{book} #{mib(kib)} MiB; peak #{mib(kib)} <= #{peak_mib} MiB: #{ok ? "ok" : "FAIL"}", ok]
    end

    def run(argv)
      path, limits = parse(argv)
      results = JSON.parse(File.read(path)).fetch("results")
      checks = PEAKS.map { |reader, option| check(results, reader, limits.fetch(option), limits.fetch("--growth-mib")) }
      checks += SESSIONS.map { |reader, (book, option)| check_session(results, reader, book, limits.fetch(option)) }
      checks.each { |line, _| puts line }
      exit(1) unless checks.all? { |_, ok| ok }
    end
  end
end

Bench::Memory.run(ARGV) if $PROGRAM_NAME == __FILE__
