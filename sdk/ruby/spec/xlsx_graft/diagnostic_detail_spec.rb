# frozen_string_literal: true

require "json"

# The `detail` of a diagnostic: the whole of a message that quotes a text short,
# the engine's `error.detail` and what the gem writes of its own
# (docs/sdk.md § The `detail` of an error).
RSpec.describe XlsxGraft::Diagnostic, "#detail" do
  # A workbook whose row 7 holds a date-time.
  let(:bytes) do
    Workbook.xlsx(Workbook.worksheet("Data", '<row r="7"><c r="A7" s="3"><v>45000</v></c></row>'))
  end
  let(:reason) { "No such file or directory (os error 2)" }

  # A path of `length` characters in a directory there is not.
  def missing(length)
    "/nowhere/#{"x" * (length - 9)}"
  end

  # The engine's Echo of `path`.
  def echoed(path)
    line = path.delete("\n")
    line.length > 200 ? "#{line[0, 200]}…" : line
  end

  describe "a Diagnostic" do
    let(:fields) do
      { code: "io", severity: "error", message: "m", args: {}, location: {}, decided_by: nil,
        fix: nil }
    end

    it "has no detail when none is given, by keyword or by position" do
      expect(described_class.new(**fields).detail).to be_nil
      expect(described_class.new(*fields.values).detail).to be_nil
    end

    it "compares, copies and shows its detail" do
      with = described_class.new(**fields, detail: "whole")
      expect(with).not_to eq(described_class.new(**fields))
      expect(with.with(message: "n")).to have_attributes(message: "n", detail: "whole")
      expect(with.to_h).to eq(fields.merge(detail: "whole"))
      expect(with.inspect).to include('detail="whole"')
    end
  end

  describe "the engine's error" do
    it "is copied from a book's diagnostics, and an element of them has none" do
      record = { code: "part_denied", severity: "error", message: "m", args: {}, location: {},
                 decidedBy: nil, fix: nil }
      json = JSON.generate(has_errors: true, error: { code: "io", message: "m", detail: "whole" },
                           diagnostics: [record])
      report = XlsxGraft::EngineDiagnostics.call(json)
      expect(report.error.detail).to eq("whole")
      expect(report.diagnostics.map(&:detail)).to eq([nil])
    end

    # The `io` errors of an open: the C ABI's, and a result's of verify, the
    # two views and a write session.
    def errors(path)
      [XlsxGraft::XlsxReader.open(path) { nil }.error,
       XlsxGraft::Verifier.new.verify(path).error,
       XlsxGraft::Viewer.new.tree(path).error,
       XlsxGraft::Viewer.new.describe_sheet(path).error,
       XlsxGraft::Writer.new.open(path, "/nowhere/out.xlsx") { nil }.error]
    end

    def open_sentences(path)
      ["#{path}: #{reason}"] + (["#{path} could not be opened: #{reason}"] * 4)
    end

    it "has no detail for a path its message holds whole" do
      [missing(20), missing(200)].each do |path|
        expect(errors(path).map(&:message)).to eq(open_sentences(path))
        expect(errors(path).map(&:detail)).to eq([nil] * 5)
      end
    end

    it "has the whole sentence for a path its message cuts or takes a line feed from" do
      [missing(201), "/nowhere/a\nb"].each do |path|
        expect(errors(path).map(&:message)).to eq(open_sentences(echoed(path)))
        expect(errors(path).map(&:detail)).to eq(open_sentences(path))
      end
    end

    it "does not keep the detail of the failure before" do
      XlsxGraft::XlsxReader.open(missing(201)) { nil }
      expect(XlsxGraft::XlsxReader.open(missing(20)) { nil }.error.detail).to be_nil
    end

    # The error of reading, and of viewing, the sheet named `name`.
    def sheet_errors(name)
      read = XlsxGraft::XlsxReader.open_bytes(bytes) { |book| book.sheet(name).each_row { nil } }
      view = XlsxGraft::Viewer.new.describe_sheet_bytes(bytes, sheet: name)
      [read.error, view.error]
    end

    def not_found(name)
      "no sheet is named \"#{name}\""
    end

    it "has no detail for a short name of a sheet there is not" do
      expect(sheet_errors("Nope")).to all(have_attributes(message: not_found("Nope"), detail: nil))
    end

    it "has the whole sentence for a name its message cuts or takes a line feed from" do
      { "n" * 201 => "#{"n" * 200}…", "a\nb" => "ab" }.each do |name, shown|
        expect(sheet_errors(name))
          .to all(have_attributes(message: not_found(shown), detail: not_found(name)))
      end
    end

    it "has the whole sentence for a long output in a directory there is not" do
      directory = missing(201)
      error = XlsxGraft::Writer.new.create("#{directory}/out.xlsx") { |b| b.add_sheet("S") }.error
      prefix = "writing the zip failed: "
      whole = "#{reason} at path \"#{directory}/.xlsx-graft-"
      # The temporary file the engine could not make has a name of its own.
      expect(error.detail).to match(/\A#{Regexp.escape(prefix + whole)}\w{6}"\z/)
      expect(error.message).to eq("#{prefix}#{whole[0, 200]}…")
    end

    it "has the whole sentence of an open refused to a write session" do
      call = instance_double(XlsxGraft::WriteCall, make: [3, 0], error_message: "cut",
                                                   error_detail: "whole")
      allow(XlsxGraft::WriteCall).to receive(:new).and_return(call)
      writer = XlsxGraft::Writer.new
      expect(writer.create_bytes { nil }.error).to have_attributes(message: "cut", detail: "whole")
    end

    it "has the whole sentence when a book's diagnostics cannot be lent" do
      capi = XlsxGraft::Capi.new(XlsxGraft::Library.open)
      allow(XlsxGraft::Capi).to receive(:new).and_return(capi)
      allow(capi).to receive_messages(book_diagnostics: [3, ""], error_message: "cut",
                                      error_detail: "whole")
      result = XlsxGraft::XlsxReader.open_bytes(bytes) { nil }
      expect(result.error).to have_attributes(message: "cut", detail: "whole")
    end

    it "lends no detail after a failure whose message is whole, on the same Capi" do
      capi = XlsxGraft::Capi.new(XlsxGraft::Library.open)
      details = [missing(201), missing(20)].map do |path|
        capi.book_open_path(path)
        capi.error_detail
      end
      expect(details).to eq(["#{missing(201)}: #{reason}", nil])
    end

    it "lends no detail to a thread that has had no failure" do
      library = XlsxGraft::Library.open
      details = Thread.new do
        [XlsxGraft::Capi.new(library).error_detail, XlsxGraft::WriteCall.new(library).error_detail]
      end.value
      expect(details).to eq([nil, nil])
    end
  end

  describe "a file the gem reads itself, its path not UTF-8" do
    # A path that says it is Latin-1, which the gem does not give the engine.
    def latin1(path)
      path.dup.force_encoding(Encoding::ISO_8859_1)
    end

    def error_of(path)
      XlsxGraft::Viewer.new.tree(path).error
    end

    def sentence(path)
      "the file could not be read: No such file or directory @ rb_sysopen - #{path}"
    end

    # A path whose error of the system has `length` characters.
    def path_of(length)
      missing(length - "No such file or directory @ rb_sysopen - ".length)
    end

    it "has no detail for an error its message holds whole" do
      path = path_of(200)
      expect(error_of(latin1(path))).to have_attributes(message: sentence(path), detail: nil)
    end

    it "quotes a longer error, and one with a line feed, and has the whole in the detail" do
      path = path_of(201)
      expect(error_of(latin1(path))).to have_attributes(
        message: "#{sentence(path[0..-2])}...", detail: sentence(path)
      )
      expect(error_of(latin1("/nowhere/a\nb"))).to have_attributes(
        message: sentence("/nowhere/a b"), detail: sentence("/nowhere/a\nb")
      )
    end

    it "reads a path in another encoding as that encoding" do
      path = "/no/表.xlsx"
      expect(error_of(path.encode(Encoding::Windows_31J)))
        .to have_attributes(message: sentence(path), detail: nil)
      long = "/no/#{"表" * 201}.xlsx"
      error = error_of(long.encode(Encoding::Windows_31J))
      expect(error).to have_attributes(detail: end_with(" - #{long}"))
      expect(error.message).to eq("the file could not be read: #{error.detail[28, 200]}...")
    end

    it "keeps a byte that is no UTF-8 as U+FFFD in the detail" do
      expect(error_of("/nowhere/\xFF".b)).to have_attributes(
        message: sentence("/nowhere/ "), detail: sentence("/nowhere/\uFFFD")
      )
    end
  end

  describe "a date-time a zone cannot place" do
    # The error of reading the workbook's row 7 in a zone that shows itself
    # as `name` and refuses with `text`.
    def error_of(name, text = "skipped")
      zone = Object.new
      zone.define_singleton_method(:inspect) { name }
      zone.define_singleton_method(:local_to_utc) do |time|
        # The reader asks about the year 2000 first, to check the zone.
        raise IndexError, text unless time.year == 2000

        time
      end
      XlsxGraft::XlsxReader.open_bytes(bytes, timezone: zone) do |book|
        book.sheet.each_row { nil }
      end.error
    end

    def sentence(name, text = "skipped")
      "row 7: 2023-03-15 00:00:00.000 cannot be placed in #{name}: #{text}"
    end

    it "has no detail for a zone and an error its message holds whole" do
      name = "z" * 200
      expect(error_of(name, name))
        .to have_attributes(message: sentence(name, name), detail: nil)
    end

    it "quotes each long one, and has the row and the whole sentence in the detail" do
      long = "z" * 201
      cut = "#{"z" * 200}..."
      expect(error_of(long)).to have_attributes(message: sentence(cut), detail: sentence(long))
      expect(error_of("Z", long))
        .to have_attributes(message: sentence("Z", cut), detail: sentence("Z", long))
      expect(error_of("a\nb", "c\nd"))
        .to have_attributes(message: sentence("a b", "c d"), detail: sentence("a\nb", "c\nd"))
    end

    it "has a detail of valid UTF-8 whatever the zone and the error are written in" do
      error = error_of("\xFF".b, "é".encode(Encoding::UTF_16LE))
      expect(error.detail).to eq(sentence("\uFFFD", "é"))
      expect { JSON.generate(error.to_h) }.not_to raise_error
    end

    it "has U+FFFD for what a text in another encoding cannot say" do
      text = "\x82\xA0\x82".b.force_encoding(Encoding::Shift_JIS)
      expect(error_of("Z", text))
        .to have_attributes(message: sentence("Z", " "), detail: sentence("Z", "あ\uFFFD"))
    end

    it "keeps the printable ASCII of a text in an encoding Ruby cannot convert" do
      text = "a\xFF".b.force_encoding(Encoding::UTF_7)
      expect(error_of("Z", text))
        .to have_attributes(message: sentence("Z", "a "), detail: sentence("Z", "a\uFFFD"))
    end
  end

  describe "a text the engine wrote" do
    let(:long) { "a\n#{"x" * 300}" }

    # The sentence of `prefix` for the error `long`.
    def unreadable(prefix)
      have_attributes(code: "diagnostics_unreadable",
                      message: "#{prefix}a #{"x" * 198}...", detail: nil)
    end

    it "is quoted when the gem cannot read a result, with no detail" do
      allow(JSON).to receive(:parse).and_raise(JSON::ParserError, long)
      error = XlsxGraft::VerifyReport.call(0, "").error
      expect(error).to unreadable("the engine's result could not be read: ")
    end

    it "is quoted when the gem cannot read a book's diagnostics, with no detail" do
      capi = XlsxGraft::Capi.new(XlsxGraft::Library.open)
      allow(XlsxGraft::Capi).to receive(:new).and_return(capi)
      allow(JSON).to receive(:parse).and_raise(JSON::ParserError, long)
      error = XlsxGraft::XlsxReader.open_bytes(bytes) { nil }.error
      expect(error).to unreadable("the engine's diagnostics could not be read: ")
    end

    it "is one a gem cannot read when its error has no detail key" do
      json = '{"ok":false,"error":{"code":"io","message":"gone"},"diagnostics":[]}'
      expect(XlsxGraft::VerifyReport.call(0, json).error.code).to eq("diagnostics_unreadable")
    end
  end

  # Over random texts of the characters that make a quote differ: the message
  # is one line, and there is a detail exactly when it is not the whole.
  describe "for any text the gem quotes" do
    let(:alphabet) { ["a", " ", "é", "😀", "\n", "\u2028", "\u200D", "\e", "\xFF".b] }

    def random_text
      Array.new(rand(190..210)) { alphabet.sample.b }.join.force_encoding(Encoding::UTF_8)
    end

    it "keeps one line, and the whole in the detail when the message is not the whole" do
      300.times do
        text = rand < 0.5 ? random_text : "a" * rand(195..205)
        made = XlsxGraft.const_get(:StatusDiagnostic).quoting("io", text) { |shown| "(#{shown})" }
        whole = "(#{text.scrub("\uFFFD")})"
        expect(made.message).not_to match(/[\n\u2028]/)
        expect(made.detail).to eq(made.message == whole ? nil : whole)
      end
    end
  end
end
