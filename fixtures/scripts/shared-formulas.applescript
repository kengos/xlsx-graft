-- Makes fixtures/shared-formulas.xlsx in Excel for Mac (see fixtures/README.md).
--
-- osascript fixtures/scripts/shared-formulas.applescript <output .xlsx path>
--
-- The output path must be one Excel may write without asking, such as a
-- folder under ~/Library/Containers/com.microsoft.Excel/Data/, and no file
-- may be there yet: Excel would ask whether to replace it.
--
-- Each formula is set in one cell and filled into the cells beside it. The
-- fill is expected to make Excel save the formulas as shared formulas
-- (<f t="shared">); check the saved sheet XML to see what it wrote.
-- No formula returns an array, so each is set through `formula`, without
-- the clipboard.

on run argv
	set outPath to item 1 of argv
	tell application "Microsoft Excel"
		set wb to make new workbook
		set fillSheet to worksheet 1 of wb
		set name of fillSheet to "Fill"
		make new worksheet at end of wb
		set dataSheet to worksheet 2 of wb
		set name of dataSheet to "Data"
		-- A sheet whose name has the form of a cell, which a formula must
		-- write in quotes.
		make new worksheet at end of wb
		set cellNamedSheet to worksheet 3 of wb
		set name of cellNamedSheet to "Q1"

		-- Constants. Each value on Data is column number * 100 + row number,
		-- so a result shows which cells a formula read.
		set value of range "A1:E10" of dataSheet to {¬
			{101, 201, 301, 401, 501}, ¬
			{102, 202, 302, 402, 502}, ¬
			{103, 203, 303, 403, 503}, ¬
			{104, 204, 304, 404, 504}, ¬
			{105, 205, 305, 405, 505}, ¬
			{106, 206, 306, 406, 506}, ¬
			{107, 207, 307, 407, 507}, ¬
			{108, 208, 308, 408, 508}, ¬
			{109, 209, 309, 409, 509}, ¬
			{110, 210, 310, 410, 510}}
		set value of range "A1:A10" of cellNamedSheet to {{1001}, {1002}, {1003}, {1004}, {1005}, {1006}, {1007}, {1008}, {1009}, {1010}}
		set value of range "A1:A10" of fillSheet to {{1}, {2}, {3}, {4}, {5}, {6}, {7}, {8}, {9}, {10}}
		set value of range "G1:K1" of fillSheet to {{11, 12, 13, 14, 15}}

		-- A relative reference, filled down.
		set formula of range "B1" of fillSheet to "=A1*2"
		fill down range "B1:B10" of fillSheet

		-- Each combination of $ on the column and the row, filled down.
		set formula of range "C1" of fillSheet to "=$A1+A$1+$A$1+A1"
		fill down range "C1:C10" of fillSheet

		-- References to another sheet, a single cell and a range.
		set formula of range "D1" of fillSheet to "=Data!A1+Data!$B$1+SUM(Data!A1:B2)"
		fill down range "D1:D10" of fillSheet

		-- A whole column and a whole row, filled down.
		set formula of range "E1" of fillSheet to "=SUM(Data!A:A)+SUM(Data!1:1)+SUM(Data!$A:$A)"
		fill down range "E1:E10" of fillSheet

		-- A fill to the right.
		set formula of range "G2" of fillSheet to "=G1+$G1+G$1"
		fill right range "G2:K2" of fillSheet

		-- A whole column and a whole row, filled to the right.
		set formula of range "G3" of fillSheet to "=SUM(Data!A:A)+SUM(Data!1:1)"
		fill right range "G3:K3" of fillSheet

		-- One cell inside a filled range is then given another formula.
		set formula of range "M1" of fillSheet to "=A1+1"
		fill down range "M1:M10" of fillSheet
		set formula of range "M5" of fillSheet to "=A5*100"

		-- A function name and a string that look like cell references.
		set formula of range "N1" of fillSheet to "=LOG10(A1)&\"A1\""
		fill down range "N1:N10" of fillSheet

		-- The next four fills move a relative reference past an edge of the
		-- sheet, to show what Excel writes for those cells.

		-- Up: in P1 and P2 the referenced row is above row 1.
		set formula of range "P10" of fillSheet to "=A8"
		fill up range "P1:P10" of fillSheet

		-- Left: in R12 and S12 the referenced column is left of column A.
		set formula of range "V12" of fillSheet to "=C12"
		fill left range "R12:V12" of fillSheet

		-- Down: in R4 and R5 the referenced row is below row 1048576.
		set formula of range "R1" of fillSheet to "=A1048574"
		fill down range "R1:R5" of fillSheet

		-- Right: in U14 and V14 the referenced column is right of column XFD.
		set formula of range "R14" of fillSheet to "=XFB1"
		fill right range "R14:V14" of fillSheet

		-- The two corners of the range change order: from X4 upwards the
		-- relative row is above row 5, the absolute one.
		set formula of range "X10" of fillSheet to "=SUM(A$5:A10)"
		fill up range "X1:X10" of fillSheet

		-- A reference to the sheet named like a cell, filled down.
		set formula of range "Z1" of fillSheet to "='Q1'!A1"
		fill down range "Z1:Z10" of fillSheet

		save workbook as wb filename outPath file format Excel XML file format
		close active workbook saving no
	end tell
end run
