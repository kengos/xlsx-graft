# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteCall do
  let(:call) { described_class.new(XlsxGraft::Library.open) }
  let(:dir) { Dir.mktmpdir }
  let(:ops) do
    %({"op":"create"}\n{"op":"addSheet","name":"Sheet1"}\n) +
      %({"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}\n)
  end

  after do
    FileUtils.remove_entry(dir)
  end

  it "runs a session in memory, and lends its result's JSON" do
    status, handle = call.make(:bytes, "", nil, "")
    expect([status, handle.positive?, call.chunk(handle, ops), call.finish(handle)])
      .to eq([0, true, 0, 0])
    status, json = call.result(handle)
    expect([status, json]).to eq(
      [0, [%({"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},),
           %("carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"diagnostics":[],),
           %("carriedDiagnostics":[],"stylesPart":{"cellFormats":1,"cellFormatsAdded":0},),
           %("sheets":[{"name":"Sheet1","added":true,"firstRow":null,"lastRow":null,),
           %("rowsOp":null}]})].join]
    )
    expect(call.close(handle)).to eq(0)
  end

  it "lends the workbook of a session in memory as BINARY bytes" do
    _status, handle = call.make(:bytes, "", nil, "")
    call.chunk(handle, ops)
    call.finish(handle)
    status, workbook = call.workbook(handle)
    expect([status, workbook.encoding, workbook.byteslice(0, 2)]).to eq([0, Encoding::BINARY, "PK"])
    call.close(handle)
  end

  it "writes a file for a session over paths, and then has no workbook to lend" do
    output = File.join(dir, "out.xlsx")
    _status, handle = call.make(:path, "", output, %({"policy":null}))
    call.chunk(handle, ops)
    call.finish(handle)
    expect(call.workbook(handle)).to eq([0, nil])
    call.close(handle)
    expect(File.binread(output)).to start_with("PK")
  end

  it "takes a workbook's bytes as the input of a session in memory" do
    status, handle = call.make(:bytes, File.binread(File.join(FIXTURES, "table.xlsx")), nil, "")
    expect(status).to eq(0)
    expect(call.chunk(handle, %({"op":"open"}\n{"op":"save"}\n))).to eq(0)
    call.finish(handle)
    expect(call.workbook(handle).last).to start_with("PK")
    call.close(handle)
  end

  it "returns XLSX_GRAFT_ERR_WRITE_ENDED, 12, to the chunk that holds the op that stops it" do
    _status, handle = call.make(:bytes, "", nil, "")
    expect(call.chunk(handle, %({"op":"create"}\n{"op":"addSheet"}\n))).to eq(12)
    expect(call.chunk(handle, %({"op":"save"}\n))).to eq(12)
    expect(call.finish(handle)).to eq(0)
    status, json = call.result(handle)
    expect([status, JSON.parse(json)["ok"], call.workbook(handle)]).to eq([0, false, [0, nil]])
    call.close(handle)
  end

  it "sends nothing for an empty chunk" do
    _status, handle = call.make(:bytes, "", nil, "")
    expect(call.chunk(handle, "")).to eq(0)
    call.close(handle)
  end

  it "returns the status and no handle for options the engine refuses" do
    expect(call.make(:bytes, "", nil, "[]")).to eq([4, 0])
  end

  it "reads an empty text on a thread that has made no call" do
    message = Thread.new { described_class.new(XlsxGraft::Library.open).error_message }.value
    expect(message).to eq("")
  end
end
