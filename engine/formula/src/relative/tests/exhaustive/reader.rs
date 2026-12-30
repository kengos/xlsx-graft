//! A reader of the formulas that the parts of the exhaustive test can make,
//! in the forms Excel saves. It shares nothing with the engine: it has its
//! own tokens and grammar, and it shifts the cells, columns and rows it reads
//! by one column and one row.

/// Why a text is no correct formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Why {
    /// A run of letters, digits and `.` that is no cell, column, name or
    /// number: `1A`, `.A`.
    BadWord,
    /// A `|` (a DDE link needs `!` and an item, which Excel quotes), or a
    /// quoted sheet name with no `!` after it.
    Stray,
    /// Something follows a whole operand with nothing between them: `)A`,
    /// `A#A`, or a `(` right after a cell.
    Adjacent,
    /// An operand is missing: at the start, after `:`, `(` or a prefix.
    NoOperand,
    /// A `(` with no `)`, or a `)` with no `(`.
    Unbalanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Space,
    Cell,
    Letters,
    Name,
    Integer,
    Decimal,
    Quoted,
    /// `[1]`: an external book before `!` or a sheet, else the column `1`
    /// of a table.
    Bracket,
    Colon,
    Bang,
    Open,
    Close,
    Hash,
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    kind: Kind,
    text: &'a str,
    start: usize,
}

/// The kind of a run of letters, digits and `.`.
fn word(text: &str) -> Option<Kind> {
    let letters = text.len()
        - text
            .trim_start_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    let rest = &text[letters..];
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = &rest[digits..];
    if letters == 0 {
        let numeric = text.chars().all(|c| c.is_ascii_digit() || c == '.');
        let dots = text.matches('.').count();
        return match (numeric, dots) {
            (true, 0) => Some(Kind::Integer),
            (true, 1) if text.len() > 1 => Some(Kind::Decimal),
            _ => None,
        };
    }
    let cell_like = letters <= 3 && digits > 0;
    match (cell_like, after.is_empty()) {
        (true, true) => Some(Kind::Cell),
        (true, false) => Some(Kind::Name),
        (false, _) if rest.is_empty() && letters <= 3 => Some(Kind::Letters),
        (false, _) => Some(Kind::Name),
    }
}

fn tokens(text: &str) -> Result<Vec<Token<'_>>, Why> {
    let mut tokens = Vec::new();
    let mut start = 0;
    while let Some(c) = text[start..].chars().next() {
        let rest = &text[start..];
        let in_word = |c: char| c.is_ascii_alphanumeric() || c == '.';
        let (kind, len) = match c {
            ' ' => (Kind::Space, rest.len() - rest.trim_start_matches(' ').len()),
            ':' => (Kind::Colon, 1),
            '!' => (Kind::Bang, 1),
            '(' => (Kind::Open, 1),
            ')' => (Kind::Close, 1),
            '#' => (Kind::Hash, 1),
            '[' if rest.starts_with("[1]") => (Kind::Bracket, 3),
            '\'' => {
                // `''` in the quotes is one `'`.
                let mut at = 1;
                loop {
                    at += rest[at..].find('\'').ok_or(Why::Stray)? + 1;
                    if !rest[at..].starts_with('\'') {
                        break;
                    }
                    at += 1;
                }
                (Kind::Quoted, at)
            }
            _ if in_word(c) => {
                let len = rest.len() - rest.trim_start_matches(in_word).len();
                (word(&rest[..len]).ok_or(Why::BadWord)?, len)
            }
            _ => return Err(Why::Stray),
        };
        tokens.push(Token {
            kind,
            text: &rest[..len],
            start,
        });
        start += len;
    }
    Ok(tokens)
}

struct Reader<'a> {
    tokens: Vec<Token<'a>>,
    at: usize,
    /// The bytes of each column and row read, in ascending order.
    parts: Vec<(usize, usize)>,
}

impl<'a> Reader<'a> {
    fn kind(&self, ahead: usize) -> Option<Kind> {
        self.tokens.get(self.at + ahead).map(|token| token.kind)
    }

    fn space(&mut self) -> bool {
        let space = self.kind(0) == Some(Kind::Space);
        self.at += usize::from(space);
        space
    }

    /// Operands with `:` between them, and spaces between those ranges (the
    /// intersection), up to the end or a `)`.
    fn intersection(&mut self) -> Result<(), Why> {
        loop {
            self.operand()?;
            let spaced = self.space();
            if self.kind(0) == Some(Kind::Colon) {
                self.at += 1;
                self.space();
            } else if matches!(self.kind(0), None | Some(Kind::Close)) {
                return Ok(());
            } else if !spaced {
                return Err(Why::Adjacent);
            }
        }
    }

    fn is_sheet(&self, ahead: usize) -> bool {
        matches!(self.kind(ahead), Some(Kind::Letters | Kind::Name))
    }

