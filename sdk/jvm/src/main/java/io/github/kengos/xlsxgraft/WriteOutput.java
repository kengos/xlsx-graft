package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * The value of the {@link Result} of a write session of a {@link Writer}, on a failure too. {@link
 * #sheets()}, {@link #stylesPart()} and {@link #carriedDiagnostics()} are the keys {@code sheets},
 * {@code stylesPart} and {@code carriedDiagnostics} of the engine's write result; {@link
 * #workbook()} is the bytes the engine returned for a session in memory; {@link #stop()} is
 * computed by the package.
 *
 * <p>The value of the result is null only when the package got no result JSON from the engine that
 * it could read: a status other than {@code XLSX_GRAFT_OK}, JSON it cannot read, or a session whose
 * handle could not be made (the {@link WriteBuild} is then not called).
 *
 * <p>When the result is not ok, the engine returns no workbook, no sheets and no styles part:
 * {@link #workbook()} is null, {@link #sheets()} is empty and {@link #stylesPart()} is null.
 *
 * <p>This class does not override {@code equals}: two outputs with the same contents are not equal.
 * {@link #toString()} shows the workbook as its length in bytes only, and the elements of the two
 * lists.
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
   * <p>Each call returns the same array, not a copy, so changing the returned array changes what
   * later calls return. No copy is made because it would double the memory a large workbook takes.
   *
   * @return the bytes; null for a session that wrote a file and for a result that is not ok
   */
  public byte[] workbook() {
    return workbook;
  }

  /**
   * The sheets of the workbook written, in the order of the workbook, hidden sheets included.
   *
   * @return the sheets, which cannot be changed; empty when the result is not ok, and when the
   *     workbook part of an opened workbook cannot be read and the session wrote no op that changes
   *     the list of sheets (such as {@code addSheet})
   */
  public List<WriteOutputSheet> sheets() {
    return sheets;
  }

  /**
   * The counts of the cell formats in the styles part of the workbook written.
   *
   * @return the counts; null when the result is not ok, and when the styles part of the workbook
   *     written cannot be read to count its cell formats
   */
  public WriteOutputStylesPart stylesPart() {
    return stylesPart;
  }

  /**
   * The findings of the workbook written that the input workbook had too.
   *
   * @return the diagnostics, which cannot be changed; empty when the workbook written was not
   *     verified
   */
  public List<Diagnostic> carriedDiagnostics() {
    return carriedDiagnostics;
  }

  /**
   * Where the engine stopped the session. It is set only when the engine stopped the session at the
   * send of an op that a call on the {@link WriteSession} wrote. It is null when the session
   * stopped at the {@code create}, {@code open} or {@code save} line, at a fault the engine finds
   * when the session ends after the last chunk is sent (not at a send; the {@code line} in the
   * {@link Diagnostic#location()} of its diagnostic is the line of the op, which may be in any
   * chunk), when the engine stopped the session for a fault whose diagnostic has no {@code line} (a
   * part of the input workbook that cannot be read, or an {@code io} error), and when it did not
   * stop.
   *
   * @return the call and the element, or null
   */
  public WriteOutputStop stop() {
    return stop;
  }

  @Override
  public String toString() {
    return "WriteOutput[workbook="
        + (workbook == null ? null : "<" + workbook.length + " bytes>")
        + ", sheets="
        + sheets
        + ", stylesPart="
        + stylesPart
        + ", carriedDiagnostics="
        + carriedDiagnostics
        + ", stop="
        + stop
        + "]";
  }
}
