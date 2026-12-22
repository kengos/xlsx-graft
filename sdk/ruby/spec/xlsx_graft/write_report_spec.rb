# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteReport do
  let(:ok_json) { %({"ok":true,"failOn":"error","counts":{},"error":null,"diagnostics":[]}) }
  let(:failed_json) do
    %({"ok":false,"failOn":"error","counts":{},) +
      %("error":{"code":"io","message":"disk full"},"diagnostics":[]})
  end

  it "succeeds with the workbook as the value when the engine says ok" do
    result = described_class.call(0, ok_json, "PK-bytes")
    expect(result)
      .to have_attributes(success?: true, error: nil, diagnostics: [], value: "PK-bytes")
  end

  it "succeeds with no value for a session that wrote a file" do
    expect(described_class.call(0, ok_json, nil))
      .to have_attributes(success?: true, error: nil, diagnostics: [], value: nil)
  end

  it "fails with the engine's error when the engine says it is not ok" do
    result = described_class.call(0, failed_json, "PK")
    expect(result).to have_attributes(success?: false, value: nil, diagnostics: [],
                                      error: have_attributes(code: "io", message: "disk full"))
  end

  it "fails with a panic error for a status the engine gave no result under" do
    result = described_class.call(2, nil, nil)
    expect(result).to have_attributes(success?: false, value: nil, diagnostics: [])
    expect(result.error).to have_attributes(code: "panic")
  end

  it "raises Error for XLSX_GRAFT_ERR_INVALID_ARG" do
    expect { described_class.call(4, nil, nil) }.to raise_error(XlsxGraft::Error, /status 4/)
  end

  it "fails with diagnostics_unreadable for a result that is not JSON" do
    result = described_class.call(0, "nope", nil)
    expect(result).to have_attributes(
      success?: false, value: nil, diagnostics: [],
      error: have_attributes(code: "diagnostics_unreadable")
    )
  end
end
