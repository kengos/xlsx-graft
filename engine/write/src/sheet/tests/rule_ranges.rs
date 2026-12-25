//! `RuleRanges::overlap` and `inside`, which search an index, against the
//! answers of comparing every range one by one, at the sizes where the groups
//! of the index and the rebuild of it change.

use super::range;
use crate::sheet::rule_ranges::RuleRanges;
use crate::sheet::{CellRange, Sqref};

/// The rules as ranges and whether each was removed.
#[derive(Default)]
struct Model(Vec<(Vec<CellRange>, bool)>);

impl Model {
    fn overlap(&self, ranges: &[CellRange]) -> Option<(CellRange, CellRange)> {
        let live = self.0.iter().filter(|rule| !rule.1);
        live.flat_map(|rule| &rule.0).find_map(|&held| {
            let new = ranges.iter().find(|new| new.overlaps(held));
            new.map(|&new| (new, held))
        })
    }

    fn inside(&self, range: CellRange) -> Result<Vec<usize>, CellRange> {
        let mut inside = Vec::new();
        for (position, (held, removed)) in self.0.iter().enumerate() {
            if *removed || !held.iter().any(|held| held.overlaps(range)) {
                continue;
            }
            let union = held.iter().copied().reduce(CellRange::union).unwrap();
            if !range.holds(union) {
                return Err(union);
            }
            inside.push(position);
        }
        Ok(inside)
    }
}

/// Numbers that look random, the same on each run.
struct Numbers(u32);

impl Numbers {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % limit
    }

    /// A range of up to 3 columns and 3 rows in the columns A to P and the
    /// rows 1 to 3,000.
    fn range(&mut self) -> CellRange {
        let column = 1 + self.below(14);
        let row = 1 + self.below(2_998);
        let name = |column: u32| char::from(b'A' + u8::try_from(column - 1).unwrap());
        range(&format!(
            "{}{row}:{}{}",
            name(column),
            name(column + self.below(3)),
            row + self.below(3)
        ))
    }
}

/// Adds `count` rules of one to three ranges to `rules` and `model`.
fn push(rules: &mut RuleRanges, model: &mut Model, numbers: &mut Numbers, count: usize) {
    for _ in 0..count {
        let held: Vec<_> = (0..=numbers.below(3)).map(|_| numbers.range()).collect();
        rules.push(&Sqref::new(held.clone()).unwrap());
        model.0.push((held, false));
    }
}

/// Asks both of them the same things, and removes some of the rules found.
fn compare(rules: &mut RuleRanges, model: &mut Model, numbers: &mut Numbers, label: &str) {
    for _ in 0..200 {
        let new = [numbers.range(), numbers.range()];
        assert_eq!(rules.overlap(&new), model.overlap(&new), "{label}");
        let wide = numbers.range().union(numbers.range());
        for asked in [new[0], wide, new[0].union(new[1])] {
            let found = rules.inside(asked);
            assert_eq!(found, model.inside(asked), "{label} {asked}");
            if let Ok(found) = found {
                rules.remove(&found);
                for position in found {
                    model.0[position].1 = true;
                }
            }
        }
    }
    let whole = range("A1:P3000");
    assert_eq!(rules.inside(whole), model.inside(whole), "{label}");
}

/// A rule of exactly one range, so that the number of ranges is known.
fn push_single(rules: &mut RuleRanges, model: &mut Model, held: CellRange) {
    rules.push(&Sqref::from(held));
    model.0.push((vec![held], false));
}

#[test]
fn the_answers_at_the_edges_of_the_groups_of_the_index_are_those_of_comparing_each() {
    for size in [0, 1, 15, 16, 17, 255, 256, 257, 4_096, 4_097] {
        let mut numbers = Numbers(size + 1);
        let (mut rules, mut model) = (RuleRanges::default(), Model::default());
        for _ in 0..size {
            let held = numbers.range();
            push_single(&mut rules, &mut model, held);
        }
        compare(&mut rules, &mut model, &mut numbers, &format!("{size}"));
    }
}

#[test]
fn rules_of_several_ranges_give_the_answers_of_comparing_each() {
    let mut numbers = Numbers(7);
    let (mut rules, mut model) = (RuleRanges::default(), Model::default());
    push(&mut rules, &mut model, &mut numbers, 2_000);
    compare(&mut rules, &mut model, &mut numbers, "several");
}

#[test]
fn ranges_added_after_the_index_was_made_are_found_before_and_after_it_is_made_again() {
    let mut numbers = Numbers(11);
    let (mut rules, mut model) = (RuleRanges::default(), Model::default());
    push_single(&mut rules, &mut model, range("Z1"));
    // Makes an index of one range.
    assert_eq!(rules.overlap(&[range("Z2")]), None);
    for added in 1..=2_100_u32 {
        let held = range(&format!("Y{added}"));
        push_single(&mut rules, &mut model, held);
        // 1,024 ranges outside the index are compared one by one; the 1,025th
        // makes the index again.
        if [1, 1_024, 1_025, 2_049, 2_050].contains(&added) {
            let last = [held];
            assert_eq!(rules.overlap(&last), model.overlap(&last), "{added}");
            assert_eq!(rules.inside(held), model.inside(held), "{added}");
        }
    }
    compare(&mut rules, &mut model, &mut numbers, "rebuilt");
}

