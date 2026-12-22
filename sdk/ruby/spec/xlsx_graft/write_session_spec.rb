# frozen_string_literal: true

MERGED = File.join(FIXTURES, "merged.xlsx")

RSpec.describe XlsxGraft::WriteSession do
  include WriteSpy

  let(:writer) { XlsxGraft::Writer.new }

  def create_book(&)
    writer.create_bytes(created: Time.utc(2026, 12, 15), &)
  end

  def open_book(&)
    writer.open_bytes(File.binread(MERGED), modified: Time.utc(2026, 12, 15), &)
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

  # The Result of a session the engine ended at the op of the call `call`, with the one
  # diagnostic it gave.
  def stopped_at(call, text, args:, line:, pointer: "")
    reason, op, hint = args
    diagnostic = have_attributes(code: "op_invalid", severity: "error", message: text,
                                 args: { "reason" => reason, "op" => op, "hint" => hint },
                                 location: { "line" => line, "pointer" => pointer },
                                 decided_by: nil, fix: nil)
    have_attributes(success?: false, error: nil, diagnostics: [diagnostic],
                    value: written(stop: stop_at(call)))
  end

  describe "the ops of the workbook" do
    context "with addSheet, renameSheet, moveSheet and activateSheet" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.add_sheet("Two", position: 1)
          book.rename_sheet("Two", "Second")
          book.move_sheet("Second", 2)
          book.activate_sheet("Sheet1")
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"addSheet","name":"Two","position":1}',
                      '{"op":"renameSheet","sheet":"Two","name":"Second"}',
                      '{"op":"moveSheet","sheet":"Second","position":2}',
                      '{"op":"activateSheet","sheet":"Sheet1"}')
      end

      it "sends each op as a line, and leaves out the position that is nil" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil),
                                    sheet_of("Second", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with setSheetState and deleteSheet" do
      let(:result) do
        create_book do |book|
          %w[Sheet1 Two Three].each { |name| book.add_sheet(name) }
          book.set_sheet_state("Two", "hidden")
          book.delete_sheet("Three")
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}', '{"op":"addSheet","name":"Two"}',
                      '{"op":"addSheet","name":"Three"}',
                      '{"op":"setSheetState","sheet":"Two","state":"hidden"}',
                      '{"op":"deleteSheet","sheet":"Three"}')
      end

      it "sends each op as a line" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil),
                                    sheet_of("Two", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with setDefinedName and removeDefinedName" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.set_defined_name("Total", "Sheet1!$A$1")
          book.set_defined_name("Local", "Sheet1!$B$1", scope: "Sheet1")
          book.remove_defined_name("Total")
          book.remove_defined_name("Local", scope: "Sheet1")
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"setDefinedName","name":"Total","formula":"Sheet1!$A$1"}',
                      '{"op":"setDefinedName","name":"Local","formula":"Sheet1!$B$1",' \
                      '"scope":"Sheet1"}',
                      '{"op":"removeDefinedName","name":"Total"}',
                      '{"op":"removeDefinedName","name":"Local","scope":"Sheet1"}')
      end

      it "sends the scope only when it is given" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with style" do
      let(:result) do
        create_book do |book|
          book.style("Head", font: { bold: true, vertical_align: "superscript" },
                             fill: { pattern: "solid", foreground: "#FFFF00" },
                             number_format: "0.00", alignment: { wrap_text: true },
                             protection: { locked: false })
          book.style("Edge", border: { bottom: { style: "thin" }, diagonal_up: true })
          book.add_sheet("Sheet1")
        end
      end
      let(:chunk) do
        created_chunk(
          '{"op":"style","name":"Head","font":{"bold":true,"verticalAlign":"superscript"},' \
          '"fill":{"pattern":"solid","foreground":"#FFFF00"},"numberFormat":"0.00",' \
          '"alignment":{"wrapText":true},"protection":{"locked":false}}',
          '{"op":"style","name":"Edge","border":{"bottom":{"style":"thin"},"diagonalUp":true}}',
          '{"op":"addSheet","name":"Sheet1"}'
        )
      end

      it "sends the keys of the groups as camelCase and leaves out the groups that are nil" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end
  end

  describe "the value an op method returns" do
    it "returns nil for a line of more than the 64 KiB the session holds before it sends them" do
      returned = nil
      create_book { |book| returned = book.set_defined_name("Long", "#{"1+" * 40_000}1") }
      expect(returned).to be_nil
    end

    it "returns nil from an op method" do
      returned = []
      create_book { |book| returned << book.add_sheet("Sheet1") << book.cell("Sheet1", "A1", 1) }
      expect(returned).to eq([nil, nil])
    end
  end

  describe "the ops of the content, on a sheet the session added" do
    context "with rows" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.rows("Sheet1", [["a", 1],
                               { row: 5, height: 30, cells: [Date.new(2026, 12, 15), nil] },
                               { cells: [Time.utc(2026, 12, 15, 9, 5, 7)] }],
                    columns: [{ type: "string" }, { type: "number" }])
        end
      end
      let(:chunk) do
        created_chunk(
          '{"op":"addSheet","name":"Sheet1"}',
          '{"op":"rows","sheet":"Sheet1","columns":[{"type":"string"},' \
          '{"type":"number"}],"rows":[{"cells":["a",1]},{"row":5,"height":30,' \
          '"cells":[{"date":"2026-12-15"},null]},' \
          '{"cells":[{"datetime":"2026-12-15T09:05:07.000"}]}]}'
        )
      end

      it "sends one line of the Array rows, the Hash rows and the columns" do
        expect(result).to accepted([sheet_of("Sheet1", true, 1, 6)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with rows that are an Enumerator::Lazy, and a row that is nil" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.rows("Sheet1", (1..2).lazy.map { |number| [number] })
          book.rows("Sheet1", [nil])
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"rows","sheet":"Sheet1","rows":[{"cells":[1]},{"cells":[2]}]}',
                      '{"op":"rows","sheet":"Sheet1","rows":[null]}')
      end

      it "reads the Lazy to the end and sends a row that is not an Array or a Hash as it is" do
        expect(result).to stopped_at(2, "the op is not a JSON object",
                                     args: ["not_object", "rows", ""], line: 4,
                                     pointer: "/rows/0")
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with keys in snake_case in the columns and in a Hash row" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.rows("Sheet1", [{ row_height: 3, cells: [1] }],
                    columns: [{ type: "string", number_format: "0" }])
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"rows","sheet":"Sheet1","columns":[{"type":"string",' \
                      '"numberFormat":"0"}],"rows":[{"rowHeight":3,"cells":[1]}]}')
      end

      it "sends the keys of the columns and of a Hash row as camelCase" do
        expect(result).to stopped_at(1, "the op has a key it does not take",
                                     args: ["unknown_key", "rows", ""], line: 3,
                                     pointer: "/columns/0/numberFormat")
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with a row that is a Hash whose cells are not an Array" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.rows("Sheet1", [{ cells: nil }])
        end
      end

      it "sends the cells as they are" do
        expect(result).to stopped_at(1, "the op has a value that is not an array",
                                     args: ["wrong_type", "rows", "an array"], line: 3,
                                     pointer: "/rows/0/cells")
        expect(sent[:chunks]).to eq(
          [created_chunk('{"op":"addSheet","name":"Sheet1"}',
                         '{"op":"rows","sheet":"Sheet1","rows":[{"cells":null}]}')]
        )
      end
    end

    context "with cell and neither a value nor a style" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.cell("Sheet1", "A1")
        end
      end

      it "sends the op with no value and the engine ends the session" do
        expect(result).to stopped_at(1, "the op has no `value`",
                                     args: %w[required cell value], line: 3)
        expect(sent[:chunks]).to eq([created_chunk('{"op":"addSheet","name":"Sheet1"}',
                                                   '{"op":"cell","sheet":"Sheet1","at":"A1"}')])
      end
    end

    context "with cell" do
      let(:result) do
        create_book do |book|
          book.style("Head", font: { bold: true })
          book.add_sheet("Sheet1")
          book.cell("Sheet1", "A1", "x")
          book.cell("Sheet1", "B1", 2, style: "Head")
          book.cell("Sheet1", "C1", style: "Head")
          book.cell("Sheet1", "D1", XlsxGraft::Cell.formula("SUM(A1:C1)", result: 2))
          book.cell("Sheet1", "E1", { string: "007", style: "Head" })
        end
      end
      let(:chunk) do
        created_chunk(
          '{"op":"style","name":"Head","font":{"bold":true}}', '{"op":"addSheet","name":"Sheet1"}',
          '{"op":"cell","sheet":"Sheet1","at":"A1","value":"x"}',
          '{"op":"cell","sheet":"Sheet1","at":"B1","value":2,"style":"Head"}',
          '{"op":"cell","sheet":"Sheet1","at":"C1","style":"Head"}',
          '{"op":"cell","sheet":"Sheet1","at":"D1","formula":"SUM(A1:C1)","result":2}',
          '{"op":"cell","sheet":"Sheet1","at":"E1","string":"007","style":"Head"}'
        )
      end

      it "sends a value, a value with a style, a style alone, a formula and a Hash" do
        expect(result).to accepted([sheet_of("Sheet1", true, 1, 1)], styles_of(2, 1))
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with merge, columnWidth, freezePanes and protectSheet" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.merge("Sheet1", "D1:E1")
          book.column_width("Sheet1", "A:B", 20)
          book.freeze_panes("Sheet1", rows: 1)
          book.freeze_panes("Sheet1", columns: 2)
          book.protect_sheet("Sheet1", allow: { format_cells: true })
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"merge","sheet":"Sheet1","range":"D1:E1"}',
                      '{"op":"columnWidth","sheet":"Sheet1","columns":"A:B","width":20}',
                      '{"op":"freezePanes","sheet":"Sheet1","rows":1}',
                      '{"op":"freezePanes","sheet":"Sheet1","columns":2}',
                      '{"op":"protectSheet","sheet":"Sheet1","allow":{"formatCells":true}}')
      end

      it "sends each op as a line, with the keys of allow as camelCase" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with protectSheet and a password" do
      let(:result) do
        create_book do |book|
          book.add_sheet("Sheet1")
          book.protect_sheet("Sheet1", password: "pw", salt: "AAAAAAAAAAAAAAAAAAAAAA==",
                                       spin_count: 1000)
        end
      end
      let(:chunk) do
        created_chunk('{"op":"addSheet","name":"Sheet1"}',
                      '{"op":"protectSheet","sheet":"Sheet1","password":"pw",' \
                      '"salt":"AAAAAAAAAAAAAAAAAAAAAA==","spinCount":1000}')
      end

      it "sends the salt and the spin count, the latter as spinCount" do
        expect(result).to accepted([sheet_of("Sheet1", true, nil, nil)])
        expect(sent[:chunks]).to eq([chunk])
      end
    end
  end

  describe "the ops of the content, on a sheet the workbook had" do
    let(:existing) { [sheet_of("Sheet1", false, nil, nil)] }

    context "with unmerge, columnWidth of nil, rowHeight and unprotectSheet" do
      let(:result) do
        open_book do |book|
          book.unmerge("Sheet1", "A1:C1")
          book.column_width("Sheet1", "B", nil)
          book.row_height("Sheet1", 2, 30)
          book.row_height("Sheet1", 3, nil)
          book.unprotect_sheet("Sheet1")
        end
      end
      let(:chunk) do
        opened_chunk('{"op":"unmerge","sheet":"Sheet1","range":"A1:C1"}',
                     '{"op":"columnWidth","sheet":"Sheet1","columns":"B","width":null}',
                     '{"op":"rowHeight","sheet":"Sheet1","row":2,"height":30}',
                     '{"op":"rowHeight","sheet":"Sheet1","row":3,"height":null}',
                     '{"op":"unprotectSheet","sheet":"Sheet1"}')
      end

      it "sends a width and a height that are nil as null" do
        expect(result).to accepted(existing, styles_of(4, 0))
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with cell of nil, replace_format and merge with clear_values" do
      let(:result) do
        open_book do |book|
          book.style("Head", font: { bold: true })
          book.cell("Sheet1", "AA1", nil)
          book.cell("Sheet1", "AB1", style: "Head", replace_format: true)
          book.merge("Sheet1", "AA2:AB3", clear_values: true)
        end
      end
      let(:chunk) do
        opened_chunk('{"op":"style","name":"Head","font":{"bold":true}}',
                     '{"op":"cell","sheet":"Sheet1","at":"AA1","value":null}',
                     '{"op":"cell","sheet":"Sheet1","at":"AB1","style":"Head",' \
                     '"replaceFormat":true}',
                     '{"op":"merge","sheet":"Sheet1","range":"AA2:AB3","clearValues":true}')
      end

      it "sends a value of null, replaceFormat and clearValues" do
        expect(result).to accepted(existing, styles_of(5, 1))
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with appendRows" do
      let(:result) do
        open_book { |book| book.append_rows("Sheet1", [["x", 1]], columns: [{ type: "string" }]) }
      end
      let(:chunk) do
        opened_chunk('{"op":"appendRows","sheet":"Sheet1","columns":[{"type":"string"}],' \
                     '"rows":[{"cells":["x",1]}]}')
      end

      it "sends one line of the rows" do
        expect(result).to accepted([sheet_of("Sheet1", false, 9, 9, "appendRows")], styles_of(4, 0))
        expect(sent[:chunks]).to eq([chunk])
      end
    end

    context "with replaceRows" do
      let(:result) { open_book { |book| book.replace_rows("Sheet1", [["a"]]) } }
      let(:chunk) do
        opened_chunk('{"op":"replaceRows","sheet":"Sheet1","rows":[{"cells":["a"]}]}')
      end

      it "sends one line of the rows, without columns" do
        expect(result).to accepted([sheet_of("Sheet1", false, 1, 1, "replaceRows")],
                                   styles_of(4, 0))
        expect(sent[:chunks]).to eq([chunk])
      end
    end
  end

  describe "a value the SDK refuses" do
    it "raises ArgumentError for a Hash with a style when style: is given too" do
      create_book do |book|
        expect { book.cell("Sheet1", "A1", { string: "a", style: "X" }, style: "Y") }
          .to raise_error(ArgumentError, "the cell has a style and style: is given too; " \
                                         "give one of them")
      end
      expect(sent[:chunks]).to eq([created_chunk])
    end

    it "raises ArgumentError for a Hash with a key that the cell op sets" do
      messages = []
      create_book do |book|
        [{ op: "rows" }, { "sheet" => "T" }, { at: "B2" }].each do |keys|
          book.cell("Sheet1", "A1", { number: 1, **keys })
        rescue ArgumentError => e
          messages << e.message
        end
      end
      expect(messages).to eq(["the cell has a key `op` that the cell op sets",
                              "the cell has a key `sheet` that the cell op sets",
                              "the cell has a key `at` that the cell op sets"])
      expect(sent[:chunks]).to eq([created_chunk])
    end

    it "raises ArgumentError for NaN and for a class CellJson refuses, and writes later ops" do
      create_book do |book|
        expect { book.cell("Sheet1", "A1", Float::NAN) }
          .to raise_error(ArgumentError, /the op cannot be written as JSON/)
        expect { book.add_sheet(Float::NAN) }
          .to raise_error(ArgumentError, /the op cannot be written as JSON/)
        expect { book.rows("Sheet1", [[Object.new]]) }
          .to raise_error(ArgumentError, /a cell is nil/)
        book.add_sheet(nil)
      end
      expect(sent[:chunks]).to eq([created_chunk('{"op":"addSheet","name":null}')])
    end
  end

  describe "after the engine ended the session" do
    let(:result) do
      create_book do |book|
        book.add_sheet("Sheet1")
        book.raw_op({ "op" => "addSheet" })
        book.stopped?
        book.add_sheet("Two")
        book.cell("Sheet1", "A1", 1)
        book.rows("Sheet1", [[1]])
      end
    end

    it "sends nothing for an op method and reports the call the engine stopped at" do
      expect(result).to stopped_at(1, "the op has no `name`",
                                   args: %w[required addSheet name], line: 3)
      expect(sent[:chunks]).to eq(
        ["{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"Sheet1\"}\n{\"op\":\"addSheet\"}\n"]
      )
    end
  end

  describe "the call number of value.stop" do
    it "counts the calls of op methods and raw_op in one number" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        book.rename_sheet("Sheet1", "Two")
        book.raw_op({ "op" => "addSheet" })
      end
      expect(result).to stopped_at(2, "the op has no `name`",
                                   args: %w[required addSheet name], line: 4)
    end

    it "counts a call that raised ArgumentError" do
      result = create_book do |book|
        book.add_sheet("Sheet1")
        begin
          book.cell("Sheet1", "A1", :symbol)
        rescue ArgumentError
          nil
        end
        book.raw_op({ "op" => "addSheet" })
      end
      expect(result).to stopped_at(2, "the op has no `name`",
                                   args: %w[required addSheet name], line: 3)
    end
  end
end
