# frozen_string_literal: true

# `Quoted`, how a message quotes text of the caller: on one line, and cut.
RSpec.describe "XlsxGraft::Quoted" do
  def of(text)
    XlsxGraft.const_get(:Quoted).of(text)
  end

  it "is not part of the gem's public names" do
    expect { XlsxGraft::Quoted }.to raise_error(NameError, /private constant/)
  end

  it "writes each run of hidden characters as one space" do
    ["\e", "\r\n\t", "\u0000", "\u202E", "\u200D", "\uE000", "\u0378", "\u2028", "\u2029",
     "\n\u202E\uE000\u2028\u2029"].each do |hidden|
      expect(of("a#{hidden}b")).to eq("a b")
    end
  end

  it "leaves a short plain text as it is, spaces at the ends too" do
    ["", "  a  b ", "\u00A0a\u3000", "表 é e\u0301 😀 'a' \"b\" ~1/0", "x" * 200,
     "😀" * 200].each do |text|
      expect(of(text)).to eq(text)
    end
  end

  it "cuts after 200 characters, never through one" do
    { "x" * 201 => "#{"x" * 200}...",
      "表" * 1000 => "#{"表" * 200}...",
      "#{"x" * 199}😀y" => "#{"x" * 199}😀...",
      "😀" * 201 => "#{"😀" * 200}...",
      "#{"x" * 199}e\u0301" => "#{"x" * 199}e...",
      " #{"x" * 199} " => " #{"x" * 199}..." }.each do |text, expected|
      expect(of(text)).to eq(expected)
    end
  end

  it "makes the spaces before it cuts" do
    expect(of("a#{"\n" * 300}b")).to eq("a b")
    expect(of("a\r\n" * 150)).to eq("#{"a " * 100}...")
  end

  it "reads a BINARY text as UTF-8 and converts one of another encoding" do
    [["表\n".b, "表 "], ["表\n".encode("UTF-16LE"), "表 "], ["表\n".encode("Shift_JIS"), "表 "],
     ["é\u0085".b, "é "], [("表" * 201).b, "#{"表" * 200}..."]].each do |text, expected|
      expect(of(text)).to have_attributes(to_s: expected, encoding: Encoding::UTF_8)
    end
  end

  it "keeps the printable ASCII alone of a text it cannot read as characters" do
    utf7 = "a+\n".dup.force_encoding("UTF-7")
    [["a\xFF\n表b", "a b"], ["a\x7F\xFFb", "a b"], ["a\xED\xA0\x80b".b, "a b"], [utf7, "a+ "],
     ["a\x00\x00\xD8".dup.force_encoding("UTF-16LE"), "a "],
     ["\x82\xA0\x82".dup.force_encoding("Shift_JIS"), " "],
     ["#{"x" * 201}\xFF", "#{"x" * 200}..."]].each do |text, expected|
      expect(of(text)).to have_attributes(to_s: expected, encoding: Encoding::UTF_8)
    end
  end

  it "does not change the text it is given" do
    text = "表\n".b
    expect { of(text) }.not_to(change { [text.bytes, text.encoding] })
  end

  it "quotes what is not a String by its to_s" do
    expect(of(nil)).to eq("")
  end

  describe "of any text" do
    let(:plain) { ["a", " ", "表", "é", "😀", "."] }
    let(:hidden) { ["\n", "\r", "\u0000", "\e", "\u202E", "\u2028"] }
    let(:random) { Random.new(404) }

    def text(alphabet)
      Array.new(random.rand(500)) { alphabet.sample(random:) }.join
    end

    it "is one line of at most 203 characters" do
      500.times do
        out = of(text(plain + hidden))
        expect(out).to have_attributes(valid_encoding?: true, length: be <= 203)
        expect(out).not_to match(/[\p{C}\p{Zl}\p{Zp}]/)
      end
    end

    it "is one line of at most 203 characters for any bytes" do
      500.times do
        out = of(random.bytes(random.rand(500)))
        expect(out).to have_attributes(valid_encoding?: true, length: be <= 203)
        expect(out).not_to match(/[\p{C}\p{Zl}\p{Zp}]/)
      end
    end

    it "is a plain text of at most 200 characters itself, and its start when longer" do
      500.times do
        given = text(plain)
        expect(of(given)).to eq(given.length <= 200 ? given : "#{given[0, 200]}...")
      end
    end
  end
end
