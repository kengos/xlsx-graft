//! The part of the frames, in VML (ECMA-376-4:2016 §19): [`Shapes`], the frames
//! of the notes added, is the writer of a new one, and [`DrawingRewriter`] puts
//! them in the one a sheet has.

use super::anchor::Frames;
use super::existing::{Drawing, OFFICE, SHAPE, SHAPE_TYPE, VML, is_in};
use crate::sheet::{attribute, retag};
use crate::{PartRewriter, PartWriter, WriteError};
use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::events::{BytesStart, Event};
use xlsx_graft_xml::{XmlLimits, XmlRewriter};

/// The namespace of `x:` names.
const EXCEL: &str = "urn:schemas-microsoft-com:office:excel";

/// The prefixes the shapes are written with, and the namespace of each.
const PREFIXES: [(&str, &str); 3] = [("v", VML), ("o", OFFICE), ("x", EXCEL)];

/// How many numbers of shapes make a group, which an `o:idmap` names.
const GROUP: u32 = 1_024;

/// The frames of notes added to a sheet.
#[derive(Debug)]
pub(super) struct Shapes {
    /// The cell of each note, in the order they are written. There is one.
    pub(super) cells: Vec<CellRef>,
    pub(super) frames: Frames,
    /// What the part they are added to holds.
    pub(super) held: Drawing,
}

/// The declarations of [`PREFIXES`].
fn declarations() -> String {
    let declared = PREFIXES.map(|(prefix, namespace)| format!(" xmlns:{prefix}=\"{namespace}\""));
    declared.concat()
}

impl Shapes {
    /// The groups the numbers of the shapes are in.
    fn groups(&self) -> impl Iterator<Item = u32> {
        let base = self.held.base;
        let count = u32::try_from(self.cells.len()).unwrap_or(u32::MAX);
        (base.saturating_add(1) / GROUP)..=(base.saturating_add(count) / GROUP)
    }

    /// `data`, the groups an `o:idmap` names, with those of the shapes after them.
    fn data(&self, data: &str) -> String {
        let named: HashSet<Option<u32>> = data.split(',').map(|n| n.trim().parse().ok()).collect();
        let missing = self.groups().filter(|group| !named.contains(&Some(*group)));
        let mut text = data.to_owned();
        for group in missing {
            if !text.is_empty() {
                text.push(',');
            }
            text.push_str(&group.to_string());
        }
        text
    }

    /// Writes the `v:shapetype` when the part has none, and a `v:shape` for each
    /// note, each with the declarations `declared`.
    fn write_shapes(&self, out: &mut dyn Write, declared: &str) -> io::Result<()> {
        if !self.held.has_type {
            write!(
                out,
                "<v:shapetype{declared} id=\"{SHAPE_TYPE}\" coordsize=\"21600,21600\" o:spt=\"202\" path=\"m,l,21600r21600,l21600,xe\"><v:stroke joinstyle=\"miter\"/><v:path gradientshapeok=\"t\" o:connecttype=\"rect\"/></v:shapetype>"
            )?;
        }
        for (cell, added) in self.cells.iter().zip(1_u32..) {
            let number = self.held.base.saturating_add(added);
            let anchor = self.frames.anchor(*cell);
            let anchor = anchor.map(|number| number.to_string()).join(", ");
            let (row, column) = (cell.row() - 1, cell.column() - 1);
            write!(
                out,
                "<v:shape{declared} id=\"{SHAPE}{number}\" type=\"#{SHAPE_TYPE}\" style=\"position:absolute;visibility:hidden\" fillcolor=\"#ffffe1\" o:insetmode=\"auto\"><v:fill color2=\"#ffffe1\"/><v:shadow on=\"t\" color=\"black\" obscured=\"t\"/><v:path o:connecttype=\"none\"/><v:textbox style=\"mso-direction-alt:auto\"><div style=\"text-align:left\"></div></v:textbox><x:ClientData ObjectType=\"Note\"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{anchor}</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{row}</x:Row><x:Column>{column}</x:Column></x:ClientData></v:shape>"
            )?;
        }
        Ok(())
    }
}

impl PartWriter for Shapes {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let (declared, data) = (declarations(), self.data(""));
        write!(
            out,
            "<xml{declared}><o:shapelayout v:ext=\"edit\"><o:idmap v:ext=\"edit\" data=\"{data}\"/></o:shapelayout>"
        )?;
        self.write_shapes(out, "")?;
        out.write_all(b"</xml>")?;
        Ok(())
    }
}

/// Writes the part of the frames a sheet has with shapes added at its end, and
/// every byte it does not change as it was.
pub(super) struct DrawingRewriter {
    shapes: Shapes,
    limits: XmlLimits,
}

impl DrawingRewriter {
    /// The rewriter that adds `shapes`.
    pub(super) fn new(shapes: Shapes, limits: XmlLimits) -> Self {
        Self { shapes, limits }
    }

    /// `start`, an `o:idmap`, naming the groups of the shapes too.
    fn named(&self, start: &BytesStart<'_>) -> BytesStart<'static> {
        let data = attribute(start, "data").unwrap_or_default();
        retag(start, &[("data", Some(self.shapes.data(&data)))])
    }
}

impl PartRewriter for DrawingRewriter {
    fn rewrite(
        &mut self,
        original: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), WriteError> {
        let mut rw = XmlRewriter::new(original, out, &self.limits);
        let mut buf = Vec::new();
        let (mut depth, mut mapped) = (0_usize, false);
        // The declarations each shape needs, known at the root.
        let mut declared = String::new();
        while let Some(event) = rw.next(&mut buf)? {
            let (start, opened) = match event {
                Event::Start(start) => (start, true),
                Event::Empty(start) => (start, false),
                Event::End(end) => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.shapes.write_shapes(rw.output_mut(), &declared)?;
                    }
                    rw.write(Event::End(end))?;
                    continue;
                }
                other => {
                    rw.write(other)?;
                    continue;
                }
            };
            let is_map = !mapped && is_in(&rw.resolve_element(start.name()), OFFICE, "idmap");
            if depth == 0 {
                let bound = |(prefix, namespace)| rw.resolve_prefix(prefix) == Some(namespace);
                if !PREFIXES.into_iter().all(bound) {
                    declared = declarations();
                }
            }
            let start = if is_map {
                mapped = true;
                self.named(&start)
            } else {
                start.into_owned()
            };
            if opened {
                depth += 1;
                rw.write(Event::Start(start))?;
            } else if depth == 0 {
                let end = start.to_end().into_owned();
                rw.write(Event::Start(start))?;
                self.shapes.write_shapes(rw.output_mut(), &declared)?;
                rw.write(Event::End(end))?;
            } else {
                rw.write(Event::Empty(start))?;
            }
        }
        Ok(())
    }
}
