# frozen_string_literal: true

# Compares xlsx-graft with the Ruby and Python xlsx libraries on the generated
# workbooks (reading, verifying, writing and editing), and writes what it
# measured:
#
#   ruby compare.rb [--only cli] [--books a,b] [--readers x,y] --out <prefix>
#
# <prefix>.json holds the conditions and, for each book and reader, the runs
# (status, peak memory, time), the status of the pair, the largest peak memory
# and the median time; <prefix>.md the same as tables (report.rb).
# `--only cli` keeps the readers that run a program of the engine, with no Ruby.
# The writers and editors (plan/writes.rb) run on the shared-* books: the
# library ones write or edit through their scripts, and the CLI's write and edit
# (cli_write, cli_edit) read, on their standard input, the NDJSON that
# fixtures-gen's `shared-ops` writes (compare.rb runs `shared-ops` for each
# shared book first). compare.rb deletes the workbook a writer or an editor
# writes (Plan.output) before each run of that writer or editor, so that every
# run of the pair writes a new file.
# The book `ops-worst` is a write session of the worst ops, which only the
# reader cli_ops runs, as the CLI's write on its standard input under a policy
# (compare.rb has fixtures-gen write the session and the policy first), and
# `links-worst` and `notes-worst` are those of the most links and of the most
# notes, which cli_links and cli_notes run the same way.
# `make bench:compare` and `make bench:cli` run it in the image bench/ruby builds.
#
# Each pair of a book (fixtures/generated/) and a reader (plan.rb) runs RUNS
# times, each in a process of its own under `timeout` and GNU time
# (measure.rb). A pair that times out or is killed for its memory is not run
# again: the runs left would take as long. Loading alone is measured for each
# library too, so a reading's memory can be shown net of it. One line per run
# goes to stderr as it finishes, so that a run of many minutes prints progress.
#
# Options that narrow or move a run: `--books a,b` (bench:memory passes it) and
# `--readers x,y` narrow what runs (the loading-alone runs follow the readers),
# `--book-dir DIR` reads the books from DIR, `--runs N` and `--timeout SECONDS`
# replace the constants below.

require "fileutils"
require "optparse"
require "rbconfig"
require "time"

module Bench
  RUNS = 3
  TIMEOUT_SECONDS = 1800
  MEMORY_LIMIT_GIB = 8 # what `make` gives the container (mk/bench.mk), named in the report
end

require_relative "measure"
require_relative "plan"
require_relative "report"

