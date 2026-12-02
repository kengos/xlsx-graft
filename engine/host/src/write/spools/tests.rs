//! `Spools`: a clone makes spools from the factory the original wraps.

use super::{Dest, Spools, split};
use crate::write::session::Sink;
use std::path::Path;
use xlsx_graft_spool::{MemorySpools, SpoolFactory};

#[test]
fn a_path_sink_makes_temporary_files_and_a_memory_sink_uses_the_hosts_factory() {
    let path = Path::new("out.xlsx");
    let (mut files, dest) = split(Sink::Path(path));
    assert_eq!(dest, Dest::Path(path));
    let mut spool = files.create().unwrap();
    spool.append(b"abc").unwrap();
    let mut back = [0; 3];
    spool.read_exact_at(0, &mut back).unwrap();
    assert_eq!(&back, b"abc");

    let mut memory = MemorySpools;
    let (spools, dest) = split(Sink::Bytes(&mut memory));
    assert_eq!(dest, Dest::Bytes);
    let mut clone = spools.clone();
    let mut spool = clone.create().unwrap();
    spool.append(b"xyz").unwrap();
    let mut back = [0; 3];
    spool.read_exact_at(0, &mut back).unwrap();
    assert_eq!(&back, b"xyz");
    assert!(matches!(spools, Spools::Memory(_)));
}
