// Reads the keys of a view's JSON after "ok", "error" and "diagnostics" into a Tree or a Grid. A
// key it does not know is skipped. A key that is missing or of the wrong type is a
// Json.UnreadableException, which ViewReport turns into a diagnostics_unreadable failure; nothing
// here checks a value beyond what the static type of a field needs.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;

final class ViewContent {

  private ViewContent() {}

  /** The Tree that the {@code tree} view holds. */
  static Tree tree(Map<String, Object> view) throws Json.UnreadableException {
    List<TreePart> parts = new ArrayList<>();
    for (Object part : EngineDiagnostics.list(view, "parts")) {
      parts.add(part(EngineDiagnostics.object(part, "a part")));
    }
    return new Tree(
        EngineDiagnostics.flag(view, "complete"),
        EngineDiagnostics.flag(view, "relationshipsKnown"),
        relationships(view),
        Collections.unmodifiableList(parts));
  }

  /** The Grid that the {@code describe_sheet} view holds. */
  static Grid grid(Map<String, Object> view) throws Json.UnreadableException {
    Map<String, Object> truncated =
        EngineDiagnostics.object(EngineDiagnostics.member(view, "truncated"), "truncated");
    List<GridRow> rows = new ArrayList<>();
    for (Object row : EngineDiagnostics.list(view, "rows")) {
      rows.add(row(EngineDiagnostics.object(row, "a row")));
    }
    List<String> merges = new ArrayList<>();
    for (Object merge : EngineDiagnostics.list(view, "merges")) {
      merges.add(EngineDiagnostics.of(String.class, merge, "merges"));
    }
    return new Grid(
        sheet(EngineDiagnostics.member(view, "sheet")),
        EngineDiagnostics.nullableText(view, "dimension"),
        EngineDiagnostics.nullableText(view, "used"),
        EngineDiagnostics.nullableText(view, "shown"),
        new GridTruncated(
            EngineDiagnostics.flag(truncated, "rows"),
            EngineDiagnostics.flag(truncated, "columns"),
            EngineDiagnostics.flag(truncated, "merges")),
        EngineDiagnostics.flag(view, "complete"),
        Collections.unmodifiableList(rows),
        Collections.unmodifiableList(merges));
  }

  private static TreePart part(Map<String, Object> part) throws Json.UnreadableException {
    Object referenced = EngineDiagnostics.member(part, "referenced");
    return new TreePart(
        EngineDiagnostics.text(part, "name"),
        EngineDiagnostics.nullableText(part, "contentType"),
        EngineDiagnostics.flag(part, "contentTypeKnown"),
        EngineDiagnostics.of(Long.class, EngineDiagnostics.member(part, "size"), "size"),
        EngineDiagnostics.of(
            Long.class, EngineDiagnostics.member(part, "compressedSize"), "compressedSize"),
        EngineDiagnostics.flag(part, "readable"),
        referenced == null ? null : EngineDiagnostics.of(Boolean.class, referenced, "referenced"),
        EngineDiagnostics.flag(part, "relationshipsKnown"),
        relationships(part));
  }

  private static List<TreeRelationship> relationships(Map<String, Object> owner)
      throws Json.UnreadableException {
    List<TreeRelationship> relationships = new ArrayList<>();
    for (Object record : EngineDiagnostics.list(owner, "relationships")) {
      Map<String, Object> relationship = EngineDiagnostics.object(record, "a relationship");
      relationships.add(
          new TreeRelationship(
              EngineDiagnostics.text(relationship, "id"),
              EngineDiagnostics.text(relationship, "type"),
              target(
                  EngineDiagnostics.object(
                      EngineDiagnostics.member(relationship, "target"), "target"))));
    }
    return Collections.unmodifiableList(relationships);
  }

  // "part" or "external" is absent when the target is not that kind.
  private static TreeTarget target(Map<String, Object> target) throws Json.UnreadableException {
    return new TreeTarget(
        target.containsKey("part") ? EngineDiagnostics.nullableText(target, "part") : null,
        target.containsKey("external") ? EngineDiagnostics.nullableText(target, "external") : null);
  }

  private static SheetInfo sheet(Object value) throws Json.UnreadableException {
    if (value == null) {
      return null;
    }
    Map<String, Object> sheet = EngineDiagnostics.object(value, "sheet");
    return new SheetInfo(
        EngineDiagnostics.integer(sheet, "index"),
        EngineDiagnostics.text(sheet, "name"),
        SheetKind.named(EngineDiagnostics.text(sheet, "kind")),
        SheetState.named(EngineDiagnostics.text(sheet, "state")));
  }

  private static GridRow row(Map<String, Object> row) throws Json.UnreadableException {
    List<GridCell> cells = new ArrayList<>();
    for (Object record : EngineDiagnostics.list(row, "cells")) {
      Map<String, Object> cell = EngineDiagnostics.object(record, "a cell");
      cells.add(
          new GridCell(
              EngineDiagnostics.text(cell, "ref"),
              EngineDiagnostics.text(cell, "type"),
              // The value as Json read it: a String, a Boolean, a Long (a number written as an
              // integer) or a Double.
              EngineDiagnostics.member(cell, "value"),
              cell.containsKey("truncated") && EngineDiagnostics.flag(cell, "truncated")));
    }
    return new GridRow(EngineDiagnostics.integer(row, "row"), Collections.unmodifiableList(cells));
  }
}
