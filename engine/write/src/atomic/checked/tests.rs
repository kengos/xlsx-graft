//! [`write_file_checked`]: the file is renamed only for a `Keep`, the check
//! reads exactly the bytes written from the first one, and in every other
//! case the file is as it was and no temporary file is left.

use crate::{Verdict, WriteError, write_file_checked};
use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::rc::Rc;

/// The error type of a caller of the function.
#[derive(Debug, PartialEq, Eq)]
enum Mine {
    Write(String),
    Check,
}

impl From<WriteError> for Mine {
    fn from(error: WriteError) -> Self {
        Self::Write(error.to_string())
    }
}

/// The names in `folder`, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

type Written = Box<dyn FnOnce(&mut dyn Write) -> Result<Option<u64>, WriteError>>;
type Checked = Box<dyn FnOnce(u64, &mut File) -> Result<Verdict<Vec<u8>>, Mine>>;

/// Calls `write_file_checked` with the one set of types every test uses:
/// the coverage gate counts a line of a generic function as covered only
/// when one instantiation covers it, and each closure has a type of its own.
fn run(path: &Path, write: Written, check: Checked) -> Result<Option<Verdict<Vec<u8>>>, Mine> {
    write_file_checked(path, write, check)
}

/// Writes `bytes`.
fn writes(bytes: Vec<u8>) -> Written {
    Box::new(move |out| {
        out.write_all(&bytes)?;
        Ok(Some(7))
    })
}

/// A check that gives `verdict` of nothing.
fn says(verdict: fn(Vec<u8>) -> Verdict<Vec<u8>>) -> Checked {
    Box::new(move |_, _| Ok(verdict(Vec::new())))
}

#[test]
fn a_keep_renames_the_file_and_the_check_reads_the_bytes_written_from_the_first() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    std::fs::write(&path, b"before").unwrap();
    let data = vec![b'x'; 200_000];
    let (during, expected) = (path.clone(), data.clone());
    let check: Checked = Box::new(move |value, file| {
        assert_eq!(value, 7);
        // The old file is still there while the check runs.
        assert_eq!(std::fs::read(&during).unwrap(), b"before");
        let mut seen = Vec::new();
        file.read_to_end(&mut seen).unwrap();
        assert_eq!(seen, expected);
        // It can be read again from where the check seeks.
        file.seek(SeekFrom::Start(199_990)).unwrap();
        let mut tail = Vec::new();
        file.read_to_end(&mut tail).unwrap();
        assert_eq!(tail, vec![b'x'; 10]);
        Ok(Verdict::Keep(b"kept".to_vec()))
    });
    let verdict = run(&path, writes(data.clone()), check).unwrap();
    assert_eq!(verdict, Some(Verdict::Keep(b"kept".to_vec())));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert_eq!(names(folder.path()), ["book.xlsx"]);
}

#[test]
fn a_keep_makes_the_file_where_there_was_none() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("new.xlsx");
    let verdict = run(&path, writes(b"new".to_vec()), says(Verdict::Keep)).unwrap();
    assert_eq!(verdict, Some(Verdict::Keep(Vec::new())));
    assert_eq!(std::fs::read(&path).unwrap(), b"new");
    assert_eq!(names(folder.path()), ["new.xlsx"]);
}

#[test]
fn a_discard_leaves_the_file_as_it_was_and_no_temporary_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    std::fs::write(&path, b"before").unwrap();
    let verdict = run(&path, writes(b"after".to_vec()), says(Verdict::Discard)).unwrap();
    assert_eq!(verdict, Some(Verdict::Discard(Vec::new())));
    assert_eq!(std::fs::read(&path).unwrap(), b"before");
    assert_eq!(names(folder.path()), ["book.xlsx"]);
}

#[test]
fn an_error_of_the_check_is_returned_and_the_file_is_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    std::fs::write(&path, b"before").unwrap();
    let check: Checked = Box::new(|_, _| Err(Mine::Check));
    let result = run(&path, writes(b"after".to_vec()), check);
    assert_eq!(result, Err(Mine::Check));
    assert_eq!(std::fs::read(&path).unwrap(), b"before");
    assert_eq!(names(folder.path()), ["book.xlsx"]);
}

#[test]
fn a_write_that_gives_nothing_gives_nothing_and_the_check_is_not_called() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    std::fs::write(&path, b"before").unwrap();
    let called = Rc::new(Cell::new(false));
    let seen = Rc::clone(&called);
    let write: Written = Box::new(|out| {
        out.write_all(b"partial")?;
        Ok(None)
    });
    let check: Checked = Box::new(move |_, _| {
        seen.set(true);
        Ok(Verdict::Keep(Vec::new()))
    });
    let result = run(&path, write, check);
    assert_eq!(result, Ok(None));
    assert!(!called.get());
    assert_eq!(std::fs::read(&path).unwrap(), b"before");
    assert_eq!(names(folder.path()), ["book.xlsx"]);
}

#[test]
fn an_error_of_the_write_is_converted_and_a_folder_that_is_not_there_is_an_io_error() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    let write: Written = Box::new(|_| Err(WriteError::Unusable));
    let result = run(&path, write, says(Verdict::Keep));
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.contains("an earlier call failed"), "{message}");
    assert!(names(folder.path()).is_empty());
    let missing = folder.path().join("missing").join("book.xlsx");
    let result = run(&missing, writes(Vec::new()), says(Verdict::Keep));
    let Err(Mine::Write(message)) = result else {
        panic!("{result:?}");
    };
    assert!(message.starts_with("writing the zip failed"), "{message}");
}

#[test]
fn a_keep_that_cannot_rename_over_a_folder_is_an_io_error_and_leaves_no_temporary_file() {
    let folder = tempfile::tempdir().unwrap();
    let taken = folder.path().join("taken");
    std::fs::create_dir(&taken).unwrap();
    let result = run(&taken, writes(b"new".to_vec()), says(Verdict::Keep));
    assert!(matches!(result, Err(Mine::Write(_))), "{result:?}");
    assert_eq!(names(folder.path()), ["taken"]);
}

#[cfg(unix)]
#[test]
fn a_kept_file_replaced_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.xlsx");
    std::fs::write(&path, b"before").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    run(&path, writes(b"after".to_vec()), says(Verdict::Keep)).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"after");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
}
