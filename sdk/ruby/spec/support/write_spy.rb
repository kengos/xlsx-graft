# frozen_string_literal: true

# What the specs of a write session need to see: the arguments the engine
# library was given through the WriteCall a writer made, the expected values
# of a Result's WriteOutput, and the sessions to write on. A spec that
# includes it gets `sent` (`{ made:, chunks:, finishes: }`), `writer` (which a
# spec may override) and a hook that records each WriteCall.
module WriteSpy
  def self.included(base)
    base.let(:writer) { XlsxGraft::Writer.new }
    base.let(:sent) { { made: [], chunks: [], finishes: [] } }
    base.before do
      allow(XlsxGraft::WriteCall).to receive(:new).and_wrap_original do |original, *args|
        original.call(*args).tap { |call| spy_on(call) }
      end
    end
  end

  def spy_on(call)
    record(call, :make) { |args| sent[:made] << args.first }
    record(call, :chunk) { |args| sent[:chunks] << args.last.dup }
    record(call, :finish) { |args| sent[:finishes] << args }
  end

  # Records the arguments of each call of `name` on `call`, which still runs.
  def record(call, name)
    allow(call).to receive(name).and_wrap_original do |original, *args|
      yield args
      original.call(*args)
    end
  end

  # The attributes of a WriteOutput, those not given being as for a session that
  # wrote nothing.
  def written(**attributes)
    have_attributes(workbook: nil, sheets: [], styles_part: nil, carried_diagnostics: [],
                    stop: nil, **attributes)
  end

  def sheet_of(name, added, first_row, last_row, rows_op = nil)
    XlsxGraft::WriteOutputSheet.new(name:, added:, first_row:, last_row:, rows_op:)
  end

  def styles_of(cell_formats, cell_formats_added)
    XlsxGraft::WriteOutputStylesPart.new(cell_formats:, cell_formats_added:)
  end

  def stop_at(call, item = nil)
    XlsxGraft::WriteOutputStop.new(call:, item:)
  end

  def create_book(&)
    writer.create_bytes(created: Time.utc(2026, 12, 15), &)
  end

  def open_book(&)
    data = File.binread(File.join(FIXTURES, "merged.xlsx"))
    writer.open_bytes(data, modified: Time.utc(2026, 12, 15), &)
  end

  def create_line
    '{"op":"create"}'
  end

  def created_save
    '{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}'
  end

  def open_line
    '{"op":"open"}'
  end

  def opened_save
    '{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}'
  end

  # The chunks a session sent, each given as the Array of its lines: a row method sends
  # the lines the session holds when it is called and each op line it completes.
  def chunks_of(*groups)
    groups.map { |lines| lines.map { |line| "#{line}\n" }.join }
  end

  # The NDJSON of a created workbook's session that writes the given op lines.
  def created_chunk(*lines)
    ['{"op":"create"}', *lines, '{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}']
      .map { |line| "#{line}\n" }.join
  end

  # The NDJSON of an opened workbook's session that writes the given op lines.
  def opened_chunk(*lines)
    ['{"op":"open"}', *lines, '{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}']
      .map { |line| "#{line}\n" }.join
  end

  # The Result of a session the engine accepted, with the sheets and the styles part it reports.
  def accepted(sheets, formats = styles_of(1, 0))
    have_attributes(success?: true, error: nil, diagnostics: [],
                    value: written(workbook: start_with("PK"), styles_part: formats, sheets:))
  end

  # The Result of a session the engine ended at the op of the call `call` (at the element
  # `item` of its rows), with the one diagnostic it gave. A `pointer` of nil leaves the
  # pointer out of the diagnostic's location.
  def stopped_at(call, text, args:, line:, pointer: "", item: nil, code: "op_invalid")
    reason, op, hint = args
    location = pointer.nil? ? { "line" => line } : { "line" => line, "pointer" => pointer }
    diagnostic = have_attributes(code:, severity: "error", message: text,
                                 args: { "reason" => reason, "op" => op, "hint" => hint },
                                 location:, decided_by: nil, fix: nil)
    have_attributes(success?: false, error: nil, diagnostics: [diagnostic],
                    value: written(stop: stop_at(call, item)))
  end
end
