//! `written` for a session whose structure was not opened; what is written of a
//! link is in `write/tests/hyperlink.rs`.

use super::written;
use crate::failure::Failure;
use crate::write::book::SheetPlace;
use crate::write::links::{Goes, HeldLinks, Link};
use crate::write::stop::Stop;
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::CellRange;

#[test]
fn a_link_with_no_structure_is_an_error_and_a_sheet_with_no_link_is_not() {
    let place = || SheetPlace::Existing(0, PartName::parse("/xl/a.xml").unwrap());
    let placed = |links: HeldLinks| links.placed(&[]).ok().unwrap();
    let none = vec![(place(), placed(HeldLinks::default()))];
    let kept = written(none, None).ok().unwrap();
    assert!(kept.iter().all(|(_, links)| links.is_empty()));

    let mut held = HeldLinks::default();
    let link = Link {
        range: CellRange::parse("A1").unwrap(),
        goes: Goes::Name("Total".to_owned()),
        tooltip: None,
        bytes: 0,
    };
    held.hold(3, link);
    let links = vec![
        (place(), placed(HeldLinks::default())),
        (place(), placed(held)),
    ];
    let Err(Stop::Failed(error)) = written(links, None) else {
        panic!("not an error of the engine");
    };
    let message = "a link cannot be added: no op opened the structure of the workbook";
    assert_eq!(error, Failure::io(message.to_owned()));
}
