# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteHandle do
  let(:call) do
    instance_double(XlsxGraft::WriteCall, chunk: 0, finish: 0, result: [0, "{}"],
                                          workbook: [0, nil], close: 0)
  end
  let(:handle) { described_class.new(call, 77, %({"op":"create"})) }
  let(:big) { "x" * 65_000 }

  describe "#line" do
    it "keeps lines until 64 KiB are held, then sends them in one chunk" do
      handle.line(%({"a":"#{big}"}))
      expect(call).not_to have_received(:chunk)
      handle.line(%({"b":"#{big}"}))
      expect(call).to have_received(:chunk)
        .with(77, %({"op":"create"}\n{"a":"#{big}"}\n{"b":"#{big}"}\n)).once
    end

    it "sends the lines once exactly 64 KiB are held" do
      # The create line is 15 bytes and a line break; the line added is 65,519
      # bytes and a line break, so 65,536 bytes (64 KiB) are held.
      handle.line("x" * 65_519)
      expect(call).to have_received(:chunk)
        .with(77, %({"op":"create"}\n#{"x" * 65_519}\n)).once
    end

    it "holds the lines while they are one byte short of 64 KiB" do
      handle.line("x" * 65_518)
      expect(call).not_to have_received(:chunk)
    end

    it "sends nothing after the session has stopped" do
      allow(call).to receive(:chunk).and_return(12)
      expect(handle.stopped?).to be(true)
      handle.line(%({"a":1}))
      expect(handle.stopped?).to be(true)
      expect(call).to have_received(:chunk).once
    end

    it "raises ClosedError once closed" do
      handle.close
      expect { handle.line("{}") }.to raise_error(XlsxGraft::ClosedError)
    end
  end

  describe "#stopped?" do
    it "sends the held lines first and is false when the engine took them" do
      handle.line(%({"a":1}))
      expect(handle.stopped?).to be(false)
      expect(call).to have_received(:chunk).with(77, %({"op":"create"}\n{"a":1}\n)).once
    end

    it "does not send when nothing is held" do
      handle.stopped?
      handle.stopped?
      expect(call).to have_received(:chunk).once
    end

    it "is true when the engine ended the session, and raises ClosedError once closed" do
      allow(call).to receive(:chunk).and_return(12)
      expect(handle.stopped?).to be(true)
      handle.close
      expect { handle.stopped? }.to raise_error(XlsxGraft::ClosedError)
    end

    it "is true for a status that is not OK, such as a panic" do
      allow(call).to receive(:chunk).and_return(2)
      expect(handle.stopped?).to be(true)
    end
  end

  describe ".line_bytes_within" do
    it "is 64 KiB, or the policy's limit when the policy's value is smaller" do
      limits = [nil, 1000, 65_536, 65_537, 1_048_576].map do |max|
        described_class.line_bytes_within(max)
      end
      expect(limits).to eq([65_536, 1000, 65_536, 65_536, 65_536])
    end
  end

  describe "#line_bytes" do
    it "is 65,536 unless the handle is given another limit" do
      expect(handle.line_bytes).to eq(65_536)
      expect(described_class.new(call, 77, "{}", line_bytes: 1000).line_bytes).to eq(1000)
    end
  end

  describe "#first_item_at" do
    it "names the element the op line the engine stopped at starts at, nil for the others" do
      handle.line(%({"op":"rows"}), number: 0, first_item: 0)
      handle.line(%({"op":"rows"}), number: 0, first_item: 40)
      handle.line(%({"op":"cell"}), number: 1)
      allow(call).to receive(:chunk).and_return(12)
      expect(handle.stopped?).to be(true)
      expect([0, 1, 2, 3, 4, 5].map { |line| handle.first_item_at(line) }).to eq(
        [nil, nil, 0, 40, nil, nil]
      )
    end

    it "is nil for every line while the session has not stopped" do
      handle.line(%({"op":"rows"}), number: 0, first_item: 0)
      expect(handle.first_item_at(2)).to be_nil
      expect(handle.first_item_at(1)).to be_nil
    end
  end

  describe "#number_at" do
    it "names the call that sent the line the engine stopped at, and nil for the other lines" do
      handle.line(%({"op":"a"}), number: 0)
      expect(handle.stopped?).to be(false)
      handle.line(%({"op":"b"}), number: 1)
      handle.line(%({"op":"c"}), number: 2)
      allow(call).to receive(:chunk).and_return(12)
      expect(handle.stopped?).to be(true)
      expect([0, 1, 2, 3, 4, 5].map { |line| handle.number_at(line) }).to eq(
        [nil, nil, nil, 1, 2, nil]
      )
    end

    it "is nil for a create line and for every line while the session has not stopped" do
      allow(call).to receive(:chunk).and_return(12)
      handle.stopped?
      expect(handle.number_at(1)).to be_nil
      expect(described_class.new(call, 1, "{}").number_at(1)).to be_nil
    end
  end

  describe "#finish" do
    it "sends the save line and what is held, finishes, and returns the result and workbook" do
      allow(call).to receive_messages(result: [0, %({"ok":true})], workbook: [0, "PK"])
      handle.line(%({"op":"x"}), number: 0)
      expect(handle.finish(%({"op":"save"}))).to eq([0, %({"ok":true}), "PK"])
      expect(call).to have_received(:chunk)
        .with(77, %({"op":"create"}\n{"op":"x"}\n{"op":"save"}\n)).once
      expect(call).to have_received(:finish).with(77).once
    end

    it "sends no save line to a session that has stopped, and still finishes" do
      allow(call).to receive(:chunk).and_return(12)
      handle.stopped?
      handle.finish(%({"op":"save"}))
      expect(call).to have_received(:chunk).once
      expect(call).to have_received(:finish).with(77)
    end

    it "returns the status alone when the finish is not OK" do
      allow(call).to receive(:finish).and_return(2)
      expect(handle.finish("{}")).to eq([2, nil, nil])
      expect(call).not_to have_received(:result)
    end

    it "returns the status alone when the result is not OK" do
      allow(call).to receive(:result).and_return([13, nil])
      expect(handle.finish("{}")).to eq([13, nil, nil])
      expect(call).not_to have_received(:workbook)
    end

    it "returns the status alone when the workbook is not OK" do
      allow(call).to receive(:workbook).and_return([2, nil])
      expect(handle.finish("{}")).to eq([2, nil, nil])
    end
  end

  describe "#close" do
    it "closes the handle once, however often it is called" do
      handle.close
      handle.close
      expect(call).to have_received(:close).with(77).once
    end
  end
end
