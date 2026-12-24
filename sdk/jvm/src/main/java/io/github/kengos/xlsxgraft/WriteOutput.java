package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * The value of the {@link Result} of a write session of a {@link Writer}, on a failure too. The
 * value of the result is null only when the package got no result from the engine that it could
 * read, or when the session could not start.
 *
 * <p>In this version of the package, {@link #sheets()} and {@link #carriedDiagnostics()} are always
 * empty and {@link #stylesPart()} and {@link #stop()} are always null.
 */
public final class WriteOutput {

  private final byte[] workbook;
  private final List<WriteOutputSheet> sheets;
  private final WriteOutputStylesPart stylesPart;
  private final List<Diagnostic> carriedDiagnostics;
  private final WriteOutputStop stop;

  WriteOutput(
      byte[] workbook,
      List<WriteOutputSheet> sheets,
      WriteOutputStylesPart stylesPart,
      List<Diagnostic> carriedDiagnostics,
      WriteOutputStop stop) {
    this.workbook = workbook;
    this.sheets = Collections.unmodifiableList(new ArrayList<>(sheets));
    this.stylesPart = stylesPart;
    this.carriedDiagnostics = Collections.unmodifiableList(new ArrayList<>(carriedDiagnostics));
    this.stop = stop;
  }

  /**
   * The bytes of the workbook that a session in memory wrote ({@link Writer#createBytes}, {@link
   * Writer#openBytes}), when its result is ok.
   *
   * @return the bytes; null for a session that wrote a file and for a result that is not ok
   */
  public byte[] workbook() {
    return workbook;
  }

  /**
   * The sheets of the workbook written.
   *
   * @return the sheets, which cannot be changed
   */
  public List<WriteOutputSheet> sheets() {
    return sheets;
  }

  /**
   * The counts of the cell formats in the styles part of the workbook written.
   *
   * @return the counts; null when the result is not ok or the styles part cannot be read
   */
  public WriteOutputStylesPart stylesPart() {
    return stylesPart;
  }

  /**
   * The findings of the workbook written that the input workbook had too.
   *
   * @return the diagnostics, which cannot be changed
   */
  public List<Diagnostic> carriedDiagnostics() {
    return carriedDiagnostics;
  }

  /**
   * Where the engine stopped the session.
   *
   * @return the call and the element; null unless the engine stopped the session when the package
   *     sent it an op that a call of the {@link WriteSession} wrote
   */
  public WriteOutputStop stop() {
    return stop;
  }
}
