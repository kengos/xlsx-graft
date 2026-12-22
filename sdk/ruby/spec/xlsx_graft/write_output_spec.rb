# frozen_string_literal: true

RSpec.describe XlsxGraft::WriteOutput do
  let(:sheet) do
    XlsxGraft::WriteOutputSheet.new(name: "S", added: true, first_row: 1, last_row: 2,
                                    rows_op: nil)
  end

  def output(workbook)
    described_class.new(workbook:, sheets: [sheet], styles_part: nil,
                        carried_diagnostics: [], stop: nil)
  end

  describe "#inspect" do
    it "shows the workbook as its length in bytes only, and nil as nil" do
      sheets = %([#<data XlsxGraft::WriteOutputSheet name="S", added=true, first_row=1, ) +
               %(last_row=2, rows_op=nil>])
      tail = ", sheets=#{sheets}, styles_part=nil, carried_diagnostics=[], stop=nil>"
      head = "#<XlsxGraft::WriteOutput workbook="
      expect(output("PK-bytes".b).inspect).to eq("#{head}(8 bytes)#{tail}")
      expect(output(nil).inspect).to eq("#{head}nil#{tail}")
    end
  end

  it "is frozen but does not freeze the workbook" do
    workbook = +"PK"
    expect(output(workbook)).to be_frozen
    expect(workbook).not_to be_frozen
  end
end
