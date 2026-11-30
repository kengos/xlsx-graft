//! The eleven workbooks `row-height` writes: [`Book`] and the table [`BOOKS`].

/// A workbook written: its file name, the font of the Normal cell style, the
/// `sheetFormatPr` (`defaultRowHeight` and `customHeight`; none when it is
/// not written), the height of row 2, and what else the workbook has.
pub(super) struct Book {
    pub(super) name: &'static str,
    pub(super) font: (&'static str, f64),
    pub(super) format: Option<(f64, bool)>,
    pub(super) height: f64,
    pub(super) dy_descent: bool,
    pub(super) known_fonts: bool,
    pub(super) cell_font: bool,
    pub(super) theme: bool,
    /// Whether the worksheet has a `sheetViews` with one `sheetView`.
    pub(super) sheet_views: bool,
}

/// The workbook 1, from which the others differ.
const BASE: Book = Book {
    name: "01-auto.xlsx",
    font: ("Yu Gothic", 11.0),
    format: None,
    height: 20.0,
    dy_descent: false,
    known_fonts: false,
    cell_font: false,
    theme: false,
    sheet_views: false,
};

/// The workbook 3, from which the workbooks 5 to 11 differ.
const CUSTOM: Book = Book {
    name: "03-custom-20.xlsx",
    format: Some((20.0, true)),
    ..BASE
};

/// The workbooks written, in order.
pub(super) const BOOKS: [Book; 11] = [
    BASE,
    Book {
        name: "02-default-15.xlsx",
        format: Some((15.0, false)),
        height: 15.0,
        ..BASE
    },
    CUSTOM,
    Book {
        name: "04-custom-30.xlsx",
        format: Some((30.0, true)),
        height: 30.0,
        ..BASE
    },
    Book {
        name: "05-dy-descent.xlsx",
        dy_descent: true,
        ..CUSTOM
    },
    Book {
        name: "06-known-fonts.xlsx",
        dy_descent: true,
        known_fonts: true,
        ..CUSTOM
    },
    Book {
        name: "07-calibri-cell-font.xlsx",
        font: ("Calibri", 11.0),
        cell_font: true,
        ..CUSTOM
    },
    Book {
        name: "08-ms-gothic.xlsx",
        font: ("MS Gothic", 11.0),
        ..CUSTOM
    },
    Book {
        name: "09-arial-10.xlsx",
        font: ("Arial", 10.0),
        ..CUSTOM
    },
    Book {
        name: "10-theme.xlsx",
        theme: true,
        ..CUSTOM
    },
    Book {
        name: "11-sheet-views.xlsx",
        sheet_views: true,
        ..CUSTOM
    },
];
