# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteHandle do
  let(:call) do
    instance_double(XlsxGraft::WriteCall, chunk: 0, finish: 0, result: [0, "{}"],
                                          workbook: [0, nil], close: 0)
  end
  let(:handle) { described_class.new(call, 77, %({"op":"create"})) }

  describe "#line" do
    it "keeps lines until 64 KiB are held, then sends them in one chunk" do
      big = "x" * 65_000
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

    it "is nil for a line before the chunk when the chunk's last line is of a row op" do
      expect(handle.stopped?).to be(false)
      handle.line(%({"op":"rows"}), number: 0, first_item: 40)
      allow(call).to receive(:chunk).and_return(12)
      expect(handle.stopped?).to be(true)
      expect([1, 2].map { |line| handle.first_item_at(line) }).to eq([nil, 40])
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

  describe "after #finish has started" do
    let(:late_calls) do
      [-> { handle.line("x" * 70_000) }, -> { handle.stopped? }, -> { handle.finish("{}") }]
    end

    it "raises ClosedError for #line, #stopped? and #finish, and sends nothing more" do
      handle.finish(%({"op":"save"}))
      expect(late_calls).to all(raise_error(XlsxGraft::ClosedError, "the write session has ended"))
      expect(call).to have_received(:chunk).with(77, %({"op":"create"}\n{"op":"save"}\n)).once
      expect(call).to have_received(:finish).once
    end

    it "raises ClosedError for #line, #stopped? and #finish when the library's finish raised" do
      allow(call).to receive(:finish).and_raise(IOError)
      expect { handle.finish("{}") }.to raise_error(IOError)
      expect(late_calls).to all(raise_error(XlsxGraft::ClosedError))
      handle.close
      expect(call).to have_received(:close).with(77).once
    end

    it "raises ClosedError for #line, #stopped? and #finish when the send of the save raised" do
      allow(call).to receive(:chunk).and_raise(IOError)
      expect { handle.finish("{}") }.to raise_error(IOError)
      expect(late_calls).to all(raise_error(XlsxGraft::ClosedError))
      expect(call).to have_received(:chunk).once
      expect(call).not_to have_received(:finish)
    end

    it "lets #number_at and #first_item_at return the numbers of a line the engine stopped at" do
      allow(call).to receive(:chunk).and_return(12)
      handle.line(%({"op":"rows"}), number: 3, first_item: 40)
      handle.finish(%({"op":"save"}))
      expect([handle.number_at(2), handle.first_item_at(2)]).to eq([3, 40])
    end
  end

  it "raises ClosedError after #finish for a session the engine had ended" do
    allow(call).to receive(:chunk).and_return(12)
    expect(handle.stopped?).to be(true)
    handle.finish("{}")
    [-> { handle.line("{}") }, -> { handle.stopped? }, -> { handle.finish("{}") }].each do |late|
      expect(&late).to raise_error(XlsxGraft::ClosedError)
    end
    expect(call).to have_received(:chunk).once
  end

  describe "#ended?" do
    it "sends the held lines first and tells whether the engine has ended the session" do
      expect(handle.ended?).to be(false)
      handle.line(%({"a":1}))
      allow(call).to receive(:chunk).and_return(12)
      expect([handle.ended?, handle.ended?]).to eq([true, true])
      expect(call).to have_received(:chunk).with(77, %({"a":1}\n)).once
    end
  end

  describe "after an exception left #line, #stopped? or #ended?" do
    let(:refused) do
      [-> { handle.line("{}") }, -> { handle.ended? }, -> { handle.finish("{}") }]
    end

    it "raises SessionInterrupted and never sends the lines again when the send raised" do
      allow(call).to receive(:chunk).and_raise(IOError, "interrupted")
      expect { handle.line("x" * 70_000) }.to raise_error(IOError, "interrupted")
      expect(refused).to all(raise_error(XlsxGraft::SessionInterrupted) do |e|
        expect(e.cause).to have_attributes(class: IOError, message: "interrupted")
      end)
      expect(handle.stopped?).to be(true)
      expect(call).to have_received(:chunk).once
    end

    it "raises SessionInterrupted when the send of #stopped? or of #ended? raised" do
      allow(call).to receive(:chunk).and_raise(IOError)
      %i[stopped? ended?].each do |name|
        handle = described_class.new(call, 77, "{}")
        expect { handle.public_send(name) }.to raise_error(IOError)
        expect { handle.line("{}") }.to raise_error(XlsxGraft::SessionInterrupted)
      end
    end

    it "raises SessionInterrupted when the exception came while a line was being held" do
      # A line that is not a String makes the holding of it raise.
      expect { handle.line(nil) }.to raise_error(TypeError)
      expect(refused).to all(raise_error(XlsxGraft::SessionInterrupted))
      expect(call).not_to have_received(:chunk)
    end

    it "raises SessionInterrupted when a throw, which no rescue sees, left the send" do
      allow(call).to receive(:chunk) { throw :left }
      catch(:left) { handle.stopped? }
      expect(refused).to all(raise_error(XlsxGraft::SessionInterrupted) do |e|
        expect(e.cause).to be_nil
      end)
    end

    it "closes the handle, then raises ClosedError" do
      allow(call).to receive(:chunk).and_raise(IOError)
      expect { handle.stopped? }.to raise_error(IOError)
      handle.close
      expect(call).to have_received(:close).with(77).once
      expect(refused).to all(raise_error(XlsxGraft::ClosedError))
    end
  end

  describe "calls from two threads" do
    let(:calls) { [] }
    let(:queues) { { started: Queue.new, release: Queue.new } }

    # A send is recorded when it starts and when it returns, a finish and a
    # close once; the first send returns only once `queues[:release]` has an
    # element.
    before do
      allow(call).to receive(:chunk) do |_, bytes|
        first = calls.empty?
        calls << [:chunk, bytes.scan(/"op":"(\w+)"/).flatten]
        if first
          queues[:started] << true
          queues[:release].pop
        end
        calls << :returned
        0
      end
      %i[finish close].each do |name|
        allow(call).to receive(name) do
          calls << name
          0
        end
      end
    end

    # Runs the block on a second thread while a send that #line made has not
    # returned, and lets that send return once the second thread waits or has
    # ended.
    def during_a_send(&)
      sender = Thread.new { handle.line(%({"op":"big","v":"#{"x" * 70_000}"})) }
      queues[:started].pop
      second = Thread.new(&)
      Thread.pass until second.stop?
      queues[:release] << true
      [sender, second].each(&:join)
    end

    it "sends no line twice when #finish is called during a send that #line made" do
      during_a_send { handle.finish(%({"op":"save"})) }
      expect(calls).to eq([[:chunk, %w[create big]], :returned, [:chunk, %w[save]], :returned,
                           :finish])
    end

    it "sends no line twice when #stopped? is called during a send that #line made" do
      during_a_send { handle.stopped? }
      expect(calls).to eq([[:chunk, %w[create big]], :returned])
    end

    it "closes the handle only after the send that #line made has returned" do
      during_a_send { handle.close }
      expect(calls).to eq([[:chunk, %w[create big]], :returned, :close])
    end

    it "keeps a line given while another thread's send runs, and sends it in the next chunk" do
      during_a_send { handle.line(%({"op":"small"})) }
      handle.stopped?
      expect(calls).to eq([[:chunk, %w[create big]], :returned, [:chunk, %w[small]], :returned])
    end

    it "raises ClosedError for #line and #stopped? that waited while #finish ran" do
      late = []
      during_a_send do
        finish = Thread.new { handle.finish(%({"op":"save"})) }
        Thread.pass until finish.stop?
        late << Thread.new { handle.line(%({"op":"late"})) } << Thread.new { handle.stopped? }
        late.each { |thread| thread.report_on_exception = false }
        Thread.pass until late.all?(&:stop?)
        finish.join
      end
      expect(late.map { |thread| -> { thread.join } }).to all(raise_error(XlsxGraft::ClosedError))
    end

    it "closes the handle only after the library's finish has returned" do
      closer = nil
      allow(call).to receive(:finish) do
        closer = Thread.new { handle.close }
        Thread.pass until closer.stop?
        calls << :finished
        0
      end
      queues[:release] << true
      handle.finish(%({"op":"save"}))
      closer.join
      expect(calls.last(2)).to eq(%i[finished close])
    end
  end

  describe "in a signal trap handler" do
    # Runs the block in a trap handler, and returns the class of the error it
    # raised, or of its value when it raised none.
    def error_in_trap
      raised = Queue.new
      before = trap("USR2") do
        raised << yield.class
      rescue StandardError => e
        raised << e.class
      end
      Process.kill("USR2", Process.pid)
      raised.pop
    ensure
      trap("USR2", before)
    end

    it "raises ThreadError for #line, #stopped?, #finish and #close" do
      handle
      errors = [error_in_trap { handle.line("{}") }, error_in_trap { handle.stopped? },
                error_in_trap { handle.finish("{}") }, error_in_trap { handle.close }]
      expect(errors).to eq([ThreadError] * 4)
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
