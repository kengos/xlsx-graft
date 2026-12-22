# frozen_string_literal: true

# What the specs of a write session need to see: the arguments the engine
# library was given through the WriteCall a writer made, and the expected
# values of a Result's WriteOutput. A spec that includes it gets `sent`
# (`{ made:, chunks:, finishes: }`) and a hook that records each WriteCall.
module WriteSpy
  def self.included(base)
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

  def stop_at(call)
    XlsxGraft::WriteOutputStop.new(call:, item: nil)
  end
end
