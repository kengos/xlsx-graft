package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.Map;

/**
 * The optional keys of the table that {@link WriteSession#addTable(String, String, String,
 * Iterable, TableOptions)} adds. A value of this class does not change: each method returns a new
 * one. A null argument leaves the method's key out of the op, also when an earlier call of the same
 * method gave a value; an argument that is not null replaces the earlier value.
 *
 * <p>The SDK does not check the content of a value: the engine ends the session at a value it does
 * not take.
 *
 * <pre>{@code
 * TableOptions options = TableOptions.none().lastRow(20).tableStyle("none");
 * session.addTable("Data", "Sales", "A1", Arrays.asList("Item", "Amount"), options);
 * }</pre>
 */
public final class TableOptions {

  private static final TableOptions NONE = new TableOptions(Collections.<String, Object>emptyMap());

  // The keys of the addTable op that were given, in the order given.
  final Map<String, Object> members;

  private TableOptions(Map<String, Object> members) {
    this.members = members;
  }

  /**
   * The options with nothing given.
   *
   * @return options of a table that ends at the last row the sheet has when the workbook is saved,
   *     whatever its columns, and at least at the row below the header row, has the style {@code
   *     TableStyleMedium2} and has filter buttons
   */
  public static TableOptions none() {
    return NONE;
  }

  /**
   * These options with the last row of the table.
   *
   * @param lastRow the row's number, at least the row below the header row; null to leave the key
   *     out, and the table then ends at the last row the sheet has when the workbook is saved,
   *     whatever its columns, and at least at the row below the header row
   * @return the new options
   */
  public TableOptions lastRow(Integer lastRow) {
    return with("lastRow", lastRow);
  }

  /**
   * These options with the table's style.
   *
   * @param tableStyle a table style built into Excel, or {@code none} for no style; null to leave
   *     the key out, and the style is then {@code TableStyleMedium2}
   * @return the new options
   */
  public TableOptions tableStyle(String tableStyle) {
    return with("tableStyle", tableStyle);
  }

  /**
   * These options with whether the header cells have filter buttons.
   *
   * @param filterButtons false for none; null to leave the key out, and they are then there
   * @return the new options
   */
  public TableOptions filterButtons(Boolean filterButtons) {
    return with("filterButtons", filterButtons);
  }

  private TableOptions with(String key, Object value) {
    return new TableOptions(OptionMembers.with(members, key, value));
  }
}
