package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.function.Supplier;
import java.util.stream.Stream;

/**
 * The session a {@link Writer} gives its {@link WriteBuild}, on which the function writes the ops.
 *
 * <p>There is one method, with its overloads, for each op but {@code create}, {@code open} and
 * {@code save}, which the {@code Writer} sends itself. Two methods write the {@code cell} op:
 * {@link #cell(String, String, Object) cell} writes a value, and {@link #styleCell(String, String,
 * String) styleCell} writes a style alone. An optional argument that is null is not sent; a
 * required argument that is null is sent as {@code null}. The keys of a map are sent in camelCase,
 * except those of {@link #rawOp}. The SDK does not check the content of a value: the engine ends
 * the session at a value it does not take. A call that throws also counts in the call numbers that
 * {@link WriteOutputStop#call()} reports.
 *
 * <p>It is for use inside the {@code WriteBuild} only: used after the function returned, each
 * method throws {@link IllegalStateException}. An op written after the engine ended the session
 * (see {@link #stopped()}) is not sent.
 *
 * <p>An {@code Error}, such as {@code OutOfMemoryError}, thrown while the session holds or sends an
 * op interrupts the session, because the SDK cannot tell then which ops the engine took. When the
 * {@code WriteBuild} catches that {@code Error} and goes on, each op method after it sends nothing
 * and throws {@link IllegalStateException} whose cause is the {@code Error}, and the {@code
 * Writer}'s method throws the same when the function returns; nothing is saved. Of the two {@link
 * IllegalStateException}s that the session itself throws, only the one of an interrupted session
 * has a cause; the one of a method used after the function returned has none. An {@code Error}
 * thrown anywhere else, such as while the SDK makes the JSON of a row, does not interrupt the
 * session: when the {@code WriteBuild} catches it and returns, the workbook is saved, and it can
 * lack rows of the call that threw.
 */
public final class WriteSession {

  private final WriteHandle handle;

  // The most bytes an op line of a row method may have, except a line of a single row.
  private final int lineBytes;

  WriteSession(WriteHandle handle, int lineBytes) {
    this.handle = handle;
    this.lineBytes = lineBytes;
  }

