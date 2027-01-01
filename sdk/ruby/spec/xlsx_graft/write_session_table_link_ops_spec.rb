# frozen_string_literal: true

require_relative "../support/zip_parts"

# The ops of tables, filters, links and notes: the lines they send, the
# workbook the engine saves, and what is refused.
RSpec.describe XlsxGraft::WriteSession do
  include WriteSpy

  # The session of sheet "S" that runs the block's ops.
  def on_sheet
    create_book do |book|
      book.add_sheet("S")
      yield book
    end
  end

  def lines_sent
    sent[:chunks].join.lines(chomp: true)[2...-1]
  end

  describe "the parameters" do
    {
      auto_filter: [%i[req sheet], %i[req range]],
      add_table: [%i[req sheet], %i[req name], %i[req at], %i[req columns], %i[key last_row],
                  %i[key table_style], %i[key filter_buttons]],
      hyperlink: [%i[req sheet], %i[req range], %i[key url], %i[key target],
                  %i[key defined_name], %i[key tooltip]],
      note: [%i[req sheet], %i[req at], %i[req text], %i[key author]]
    }.each do |name, parameters|
      it "takes those of #{name} in the op's order" do
        expect(described_class.instance_method(name).parameters).to eq(parameters)
      end
    end
  end

  describe "#auto_filter" do
    it "sends the range, and null for nil" do
      result = on_sheet do |book|
        book.auto_filter("S", "A1:B4")
        book.auto_filter("S", nil)
      end
      expect(result).to be_success
      expect(lines_sent).to eq(['{"op":"autoFilter","sheet":"S","range":"A1:B4"}',
                                '{"op":"autoFilter","sheet":"S","range":null}'])
    end
  end

  describe "#add_table" do
    it "sends the values the op needs, and leaves out the keywords that are nil" do
      result = on_sheet do |book|
        book.add_table("S", "Sales", "A1", %w[Item Amount])
        book.add_table("S", "Other", "D1", ["a"], last_row: nil, table_style: nil,
                                                  filter_buttons: nil)
      end
      expect(result).to be_success
      expect(lines_sent).to eq(
        ['{"op":"addTable","sheet":"S","name":"Sales","at":"A1","columns":["Item","Amount"]}',
         '{"op":"addTable","sheet":"S","name":"Other","at":"D1","columns":["a"]}']
      )
    end

    it "sends the keywords that are given, false and \"none\" as they are" do
      result = on_sheet do |book|
        book.add_table("S", "T", "A1", ["a"], last_row: 4, table_style: "none",
                                              filter_buttons: false)
      end
      expect(result).to be_success
      expect(lines_sent).to eq(
        ['{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"],"lastRow":4,' \
         '"tableStyle":"none","filterButtons":false}']
      )
    end
  end

  describe "#hyperlink" do
    let(:result) do
      on_sheet do |book|
        book.add_sheet("My Data")
        book.set_defined_name("Total", "'My Data'!$B$2")
        book.hyperlink("S", "A1", url: "https://example.com/", tooltip: "t")
        book.hyperlink("S", "A2:B2", target: { sheet: "My Data", range: "B2" })
        book.hyperlink("S", "A3", defined_name: "Total")
        book.hyperlink("S", "A4", url: "https://example.com/", target: nil, defined_name: nil,
                                  tooltip: nil)
      end
    end

    it "sends each destination, and leaves out the keywords that are nil" do
      expect(result).to be_success
      expect(lines_sent.drop(2)).to eq(
        ['{"op":"hyperlink","sheet":"S","range":"A1","url":"https://example.com/",' \
         '"tooltip":"t"}',
         '{"op":"hyperlink","sheet":"S","range":"A2:B2",' \
         '"target":{"sheet":"My Data","range":"B2"}}',
         '{"op":"hyperlink","sheet":"S","range":"A3","definedName":"Total"}',
         '{"op":"hyperlink","sheet":"S","range":"A4","url":"https://example.com/"}']
      )
    end
  end

  describe "#note" do
    it "sends the text, and the author only when it is given" do
      result = on_sheet do |book|
        book.note("S", "B2", "a\nb", author: "Kim")
        book.note("S", "B3", "c", author: nil)
        book.note("S", "B4", "d")
      end
      expect(result).to be_success
      expect(lines_sent).to eq(['{"op":"note","sheet":"S","at":"B2","text":"a\nb",' \
                                '"author":"Kim"}',
                                '{"op":"note","sheet":"S","at":"B3","text":"c"}',
                                '{"op":"note","sheet":"S","at":"B4","text":"d"}'])
    end
  end

  describe "keywords that are empty or zero" do
    it "sends each as it is, and every destination given" do
      on_sheet do |book|
        book.add_table("S", "T", "A1", ["a"], last_row: 0, table_style: "", filter_buttons: false)
        book.hyperlink("S", "A1", url: "", target: {}, defined_name: "", tooltip: "")
        book.note("S", "A1", "a", author: "")
      end
      expect(lines_sent).to eq(
        ['{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"],"lastRow":0,' \
         '"tableStyle":"","filterButtons":false}',
         '{"op":"hyperlink","sheet":"S","range":"A1","url":"","target":{},"definedName":"",' \
         '"tooltip":""}',
         '{"op":"note","sheet":"S","at":"A1","text":"a","author":""}']
      )
    end
  end

  describe "a nil for every value the op needs" do
    it "is sent as null" do
      on_sheet do |book|
        book.add_table(nil, nil, nil, nil)
        book.hyperlink(nil, nil)
        book.note(nil, nil, nil)
      end
      expect(lines_sent).to eq(
        ['{"op":"addTable","sheet":null,"name":null,"at":null,"columns":null}',
         '{"op":"hyperlink","sheet":null,"range":null}',
         '{"op":"note","sheet":null,"at":null,"text":null}']
      )
    end
  end

  describe "a target with a key that is not known" do
    it "sends the key in camelCase, and does not leave it out" do
      on_sheet { |book| book.hyperlink("S", "A1", target: { sheet: "S", a_b: 1 }) }
      expect(lines_sent).to eq(
        ['{"op":"hyperlink","sheet":"S","range":"A1","target":{"sheet":"S","aB":1}}']
      )
    end
  end

  describe "the workbook the engine saves" do
    let(:workbook) do
      create_book do |book|
        book.add_sheet("S")
        book.add_sheet("My Data")
        book.set_defined_name("Total", "'My Data'!$B$2")
        book.add_table("S", "Sales", "A1", %w[Item Amount])
        book.rows("S", [["a", 1]])
        book.hyperlink("S", "D1", url: "https://example.com/")
        book.hyperlink("S", "D3:E3", target: { sheet: "My Data", range: "B2" })
        book.hyperlink("S", "D4", defined_name: "Total")
        book.note("S", "D2", "Check this", author: "Kim")
        book.add_sheet("F")
        book.rows("F", [["h"], [1]])
        book.auto_filter("F", "A1:A2")
      end.value.workbook
    end
    let(:parts) { ZipParts.call(workbook) }

    it "holds the table, the note, the filter, the links and the URL's relationship" do
      expect(parts["xl/tables/table1.xml"]).to include('name="Sales"', 'ref="A1:B2"')
      expect(parts.find { |name, _| name.match?(/comments\d*\.xml/) }&.last)
        .to include("Check this", "Kim")
      expect(parts["xl/worksheets/sheet2.xml"])
        .to include('<hyperlink ref="D1" r:id=', '<hyperlink ref="D3:E3" location="\'My Data\'!B2"',
                    '<hyperlink ref="D4" location="Total"')
      expect(parts["xl/worksheets/sheet4.xml"]).to include('<autoFilter ref="A1:A2"')
      expect(parts["xl/worksheets/_rels/sheet2.xml.rels"]).to include("https://example.com/")
    end

    it "has no filter once auto_filter with nil removed it from an opened workbook" do
      edited = writer.open_bytes(workbook) { |book| book.auto_filter("F", nil) }
      expect(edited).to be_success
      expect(ZipParts.call(edited.value.workbook)["xl/worksheets/sheet4.xml"])
        .not_to include("autoFilter")
    end
  end

  describe "a value the engine does not take" do
    it "stops at a hyperlink with no destination" do
      result = on_sheet { |book| book.hyperlink("S", "A1") }
      expect(result).to stopped_at(1, "the op has no `url`", args: %w[required hyperlink url],
                                                             line: 3)
    end

    it "stops at columns that are a String, which is sent as it is" do
      result = on_sheet { |book| book.add_table("S", "T", "A1", "Item") }
      expect(result).to stopped_at(1, a_kind_of(String),
                                   args: ["wrong_type", "addTable", a_kind_of(String)],
                                   line: 3, pointer: "/columns")
    end

    it "stops at a table with no column" do
      result = on_sheet { |book| book.add_table("S", "T", "A1", []) }
      expect(result).to stopped_at(1, a_string_including("out of range"),
                                   args: ["out_of_range", "addTable", a_kind_of(String)],
                                   line: 3, pointer: "/columns")
    end

    it "stops at a table style that is not one of Excel's" do
      result = on_sheet { |book| book.add_table("S", "T", "A1", ["a"], table_style: "None") }
      expect(result).to stopped_at(1, a_string_including("is not one its key takes"),
                                   args: ["unknown_value", "addTable", a_kind_of(String)],
                                   line: 3, pointer: "/tableStyle")
    end
  end

  describe "a call that is refused by the SDK" do
    it "raises ArgumentError for a value JSON cannot write" do
      create_book do |book|
        expect { book.note("S", "A1", Float::NAN) }.to raise_error(ArgumentError, /as JSON/)
        expect { book.add_table("S", "T", "A1", [Float::NAN]) }
          .to raise_error(ArgumentError, /as JSON/)
      end
    end

    it "counts a call of add_table whose columns JSON cannot write" do
      result = create_book do |book|
        expect { book.add_table("S", "T", "A1", [Float::NAN]) }
          .to raise_error(ArgumentError, /as JSON/)
        book.add_sheet("")
      end
      expect(result.value.stop.call).to eq(1)
    end

    it "raises ClosedError once the block has ended" do
      closed = nil
      create_book { |book| closed = book }
      expect { closed.auto_filter("S", nil) }.to raise_error(XlsxGraft::ClosedError)
    end
  end
end