#[test]
fn the_index_is_made_again_when_comparing_one_by_one_would_take_more_than_64_pairs_for_each_range_held()
 {
    // 512 ranges are in the index and 512 are not: looking for 128 ranges
    // compares 65,536 pairs, which is 64 for each of the 1,024 ranges held.
    for (looked_for, indexed) in [(128, 512), (129, 1_024)] {
        let mut rules = RuleRanges::default();
        for row in 1..=1_024 {
            if row == 513 {
                assert_eq!(rules.overlap(&[range("B1")]), None);
            }
            rules.push(&Sqref::from(range(&format!("A{row}"))));
        }
        let asked: Vec<_> = (1..=looked_for)
            .map(|row| range(&format!("B{row}")))
            .collect();
        assert_eq!(rules.overlap(&asked), None);
        assert_eq!(rules.indexed(), indexed, "{looked_for}");
    }
}

#[test]
fn ranges_past_the_limit_are_not_held() {
    let mut rules = RuleRanges::default();
    for _ in 0..=262_144 {
        rules.add_range(range("A1"));
    }
    rules.end_rule(true);
    assert!(rules.over());
    assert!(!rules.room(0));
    assert_eq!(rules.range_count(), 262_144);
}

#[test]
fn a_rule_with_no_range_is_counted_and_not_held() {
    let mut rules = RuleRanges::default();
    for readable in [false, true, false, true, false] {
        rules.add_range(range("A1"));
        rules.end_rule(readable);
    }
    rules.end_rule(true);
    assert_eq!((rules.len(), rules.held_rules()), (6, 2));
    assert_eq!(rules.inside(range("A1")), Ok(vec![1, 3]));
    rules.remove(&[3]);
    assert_eq!(
        (rules.len(), rules.is_removed(3), rules.is_removed(1)),
        (5, true, false)
    );
}

#[test]
fn a_rule_past_the_limit_is_not_held() {
    let mut rules = RuleRanges::default();
    for _ in 0..262_145 {
        rules.add_range(range("A1"));
    }
    rules.end_rule(true);
    for _ in 0..10 {
        rules.add_range(range("A1"));
        rules.end_rule(true);
    }
    assert_eq!((rules.len(), rules.held_rules()), (11, 1));
}

/// Rules of the cells A1 to A2000, indexed by a first search.
fn indexed() -> RuleRanges {
    let mut rules = RuleRanges::default();
    for row in 1..=2_000 {
        rules.push(&Sqref::from(range(&format!("A{row}"))));
    }
    assert_eq!(rules.overlap(&[range("B1")]), None);
    assert_eq!(rules.indexed(), 2_000);
    rules
}

#[test]
fn the_index_is_made_again_without_the_removed_ranges_past_1024_of_them() {
    for (removed, held) in [(1_024, 2_000), (1_025, 975)] {
        let mut rules = indexed();
        let found = rules.inside(range(&format!("A1:A{removed}"))).unwrap();
        rules.remove(&found);
        let next = range(&format!("A{}", removed + 1));
        assert_eq!(
            rules.overlap(&[range("A1:A2000")]),
            Some((range("A1:A2000"), next))
        );
        assert_eq!(rules.indexed(), held, "{removed}");
    }
}

/// Rules of the cells A1 to A16384, indexed by a first search. An eighth of
/// them is 2,048.
fn indexed_16384() -> RuleRanges {
    let mut rules = RuleRanges::default();
    for row in 1..=16_384 {
        rules.push(&Sqref::from(range(&format!("A{row}"))));
    }
    assert_eq!(rules.overlap(&[range("B1")]), None);
    assert_eq!(rules.indexed(), 16_384);
    rules
}

#[test]
fn a_large_index_is_made_again_past_an_eighth_of_its_ranges_added() {
    for (added, held) in [(2_048, 16_384), (2_049, 18_433)] {
        let mut rules = indexed_16384();
        for row in 1..=added {
            rules.push(&Sqref::from(range(&format!("C{row}"))));
        }
        assert_eq!(rules.overlap(&[range("B1")]), None);
        assert_eq!(rules.indexed(), held, "{added}");
    }
}

#[test]
fn a_large_index_is_made_again_past_an_eighth_of_its_ranges_removed() {
    for (removed, held) in [(2_048, 16_384), (2_049, 14_335)] {
        let mut rules = indexed_16384();
        let found = rules.inside(range(&format!("A1:A{removed}"))).unwrap();
        rules.remove(&found);
        assert_eq!(rules.overlap(&[range("B1")]), None);
        assert_eq!(rules.indexed(), held, "{removed}");
    }
}
