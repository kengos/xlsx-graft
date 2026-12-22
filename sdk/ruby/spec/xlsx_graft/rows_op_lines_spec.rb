# frozen_string_literal: true

RSpec.describe XlsxGraft::RowsOpLines do
  # The lines the method yields, each with the number of the element of `rows` it starts at.
  # The Strings are kept as they are yielded, to show a later line does not change them.
  def lines_of(name, rows, columns: nil, limit: 65_536)
    lines = []
    described_class.each(name, "S", rows, columns, limit:) { |json, first| lines << [json, first] }
    lines
  end

  # An object that has `each` and is not an Enumerable, and counts the elements it gives.
  def counting(rows, reads)
    Class.new do
      define_method(:each) do |&block|
        rows.each do |row|
          reads << row
          block.call(row)
        end
      end
    end.new
  end

  describe ".each" do
    it "yields one line for rows that fit, with the keys in the order op, sheet, columns, rows" do
      lines = lines_of("appendRows", [["a", 1], { row: 5, cells: [nil] }, [2]],
                       columns: [{ type: "string", number_format: "0" }])
      expect(lines).to eq(
        [['{"op":"appendRows","sheet":"S","columns":[{"type":"string","numberFormat":"0"}],' \
          '"rows":[{"cells":["a",1]},{"row":5,"cells":[null]},{"cells":[2]}]}', 0]]
      )
    end

    it "leaves out the columns that are nil" do
      expect(lines_of("rows", [[1]]))
        .to eq([['{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}', 0]])
    end

    it "sends a row that is neither an Array nor a Hash as it is, and a Hash row whose " \
       "cells are not an Array as it is" do
      expect(lines_of("rows", [nil, 5, { cells: nil }])).to eq(
        [['{"op":"rows","sheet":"S","rows":[null,5,{"cells":null}]}', 0]]
      )
    end

    it "yields one line without rows for rows that are empty" do
      expect(lines_of("replaceRows", [])).to eq([['{"op":"replaceRows","sheet":"S","rows":[]}', 0]])
    end

    it "yields the one line that sends the value of rows as it is for rows without `each`" do
      expect(lines_of("rows", nil, columns: [{ type: "string" }])).to eq(
        [['{"op":"rows","sheet":"S","columns":[{"type":"string"}],"rows":null}', 0]]
      )
      expect(lines_of("rows", 5)).to eq([['{"op":"rows","sheet":"S","rows":5}', 0]])
    end

    it "reads rows that have `each` and are not an Enumerable" do
      reads = []
      expect(lines_of("rows", counting([[1], [2]], reads))).to eq(
        [['{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}', 0]]
      )
      expect(reads).to eq([[1], [2]])
    end

    it "closes a line before the row that would take it past the limit, and numbers each " \
       "line by the element it starts at" do
      # A line of two rows is 62 bytes, one of three rows is 76.
      expect(lines_of("rows", [[1], [2], [3], [4], [5]], limit: 75)).to eq(
        [['{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}', 0],
         ['{"op":"rows","sheet":"S","rows":[{"cells":[3]},{"cells":[4]}]}', 2],
         ['{"op":"rows","sheet":"S","rows":[{"cells":[5]}]}', 4]]
      )
    end

    it "keeps a line of exactly the limit and splits when the limit is one byte less" do
      rows = [[1], [2], [3]]
      expect(lines_of("rows", rows, limit: 62).map(&:last)).to eq([0, 2])
      expect(lines_of("rows", rows, limit: 61).map(&:last)).to eq([0, 1, 2])
    end

    it "yields a row that alone is larger than the limit as a line of its own" do
      expect(lines_of("rows", [[1], ["x" * 40], [2]], limit: 60)).to eq(
        [['{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}', 0],
         ["{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[\"#{"x" * 40}\"]}]}", 1],
         ['{"op":"rows","sheet":"S","rows":[{"cells":[2]}]}', 2]]
      )
    end

    it "counts the limit in bytes, not characters" do
      # "あ" is 3 bytes: a line of one such row is 33 + 17 + 2 = 52 bytes, two rows 70.
      rows = [["あ"], ["あ"]]
      expect(lines_of("rows", rows, limit: 69).map(&:last)).to eq([0, 1])
      expect(lines_of("rows", rows, limit: 70).map(&:last)).to eq([0])
    end

    it "reads one row past the line yielded to the block, and no more, once the block leaves" do
      reads = []
      yielded = []
      described_class.each("rows", "S", counting((0...1000).map { |n| [n] }, reads), nil,
                           limit: 62) do |json, first|
        yielded << [json, first]
        break if yielded.size == 1
      end
      expect(yielded).to eq([['{"op":"rows","sheet":"S","rows":[{"cells":[0]},{"cells":[1]}]}', 0]])
      expect(reads).to eq([[0], [1], [2]])
    end

    it "raises ArgumentError for a cell it refuses, after it yielded the lines before it" do
      yielded = []
      rows = [[1], [2], [3], [Object.new]]
      expect do
        described_class.each("rows", "S", rows, nil, limit: 62) { |json, _| yielded << json }
      end.to raise_error(ArgumentError, /a cell is nil/)
      expect(yielded).to eq(['{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}'])
    end
  end
end
