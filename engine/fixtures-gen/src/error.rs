//! `FixturesGenError`: why the workbooks were not all written. `main.rs`
//! prints it to stderr and exits with [`FixturesGenError::exit_status`].

use crate::MAX_ROWS;
use rust_xlsxwriter::XlsxError;
use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Why [`run`](crate::run) stopped. The workbooks written before it
/// stopped stay written.
#[derive(Debug, Error)]
pub enum FixturesGenError {
    /// The command line gives no directory, `repack`, `styles`, `structure`,
    /// `layout`, `cells-edit`, `ops` or `rows` is not followed by two directories, `cells`,
    /// `blank` or `row-height` is not followed by exactly one directory, or
    /// `write-shared` or `write-shared-verified` is not followed by exactly a
    /// directory and a book, `ops-worst` is not followed by exactly one
    /// directory, `write-ops` by exactly two paths, or `shared-ops` by exactly
    /// a directory and a book.
    #[error(
        "usage: xlsx-graft-fixtures-gen <dir> [rows-<n>|shared-<n>...] | repack <fixtures-dir> <dir> | cells <dir> | blank <dir> | rows <fixtures-dir> <dir> | row-height <dir> | styles <fixtures-dir> <dir> | structure <fixtures-dir> <dir> | layout <fixtures-dir> <dir> | cells-edit <fixtures-dir> <dir> | ops <fixtures-dir> <dir> | ops-worst <dir> | write-ops <ops.ndjson> <out.xlsx> | write-shared <dir> shared-<n> | write-shared-verified <dir> shared-<n> | shared-ops <dir> shared-<n>"
    )]
    Usage,
    /// A book on the command line is not `rows-<n>` or `shared-<n>` with
    /// `<n>` a decimal number from 1 to [`MAX_ROWS`]; the field is the
    /// argument as given.
    #[error("{0:?} is not rows-<n> or shared-<n> with <n> from 1 to {MAX_ROWS}")]
    Book(String),
    /// The directory could not be created, or a workbook written could not
    /// be renamed to its file name; `path` is the directory or the
    /// workbook's path.
    #[error("{}: {source}", path.display())]
    Io {
        /// The directory, or the workbook's path.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// rust_xlsxwriter could not write the workbook to `path`.
    #[error("{}: {source}", path.display())]
    Xlsx {
        /// The path the workbook was being written to.
        path: PathBuf,
        /// What rust_xlsxwriter said.
        source: XlsxError,
    },
    /// `repack` or `styles` could not write the workbook at `path` again: it
    /// is not a package the engine reads, or it holds an entry that cannot be
    /// read (for `styles`, a styles part or a worksheet it refuses), or the
    /// engine failed to write it. `detail` says which.
    #[error("{}: {detail}", path.display())]
    Repack {
        /// The workbook that was being repacked or given styles.
        path: PathBuf,
        /// The diagnostics or the error, as text.
        detail: String,
    },
    /// `cells` could not write the workbook at `path`: its parts could not
    /// be written, or the zip or the file could not. `detail` says which.
    #[error("{}: {detail}", path.display())]
    Cells {
        /// The workbook that was being written.
        path: PathBuf,
        /// The error, as text.
        detail: String,
    },
    /// `blank` could not write the workbook at `path`: its defaults were
    /// refused, the built-in workbook could not be edited, or the zip or the
    /// file could not be written. `detail` says which.
    #[error("{}: {detail}", path.display())]
    Blank {
        /// The workbook that was being written.
        path: PathBuf,
        /// The error, as text.
        detail: String,
    },
    /// `rows` could not write the workbook at `path`: the built-in workbook
    /// could not be edited, a value was refused, or the zip or the file could
    /// not be written. `detail` says which.
    #[error("{}: {detail}", path.display())]
    Rows {
        /// The workbook that was being written.
        path: PathBuf,
        /// The error, as text.
        detail: String,
    },
    /// `ops` could not write the workbook at `path`: the write session that
    /// makes it did not end `ok`. `detail` is its report, as JSON.
    #[error("{}: {detail}", path.display())]
    Ops {
        /// The workbook that was being written.
        path: PathBuf,
        /// The session's report, as JSON.
        detail: String,
    },
    /// `write-shared` or `write-shared-verified` was given a book that is not `shared-<n>` with `<n>` a
    /// decimal number from 1 to [`MAX_ROWS`]; the field is the argument as
    /// given.
    #[error("{0:?} is not shared-<n> with <n> from 1 to {MAX_ROWS}")]
    WriteSharedBook(String),
    /// `write-shared` or `write-shared-verified` could not write the workbook
    /// at `path`: the built-in workbook could not be edited, the `RowsWriter`
    /// refused a row, the zip or the file could not be written, or (for
    /// `write-shared-verified`) `prepare_parts` returns `Prepared::Invalid` for the
    /// default policy and rules, or the workbook written fails its verification. `detail` says which.
    #[error("{}: {detail}", path.display())]
    WriteShared {
        /// The workbook that was being written.
        path: PathBuf,
        /// The error, as text.
        detail: String,
    },
    /// `shared-ops` was given a book that is not `shared-<n>` with `<n>` a
    /// decimal number from 1 to [`MAX_ROWS`]; the field is the argument as
    /// given.
    #[error("{0:?} is not shared-<n> with <n> from 1 to {MAX_ROWS}")]
    SharedOpsBook(String),
    /// `row-height` could not write the workbook at `path`: its defaults were
    /// refused, the built-in workbook could not be edited, or the zip or the
    /// file could not be written. `detail` says which.
    #[error("{}: {detail}", path.display())]
    RowHeight {
        /// The workbook that was being written.
        path: PathBuf,
        /// The error, as text.
        detail: String,
    },
    /// Writing the line that names a written workbook to `out` (standard
    /// output in the binary) failed.
    #[error("writing to the output failed: {0}")]
    Output(io::Error),
}

impl FixturesGenError {
    /// The binary's exit status for this error: 2 for a command line it
    /// cannot read ([`Usage`](Self::Usage), [`Book`](Self::Book),
    /// [`WriteSharedBook`](Self::WriteSharedBook),
    /// [`SharedOpsBook`](Self::SharedOpsBook)),
    /// 1 for a workbook it could not write or report.
    #[must_use]
    pub fn exit_status(&self) -> u8 {
        match self {
            Self::Usage | Self::Book(_) | Self::WriteSharedBook(_) | Self::SharedOpsBook(_) => 2,
            Self::Io { .. }
            | Self::Xlsx { .. }
            | Self::Repack { .. }
            | Self::Cells { .. }
            | Self::Blank { .. }
            | Self::Rows { .. }
            | Self::RowHeight { .. }
            | Self::Ops { .. }
            | Self::WriteShared { .. }
            | Self::Output(_) => 1,
        }
    }
}
