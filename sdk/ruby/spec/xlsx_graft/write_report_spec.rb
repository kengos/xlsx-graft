# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteReport do
  let(:handle) { instance_double(XlsxGraft::WriteHandle, number_at: nil, first_item_at: nil) }
  let(:ok_json) do
    <<~JSON.delete("\n")
      {"ok":true,"failOn":"error","counts":{},"carriedCounts":{},"error":null,
      "diagnostics":[],
      "carriedDiagnostics":[{"code":"part_unknown","severity":"warn","message":"carried",
        "args":{"part":"xl/x.xml"},"location":{"part":"xl/x.xml"},"decidedBy":"rules","fix":null}],
      "stylesPart":{"cellFormats":3,"cellFormatsAdded":2},
      "sheets":[
        {"name":"Data","added":true,"firstRow":1,"lastRow":5,"rowsOp":null},
        {"name":"Ledger","added":false,"firstRow":341,"lastRow":345,"rowsOp":"appendRows"},
        {"name":"Notes","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]}
    JSON
  end

  let(:warn_json) do
    record = <<~JSON.delete("\n")
      {"code":"cell_truncated","severity":"warn","message":"cut","args":{"sheet":"Data"},
      "location":{"line":3,"pointer":"/rows/0/cells/0","place":"A1"},"decidedBy":null,"fix":null}
    JSON
    ok_json.sub(%("diagnostics":[]), %("diagnostics":[#{record}]))
  end

  let(:expected_sheets) do
    [
      XlsxGraft::WriteOutputSheet.new(name: "Data", added: true, first_row: 1, last_row: 5,
                                      rows_op: nil),
      XlsxGraft::WriteOutputSheet.new(name: "Ledger", added: false, first_row: 341,
                                      last_row: 345, rows_op: "appendRows"),
      XlsxGraft::WriteOutputSheet.new(name: "Notes", added: false, first_row: nil,
                                      last_row: nil, rows_op: nil)
    ]
  end

  def failed_json(diagnostics, error: "null")
    %({"ok":false,"failOn":"error","counts":{},"carriedCounts":{},"error":#{error},) +
      %("diagnostics":[#{diagnostics}],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]})
  end

  def error_record(line, code: "op_invalid", severity: "error", pointer: nil)
    location = line ? %({"line":#{line}#{%(,"pointer":"#{pointer}") if pointer}}) : "{}"
    %({"code":"#{code}","severity":"#{severity}","message":"m","args":{},) +
      %("location":#{location},"decidedBy":null,"fix":null})
  end

  def empty_output(stop: nil)
    have_attributes(workbook: nil, sheets: [], styles_part: nil, carried_diagnostics: [], stop:)
  end

  it "succeeds with a WriteOutput that holds the sheets, the styles part and " \
     "the carried diagnostics of the engine's result" do
    result = described_class.call(0, ok_json, "PK-bytes", handle)
    expect(result).to have_attributes(success?: true, error: nil, diagnostics: [])
    expect(result.value).to have_attributes(
      workbook: "PK-bytes", sheets: expected_sheets, stop: nil,
      styles_part: XlsxGraft::WriteOutputStylesPart.new(cell_formats: 3, cell_formats_added: 2)
    )
    expect(result.value.carried_diagnostics.size).to eq(1)
    expect(result.value.carried_diagnostics.first).to have_attributes(
      code: "part_unknown", severity: "warn", message: "carried", args: { "part" => "xl/x.xml" },
      location: { "part" => "xl/x.xml" }, decided_by: "rules", fix: nil
    )
  end

  it "succeeds with the warnings of the engine as the diagnostics and no stop" do
    result = described_class.call(0, warn_json, "PK-bytes", handle)
    expect(result.success?).to be(true)
    expect(result.diagnostics.size).to eq(1)
    expect(result.diagnostics.first).to have_attributes(
      code: "cell_truncated", severity: "warn", message: "cut", args: { "sheet" => "Data" },
      location: { "line" => 3, "pointer" => "/rows/0/cells/0", "place" => "A1" },
      decided_by: nil, fix: nil
    )
    expect(result.value.stop).to be_nil
  end

  it "has no workbook for a session that wrote a file" do
    expect(described_class.call(0, ok_json, nil, handle).value).to have_attributes(workbook: nil)
  end

  it "fails with a WriteOutput whose stop is the call of the block that wrote " \
     "the line of the error" do
    allow(handle).to receive(:number_at).with(3).and_return(1)
    result = described_class.call(0, failed_json(error_record(3)), nil, handle)
    expect(result).to have_attributes(success?: false, error: nil)
    expect(result.diagnostics.size).to eq(1)
    expect(result.diagnostics.first).to have_attributes(
      code: "op_invalid", severity: "error", message: "m", args: {}, location: { "line" => 3 },
      decided_by: nil, fix: nil
    )
    expect(result.value).to empty_output(stop: XlsxGraft::WriteOutputStop.new(call: 1, item: nil))
    expect(handle).to have_received(:number_at).with(3)
  end

  it "takes the first error to find where the session stopped, not a warning before it" do
    allow(handle).to receive(:number_at).with(4).and_return(2)
    diagnostics = [error_record(2, code: "string_cut", severity: "warn"), error_record(4),
                   error_record(6)].join(",")
    result = described_class.call(0, failed_json(diagnostics), nil, handle)
    expect(result.value).to empty_output(stop: XlsxGraft::WriteOutputStop.new(call: 2, item: nil))
    expect(handle).to have_received(:number_at).once.with(4)
  end

  describe "the item of the stop" do
    def item_for(pointer, first_item)
      allow(handle).to receive_messages(number_at: 4, first_item_at: first_item)
      json = failed_json(error_record(7, pointer:))
      described_class.call(0, json, nil, handle).value.stop
    end

    it "is the element the op line starts at plus the number in /rows/N, for a pointer in a row" do
      expect(item_for("/rows/3/cells/0", 100))
        .to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: 103))
      expect(item_for("/rows/3", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: 103))
      expect(item_for("/rows/12", 0)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: 12))
      expect(handle).to have_received(:first_item_at).with(7).at_least(:once)
    end

    it "is nil for a pointer that goes on after /rows/N with a character other than a /" do
      expect(item_for("/rows/3x", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
    end

    it "is nil for a pointer that is not in /rows/N, and for no pointer" do
      expect(item_for("/rowsX/1", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
      expect(item_for("/columns/0", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
      expect(item_for("/rows", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
      expect(item_for("", 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
      expect(item_for(nil, 100)).to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
    end

    it "is nil for a line that is not a line of a row method's op (first_item_at returns nil)" do
      expect(item_for("/rows/3/cells/0", nil))
        .to eq(XlsxGraft::WriteOutputStop.new(call: 4, item: nil))
    end
  end

  it "has no stop for an error with no line" do
    result = described_class.call(0, failed_json(error_record(nil)), nil, handle)
    expect(result.value).to empty_output
    expect(handle).not_to have_received(:number_at)
  end

  it "has no stop when WriteHandle#number_at returns nil for the line" do
    result = described_class.call(0, failed_json(error_record(1)), nil, handle)
    expect(result.value).to empty_output
    expect(handle).to have_received(:number_at).with(1)
  end

  it "fails with the engine's error and an empty WriteOutput when the engine says it is not ok" do
    json = failed_json("", error: %({"code":"io","message":"disk full","detail":null}))
    result = described_class.call(0, json, nil, handle)
    expect(result).to have_attributes(success?: false, diagnostics: [],
                                      error: have_attributes(code: "io", message: "disk full"))
    expect(result.value).to empty_output
  end

  it "fails with a panic error and no value for a status the engine gave no result under" do
    result = described_class.call(2, nil, nil, handle)
    expect(result).to have_attributes(success?: false, value: nil, diagnostics: [])
    expect(result.error).to have_attributes(code: "panic")
  end

  it "raises Error for XLSX_GRAFT_ERR_INVALID_ARG" do
    expect { described_class.call(4, nil, nil, handle) }
      .to raise_error(XlsxGraft::Error, /status 4/)
  end

  it "fails with diagnostics_unreadable and no value for JSON that cannot be read" do
    no_sheets = %({"ok":true,"error":null,"diagnostics":[],"carriedDiagnostics":[],) +
                %("stylesPart":null})
    ["nope", no_sheets].each do |json|
      result = described_class.call(0, json, nil, handle)
      expect(result).to have_attributes(
        success?: false, value: nil, diagnostics: [],
        error: have_attributes(code: "diagnostics_unreadable")
      )
    end
  end
end
