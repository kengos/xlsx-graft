# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteSession, "#rows" do
  include WriteSpy

  # The lines of the ops named `name` that the session sent, without their line breaks.
  def op_lines(name = "rows")
    sent[:chunks].join.lines(chomp: true).select { |line| line.start_with?(%({"op":"#{name}")) }
  end

  # For each op line: the first cell of its first row, and how many rows it holds.
  def first_cells_and_sizes(lines)
    lines.map do |line|
      rows = JSON.parse(line).fetch("rows")
      [rows.first.fetch("cells").first, rows.size]
    end
  end

  describe "rows of many elements" do
    let(:rows) { Array.new(100_000) { |number| [number] } }
    let(:result) do
      create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows, columns: [{ type: "number" }])
      end
    end
    let(:head) { '{"op":"rows","sheet":"Sheet1","columns":[{"type":"number"}],"rows":[' }

    it "sends them as op lines of at most 65,536 bytes, each holding only its own rows" do
      expect(result).to accepted([sheet_of("Sheet1", true, 1, 100_000)])
      lines = op_lines
      expect(lines.map(&:bytesize).max).to eq(65_536)
      expect(lines).to all(start_with(head))
      expect(first_cells_and_sizes(lines)).to eq(
        [[0, 3916], [3916, 3851], [7767, 3761], [11_528, 3637], [15_165, 3637], [18_802, 3637],
         [22_439, 3637], [26_076, 3637], [29_713, 3637], [33_350, 3637], [36_987, 3637],
         [40_624, 3637], [44_261, 3637], [47_898, 3637], [51_535, 3637], [55_172, 3637],
         [58_809, 3637], [62_446, 3637], [66_083, 3637], [69_720, 3637], [73_357, 3637],
         [76_994, 3637], [80_631, 3637], [84_268, 3637], [87_905, 3637], [91_542, 3637],
         [95_179, 3637], [98_816, 1184]]
      )
    end
  end

  describe "rows given in several op lines" do
    let(:rows) do
      Array.new(10_000) { |number| [number] }.tap do |list|
        list[8000] = { row: 8001, cells: [8000] }
      end
    end

    it "numbers the rows that leave out `row` on from one op line to the next, and takes a " \
       "`row` in a later op line" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows)
      end
      expect(result).to accepted([sheet_of("Sheet1", true, 1, 10_000)])
      expect(first_cells_and_sizes(op_lines)).to eq([[0, 3918], [3918, 3852], [7770, 2230]])
      expect(op_lines.last).to include('{"row":8001,"cells":[8000]}')
    end

    it "sends the same op lines as with no policy, as the size the SDK chooses is smaller " \
       "than the policy's limit of 1,000,000 bytes" do
      writer = XlsxGraft::Writer.new(policy: { max_ops_line_bytes: 1_000_000 })
      result = writer.create_bytes do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows)
      end
      expect(result).to accepted([sheet_of("Sheet1", true, 1, 10_000)])
      expect(first_cells_and_sizes(op_lines)).to eq([[0, 3918], [3918, 3852], [7770, 2230]])
    end

    it "continues appendRows after the last row the sheet had and the rows before" do
      result = open_book { |book| book.append_rows("Sheet1", Array.new(10_000) { |n| [n] }) }
      expect(result).to accepted([sheet_of("Sheet1", false, 9, 10_008, "appendRows")],
                                 styles_of(4, 0))
      expect(first_cells_and_sizes(op_lines("appendRows")))
        .to eq([[0, 3917], [3917, 3852], [7769, 2231]])
    end

    it "continues replaceRows from the last row of the op line before it" do
      result = open_book { |book| book.replace_rows("Sheet1", Array.new(10_000) { |n| [n] }) }
      expect(result).to accepted([sheet_of("Sheet1", false, 1, 10_000, "replaceRows")],
                                 styles_of(4, 0))
      expect(first_cells_and_sizes(op_lines("replaceRows")))
        .to eq([[0, 3917], [3917, 3852], [7769, 2231]])
    end
  end

  describe "rows that are empty" do
    it "sends an op line without rows, which removes the rows of a sheet replaceRows writes on" do
      result = open_book { |book| book.replace_rows("Sheet1", []) }
      expect(result).to accepted([sheet_of("Sheet1", false, nil, nil, "replaceRows")],
                                 styles_of(4, 0))
      expect(sent[:chunks]).to eq(
        chunks_of([open_line], ['{"op":"replaceRows","sheet":"Sheet1","rows":[]}'], [opened_save])
      )
    end
  end

  describe "rows that have no `each`" do
    it "sends the value as the value of rows and the engine refuses it" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", nil)
      end
      expect(result).to stopped_at(1, "the op has a value that is not an array",
                                   args: ["wrong_type", "rows", "an array"], line: 3,
                                   pointer: "/rows")
      expect(sent[:chunks]).to eq(
        chunks_of([create_line, '{"op":"addSheet","name":"Sheet1"}'],
                  ['{"op":"rows","sheet":"Sheet1","rows":null}'])
      )
    end
  end

  describe "rows the engine refuses" do
    let(:reads) { [] }
    let(:endless) do
      # Bounded, so that a bug ends the example in place of running for ever.
      Enumerator.new do |yielder|
        1_000_000.times do |number|
          reads << number
          yielder << (number.zero? ? [{ bogus: 1 }] : [number])
        end
      end
    end

    it "reads one row past the op line the engine stopped at, and no more, and says it is item 0" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", endless)
      end
      expect(result).to stopped_at(1, "the op has a key it does not take",
                                   args: ["unknown_key", "rows", ""], line: 3,
                                   pointer: "/rows/0/cells/0", item: 0)
      expect(reads.size).to eq(3918)
      expect(op_lines.size).to eq(1)
      expect(JSON.parse(op_lines.first).fetch("rows").size).to eq(3917)
    end

    it "says which element the engine stopped at, counted over all the op lines" do
      list = Array.new(6000) { |number| [number] }.tap { |rows| rows[5000] = [{ bogus: 1 }] }
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", list)
      end
      expect(result).to stopped_at(1, "the op has a key it does not take",
                                   args: ["unknown_key", "rows", ""], line: 4,
                                   pointer: "/rows/1082/cells/0", item: 5000)
      expect(first_cells_and_sizes(op_lines)).to eq([[0, 3918], [3918, 2082]])
    end

    it "does not call `each` of rows given after an op the SDK holds and has not sent, " \
       "which the engine refuses" do
      rows = instance_double(Array)
      allow(rows).to receive(:each).and_raise("rows were read")
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.raw_op({ "op" => "addSheet" })
        %i[rows append_rows replace_rows].each { |name| book.public_send(name, "Sheet1", rows) }
      end
      expect(result).to stopped_at(1, "the op has no `name`", args: %w[required addSheet name],
                                                              line: 3)
      expect(rows).not_to have_received(:each)
    end
  end

  describe "rows the engine refuses in a later op line" do
    let(:writer) { XlsxGraft::Writer.new(policy: { max_ops_line_bytes: 1000 }) }
    let(:reads) { [] }
    let(:endless) do
      # Bounded, so that a bug ends the example in place of running for ever.
      Enumerator.new do |yielder|
        300.times do |number|
          reads << number
          yielder << (number == 150 ? [{ bogus: 1 }] : [1])
        end
      end
    end

    it "sends each op line when it is complete, and reads one row past the line the " \
       "engine stopped at" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", endless)
      end
      expect(result).to stopped_at(1, "the op has a key it does not take",
                                   args: ["unknown_key", "rows", ""], line: 5,
                                   pointer: "/rows/14/cells/0", item: 150)
      expect(op_lines.map { |line| JSON.parse(line).fetch("rows").size }).to eq([68, 68, 67])
      expect(reads.size).to eq(204)
    end
  end

  describe "an op line larger than the policy takes" do
    let(:writer) { XlsxGraft::Writer.new(policy: { max_ops_line_bytes: 1000 }) }
    let(:reads) { [] }
    let(:rows) do
      list = ([[1]] * 50) + [["x" * 2000]] + ([[2]] * 5)
      Enumerator.new { |yielder| list.each { |row| yielder << row.tap { reads << row } } }
    end

    it "keeps the op lines to the policy's limit, sends a row larger than the " \
       "limit in an op line of its own, and reads no more rows" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows)
      end
      expect(result).to stopped_at(1, "the line is longer than the 1000 bytes an op may take",
                                   args: ["too_large", "", "1000"], line: 4, pointer: nil)
      expect(op_lines.map(&:bytesize)).to eq([739, 2054])
      expect(op_lines.map { |line| JSON.parse(line).fetch("rows").size }).to eq([50, 1])
      expect(reads.size).to eq(52)
    end
  end

  describe "a cell the SDK refuses in the middle of the rows" do
    let(:rows) { Array.new(4000) { |number| [number] } + [[Object.new]] }

    it "has sent the op lines completed before the cell, and saves nothing when the error " \
       "leaves the block" do
      expect do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.rows("Sheet1", rows)
        end
      end.to raise_error(ArgumentError, /a cell is nil/)
      lines = sent[:chunks].map { |chunk| chunk.lines.map { |line| JSON.parse(line) } }
      expect(lines.map { |chunk| chunk.map { |line| line.fetch("op") } })
        .to eq([%w[create addSheet], %w[rows]])
      expect(sent[:finishes]).to eq([])
      given = lines.last.last["rows"]
      expect([given.size, given.last]).to eq([3918, { "cells" => [3917] }])
    end
  end

  describe "rows given after the block has ended" do
    it "raises ClosedError without calling `each` of the rows" do
      rows = instance_double(Array)
      allow(rows).to receive(:each).and_raise("rows were read")
      book = nil
      create_book { |given| book = given }
      expect { book.rows("Sheet1", rows) }.to raise_error(XlsxGraft::ClosedError)
      expect(rows).not_to have_received(:each)
    end
  end

  describe "a cell the SDK refuses, which the block rescues" do
    let(:rows) { Array.new(4000) { |number| [number == 3950 ? :symbol : number] } }

    it "has sent the op lines completed before it, and not the rows read after the last of them" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        begin
          book.rows("Sheet1", rows)
        rescue ArgumentError
          nil
        end
      end
      expect(result).to accepted([sheet_of("Sheet1", true, 1, 3918)])
      expect(first_cells_and_sizes(op_lines)).to eq([[0, 3918]])
    end
  end

  describe "rows whose own `each` raises, which the block rescues" do
    let(:rows) do
      Enumerator.new do |yielder|
        4000.times { |number| yielder << [number] }
        raise "the source failed"
      end
    end

    it "has sent the op lines completed before the error, and not the rows read after them" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        begin
          book.rows("Sheet1", rows)
        rescue RuntimeError
          nil
        end
      end
      expect(result).to accepted([sheet_of("Sheet1", true, 1, 3918)])
      expect(first_cells_and_sizes(op_lines)).to eq([[0, 3918]])
    end
  end

  describe "a value JSON cannot write in the rows" do
    it "raises ArgumentError, and sends the ops the block calls after the error" do
      create_book do |book|
        expect { book.rows("Sheet1", [[Float::NAN]]) }
          .to raise_error(ArgumentError, /the op cannot be written as JSON/)
        book.add_sheet("Two")
      end
      expect(sent[:chunks]).to eq(
        chunks_of([create_line], ['{"op":"addSheet","name":"Two"}', created_save])
      )
    end
  end
end
