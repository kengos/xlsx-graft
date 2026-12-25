# frozen_string_literal: true

# An exception raised by another thread (Thread#raise, which Timeout uses) or by
# Ctrl-C comes out of the call that sends lines to the engine after the engine
# took them. Here the second send of a session raises one at that point.
RSpec.describe XlsxGraft::Writer do
  include WriteSpy

  let(:interrupt) { Interrupt.new("stop") }
  let(:late) { [] }

  def spy_on(call)
    record(call, :finish) { |args| sent[:finishes] << args }
    interrupt_second_send(call)
  end

  def interrupt_second_send(call)
    allow(call).to receive(:chunk).and_wrap_original do |original, *args|
      sent[:chunks] << args.last.dup
      original.call(*args).tap { raise interrupt if sent[:chunks].size == 2 }
    end
  end

  # Interrupts the send of an addSheet op, rescues the interrupt, then runs the block.
  def after_an_interrupt(book)
    book.stopped?
    book.add_sheet("S")
    book.stopped?
  rescue Interrupt
    yield
  end

  # The class of the error the block raises, or its value when it raises none.
  def outcome
    yield
  rescue StandardError => e
    e.class
  end

  it "raises SessionInterrupted, caused by the interrupt, when the block rescued it and ended" do
    expect { create_book { |book| after_an_interrupt(book) { nil } } }.to raise_error(
      an_instance_of(XlsxGraft::SessionInterrupted)
        .and(having_attributes(message: /nothing is saved; run the whole write again/,
                               cause: interrupt))
    )
    expect(sent.slice(:chunks, :finishes)).to eq(
      chunks: chunks_of([create_line], ['{"op":"addSheet","name":"S"}']), finishes: []
    )
  end

  it "raises SessionInterrupted for each op after the interrupt, reads no rows and sends nothing" do
    rows = instance_double(Array)
    interrupted = outcome do
      create_book do |book|
        after_an_interrupt(book) do
          late << outcome { book.add_sheet("T") } << outcome { book.rows("S", rows) }
          late << outcome { book.raw_op({ "op" => "addSheet" }) }
        end
      end
    end
    expect([interrupted, *late]).to eq([XlsxGraft::SessionInterrupted] * 4)
    expect(sent[:chunks].size).to eq(2)
  end

  it "raises SessionInterrupted from a row method when another thread's op was interrupted " \
     "after the row method sent a line" do
    ended = [false, true].each
    handle = instance_double(XlsxGraft::WriteHandle, line: nil, line_bytes: 1000, stopped?: true)
    allow(handle).to receive(:ended?) { ended.next && raise(XlsxGraft::SessionInterrupted) }
    expect { XlsxGraft::WriteSession.new(handle).rows("S", [["a"]]) }
      .to raise_error(XlsxGraft::SessionInterrupted)
  end

  it "says true for stopped? after the interrupt, and sends nothing" do
    outcome do
      create_book { |book| after_an_interrupt(book) { late << book.stopped? << book.stopped? } }
    end
    expect(late).to eq([true, true])
    expect(sent[:chunks].size).to eq(2)
  end

  it "raises the interrupt itself when the block does not rescue it" do
    expect { create_book { |book| 2.times { book.stopped? || book.add_sheet("S") } } }
      .to raise_error(interrupt)
    expect(sent[:finishes]).to eq([])
  end

  it "raises ClosedError for a book used after the block of an interrupted session" do
    kept = nil
    outcome { create_book { |book| after_an_interrupt(kept = book) { nil } } }
    expect([outcome { kept.add_sheet("T") }, outcome { kept.stopped? }])
      .to eq([XlsxGraft::ClosedError] * 2)
  end
end
