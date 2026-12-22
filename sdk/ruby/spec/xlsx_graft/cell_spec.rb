# frozen_string_literal: true

RSpec.describe XlsxGraft::Cell do
  %i[string number bool date time datetime duration error value].each do |tag|
    describe ".#{tag}" do
      it "returns a frozen Hash of the tag alone, or the tag and the style" do
        plain = described_class.public_send(tag, "v")
        styled = described_class.public_send(tag, "v", style: "Head")
        expect(plain).to eq({ tag => "v" })
        expect(plain).to be_frozen
        expect(styled).to eq({ tag => "v", style: "Head" })
        expect(styled.keys).to eq([tag, :style])
        expect(styled).to be_frozen
      end
    end
  end

  describe ".value" do
    it "keeps the tag key for nil, which is an empty cell" do
      expect(described_class.value(nil)).to eq({ value: nil })
    end
  end

  describe ".number" do
    it "returns a Date given to it as it is" do
      date = Date.new(2026, 12, 15)
      expect(described_class.number(date)).to eq({ number: date })
    end
  end

  describe ".formula" do
    it "keeps the formula key for nil and leaves out the keywords that are nil" do
      expect(described_class.formula(nil)).to eq({ formula: nil })
      expect(described_class.formula("x")).to eq({ formula: "x" })
      expect(described_class.formula("x")).to be_frozen
    end

    it "returns the keys in the order formula, result, array and style" do
      cell = described_class.formula("x", style: "H", array: "A1:A3", result: 6)
      expect(cell).to eq({ formula: "x", result: 6, array: "A1:A3", style: "H" })
      expect(cell.keys).to eq(%i[formula result array style])
      expect(cell).to be_frozen
    end

    it "keeps a result that is false" do
      cell = described_class.formula("A1>2", result: false)
      expect(cell).to eq({ formula: "A1>2", result: false })
    end

    it "returns the formula with a result and a style" do
      expect(described_class.formula("SUM(B2:B9)", result: 6, style: "Head"))
        .to eq({ formula: "SUM(B2:B9)", result: 6, style: "Head" })
    end
  end
end