module Bench
  # Runs the pairs and writes the files.
  class Compare
    GEMS = %w[rubyXL roo creek xsv simple_xlsx_reader caxlsx fast_excel fiddle nokogiri rubyzip].freeze

    def initialize(options)
      @options = options
      @readers = options[:readers] || (options[:only_cli] ? Plan::CLI_READERS : Plan::READERS).keys
      @books = options[:books] || Plan::BOOKS
    end

    def call
      prepare_ops
      prepare_shared_ops
      results = startups + readings
      data = {
        "conditions" => conditions, "runs" => @options[:runs], "timeout_seconds" => @options[:timeout],
        "memory_limit_gib" => MEMORY_LIMIT_GIB, "results" => results
      }
      FileUtils.mkdir_p(File.dirname(@options[:out]))
      File.write("#{@options[:out]}.json", Report.json(data))
      File.write("#{@options[:out]}.md", Report.markdown(data))
      warn "wrote #{@options[:out]}.json and #{@options[:out]}.md"
    end

    private

    # Has fixtures-gen write the sessions of Plan::SESSIONS and their policy
    # (Plan::OPS_POLICY) when a reader is to run one.
    def prepare_ops
      return unless Plan::SESSIONS.any? { |reader, book| @books.include?(book) && @readers.include?(reader) }

      ok = system(Plan.fixtures_gen, "ops-worst", Plan::OPS_DIR, out: File::NULL)
      abort "ops-worst failed: the sessions and the policy cli_ops, cli_links and cli_notes run were not written" unless ok
    end

    # Creates Plan::WRITE_DIR, and has fixtures-gen write the NDJSON the CLI's
    # write and edit read (Plan::Writes::SHARED_OPS_DIR) for each shared book,
    # when cli_write or cli_edit is to run.
    def prepare_shared_ops
      FileUtils.mkdir_p(Plan::WRITE_DIR) # no writer or editor creates Plan::WRITE_DIR
      return unless @readers.intersect?(Plan::Writes::CLI.keys)

      @books.select { |book| book.start_with?("shared-") }.each do |book|
        ok = system(Plan.fixtures_gen, "shared-ops", Plan::Writes::SHARED_OPS_DIR, book, out: File::NULL)
        abort "shared-ops #{book} failed: the NDJSON the CLI's write and edit read was not written" unless ok
      end
    end

    def startups
      @readers.map { |r| Plan.startup_of(r) }.uniq.map do |startup|
        measure(Report::STARTUP, startup, Plan.command(startup, nil), nil)
      end
    end

    # The pairs a reader runs on (Plan.applies?); the others have no result,
    # and the report shows them as "-".
    def readings
      pairs = @books.product(@readers).select { |book, reader| Plan.applies?(reader, book) }
      pairs.map do |book, reader|
        path = Plan.book_path(@options[:book_dir], book)
        measure(book, reader, Plan.command(reader, path, book), Plan.check(reader, book), Plan.input(reader, book),
                Plan.output(reader, book))
      end
    end

    # The runs of one pair, and what they come to.
    def measure(book, reader, command, check, input = nil, output = nil)
      runs = []
      @options[:runs].times do |n|
        FileUtils.rm_f(output) if output
        run = Measure.run(command, timeout: @options[:timeout], check: check, input: input)
        runs << run
        progress(book, reader, n + 1, run)
        break if %i[timeout oom].include?(run[:status])
      end
      summary(book, reader, runs)
    end

    # `rss_max_kib` and `seconds_median` are nil unless the pair is ok: a run
    # that did not finish has no figures of its own to show, and an earlier
    # run's must not stand for it. The runs keep their raw values.
    def summary(book, reader, runs)
      bad = runs.find { |r| r[:status] != :ok }
      ok = bad.nil?
      rss = ok ? runs.filter_map { |r| r[:rss_kib] }.max : nil
      times = ok ? runs.filter_map { |r| r[:seconds] }.sort : []
      {
        "book" => book, "reader" => reader, "status" => (bad || runs.first)[:status].to_s,
        "exit" => bad && bad[:exit], # nil when every run is ok
        "rss_max_kib" => rss,
        "seconds_median" => times.empty? ? nil : (times[(times.size - 1) / 2] + times[times.size / 2]) / 2,
        "runs" => runs.map { |r| r.transform_keys(&:to_s).transform_values { |v| v.is_a?(Symbol) ? v.to_s : v } }
      }
    end

    def progress(book, reader, number, run)
      mib = run[:rss_kib] ? format("%.0f MiB", run[:rss_kib] / 1024.0) : "-"
      seconds = run[:seconds] ? format("%.1f s", run[:seconds]) : "-"
      warn "#{book} #{reader} run #{number}/#{@options[:runs]}: #{mib}, #{seconds}, #{run[:status]}"
    end

    def conditions
      {
        "date (UTC)" => Time.now.utc.strftime("%Y-%m-%d %H:%M"),
        "commit" => ENV.fetch("BENCH_COMMIT", "unknown"),
        "host" => ENV.fetch("BENCH_HOST", "unknown"),
        "container" => "#{`uname -m`.strip}, nproc #{`nproc`.strip}, memory limit #{memory_max}",
        "Ruby" => RUBY_VERSION,
        "gems" => GEMS.map { |name| "#{name} #{Gem.loaded_specs[name]&.version || "?"}" }.join(", "),
        "Python" => python_versions,
        "engine" => engine_version
      }
    end

    # The container's cgroup memory limit (cgroup v2, then v1), as bytes or "max".
    def memory_max
      %w[/sys/fs/cgroup/memory.max /sys/fs/cgroup/memory/memory.limit_in_bytes]
        .find { |path| File.exist?(path) }&.then { |path| File.read(path).strip } || "unknown"
    end

    # The Python of BENCH_PYTHON and the versions of the libraries the Python
    # writers and editors use, or "unknown" when BENCH_PYTHON is not set or does not run.
    def python_versions
      python = ENV["BENCH_PYTHON"]
      return "unknown" if python.nil? || python.empty?

      code = "import sys, importlib.metadata as m; " \
             "print(sys.version.split()[0] + ', ' + ', '.join(n + ' ' + m.version(n) for n in ('openpyxl', 'lxml', 'et-xmlfile')))"
      text = IO.popen([python, "-c", code], err: File::NULL, &:read).to_s.strip
      $?.success? && !text.empty? ? text : "unknown"
    rescue SystemCallError
      "unknown"
    end

    def engine_version
      path = ENV["XLSX_GRAFT_CLI"]
      path && File.executable?(path) ? `#{path} --version`.strip : "no CLI built"
    end
  end
end

options = { runs: Bench::RUNS, timeout: Bench::TIMEOUT_SECONDS, book_dir: "fixtures/generated" }
OptionParser.new do |parser|
  parser.banner = "usage: compare.rb [--only cli] [--books a,b] [--readers x,y] --out <prefix>"
  parser.on("--only cli", %w[cli], "the pairs of the engine's programs (the CLI's read, verify, write session of the worst ops, write and edit) alone") { options[:only_cli] = true }
  parser.on("--out PREFIX", "write PREFIX.json and PREFIX.md") { |v| options[:out] = v }
  parser.on("--books LIST") { |v| options[:books] = v.split(",") }
  parser.on("--readers LIST") { |v| options[:readers] = v.split(",") }
  parser.on("--book-dir DIR") { |v| options[:book_dir] = v }
  parser.on("--runs N", Integer) { |v| options[:runs] = v }
  parser.on("--timeout SECONDS", Integer) { |v| options[:timeout] = v }
end.parse!
abort "--runs must be at least 1" if options[:runs] < 1
abort "--timeout must be at least 1 second" if options[:timeout] < 1
abort "--out is required" unless options[:out]
(options[:readers] || []).each { |r| abort "unknown reader #{r}" unless Bench::Plan::READERS.key?(r) }
if options[:only_cli]
  (options[:readers] || []).each { |r| abort "--only cli runs the CLI's readers, and #{r} is not one" unless Bench::Plan::CLI_READERS.key?(r) }
end
(options[:books] || []).each { |b| abort "not a book name: #{b}" unless Bench::Plan.expected_counts(b) }

Bench::Compare.new(options).call
