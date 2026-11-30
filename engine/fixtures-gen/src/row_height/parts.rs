//! The text of the parts `row-height` replaces: the worksheet of each
//! workbook, the styles part of the three that differ from the built-in
//! one, and [`Text`], the writer of a part that is text as it is.

use super::Book;
use std::io::{BufRead, Write};
use xlsx_graft_cell::number_text;
use xlsx_graft_write::blank::{self, DefaultFont};
use xlsx_graft_write::{PartRewriter, PartWriter, WriteError};

/// The namespace of the markup compatibility attributes
/// (ECMA-376-3, the markup compatibility part: the `mc:Ignorable` attribute).
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The namespace of the extension attributes Excel writes (MS-XLSX 2.2.4.12
/// for the row and `sheetFormatPr`, 2.5.3 `dyDescent`, 2.5.5 `knownFonts`).
const X14AC: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac";

/// The XML declaration every part starts with.
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// The `dyDescent` that Windows' Japanese Excel is remembered to write for a
/// workbook of Yu Gothic 11: 0.4. It is not checked against a primary source.
/// MS-XLSX 2.5.3 defines the attribute and gives no value for any font.
const DY_DESCENT: &str = " x14ac:dyDescent=\"0.4\"";

/// The part's content is `self.0`, whatever the part held before.
pub(super) struct Text(pub(super) String);

impl PartRewriter for Text {
    fn rewrite(&mut self, _: &mut dyn BufRead, out: &mut dyn Write) -> Result<(), WriteError> {
        Ok(out.write_all(self.0.as_bytes())?)
    }
}

impl PartWriter for Text {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        Ok(out.write_all(self.0.as_bytes())?)
    }
}

/// The root's declarations of the namespaces of [`MC`] and [`X14AC`] and the
/// `mc:Ignorable` that names the latter (MS-XLSX 2.2.4.12 for the worksheet,
/// 2.2.4.9 for the styles part).
fn ignorable() -> String {
    format!(" xmlns:mc=\"{MC}\" xmlns:x14ac=\"{X14AC}\" mc:Ignorable=\"x14ac\"")
}

/// The worksheet part of `book`, its elements in the order of CT_Worksheet
/// (ECMA-376-1:2016 §18.3.1.99): a dimension, a `sheetViews` with one
/// `sheetView` when the book has one (the writers of `xlsx-graft-write`
/// always write it; the workbooks 1 to 10 leave it out to be compared with
/// the workbook 11), the `sheetFormatPr` when the book has one, and a
/// sheetData with two rows. Row 1 has no height, row 2 the height
/// `book.height` with `customHeight="1"`.
pub(super) fn worksheet(book: &Book) -> String {
    // The heights are finite, so `number_text` returns `Ok`.
    let number = |x| number_text(x).unwrap_or_default();
    let height = number(book.height);
    let descent = if book.dy_descent { DY_DESCENT } else { "" };
    let mut text = format!(
        "{DECLARATION}<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"{}>\n<dimension ref=\"A1:A2\"/>\n",
        if book.dy_descent {
            ignorable()
        } else {
            String::new()
        },
    );
    if book.sheet_views {
        text.push_str("<sheetViews><sheetView workbookViewId=\"0\"/></sheetViews>\n");
    }
    if let Some((default, custom)) = book.format {
        let custom = if custom { " customHeight=\"1\"" } else { "" };
        text.push_str(&format!(
            "<sheetFormatPr defaultRowHeight=\"{}\"{custom}{descent}/>\n",
            number(default)
        ));
    }
    let style = if book.cell_font { " s=\"1\"" } else { "" };
    text.push_str(&format!(
        "<sheetData>\n<row r=\"1\"{descent}><c r=\"A1\"{style} t=\"inlineStr\"><is><t>auto height</t></is></c></row>\n<row r=\"2\" ht=\"{height}\" customHeight=\"1\"{descent}><c r=\"A2\" t=\"inlineStr\"><is><t>height {height}</t></is></c></row>\n</sheetData></worksheet>"
    ));
    text
}

/// The styles part of `book` when it is not the built-in one for the font of
/// the book (ECMA-376-1:2016 §18.8): the fonts known (`x14ac:knownFonts`,
/// MS-XLSX 2.5.5) for the sixth workbook, a second font and a second cell
/// format (`applyFont`) for the seventh, and the font `scheme` `minor`
/// (§18.8.35) for the tenth. The text is [`blank::styles`] with parts of the
/// string replaced; the elements stay in the order of CT_Stylesheet
/// (§18.8.39) and CT_Font. The sixth workbook has `x14ac:knownFonts` on the
/// `fonts` element, not on `font` as MS-XLSX 2.2.4.9 says, because Windows
/// Excel is remembered to write `<fonts count="…" x14ac:knownFonts="1">`
/// (not checked against a primary source).
pub(super) fn styles(book: &Book, font: &DefaultFont) -> Option<String> {
    let base = blank::styles(font);
    let name = format!("<name val=\"{}\"/>", font.name());
    let size = number_text(font.size()).unwrap_or_default();
    let normal = format!("<font><sz val=\"{size}\"/>{name}</font>");
    if book.known_fonts {
        // MS-XLSX 2.2.4.9 says `knownFonts` extends the `font` element, but
        // Windows Excel is remembered to write it on `fonts` (not checked
        // against a primary source), so it is written on `fonts` here.
        let root =
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"";
        let with = base.replacen(root, &format!("{root}{}", ignorable()), 1);
        return Some(with.replacen(
            "<fonts count=\"1\">",
            "<fonts count=\"1\" x14ac:knownFonts=\"1\">",
            1,
        ));
    }
    if book.cell_font {
        let cell_xf = "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>";
        let second = "<font><sz val=\"11\"/><name val=\"Yu Gothic\"/></font>";
        let with = base.replacen("<fonts count=\"1\">", "<fonts count=\"2\">", 1);
        let with = with.replacen("</fonts>", &format!("{second}</fonts>"), 1);
        let applied = "<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>";
        let with = with.replacen("<cellXfs count=\"1\">", "<cellXfs count=\"2\">", 1);
        return Some(with.replacen(cell_xf, &format!("{cell_xf}{applied}"), 1));
    }
    book.theme.then(|| {
        let scheme = format!("<font><sz val=\"{size}\"/>{name}<scheme val=\"minor\"/></font>");
        base.replacen(&normal, &scheme, 1)
    })
}