    fn operand(&mut self) -> Result<(), Why> {
        let book = self.kind(0) == Some(Kind::Bracket)
            && matches!(
                self.kind(1),
                Some(Kind::Bang | Kind::Letters | Kind::Name | Kind::Quoted)
            );
        self.at += usize::from(book);
        if book && self.kind(0) == Some(Kind::Bang) {
            // A name or a function of the external book.
            self.at += 1;
            return match self.kind(0) {
                Some(Kind::Letters | Kind::Name) => self.name_or_call(),
                _ => Err(Why::NoOperand),
            };
        }
        let quoted = !book && self.kind(0) == Some(Kind::Quoted);
        if (quoted || self.is_sheet(0)) && self.kind(1) == Some(Kind::Bang) {
            self.at += 2;
            return self.after_prefix(false);
        }
        let two_sheets = self.is_sheet(0)
            && self.kind(1) == Some(Kind::Colon)
            && self.is_sheet(2)
            && self.kind(3) == Some(Kind::Bang);
        if two_sheets {
            self.at += 4;
            return self.after_prefix(true);
        }
        match self.kind(0) {
            _ if book => Err(Why::NoOperand),
            Some(Kind::Quoted) => Err(Why::Stray),
            Some(Kind::Open) => {
                self.at += 1;
                self.space();
                self.parentheses()
            }
            Some(Kind::Bracket) => {
                self.at += 1;
                Ok(())
            }
            Some(Kind::Letters | Kind::Name) if !self.is_range(Kind::Letters) => {
                self.name_or_call()
            }
            Some(Kind::Integer | Kind::Decimal) if !self.is_range(Kind::Integer) => {
                self.at += 1;
                Ok(())
            }
            Some(Kind::Cell | Kind::Letters | Kind::Integer) => self.reference(),
            _ => Err(Why::NoOperand),
        }
    }

    /// A cell, column or row, and for two sheets nothing else.
    fn after_prefix(&mut self, two_sheets: bool) -> Result<(), Why> {
        if self.kind(0) == Some(Kind::Cell)
            || self.is_range(Kind::Letters)
            || self.is_range(Kind::Integer)
        {
            self.reference()
        } else if !two_sheets && matches!(self.kind(0), Some(Kind::Letters | Kind::Name)) {
            self.name_or_call()
        } else {
            Err(Why::NoOperand)
        }
    }

    /// Whether whole columns (`Kind::Letters`) or rows (`Kind::Integer`)
    /// start at the token being read: they do not when `(`, `!`, `[1]` or
    /// `#` follows the second word with nothing between them.
    fn is_range(&self, end: Kind) -> bool {
        let skip = |at: usize| at + usize::from(self.kind(at) == Some(Kind::Space));
        let colon = skip(1);
        let last = skip(colon + 1);
        self.kind(0) == Some(end)
            && self.kind(colon) == Some(Kind::Colon)
            && self.kind(last) == Some(end)
            && !matches!(
                self.kind(last + 1),
                Some(Kind::Open | Kind::Bang | Kind::Bracket | Kind::Hash)
            )
    }

    /// A cell with its `#`, if any, or whole columns or rows.
    fn reference(&mut self) -> Result<(), Why> {
        let first = self.tokens[self.at];
        self.part(first);
        self.at += 1;
        if first.kind == Kind::Cell {
            self.spill();
        } else {
            self.space();
            self.at += 1;
            self.space();
            self.part(self.tokens[self.at]);
            self.at += 1;
        }
        Ok(())
    }

    fn part(&mut self, token: Token<'a>) {
        let row = token
            .text
            .trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let column = token.text.len() - row.len();
        if column > 0 {
            self.parts.push((token.start, token.start + column));
        }
        if !row.is_empty() {
            self.parts
                .push((token.start + column, token.start + token.text.len()));
        }
    }

    fn name_or_call(&mut self) -> Result<(), Why> {
        self.at += 1;
        if self.kind(0) == Some(Kind::Bracket) {
            // A structured reference.
            self.at += 1;
        } else if self.kind(0) == Some(Kind::Open) {
            self.at += 1;
            self.space();
            // A call may have no argument.
            if self.kind(0) == Some(Kind::Close) {
                self.at += 1;
                self.spill();
                return Ok(());
            }
            return self.parentheses();
        } else {
            self.spill();
        }
        Ok(())
    }

    /// Reads the `#` of a spilled range when the token being read is `#`.
    fn spill(&mut self) {
        self.at += usize::from(self.kind(0) == Some(Kind::Hash));
    }

    /// What follows a `(`, up to its `)`.
    fn parentheses(&mut self) -> Result<(), Why> {
        self.intersection()?;
        if self.kind(0) != Some(Kind::Close) {
            return Err(Why::Unbalanced);
        }
        self.at += 1;
        self.spill();
        Ok(())
    }
}

/// The column after `column`, both in letters.
fn next_column(column: &str) -> String {
    let mut letters: Vec<u8> = column.to_ascii_uppercase().into_bytes();
    let mut at = letters.len();
    loop {
        if at == 0 {
            letters.insert(0, b'A');
            break;
        }
        at -= 1;
        if letters[at] == b'Z' {
            letters[at] = b'A';
        } else {
            letters[at] += 1;
            break;
        }
    }
    letters.into_iter().map(char::from).collect()
}

/// `text` with each cell, column and row moved one column right and one row
/// down, or why `text` is no correct formula.
pub(super) fn shift_by_one(text: &str) -> Result<String, Why> {
    let mut reader = Reader {
        tokens: tokens(text)?,
        at: 0,
        parts: Vec::new(),
    };
    reader.space();
    reader.intersection()?;
    if reader.at < reader.tokens.len() {
        // A `)` that closes nothing.
        return Err(Why::Unbalanced);
    }
    let mut shifted = String::new();
    let mut copied = 0;
    for (start, end) in reader.parts {
        let part = &text[start..end];
        shifted.push_str(&text[copied..start]);
        match part.parse::<u32>() {
            Ok(row) => shifted.push_str(&(row + 1).to_string()),
            Err(_) => shifted.push_str(&next_column(part)),
        }
        copied = end;
    }
    shifted.push_str(&text[copied..]);
    Ok(shifted)
}