  /**
   * Writes one op as one line, with the op name and the keys as the engine names them; the keys are
   * not changed. The line is sent to the engine once 64 KiB of lines are held, when {@link
   * #stopped()} or a row method is called, or when the {@code WriteBuild} returns.
   *
   * <p>A value is a Map, a List, a String, a Boolean, null or a number, as for {@link
   * Verifier#Verifier(Map, String)}; a {@link java.math.BigDecimal} or {@link java.math.BigInteger}
   * is written as a JSON number. In a cell, the engine reads a number with a fraction, or an
   * integer outside the range of a signed or unsigned 64-bit integer, as a floating-point number,
   * which can round it, and refuses any other integer whose absolute value is past 2^53. So write
   * an amount of money or a long identifier as a tagged cell with the key {@code string}.
   *
   * @param op the op, such as {@code {"op":"addSheet","name":"Sheet1"}}; null is sent as {@code
   *     null}, which the engine refuses
   * @throws IllegalArgumentException the op holds what JSON cannot write (NaN, an infinity, a value
   *     of another type, a string holding an unpaired surrogate, a Map key that is not a String, or
   *     nesting that is too deep)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void rawOp(Map<String, ?> op) {
    int number = handle.nextNumber();
    handle.line(OpJson.line(op), number);
  }

  /**
   * Sends the ops written so far to the engine, then returns whether the engine has ended the
   * session. The engine ends a session at its first op that is not valid or is refused, when the
   * host or the engine fails (an input file that cannot be read, for example), or when the input,
   * or a part of it that an op needs, cannot be read because of what it holds, and the result of
   * the {@link Writer}'s method says why. Calling this does not change that result. In a session
   * that an {@code Error} interrupted (see the class description), this method sends nothing and
   * returns true.
   *
   * @return whether the engine has ended the session
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public boolean stopped() {
    return handle.stopped();
  }

  /**
   * Adds a sheet after the last one ({@code addSheet}).
   *
   * @param name the sheet's name
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void addSheet(String name) {
    addSheet(name, null);
  }

  /**
   * Adds a sheet at a position ({@code addSheet}).
   *
   * @param name the sheet's name
   * @param position where the sheet goes, counted from 1; null to put the sheet last
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void addSheet(String name, Integer position) {
    send(() -> OpMap.of("addSheet").required("name", name).optional("position", position));
  }

  /**
   * Gives a sheet a new name ({@code renameSheet}).
   *
   * @param sheet the sheet to rename
   * @param name the sheet's new name
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void renameSheet(String sheet, String name) {
    send(() -> OpMap.of("renameSheet").required("sheet", sheet).required("name", name));
  }

  /**
   * Deletes a sheet ({@code deleteSheet}).
   *
   * @param sheet the sheet to delete
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void deleteSheet(String sheet) {
    send(() -> OpMap.of("deleteSheet").required("sheet", sheet));
  }

  /**
   * Moves a sheet ({@code moveSheet}).
   *
   * @param sheet the sheet to move
   * @param position the sheet's new position, counted from 1
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void moveSheet(String sheet, int position) {
    send(() -> OpMap.of("moveSheet").required("sheet", sheet).required("position", position));
  }

  /**
   * Makes a sheet visible, hidden or very hidden ({@code setSheetState}).
   *
   * @param sheet the sheet
   * @param state {@code visible}, {@code hidden} or {@code veryHidden}
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void setSheetState(String sheet, String state) {
    send(() -> OpMap.of("setSheetState").required("sheet", sheet).required("state", state));
  }

  /**
   * Makes a sheet the active sheet ({@code activateSheet}).
   *
   * @param sheet the sheet
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void activateSheet(String sheet) {
    send(() -> OpMap.of("activateSheet").required("sheet", sheet));
  }

  /**
   * Sets a defined name of the workbook to a formula ({@code setDefinedName}).
   *
   * @param name the defined name
   * @param formula the formula, without a leading {@code =}
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void setDefinedName(String name, String formula) {
    setDefinedName(name, formula, null);
  }

  /**
   * Sets a defined name to a formula, replacing the one of the same name and scope ({@code
   * setDefinedName}).
   *
   * @param name the defined name
   * @param formula the formula, without a leading {@code =}
   * @param scope the sheet the name is scoped to; null to scope the name to the workbook
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void setDefinedName(String name, String formula, String scope) {
    send(
        () ->
            OpMap.of("setDefinedName")
                .required("name", name)
                .required("formula", formula)
                .optional("scope", scope));
  }

  /**
   * Removes a defined name of the workbook ({@code removeDefinedName}).
   *
   * @param name the defined name
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void removeDefinedName(String name) {
    removeDefinedName(name, null);
  }

  /**
   * Removes a defined name ({@code removeDefinedName}).
   *
   * @param name the defined name
   * @param scope the sheet the name is scoped to; null for a name of the workbook
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void removeDefinedName(String name, String scope) {
    send(() -> OpMap.of("removeDefinedName").required("name", name).optional("scope", scope));
  }

  /**
   * Declares a style under a name ({@code style}). A cell or a column written by a later call can
   * then give that name as its style.
   *
   * @param name the style's name, declared once in a session
   * @param format the format of the style
   * @throws NullPointerException {@code format} is null
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void style(String name, StyleFormat format) {
    send(
        () -> {
          Objects.requireNonNull(format, "format");
          return OpMap.of("style").required("name", name).all(format.members);
        });
  }

  /**
   * Writes rows to a sheet the session added ({@code rows}).
   *
   * <p>An element of {@code rows} is one row: an {@code Object[]} of cells, an {@code Iterable} of
   * cells, or a Map with the keys {@code row} (the number of the row), {@code height} and {@code
   * cells}. A row without the key {@code row} is written to the row below the one before it. In
   * {@code rows}, a first row of the call without the key is written below the last row written to
   * the sheet, or to row 1 for a sheet with none. An element that is a Map and an Iterable too is
   * read as a Map. Each cell is converted as the value of {@link #cell(String, String, Object)
   * cell} is.
   *
   * <p>When {@code array} is one {@code Object[]}, {@code Arrays.asList(array)} makes each element
   * of the array a row, while {@code Collections.singletonList(array)} is one row.
   *
   * <p>The type {@code T} only lets the compiler take a list of any element type: the type of a row
   * is not checked at compile time, and an element that is not a row throws {@code
   * IllegalArgumentException}.
   *
   * <p>The rows are read one at a time and sent as one or more ops of the same name on the same
   * sheet, so the memory the SDK uses does not grow with the number of rows; a row that leaves out
   * its number is numbered after the row before it, also across two ops. The method first sends the
   * ops written so far, and does not call {@code iterator()} on {@code rows} when the session has
   * stopped. When the engine stops the session at an op of the rows, no more rows are read. An
   * exception that the iterator of {@code rows} throws is thrown by this method as the same
   * instance, not wrapped. An iterator cannot throw a checked exception, so the caller wraps it,
   * such as in an {@code UncheckedIOException}. When a row is refused or the iterator throws, the
   * ops already sent stay, so a {@code WriteBuild} that catches the exception and goes on saves
   * those rows; the rows read after the last op sent are not sent.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param <T> the type of the elements
   * @throws IllegalArgumentException an element of {@code rows} is not a row; the {@code cells} of
   *     a row Map are not null, an {@code Object[]} or an {@code Iterable}; a cell value is of a
   *     type {@link #cell(String, String, Object) cell} does not take; another value of a row or a
   *     column is not null, a String, a Boolean, a Byte, Short, Integer, Long, Float, Double, Map
   *     or List; a number is NaN or infinite; a key of a Map is not a String; maps and lists nest
   *     too deeply; or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void rows(String sheet, Iterable<T> rows) {
    rows(sheet, rows, null);
  }

  /**
   * Writes rows to a sheet the session added ({@code rows}).
   *
   * <p>The rows are read and sent as {@link #rows(String, Iterable) rows} describes.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @param <T> the type of the elements
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void rows(String sheet, Iterable<T> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("rows", sheet, rows, columns);
  }

  /**
   * Writes the rows of a stream to a sheet the session added ({@code rows}). This method does not
   * close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped. When {@code array} is one
   * {@code Object[]}, {@code Stream.of(array)} makes each element of the array a row, while {@code
   * Stream.<Object[]>of(array)} is one row.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.rows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @throws IllegalArgumentException the rows hold what {@link #rows(String, Iterable) rows}
   *     refuses, or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void rows(String sheet, Stream<?> rows) {
    rows(sheet, rows, null);
  }

  /**
   * Writes the rows of a stream to a sheet the session added ({@code rows}). This method does not
   * close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped. When {@code array} is one
   * {@code Object[]}, {@code Stream.of(array)} makes each element of the array a row, while {@code
   * Stream.<Object[]>of(array)} is one row.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.rows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void rows(String sheet, Stream<?> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("rows", sheet, each(rows), columns);
  }

  /**
   * Writes rows after the last row of a sheet the opened workbook had ({@code appendRows}).
   *
   * <p>The rows are read and sent as {@link #rows(String, Iterable) rows} describes.
   *
   * <p>A first row of the call without the key {@code row} is written below the last row of the
   * sheet: the greater of the last row the opened workbook had and the last row that earlier calls
   * of the session changed with {@code cell}, {@code styleCell}, {@code rowHeight}, {@code
   * appendRows} or a {@code merge} that clears values.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param <T> the type of the elements
   * @throws IllegalArgumentException the rows hold what {@link #rows(String, Iterable) rows}
   *     refuses, or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void appendRows(String sheet, Iterable<T> rows) {
    appendRows(sheet, rows, null);
  }

  /**
   * Writes rows after the last row of a sheet the opened workbook had ({@code appendRows}).
   *
   * <p>The rows are read and sent as {@link #rows(String, Iterable) rows} describes.
   *
   * <p>A first row of the call without the key {@code row} is written below the last row of the
   * sheet: the greater of the last row the opened workbook had and the last row that earlier calls
   * of the session changed with {@code cell}, {@code styleCell}, {@code rowHeight}, {@code
   * appendRows} or a {@code merge} that clears values.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @param <T> the type of the elements
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void appendRows(
      String sheet, Iterable<T> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("appendRows", sheet, rows, columns);
  }

  /**
   * Writes the rows of a stream after the last row of a sheet the opened workbook had ({@code
   * appendRows}). This method does not close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.appendRows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>A first row of the call without the key {@code row} is written below the last row of the
   * sheet: the greater of the last row the opened workbook had and the last row that earlier calls
   * of the session changed with {@code cell}, {@code styleCell}, {@code rowHeight}, {@code
   * appendRows} or a {@code merge} that clears values.
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @throws IllegalArgumentException the rows hold what {@link #rows(String, Iterable) rows}
   *     refuses, or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void appendRows(String sheet, Stream<?> rows) {
    appendRows(sheet, rows, null);
  }

  /**
   * Writes the rows of a stream after the last row of a sheet the opened workbook had ({@code
   * appendRows}). This method does not close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.appendRows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>A first row of the call without the key {@code row} is written below the last row of the
   * sheet: the greater of the last row the opened workbook had and the last row that earlier calls
   * of the session changed with {@code cell}, {@code styleCell}, {@code rowHeight}, {@code
   * appendRows} or a {@code merge} that clears values.
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void appendRows(String sheet, Stream<?> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("appendRows", sheet, each(rows), columns);
  }

  /**
   * Writes rows in place of the rows of a sheet the opened workbook had ({@code replaceRows}).
   *
   * <p>The rows are read and sent as {@link #rows(String, Iterable) rows} describes.
   *
   * <p>In the session's first {@code replaceRows} call for a sheet, a first row without the key
   * {@code row} is row 1. In a later call, that row is written below the last row of the {@code
   * replaceRows} call before it for the sheet.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param <T> the type of the elements
   * @throws IllegalArgumentException the rows hold what {@link #rows(String, Iterable) rows}
   *     refuses, or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void replaceRows(String sheet, Iterable<T> rows) {
    replaceRows(sheet, rows, null);
  }

  /**
   * Writes rows in place of the rows of a sheet the opened workbook had ({@code replaceRows}).
   *
   * <p>The rows are read and sent as {@link #rows(String, Iterable) rows} describes.
   *
   * <p>In the session's first {@code replaceRows} call for a sheet, a first row without the key
   * {@code row} is row 1. In a later call, that row is written below the last row of the {@code
   * replaceRows} call before it for the sheet.
   *
   * @param sheet the sheet
   * @param rows the rows, read once; null is sent as {@code null}, which the engine refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @param <T> the type of the elements
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public <T> void replaceRows(
      String sheet, Iterable<T> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("replaceRows", sheet, rows, columns);
  }

  /**
   * Writes the rows of a stream in place of the rows of a sheet the opened workbook had ({@code
   * replaceRows}). This method does not close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.replaceRows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>In the session's first {@code replaceRows} call for a sheet, a first row without the key
   * {@code row} is row 1. In a later call, that row is written below the last row of the {@code
   * replaceRows} call before it for the sheet.
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @throws IllegalArgumentException the rows hold what {@link #rows(String, Iterable) rows}
   *     refuses, or a string holds text that cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void replaceRows(String sheet, Stream<?> rows) {
    replaceRows(sheet, rows, null);
  }

  /**
   * Writes the rows of a stream in place of the rows of a sheet the opened workbook had ({@code
   * replaceRows}). This method does not close the stream; the caller closes it.
   *
   * <p>The elements of the stream are the rows, as for {@link #rows(String, Iterable) rows}; the
   * stream is read once, and not at all when the session has stopped.
   *
   * <pre>{@code
   * try (Stream<String> lines = Files.lines(path)) {
   *   session.replaceRows("Data", lines.map(line -> line.split(",")));
   * }
   * }</pre>
   *
   * <p>In the session's first {@code replaceRows} call for a sheet, a first row without the key
   * {@code row} is row 1. In a later call, that row is written below the last row of the {@code
   * replaceRows} call before it for the sheet.
   *
   * <p>A stream made with {@code flatMap} may hold all the elements of one inner stream in memory
   * while it is read.
   *
   * @param sheet the sheet
   * @param rows the rows, not closed by this method; null is sent as {@code null}, which the engine
   *     refuses
   * @param columns the declaration of each column from A, a map of {@code type} and {@code style},
   *     the keys sent in camelCase; null to leave the key {@code columns} out of the op
   * @throws IllegalArgumentException the rows or the columns hold what {@link #rows(String,
   *     Iterable) rows} refuses, or a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void replaceRows(
      String sheet, Stream<?> rows, Iterable<? extends Map<String, ?>> columns) {
    sendRows("replaceRows", sheet, each(rows), columns);
  }

  /**
   * Writes the value of one cell ({@code cell}).
   *
   * <p>A null value is sent as {@code "value":null}, which empties the cell. On a sheet the session
   * added, the engine refuses a null value, since the sheet has no cell to empty.
   *
   * <p>A date or a time is read back as a number unless the style of the cell has a number format
   * for a date or a time.
   *
   * @param sheet the sheet
   * @param at the cell reference, such as {@code B3}
   * @param value the value: null, a String, a Boolean, a Byte, Short, Integer, Long, Float or
   *     Double, a LocalDate, LocalDateTime, OffsetDateTime, ZonedDateTime, LocalTime, Duration or
   *     CellError, or a Map that is a tagged cell, such as {@link Cell} makes
   * @throws IllegalArgumentException the value is of a type not listed for {@code value}, is NaN or
   *     infinite, is a Map that holds NaN, an infinity or a value of a type other than String,
   *     Boolean, Byte, Short, Integer, Long, Float, Double, Map and List (null is taken), or is a
   *     Map with the key {@code op}, {@code sheet} or {@code at}, or a string holds text that
   *     cannot be encoded as UTF-8 (an unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void cell(String sheet, String at, Object value) {
    cell(sheet, at, value, null, null);
  }

  /**
   * Writes the value and the style of one cell ({@code cell}).
   *
   * <p>A null value is sent as {@code "value":null}, which empties the cell. On a sheet the session
   * added, the engine refuses a null value given without a style; with a style, it writes an empty
   * cell with that style.
   *
   * @param sheet the sheet
   * @param at the cell reference, such as {@code B3}
   * @param value the value: null, a String, a Boolean, a Byte, Short, Integer, Long, Float or
   *     Double, a LocalDate, LocalDateTime, OffsetDateTime, ZonedDateTime, LocalTime, Duration or
   *     CellError, or a Map that is a tagged cell, such as {@link Cell} makes
   * @param style the name of the cell's style; null to leave the key {@code style} out of the op
   * @throws IllegalArgumentException the value is of a type not listed for {@code value}, is NaN or
   *     infinite, is a Map that holds NaN, an infinity or a value of a type other than String,
   *     Boolean, Byte, Short, Integer, Long, Float, Double, Map and List (null is taken), is a Map
   *     with the key {@code op}, {@code sheet} or {@code at}, or with the key {@code style} while
   *     {@code style} is given, or a string holds text that cannot be encoded as UTF-8 (an unpaired
   *     surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void cell(String sheet, String at, Object value, String style) {
    cell(sheet, at, value, style, null);
  }

  /**
   * Writes the value and the style of one cell, and chooses whether the style replaces the cell's
   * own format or is combined with it ({@code cell}).
   *
   * <p>A null value is sent as {@code "value":null}, which empties the cell. On a sheet the session
   * added, the engine refuses a null value given without a style; with a style, it writes an empty
   * cell with that style.
   *
   * <p>A {@code replaceFormat} that is not null is sent in place of the key {@code replaceFormat}
   * of a Map given as the value.
   *
   * @param sheet the sheet
   * @param at the cell reference, such as {@code B3}
   * @param value the value: null, a String, a Boolean, a Byte, Short, Integer, Long, Float or
   *     Double, a LocalDate, LocalDateTime, OffsetDateTime, ZonedDateTime, LocalTime, Duration or
   *     CellError, or a Map that is a tagged cell, such as {@link Cell} makes
   * @param style the name of the cell's style; null to leave the key {@code style} out of the op
   * @param replaceFormat true to give the cell the format of the style alone, in place of the
   *     cell's own format, which the engine refuses on a sheet the session added and for a cell
   *     with no style; false to change only the parts of the cell's format that the style gives and
   *     keep the others; null to leave the key {@code replaceFormat} out of the op, which the
   *     engine takes as false
   * @throws IllegalArgumentException the value is of a type not listed for {@code value}, is NaN or
   *     infinite, is a Map that holds NaN, an infinity or a value of a type other than String,
   *     Boolean, Byte, Short, Integer, Long, Float, Double, Map and List (null is taken), is a Map
   *     with the key {@code op}, {@code sheet} or {@code at}, or with the key {@code style} while
   *     {@code style} is given, or a string holds text that cannot be encoded as UTF-8 (an unpaired
   *     surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void cell(String sheet, String at, Object value, String style, Boolean replaceFormat) {
    send(() -> CellOp.of(sheet, at, value, style, replaceFormat));
  }

  /**
   * Writes the style of one cell and keeps the cell's value (a {@code cell} op with no value).
   *
   * @param sheet the sheet
   * @param at the cell reference, such as {@code B3}
   * @param style the name of the cell's style
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void styleCell(String sheet, String at, String style) {
    styleCell(sheet, at, style, null);
  }

  /**
   * Writes the style of one cell and keeps the cell's value, and chooses whether the style replaces
   * the cell's own format or is combined with it (a {@code cell} op with no value).
   *
   * @param sheet the sheet
   * @param at the cell reference, such as {@code B3}
   * @param style the name of the cell's style
   * @param replaceFormat true to give the cell the format of the style alone, in place of the
   *     cell's own format, which the engine refuses on a sheet the session added; false to change
   *     only the parts of the cell's format that the style gives and keep the others; null to leave
   *     the key {@code replaceFormat} out of the op, which the engine takes as false
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void styleCell(String sheet, String at, String style, Boolean replaceFormat) {
    send(
        () ->
            OpMap.of("cell")
                .required("sheet", sheet)
                .required("at", at)
                .required("style", style)
                .optional("replaceFormat", replaceFormat));
  }

  /**
   * Merges a range of cells ({@code merge}).
   *
   * @param sheet the sheet
   * @param range the range, such as {@code A1:B2}
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void merge(String sheet, String range) {
    merge(sheet, range, null);
  }

  /**
   * Merges a range of cells, and chooses whether to clear the values of its cells other than the
   * top-left one ({@code merge}).
   *
   * @param sheet the sheet
   * @param range the range, such as {@code A1:B2}
   * @param clearValues true to clear the values of the range's cells other than its top-left cell,
   *     which the engine refuses on a sheet the session added; null to leave the key {@code
   *     clearValues} out of the op, which the engine takes as false
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void merge(String sheet, String range, Boolean clearValues) {
    send(
        () ->
            OpMap.of("merge")
                .required("sheet", sheet)
                .required("range", range)
                .optional("clearValues", clearValues));
  }

  /**
   * Removes the merge of a range of a sheet the opened workbook had ({@code unmerge}).
   *
   * @param sheet the sheet
   * @param range the merged range
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void unmerge(String sheet, String range) {
    send(() -> OpMap.of("unmerge").required("sheet", sheet).required("range", range));
  }

  /**
   * Gives columns a width, or removes the width they have ({@code columnWidth}).
   *
   * @param sheet the sheet
   * @param columns a column or a range of columns, such as {@code B} or {@code B:D}
   * @param width the width in characters; null is sent as {@code null}, which removes the width;
   *     the engine refuses null for a sheet the session added, which has no width to remove
   * @throws IllegalArgumentException {@code width} is NaN, infinite or not a Byte, Short, Integer,
   *     Long, Float or Double, or a string holds text that cannot be encoded as UTF-8 (an unpaired
   *     surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void columnWidth(String sheet, String columns, Number width) {
    send(
        () ->
            OpMap.of("columnWidth")
                .required("sheet", sheet)
                .required("columns", columns)
                .required("width", number(width, "width")));
  }

  /**
   * Gives a row of a sheet the opened workbook had a height, or removes the height it has ({@code
   * rowHeight}). A row of a sheet the session added takes its height from the key {@code height} of
   * the row in {@link #rows(String, Iterable) rows}.
   *
   * @param sheet the sheet
   * @param row the row's number, from 1
   * @param height the height in points; null is sent as {@code null}, which removes the height
   * @throws IllegalArgumentException {@code height} is NaN, infinite or not a Byte, Short, Integer,
   *     Long, Float or Double, or a string holds text that cannot be encoded as UTF-8 (an unpaired
   *     surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void rowHeight(String sheet, int row, Number height) {
    send(
        () ->
            OpMap.of("rowHeight")
                .required("sheet", sheet)
                .required("row", row)
                .required("height", number(height, "height")));
  }

  /**
   * Freezes the first rows and columns of a sheet ({@code freezePanes}).
   *
   * @param sheet the sheet
   * @param rows how many rows to freeze; null to leave the key {@code rows} out of the op, which
   *     the engine takes as 0
   * @param columns how many columns to freeze; null to leave the key {@code columns} out of the op,
   *     which the engine takes as 0
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void freezePanes(String sheet, Integer rows, Integer columns) {
    send(
        () ->
            OpMap.of("freezePanes")
                .required("sheet", sheet)
                .optional("rows", rows)
                .optional("columns", columns));
  }

  /**
   * Protects a sheet without a password ({@code protectSheet}).
   *
   * @param sheet the sheet
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void protectSheet(String sheet) {
    protectSheet(sheet, ProtectOptions.none());
  }

  /**
   * Protects a sheet ({@code protectSheet}). {@code protectSheet(sheet, ProtectOptions.none())}
   * protects the sheet without a password, as {@link #protectSheet(String)} does.
   *
   * @param sheet the sheet
   * @param options the password and what the protected sheet allows
   * @throws NullPointerException {@code options} is null
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void protectSheet(String sheet, ProtectOptions options) {
    send(
        () -> {
          Objects.requireNonNull(options, "options");
          return OpMap.of("protectSheet").required("sheet", sheet).all(options.members);
        });
  }

  /**
   * Removes the protection of a sheet the opened workbook had ({@code unprotectSheet}).
   *
   * @param sheet the sheet
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void unprotectSheet(String sheet) {
    send(() -> OpMap.of("unprotectSheet").required("sheet", sheet));
  }

  /**
   * Adds a table, whose header row the op writes ({@code addTable}).
   *
   * <p>On a sheet the session added, call this before the rows of the table: the rows written after
   * it are below its header. The table ends at the last row the sheet has when the workbook is
   * saved, whatever its columns, and at least at the row below the header row. It has the style
   * {@code TableStyleMedium2}.
   *
   * @param sheet the sheet
   * @param name the table's name, which formulas use
   * @param at the top-left cell of the table, in its header row, such as {@code A1}
   * @param columns the names of the columns, from the left, read when this method is called; null
   *     is sent as {@code null}, which the engine refuses
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void addTable(String sheet, String name, String at, Iterable<String> columns) {
    addTable(sheet, name, at, columns, TableOptions.none());
  }

  /**
   * Adds a table with a last row, a style or no filter buttons ({@code addTable}).
   *
   * <p>On a sheet the session added, call this before the rows of the table: the rows written after
   * it are below its header. Without {@link TableOptions#lastRow lastRow} the table ends at the
   * last row the sheet has when the workbook is saved, whatever its columns, and at least at the
   * row below the header row. A {@code lastRow} that is given is at least the row below the header
   * row. The style {@code none} is no style; a style left out is {@code TableStyleMedium2}.
   *
   * @param sheet the sheet
   * @param name the table's name, which formulas use
   * @param at the top-left cell of the table, in its header row, such as {@code A1}
   * @param columns the names of the columns, from the left, read when this method is called; null
   *     is sent as {@code null}, which the engine refuses
   * @param options the last row, the style and the filter buttons
   * @throws NullPointerException {@code options} is null
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void addTable(
      String sheet, String name, String at, Iterable<String> columns, TableOptions options) {
    send(
        () -> {
          Objects.requireNonNull(options, "options");
          return OpMap.of("addTable")
              .required("sheet", sheet)
              .required("name", name)
              .required("at", at)
              .required("columns", list(columns))
              .all(options.members);
        });
  }

  /**
   * Gives the sheet the filter buttons of a range, or removes the filter it has ({@code
   * autoFilter}).
   *
   * @param sheet the sheet
   * @param range the range, from the row of the headers to the last row, such as {@code A1:D10};
   *     null is sent as {@code null}, which removes the filter
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void autoFilter(String sheet, String range) {
    send(() -> OpMap.of("autoFilter").required("sheet", sheet).required("range", range));
  }

  /**
   * Adds a link to a cell or a range, or replaces the link of the same range ({@code hyperlink}).
   *
   * <p>The options give one of {@code url}, {@code target} and {@code definedName}. The op writes
   * no text and no format: write the cell's text with {@link #cell(String, String, Object) cell}. A
   * link that shares a cell with another and has not the same range is refused when the workbook is
   * saved ({@code hyperlink_overlap}).
   *
   * @param sheet the sheet
   * @param range the cell or the range that has the link, such as {@code A1}
   * @param options where the link goes, and its tooltip
   * @throws NullPointerException {@code options} is null
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void hyperlink(String sheet, String range, HyperlinkOptions options) {
    send(
        () -> {
          Objects.requireNonNull(options, "options");
          return OpMap.of("hyperlink")
              .required("sheet", sheet)
              .required("range", range)
              .all(options.members);
        });
  }

  /**
   * Adds a note to a cell, or replaces the cell's note ({@code note}).
   *
   * @param sheet the sheet
   * @param at the cell, such as {@code B2}
   * @param text the note's text, with {@code \n} for a line break
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void note(String sheet, String at, String text) {
    note(sheet, at, text, null);
  }

  /**
   * Adds a note with its author to a cell, or replaces the cell's note ({@code note}).
   *
   * @param sheet the sheet
   * @param at the cell, such as {@code B2}
   * @param text the note's text, with {@code \n} for a line break
   * @param author who wrote it; null to leave the key {@code author} out of the op
   * @throws IllegalArgumentException a string holds text that cannot be encoded as UTF-8 (an
   *     unpaired surrogate)
   * @throws IllegalStateException the {@code WriteBuild} has returned
   */
  public void note(String sheet, String at, String text, String author) {
    send(
        () ->
            OpMap.of("note")
                .required("sheet", sheet)
                .required("at", at)
                .required("text", text)
                .optional("author", author));
  }

