//! `Maker`: from which byte the writer of a sheet's rows spills the deflated
//! rows, for a workbook written to a file and for one written to memory.

use super::Maker;
use crate::write::session::Sink;
use crate::write::spools::split;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_spool::MemorySpools;

#[test]
fn rows_written_to_a_file_spill_from_the_first_byte_and_rows_written_to_memory_at_the_limit() {
    let (files, _) = split(Sink::Path(std::path::Path::new("out.xlsx")));
    let maker = Maker::new(files, 1 << 20, DateSystem::Base1900);
    assert_eq!(maker.spill_at, 0);
    let mut factory = MemorySpools;
    let (memory, _) = split(Sink::Bytes(&mut factory));
    let maker = Maker::new(memory, 1 << 20, DateSystem::Base1900);
    assert_eq!(maker.spill_at, 1 << 20);
}
