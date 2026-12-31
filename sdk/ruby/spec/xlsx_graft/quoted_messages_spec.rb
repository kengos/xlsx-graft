# frozen_string_literal: true

require "json"

# The text of the caller in the message of an exception: on one line, without
# control characters, and cut at 200 characters.
RSpec.describe "XlsxGraft::Quoted" do
  include WriteSpy

  let(:bytes) { Workbook.xlsx(Workbook.worksheet("Data")) }
  let(:long) { "表" * 300 }
  let(:cut) { "#{"表" * 200}..." }

  # An object whose `inspect` is `text`.
  def inspected(text)
    Object.new.tap { |object| object.define_singleton_method(:inspect) { text } }
  end

  # An object whose `to_json` raises the error of JSON with `text`.
  def unwritable(text)
    Object.new.tap do |object|
      object.define_singleton_method(:to_json) { |*| raise JSON::GeneratorError, text }
    end
  end

  # A class whose name is `text`, which JSON quotes when it refuses an instance.
  def refused(text)
    Class.new.tap { |klass| klass.define_singleton_method(:to_s) { text } }.new
  end

  def message_of(type = ArgumentError)
    yield
    raise "nothing was raised"
  rescue type => e
    e.message
  end

  describe "what is given as a sheet" do
    it "is on one line and cut" do
      { "I\nJ" => "I J", " a\u202E " => " a  ", "x" * 200 => "x" * 200,
        "x" * 201 => "#{"x" * 200}...", "#{"x" * 199}😀y" => "#{"x" * 199}😀...",
        long => cut }.each do |text, shown|
        message = XlsxGraft::XlsxReader.open_bytes(bytes) do |book|
          message_of { book.sheet(inspected(text)) }
        end.value
        expect(message).to eq("a sheet is a name or an index from 0, not #{shown}")
      end
    end
  end

  describe "a path that is not UTF-8" do
    def path(text)
      inspected(text).tap { |path| path.define_singleton_method(:to_path) { "\xFF".b } }
    end

    it "is on one line and cut, as the output and as the input" do
      { "a\nb" => "a b", long => cut }.each do |text, shown|
        expected = "#{shown} is not UTF-8"
        expect(message_of { writer.create(path(text)) { nil } }).to eq(expected)
        expect(message_of { writer.open(path(text), "out.xlsx") { nil } }).to eq(expected)
        expect(message_of { writer.open("in.xlsx", path(text)) { nil } }).to eq(expected)
      end
    end

    it "is cut after what inspect escapes" do
      expect(message_of { writer.create("\xFF#{"x" * 300}".b) { nil } })
        .to eq("\"\\xFF#{"x" * 195}... is not UTF-8")
    end
  end

  describe "a zone Time does not take" do
    let(:refusal) { '"+HH:MM", "-HH:MM", "UTC" or "A".."I","K".."Z" expected for utc_offset: ' }

    def open_in(timezone)
      message_of { XlsxGraft::XlsxReader.open_bytes(bytes, timezone:) { nil } }
    end

    it "is the message of Time as it was, for a short String" do
      expect(open_in("Mars")).to eq("#{refusal}Mars")
    end

    it "is the message of Time on one line and cut, for a String" do
      expect(open_in("a\nb")).to eq("#{refusal}a b")
      expect(open_in(long)).to eq("#{refusal}#{"表" * (200 - refusal.length)}...")
      expect(open_in("x" * 300)).to eq("#{refusal}#{"x" * (200 - refusal.length)}...")
    end

    it "is the message of Time on one line, for an object Time takes as a String" do
      zone = Object.new
      %i[to_str to_s].each { |name| zone.define_singleton_method(name) { "a\nb" } }
      expect(open_in(zone)).to eq("#{refusal}a b")
    end

    it "keeps the error of Time as the cause" do
      XlsxGraft::XlsxReader.open_bytes(bytes, timezone: "a\nb") { nil }
    rescue ArgumentError => e
      expect(e.cause).to have_attributes(class: ArgumentError, message: end_with("a\nb"))
    end

    it "is the very ArgumentError a timezone object raised" do
      error = ArgumentError.new("a\n#{long}")
      zone = Object.new
      zone.define_singleton_method(:local_to_utc) { |_| raise error }
      expect { XlsxGraft::XlsxReader.open_bytes(bytes, timezone: zone) { nil } }
        .to(raise_error { |raised| expect(raised).to equal(error) })
    end

    it "quotes the object and the error of its method, each on one line and cut" do
      zone = inspected("I\n#{long}")
      text = "a\n#{long}"
      zone.define_singleton_method(:local_to_utc) { |_| raise TypeError, text }
      expect(open_in(zone)).to eq("timezone: I #{"表" * 198}... is no zone Time takes " \
                                  "(a #{"表" * 198}...)")
    end
  end

  describe "the error of JSON" do
    let(:text) { "a\n#{long}" }
    let(:shown) { "a #{"表" * 198}..." }

    it "is on one line and cut for an op" do
      create_book do |book|
        expect(message_of { book.add_sheet(refused(text)) })
          .to eq("the op cannot be written as JSON: #{shown}")
        expect(message_of { book.raw_op({ "op" => refused("a\nb") }) })
          .to eq("the op cannot be written as JSON: a b not allowed in JSON")
      end
    end

    it "is on one line and cut for a row method" do
      create_book do |book|
        rows = Object.new
        error = JSON::GeneratorError.new(text)
        rows.define_singleton_method(:each) { |&_| raise error }
        expect(message_of { book.rows("Sheet1", rows) })
          .to eq("the op cannot be written as JSON: #{shown}")
      end
    end

    it "is on one line and cut for a policy and a rule" do
      expected = "the policy or the rules cannot be written as JSON: #{shown}"
      policy = { max_entries: unwritable(text) }
      expect(message_of { XlsxGraft::Writer.new(policy:) }).to eq(expected)
      expect(message_of { XlsxGraft::Verifier.new(policy:) }).to eq(expected)
      expect(message_of { writer.create_bytes(targets: unwritable(text)) { nil } }).to eq(expected)
    end

    it "is on one line and cut for the options of a view" do
      viewer = XlsxGraft::Viewer.new
      expect(message_of { viewer.describe_sheet_bytes(bytes, range: unwritable(text)) })
        .to eq("the options cannot be written as JSON: #{shown}")
    end
  end
end