  // Sends the op that `op` makes. The number of the call is taken first, so a call for which `op`
  // throws is counted too.
  private void send(Supplier<OpMap> op) {
    int number = handle.nextNumber();
    handle.line(OpJson.line(op.get().members()), number);
  }

  // handle.stopped() first sends the ops the handle holds, so this method reads neither the rows
  // nor the columns when the engine has ended the session. Each line is sent once it is complete,
  // and no more rows are read once the engine has ended the session.
  private void sendRows(
      String op, String sheet, Iterable<?> rows, Iterable<? extends Map<String, ?>> columns) {
    int number = handle.nextNumber();
    if (handle.stopped()) {
      return;
    }
    RowsOpLines lines = new RowsOpLines(op, sheet, rows, columns, lineBytes);
    for (RowsOpLines.Line line = lines.next(); line != null; line = lines.next()) {
      handle.line(line.json, number, line.firstItem);
      if (handle.stopped()) {
        return;
      }
    }
  }

  // The elements of the stream, whose iterator is made when the elements are read. The stream is
  // not closed.
  private static <T> Iterable<T> each(Stream<T> rows) {
    return rows == null ? null : rows::iterator;
  }

  // The elements of `values`, which may be read once only, or null.
  private static List<String> list(Iterable<String> values) {
    if (values == null) {
      return null;
    }
    List<String> list = new ArrayList<>();
    for (String value : values) {
      list.add(value);
    }
    return list;
  }

  private static Number number(Number value, String name) {
    return value == null ? null : NumberArgument.checked(value, Place.of(name));
  }
}
