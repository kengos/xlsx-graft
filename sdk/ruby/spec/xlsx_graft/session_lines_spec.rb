# frozen_string_literal: true

RSpec.describe XlsxGraft::SessionLines do
  describe ".create" do
    it "is the create op alone when neither a default nor a rule is given" do
      expect(described_class.create(default: nil, rules: {})).to eq(%({"op":"create"}))
    end

    it "adds the default with its keys in camelCase, and the rules as they are" do
      line = described_class.create(
        default: { font: { name: "Yu Gothic", size: 11 }, row_height: 20 },
        rules: { "targets" => ["excel >= 2016"], "failOn" => "warn" }
      )
      expect(line).to eq(
        %({"op":"create","default":{"font":{"name":"Yu Gothic","size":11},"rowHeight":20},) +
        %("rules":{"targets":["excel >= 2016"],"failOn":"warn"}})
      )
    end

    it "does not check that the default is a Hash" do
      expect(described_class.create(default: 5, rules: {})).to eq(%({"op":"create","default":5}))
    end

    it "raises ArgumentError for a default JSON cannot write" do
      expect { described_class.create(default: { size: Float::NAN }, rules: {}) }
        .to raise_error(ArgumentError)
    end
  end

  describe ".open" do
    it "is the open op, with the rules when given" do
      expect(described_class.open(rules: {})).to eq(%({"op":"open"}))
      expect(described_class.open(rules: { "parts" => { "allow" => ["macro"] } }))
        .to eq(%({"op":"open","rules":{"parts":{"allow":["macro"]}}}))
    end
  end

  describe ".save" do
    it "sends no properties when neither date is given" do
      expect(described_class.save).to eq(%({"op":"save"}))
    end

    it "sends the one date that is given" do
      expect(described_class.save(created: "2026-01-01T00:00:00Z"))
        .to eq(%({"op":"save","properties":{"created":"2026-01-01T00:00:00Z"}}))
      expect(described_class.save(modified: "2026-02-03T04:05:06Z"))
        .to eq(%({"op":"save","properties":{"modified":"2026-02-03T04:05:06Z"}}))
    end

    it "writes a Time in UTC to the second, and a String as it is" do
      jst = Time.new(2026, 12, 15, 9, 30, 15.9r, "+09:00")
      expect(described_class.save(created: jst, modified: "not a date"))
        .to eq(%({"op":"save","properties":{"created":"2026-12-15T00:30:15Z",) +
               %("modified":"not a date"}}))
    end
  end
end
