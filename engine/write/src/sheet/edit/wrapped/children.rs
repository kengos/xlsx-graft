//! Which kinds of child of a part's root the markup compatibility elements
//! hide from a reader of the root's children: [`WrappedChildren`], filled as a
//! worksheet part (`SheetEdit::open`) or a table part (`ExistingTable::read`) is
//! read, and [`Veiled`], what it found.

use super::super::name::{Resolved, in_markup};

/// A kind of child that is veiled: the children of the root do not say all
/// that the part holds of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Veiled<K> {
    /// The kind of child.
    pub kind: K,
    /// Where the element that veils it starts in the part that was opened: the
    /// outermost markup compatibility element around or inside the child.
    pub offset: u64,
}

/// How far an element of a kind is read or rewritten. What is copied or dropped
/// whole is not read: a markup compatibility element in it hides nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Its start tag alone.
    StartTag,
    /// The start tags of the elements that are its children too, and nothing in
    /// them.
    Children,
    /// The elements in it too, at any depth.
    Content,
}

impl Reach {
    /// Whether what is below `depth` open elements of the child is read, the child
    /// itself counted.
    fn reads(self, depth: usize) -> bool {
        match self {
            Self::StartTag => false,
            Self::Children => depth == 1,
            Self::Content => true,
        }
    }
}

/// The kinds of child that are veiled, each with the first place that veils
/// it, in the order of the part.
///
/// An element of the markup compatibility namespace is transparent: which
/// `mc:Choice` an application takes is not known, so neither is what the part
/// holds there. A kind K is **veiled** when
///
/// - an element K has only transparent elements, one or more, between it and
///   the root; or
/// - an element K that is a child of the root, and whose content is read
///   ([`Reach::Content`]), has a transparent element with an end tag inside it,
///   at any depth; or
/// - an element K that is a child of the root, and whose children are read
///   ([`Reach::Children`]), has a transparent element with an end tag as a
///   child.
///
/// What is read of the children of the root is all there is of K only when K
/// is not veiled. So an edit whose result depends on a kind, because it changes
/// that kind or compares a range with it, asks here for the kind
/// ([`first_of`](Self::first_of)) and refuses the part when it is veiled; what
/// is in the transparent element is neither read nor changed. The caller says
/// with each element how far its kind is read; the rule is otherwise the same
/// for every kind and at every depth:
///
/// | The part has | Example | K |
/// | --- | --- | --- |
/// | K in an `mc:Choice` or `mc:Fallback` of a root wrapper, in any place | `mc:Fallback` > `autoFilter` | veiled |
/// | the same in nested wrappers | `mc:Choice` > `mc:AlternateContent` > `mc:Choice` > `autoFilter` | veiled |
/// | K in markup that is not well made | `mc:AlternateContent` > `autoFilter` | veiled |
/// | a wrapper as a child of a K of the root whose content is read | `mergeCells` > wrapper > `mergeCell` | veiled |
/// | a wrapper deeper in such a K | `row` > wrapper > `c` | veiled |
/// | a wrapper in a K of the root whose start tag alone is read | `autoFilter` > `filterColumn` > wrapper > `x14:iconFilter` | not veiled |
/// | a wrapper as a child of a K of the root whose children are read | `tableColumns` > wrapper > `tableColumn` | veiled |
/// | a wrapper deeper in such a K | `tableColumn` > wrapper > `calculatedColumnFormula` | not veiled |
/// | K in an element of another kind in a wrapper | `customSheetView` > `autoFilter` | not veiled |
/// | an `mc:AlternateContent` with no end tag, which holds nothing | | not veiled |
/// | a wrapper around or inside another kind | wrapper > `controls` | not veiled |
///
/// Not covered: an element that `mc:ProcessContent` names is not transparent.
#[derive(Debug)]
pub(crate) struct WrappedChildren<K> {
    found: Vec<Veiled<K>>,
    /// How many transparent elements are open one in another, from a child of
    /// the root inwards. The end tags are not read: an element that starts
    /// says by its depth how many of them are still open.
    transparent: usize,
    /// Where the outermost of them starts.
    offset: u64,
    /// The kind of the last child of the root, `None` for one of no kind and
    /// for a transparent one, and how far it is read.
    child: Option<(K, Reach)>,
}

impl<K> Default for WrappedChildren<K> {
    fn default() -> Self {
        Self {
            found: Vec::new(),
            transparent: 0,
            offset: 0,
            child: None,
        }
    }
}

impl<K: Copy + PartialEq> WrappedChildren<K> {
    /// The element `name` starts at `offset`, `depth` elements (the root
    /// included) inside; `kind` is the kind of child of the root it would be,
    /// with how far that is read, and `opened` is whether it has an end tag.
    pub(crate) fn enter(
        &mut self,
        name: &Resolved<'_, '_>,
        kind: Option<(K, Reach)>,
        (depth, opened): (usize, bool),
        offset: u64,
    ) {
        // The elements around it but for the root, 0 for a child of the root.
        let Some(around) = depth.checked_sub(1) else {
            return;
        };
        self.transparent = self.transparent.min(around);
        let seen_through = self.transparent == around;
        if around == 0 {
            self.child = kind;
            self.offset = offset;
        }
        if !in_markup(name) {
            if around > 0 && seen_through {
                self.veil(kind.map(|(kind, _)| kind), self.offset);
            }
        } else if opened && seen_through {
            self.transparent += 1;
        } else if opened {
            let child = self.child.filter(|(_, reach)| reach.reads(around));
            let read = child.map(|(kind, _)| kind);
            self.veil(read, offset);
        }
    }

    /// Records that `kind` is veiled by the element at `offset`, when nothing
    /// before it veils that kind.
    fn veil(&mut self, kind: Option<K>, offset: u64) {
        let kind = kind.filter(|&kind| self.first_of(&[kind]).is_none());
        self.found.extend(kind.map(|kind| Veiled { kind, offset }));
    }

    /// The first of `kinds` that is veiled, in the order of the part.
    pub(crate) fn first_of(&self, kinds: &[K]) -> Option<Veiled<K>> {
        (self.found.iter().copied()).find(|veiled| kinds.contains(&veiled.kind))
    }
}
