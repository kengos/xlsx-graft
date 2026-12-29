# frozen_string_literal: true

RSpec.describe XlsxGraft::TimeOfDay do
  let(:output) { File.join(Dir.mktmpdir, "out.xlsx") }

  after { FileUtils.remove_entry(File.dirname(output)) }

  # What the reader gives for a time of these parts written into a workbook,
  # or the codes of the diagnostics when it is not written.
  def written_and_read(**)
    result = write(**)
    return result.diagnostics.map(&:code) unless result.success?

    XlsxGraft::XlsxReader.open(output) { |book| book.sheet(0).each_row.first.values.first }.value
  end

  def write(**parts)
    XlsxGraft::Writer.new.create(output) do |book|
      book.add_sheet("Sheet1")
      book.style("Time", number_format: "hh:mm:ss.000")
      time = described_class.new(hour: 7, minute: 5, second: 3, millisecond: 9, **parts)
      book.cell("Sheet1", "A1", time, style: "Time")
    end
  end

  def refuse(message)
    raise_error(ArgumentError, message)
  end

  describe "written into a workbook" do
    it "is read back as the same time, the first and the last of a day included" do
      [[0, 0, 0, 0], [7, 5, 3, 9], [23, 59, 59, 999]].each do |hour, minute, second, millisecond|
        parts = { hour:, minute:, second:, millisecond: }
        expect(written_and_read(**parts)).to eq(described_class.new(**parts))
      end
    end

    { { hour: 1.5 } => "hour: is an Integer from 0 to 23, not Float",
      { hour: 7.0 } => "hour: is an Integer from 0 to 23, not Float",
      { hour: "010" } => "hour: is an Integer from 0 to 23, not String",
      { hour: "7" } => "hour: is an Integer from 0 to 23, not String",
      { hour: 25 } => "hour: is an Integer from 0 to 23, not 25",
      { millisecond: 1000 } => "millisecond: is an Integer from 0 to 999, not 1000" }
      .each do |parts, message|
        it "raises ArgumentError for #{parts}, and writes no file" do
          expect { written_and_read(**parts) }.to refuse(message)
          expect(File.exist?(output)).to be(false)
        end
      end
  end

  describe ".new" do
    { hour: 23, minute: 59, second: 59, millisecond: 999 }.each do |part, last|
      it "takes #{part}: from 0 to #{last}, and refuses the Integers around them" do
        time = described_class.new(hour: 1, minute: 2, second: 3, millisecond: 4)
        [0, last].each do |value|
          expect(described_class.new(**time.to_h, part => value).to_h)
            .to eq({ hour: 1, minute: 2, second: 3, millisecond: 4, part => value })
        end
        [-1, last + 1].each do |value|
          expect { described_class.new(**time.to_h, part => value) }
            .to refuse("#{part}: is an Integer from 0 to #{last}, not #{value}")
        end
      end

      it "refuses a #{part}: that is not an Integer, by its class" do
        { nil => "NilClass", "7" => "String", 7.0 => "Float", 1r => "Rational",
          true => "TrueClass" }.each do |value, name|
          parts = { hour: 1, minute: 2, second: 3, millisecond: 4, part => value }
          expect { described_class.new(**parts) }
            .to refuse("#{part}: is an Integer from 0 to #{last}, not #{name}")
        end
      end
    end

    it "gives an Integer of up to 20 digits, and the number of digits of a longer one" do
      { (10**20) - 1 => "99999999999999999999", 1 - (10**20) => "-99999999999999999999",
        10**20 => "one of 21 digits", -(10**20) => "one of 21 digits",
        10**400 => "one of 401 digits" }.each do |hour, named|
        expect { described_class.new(hour:, minute: 0, second: 0, millisecond: 0) }
          .to refuse("hour: is an Integer from 0 to 23, not #{named}")
      end
    end

    it "names the first of several parts it refuses, in the order of the parts" do
      expect { described_class.new(24, 60, 60, 1000) }.to refuse(/\Ahour: /)
      expect { described_class.new(23, 60, 60, 1000) }.to refuse(/\Aminute: /)
      expect { described_class.new(23, 59, 60, 1000) }.to refuse(/\Asecond: /)
    end

    it "checks positional arguments" do
      expect(described_class.new(23, 59, 58, 999))
        .to have_attributes(hour: 23, minute: 59, second: 58, millisecond: 999)
      expect { described_class.new(1, 2, 3, 1000) }
        .to refuse("millisecond: is an Integer from 0 to 999, not 1000")
    end

    it "takes String keys, and checks their values" do
      parts = { "hour" => 1, "minute" => 2, "second" => 3, "millisecond" => 4 }
      expect(described_class.new(**parts)).to eq(described_class.new(1, 2, 3, 4))
      expect { described_class.new(**parts, "minute" => 60) }
        .to refuse("minute: is an Integer from 0 to 59, not 60")
    end

    it "keeps the messages of Data for keywords and arguments missing or unknown" do
      expect { described_class.new(hour: 25) }
        .to refuse("missing keywords: :minute, :second, :millisecond")
      expect { described_class.new(1, 2, 3) }.to refuse("missing keyword: :millisecond")
      expect { described_class.new(hour: 1, minute: 2, second: 3, millisecond: 4, zone: 5) }
        .to refuse("unknown keyword: :zone")
      expect { described_class.new(1, 2, 3, 4, 5) }
        .to refuse("wrong number of arguments (given 5, expected 0..4)")
    end
  end

  describe "#with" do
    let(:time) { described_class.new(1, 2, 3, 4) }

    it "changes a part, given by a Symbol or a String key" do
      expect(time.with(hour: 23)).to eq(described_class.new(23, 2, 3, 4))
      expect(time.with("hour" => 23)).to eq(described_class.new(23, 2, 3, 4))
    end

    it "checks the part it changes" do
      expect { time.with(second: 60) }.to refuse("second: is an Integer from 0 to 59, not 60")
      expect { time.with("hour" => "5") }.to refuse("hour: is an Integer from 0 to 23, not String")
    end
  end
end
