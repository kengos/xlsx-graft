# frozen_string_literal: true

RSpec.describe XlsxGraft::TaggedCell do
  describe ".call" do
    it "wraps a value that is not a Hash in the value tag" do
      expect(described_class.call(5)).to eq({ "value" => 5 })
      expect(described_class.call(nil)).to eq({ "value" => nil })
      expect(described_class.call("a")).to eq({ "value" => "a" })
    end

    it "returns a Date, a Time and a Hash as a Hash keyed by their tag" do
      expect(described_class.call(Date.new(2026, 12, 15))).to eq({ "date" => "2026-12-15" })
      expect(described_class.call(Time.new(2026, 12, 15, 1, 2, 3, "+09:00")))
        .to eq({ "datetime" => "2026-12-15T01:02:03.000" })
      expect(described_class.call(XlsxGraft::Cell.string("a"))).to eq({ "string" => "a" })
    end

    it "adds the style to a wrapped value, to a Date's Hash and to a given Hash" do
      expect(described_class.call(5, style: "H")).to eq({ "value" => 5, "style" => "H" })
      expect(described_class.call(Date.new(2026, 12, 15), style: "Day"))
        .to eq({ "date" => "2026-12-15", "style" => "Day" })
      expect(described_class.call({ formula: "x" }, style: "H"))
        .to eq({ "formula" => "x", "style" => "H" })
    end

    it "raises ArgumentError when the cell has a style and style: is given too" do
      message = "the cell has a style and style: is given too; give one of them"
      expect { described_class.call(XlsxGraft::Cell.string("a", style: "H"), style: "X") }
        .to raise_error(ArgumentError, message)
      expect { described_class.call({ style: nil }, style: "X") }
        .to raise_error(ArgumentError, message)
      expect { described_class.call({ "string" => "a", "style" => "H" }, style: "X") }
        .to raise_error(ArgumentError, message)
    end

    it "keeps the style of the cell when style: is nil" do
      expect(described_class.call(XlsxGraft::Cell.string("a", style: "H")))
        .to eq({ "string" => "a", "style" => "H" })
    end
  end
end
