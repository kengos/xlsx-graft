# frozen_string_literal: true

TABLE = File.join(FIXTURES, "table.xlsx")

RSpec.describe XlsxGraft::Writer do
  let(:writer) { described_class.new }
  let(:dir) { Dir.mktmpdir }
  # What the engine library was given, taken from the WriteCall the writer made.
  let(:sent) { { made: [], chunks: [], finishes: [] } }
  let(:output) do
    File.join(dir, "out.xlsx")
  end

  before do
    allow(XlsxGraft::WriteCall).to receive(:new).and_wrap_original do |original, *args|
      original.call(*args).tap { |call| spy_on(call) }
    end
  end

  after do
    FileUtils.remove_entry(dir)
  end

  def spy_on(call)
    record(call, :make) { |args| sent[:made] << args.first }
    record(call, :chunk) { |args| sent[:chunks] << args.last.dup }
    record(call, :finish) { |args| sent[:finishes] << args }
  end

  # Records the arguments of each call of `name` on `call`, which still runs.
  def record(call, name)
    allow(call).to receive(name).and_wrap_original do |original, *args|
      yield args
      original.call(*args)
    end
  end

  # The attributes of a WriteOutput, those not given being as for a session that
  # wrote nothing.
  def written(**attributes)
    have_attributes(workbook: nil, sheets: [], styles_part: nil, carried_diagnostics: [],
                    stop: nil, **attributes)
  end

  def sheet_of(name, added, first_row, last_row)
    XlsxGraft::WriteOutputSheet.new(name:, added:, first_row:, last_row:, rows_op: nil)
  end

  def styles_of(cell_formats, cell_formats_added)
    XlsxGraft::WriteOutputStylesPart.new(cell_formats:, cell_formats_added:)
  end

  def stop_at(call)
    XlsxGraft::WriteOutputStop.new(call:, item: nil)
  end

  # The NDJSON the first example of #create sends, in one chunk.
  def created_chunk
    [%({"op":"create"}\n), %({"op":"addSheet","name":"Sheet1"}\n),
     %({"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}\n),
     %({"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}\n)].join
  end

  def read_rows(path)
    rows = []
    XlsxGraft::XlsxReader.open(path) do |book|
      book.sheet("Sheet1").each_row { |row| rows << row.values }
    end
    rows
  end

  describe "#create" do
    it "sends the create, the ops and the save in one chunk and writes the file" do
      result = writer.create(output, created: Time.utc(2026, 12, 15)) do |book|
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
        book.raw_op({ "op" => "rows", "sheet" => "Sheet1", "rows" => [{ "cells" => ["a", 1] }] })
      end
      expect(result).to have_attributes(
        success?: true, error: nil, diagnostics: [],
        value: written(styles_part: styles_of(1, 0), sheets: [sheet_of("Sheet1", true, 1, 1)])
      )
      expect(sent[:chunks]).to eq([created_chunk])
      expect(read_rows(output)).to eq([["a", 1.0]])
    end

    it "stops sending once the engine ended the session, and says so through stopped?" do
      stopped = []
      writer.create(output) do |book|
        stopped << book.stopped?
        book.raw_op({ "op" => "addSheet" })
        stopped << book.stopped?
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
        book.raw_op({ "op" => "rows", "sheet" => "Sheet1", "rows" => [{ "cells" => ["a", 1] }] })
        stopped << book.stopped?
      end
      expect(stopped).to eq([false, true, true])
      expect(sent[:chunks]).to eq([%({"op":"create"}\n), %({"op":"addSheet"}\n)])
    end

    it "fails with the engine's diagnostic, sets value.stop to call 0 and writes no file " \
       "when the op of the block's first call is not valid" do
      result = writer.create(output) { |book| book.raw_op({ "op" => "addSheet" }) }
      expect(result).to have_attributes(success?: false, error: nil)
      expect(result.diagnostics.size).to eq(1)
      expect(result.diagnostics.first).to have_attributes(
        code: "op_invalid", severity: "error", message: "the op has no `name`",
        args: { "hint" => "name", "op" => "addSheet", "reason" => "required" },
        location: { "line" => 2, "pointer" => "" }, decided_by: nil, fix: nil
      )
      expect(result.value).to written(stop: stop_at(0))
      expect(File.exist?(output)).to be(false)
    end

    it "sets value.stop to call 1 when the op of the block's second call is not valid" do
      result = writer.create(output) do |book|
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
        book.raw_op({ "op" => "addSheet" })
      end
      expect(result.success?).to be(false)
      expect(result.diagnostics.size).to eq(1)
      expect(result.diagnostics.first).to have_attributes(
        code: "op_invalid", severity: "error", message: "the op has no `name`",
        args: { "hint" => "name", "op" => "addSheet", "reason" => "required" },
        location: { "line" => 3, "pointer" => "" }, decided_by: nil, fix: nil
      )
      expect(result.value).to written(stop: stop_at(1))
    end

    it "puts the rules and the default in the create line as the caller gave them" do
      writer.create(output, targets: ["excel >= 2016"], default: { row_height: 20 }, &:stopped?)
      expect(sent[:chunks].first)
        .to eq(%({"op":"create","default":{"rowHeight":20},) +
               %("rules":{"targets":["excel >= 2016"]}}\n))
    end

    it "raises ArgumentError for an output that is not UTF-8" do
      expect { writer.create("\xFF.xlsx".b) { nil } }.to raise_error(ArgumentError, /UTF-8/)
    end
  end

  describe "#create_bytes" do
    it "returns the workbook's bytes as the value" do
      result = writer.create_bytes(created: Time.utc(2026, 12, 15)) do |book|
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
      end
      expect(result).to have_attributes(success?: true, error: nil, diagnostics: [])
      expect(result.value.workbook.encoding).to eq(Encoding::BINARY)
      expect(result.value).to written(workbook: start_with("PK"),
                                      sheets: [sheet_of("Sheet1", true, nil, nil)],
                                      styles_part: styles_of(1, 0))
      expect(sent[:made]).to eq([:bytes])
    end
  end

  describe "#open and #open_bytes" do
    it "edits a workbook from a path into a file" do
      result = writer.open(TABLE, output, modified: Time.utc(2026, 12, 15)) { nil }
      expect(result).to have_attributes(success?: true, error: nil, diagnostics: [])
      expect(result.value).to written(sheets: [sheet_of("Data", false, nil, nil)],
                                      styles_part: styles_of(1, 0))
      expect(sent[:chunks]).to eq(
        [[%({"op":"open"}\n),
          %({"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}\n)].join]
      )
      expect(File.binread(output)).to start_with("PK")
    end

    it "edits a workbook from bytes into bytes" do
      result = writer.open_bytes(File.binread(TABLE), modified: Time.utc(2026, 12, 15)) { nil }
      expect(result).to have_attributes(success?: true, error: nil, diagnostics: [])
      expect(result.value.workbook.encoding).to eq(Encoding::BINARY)
      expect(result.value).to written(workbook: start_with("PK"),
                                      sheets: [sheet_of("Data", false, nil, nil)],
                                      styles_part: styles_of(1, 0))
    end

    it "does not take created:" do
      expect { writer.open(TABLE, output, created: Time.utc(2026, 12, 15)) { nil } }
        .to raise_error(ArgumentError, /created/)
    end

    it "fails with an io error when the input cannot be read" do
      result = writer.open("/nowhere/in.xlsx", output) { nil }
      expect(result).to have_attributes(success?: false)
      expect(result.error).to have_attributes(code: "io", message: include("/nowhere/in.xlsx"))
      expect(result.value).to written
    end

    it "raises ArgumentError for an input that is not UTF-8" do
      expect { writer.open("\xFF.xlsx".b, output) { nil } }.to raise_error(ArgumentError, /UTF-8/)
    end
  end

  describe "the block" do
    it "raises ArgumentError without a block and makes no handle" do
      expect { writer.create(output) }.to raise_error(ArgumentError, /a block is required/)
      expect(sent[:made]).to eq([])
    end

    it "raises again the exception the block raised and writes no file" do
      expect do
        writer.create(output) do |book|
          book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
          raise "left"
        end
      end.to raise_error(RuntimeError, "left")
      expect(File.exist?(output)).to be(false)
      expect(sent[:finishes]).to eq([])
    end

    it "returns the break's value, without saving" do
      value = writer.create(output) do |book|
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
        break :left
      end
      expect(value).to eq(:left)
      expect(File.exist?(output)).to be(false)
      expect(sent[:finishes]).to eq([])
    end

    it "does not save when a throw leaves the block, and the catch receives the thrown value" do
      value = catch(:left) do
        writer.create(output) do |book|
          book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
          throw :left, :thrown
        end
      end
      expect(value).to eq(:thrown)
      expect(File.exist?(output)).to be(false)
      expect(sent[:finishes]).to eq([])
    end

    it "raises ClosedError for a book used after the block" do
      kept = nil
      writer.create(output, created: Time.utc(2026, 12, 15)) do |book|
        kept = book
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
      end
      expect { kept.raw_op({ "op" => "addSheet", "name" => "Sheet1" }) }.to raise_error(XlsxGraft::ClosedError)
      expect { kept.stopped? }.to raise_error(XlsxGraft::ClosedError)
    end

    it "raises ArgumentError for an op JSON cannot write, such as a Time or NaN value" do
      writer.create(output) do |book|
        [{ "op" => "cell", "value" => Time.utc(2026) },
         { "op" => "cell", "value" => Float::NAN }].each do |op|
          expect { book.raw_op(op) }.to raise_error(ArgumentError)
        end
      end
      expect(sent[:chunks].join).not_to include("cell")
    end
  end

  describe "a handle the engine does not make" do
    it "fails with an io result and does not call the block" do
      call = instance_double(XlsxGraft::WriteCall, make: [3, 0], error_message: "no thread")
      allow(XlsxGraft::WriteCall).to receive(:new).and_return(call)
      called = false
      result = writer.create(output) { called = true }
      expect(called).to be(false)
      expect(result).to have_attributes(success?: false, diagnostics: [], value: nil)
      expect(result.error).to have_attributes(code: "io", message: "no thread")
    end
  end

  describe "a handle the engine refuses as a bug of this gem" do
    it "raises Error for XLSX_GRAFT_ERR_INVALID_ARG and does not call the block" do
      call = instance_double(XlsxGraft::WriteCall, make: [4, 0])
      allow(XlsxGraft::WriteCall).to receive(:new).and_return(call)
      called = false
      expect { writer.create(output) { called = true } }
        .to raise_error(XlsxGraft::Error, /status 4.*a bug of the gem/)
      expect(called).to be(false)
    end
  end

  describe ".new" do
    it "raises PolicyInvalid for a policy the engine does not take" do
      expect { described_class.new(policy: { max_ops_line_bytes: 0 }) }
        .to raise_error(XlsxGraft::PolicyInvalid, /policy is not valid/)
    end

    it "raises PolicyInvalid for a policy of more than 1 MiB of JSON, the most the engine takes" do
      expect { described_class.new(policy: { "forbid" => { "functions" => ["A" * (2 << 20)] } }) }
        .to raise_error(XlsxGraft::PolicyInvalid, /larger than the 1048576 bytes/)
    end

    it "applies a policy that limits the bytes of a line to its sessions" do
      writer = described_class.new(policy: { max_ops_line_bytes: 10 })
      result = writer.create(output) do |book|
        book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
      end
      expect(result).to have_attributes(success?: false, diagnostics: have_attributes(size: 1))
      expect(result.diagnostics.first).to have_attributes(
        code: "op_invalid", severity: "error",
        message: "the line is longer than the 10 bytes an op may take",
        args: { "hint" => "10", "op" => "", "reason" => "too_large" },
        location: { "line" => 1 }, decided_by: nil, fix: nil
      )
      expect(result.value).to written
    end
  end
end
