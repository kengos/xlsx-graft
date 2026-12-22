# frozen_string_literal: true

RSpec.describe XlsxGraft::CellJson do
  describe ".call" do
    it "returns nil, a String, an Integer, a Float, true and false as they are" do
      expect([nil, "a", 3, 1.5, true, false].map { |value| described_class.call(value) })
        .to eq([nil, "a", 3, 1.5, true, false])
    end

    it "writes a Time as its own wall-clock time to the millisecond, with no zone" do
      time = Time.new(2026, 12, 15, 9, 5, 7.25r, "+09:00")
      expect(described_class.call(time)).to eq({ "datetime" => "2026-12-15T09:05:07.250" })
    end

    it "truncates the fraction of a second of a Time to milliseconds" do
      time = Time.new(2026, 12, 15, 23, 59, 7.9996r, "+09:00")
      expect(described_class.call(time)).to eq({ "datetime" => "2026-12-15T23:59:07.999" })
    end

    it "writes a Date, a TimeOfDay and a CellError by their tags" do
      expect(described_class.call(Date.new(2026, 1, 2))).to eq({ "date" => "2026-01-02" })
      time = XlsxGraft::TimeOfDay.new(hour: 7, minute: 5, second: 3, millisecond: 9)
      expect(described_class.call(time)).to eq({ "time" => "07:05:03.009" })
      expect(described_class.call(XlsxGraft::CellError.new(text: "#N/A")))
        .to eq({ "error" => "#N/A" })
    end

    it "writes a Hash with its keys as Strings in camelCase and its values as they are" do
      expect(described_class.call({ formula: "SUM(A1)", result: 6, number_format: 1 }))
        .to eq({ "formula" => "SUM(A1)", "result" => 6, "numberFormat" => 1 })
      expect(described_class.call({ number_format: 1 })).to eq({ "numberFormat" => 1 })
      expect(described_class.call({ "numberFormat" => 1 })).to eq({ "numberFormat" => 1 })
    end

    it "camelizes the keys of every Hash inside a Hash, in an Array or not" do
      expect(described_class.call({ value: { a_b: 1 }, list: [{ c_d: 2 }] }))
        .to eq({ "value" => { "aB" => 1 }, "list" => [{ "cD" => 2 }] })
    end

    it "writes a Hash of Cell.* with Strings as keys" do
      cell = XlsxGraft::Cell.formula("SUM(B2:B9)", result: 6, style: "Head")
      expect(described_class.call(cell))
        .to eq({ "formula" => "SUM(B2:B9)", "result" => 6, "style" => "Head" })
    end

    it "does not convert a Date inside a Hash" do
      expect(described_class.call({ date: Date.new(2026, 12, 15) }))
        .to eq({ "date" => Date.new(2026, 12, 15) })
    end

    it "raises ArgumentError naming the class of a value the table does not list" do
      message = "a cell is nil, a String, an Integer, a Float, true, false, a Date, a Time, " \
                "an XlsxGraft::TimeOfDay, an XlsxGraft::CellError or a Hash, not "
      { Symbol => :a, Rational => 1r / 3, Array => [1],
        DateTime => DateTime.new(2026, 12, 15, 1, 2, 3) }.each do |klass, value|
        expect { described_class.call(value) }.to raise_error(ArgumentError, "#{message}#{klass}")
      end
    end
  end
end
