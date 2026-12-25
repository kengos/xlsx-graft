// The write session as a user of the published package writes it: this package sees the public
// types alone, and the engine library is the one the environment names.

package io.github.kengos.xlsxgraft.usage;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import io.github.kengos.xlsxgraft.Book;
import io.github.kengos.xlsxgraft.Cell;
import io.github.kengos.xlsxgraft.CellError;
import io.github.kengos.xlsxgraft.Diagnostic;
import io.github.kengos.xlsxgraft.PolicyInvalidException;
import io.github.kengos.xlsxgraft.Result;
import io.github.kengos.xlsxgraft.Row;
import io.github.kengos.xlsxgraft.VerifyRules;
import io.github.kengos.xlsxgraft.WriteCreateOptions;
import io.github.kengos.xlsxgraft.WriteOpenOptions;
import io.github.kengos.xlsxgraft.WriteOutput;
import io.github.kengos.xlsxgraft.WriteSession;
import io.github.kengos.xlsxgraft.Writer;
import io.github.kengos.xlsxgraft.XlsxReader;
import java.io.IOException;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.file.Path;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WritingUsageTest {

  private static final Instant DATE = Instant.parse("2026-01-02T03:04:05Z");

  @TempDir Path dir;

  private final Writer writer = new Writer();

  private final WriteCreateOptions createOptions =
      WriteCreateOptions.none()
          .defaultFont("Yu Gothic", 11)
          .defaultRowHeight(20)
          .created(DATE)
          .modified(DATE)
          .rules(VerifyRules.none().targets(Arrays.asList("excel >= 2016")));

  private final WriteOpenOptions openOptions =
      WriteOpenOptions.none()
          .modified(DATE)
          .rules(VerifyRules.none().targets(Arrays.asList("excel >= 2016")));

  @Test
  void aBuildWithNoCheckedExceptionNeedsNoThrowsAtTheCaller() {
    Path created = dir.resolve("created.xlsx");
    Path opened = dir.resolve("opened.xlsx");

    Result<WriteOutput> file = writer.create(created, createOptions, this::addSheet);
    Result<WriteOutput> memory = writer.createBytes(createOptions, this::addSheet);
    Result<WriteOutput> again = writer.open(created, opened, openOptions, this::addData);
    Result<WriteOutput> bytes =
        writer.openBytes(memory.value().workbook(), openOptions, this::addData);

    for (Result<WriteOutput> result : Arrays.asList(file, memory, again, bytes)) {
      assertTrue(result.success(), String.valueOf(result.diagnostics()));
    }
    assertTrue(bytes.value().workbook().length > 0);
  }

  @Test
  void aCheckedExceptionOfBuildCanBeCaughtByItsType() throws IOException {
    Path created = dir.resolve("created.xlsx");
    assertTrue(writer.create(created, this::addSheet).success());
    byte[] workbook = writer.createBytes(this::addSheet).value().workbook();
    IOException failure = new IOException("the source is gone");

    try {
      writer.create(
          dir.resolve("never.xlsx"),
          createOptions,
          session -> {
            addSheet(session);
            throw failure;
          });
      fail("the method returned instead of throwing the exception of build");
    } catch (IOException caught) {
      assertSame(failure, caught);
    }
    try {
      writer.createBytes(createOptions, session -> fillFrom(session, failure));
      fail("the method returned instead of throwing the exception of build");
    } catch (IOException caught) {
      assertSame(failure, caught);
    }
    try {
      writer.open(
          created, dir.resolve("never.xlsx"), openOptions, session -> fillFrom(session, failure));
      fail("the method returned instead of throwing the exception of build");
    } catch (IOException caught) {
      assertSame(failure, caught);
    }
    try {
      writer.openBytes(workbook, openOptions, session -> fillFrom(session, failure));
      fail("the method returned instead of throwing the exception of build");
    } catch (IOException caught) {
      assertSame(failure, caught);
    }
  }

  @Test
  void theValueOfTheResultSaysWhatWasWrittenAndWhereTheEngineStopped() {
    Result<WriteOutput> saved = writer.createBytes(this::addSheet);
    Result<WriteOutput> stopped =
        writer.createBytes(
            session -> {
              addSheet(session);
              addSheet(session);
            });

    assertEquals("Sheet1", saved.value().sheets().get(0).name());
    assertEquals(1, stopped.value().stop().call());
  }

  @Test
  void aLimitOfThePolicyMayBeABigIntegerAndTakesEffect() {
    Map<String, Object> policy = new LinkedHashMap<>();
    policy.put("maxOpsLineBytes", BigInteger.valueOf(20));

    Result<WriteOutput> result = new Writer(policy).createBytes(this::addSheet);

    assertTrue(result.failed());
    assertEquals(
        Collections.singletonList(
            "op_invalid: the line is longer than the 20 bytes an op may take"),
        messages(result.diagnostics()));
  }

  @Test
  void aBigDecimalWithAFractionAsALimitIsRefusedByTheEngine() {
    Map<String, Object> policy = new LinkedHashMap<>();
    policy.put("maxOpsLineBytes", new BigDecimal("1048576.5"));

    PolicyInvalidException error =
        assertThrows(PolicyInvalidException.class, () -> new Writer(policy));

    assertEquals(
        Collections.singletonList(
            "policy_invalid: the policy `maxOpsLineBytes` is not a positive integer"),
        messages(error.diagnostics()));
  }

  @Test
  void bigNumbersInARawOpAreSavedAsNumbers() {
    Path output = dir.resolve("numbers.xlsx");

    Result<WriteOutput> result =
        writer.create(
            output,
            session -> {
              addSheet(session);
              Map<String, Object> row = new LinkedHashMap<>();
              row.put("cells", Arrays.asList(new BigDecimal("1.5"), BigInteger.TEN));
              Map<String, Object> op = new LinkedHashMap<>();
              op.put("op", "rows");
              op.put("sheet", "Sheet1");
              op.put("rows", Collections.singletonList(row));
              session.rawOp(op);
            });

    assertTrue(result.success(), String.valueOf(result.diagnostics()));
    List<List<Object>> values = new ArrayList<>();
    Book book = XlsxReader.open(output);
    try (Book open = book) {
      for (Row read : open.sheet("Sheet1").rows()) {
        values.add(read.values());
      }
    }
    assertEquals(Collections.singletonList(Arrays.<Object>asList(1.5, 10.0)), values);
  }

  @Test
  void theCellsMadeByEachMethodOfCellAreSavedByRawOpAndReadBack() {
    Path output = dir.resolve("cells.xlsx");

    Result<WriteOutput> result =
        writer.create(
            output,
            session -> {
              addSheet(session);
              session.rawOp(numberFormat("Day", "yyyy/mm/dd"));
              session.rawOp(numberFormat("Clock", "hh:mm:ss.000"));
              session.rawOp(numberFormat("Moment", "yyyy/mm/dd hh:mm:ss"));
              session.rawOp(numberFormat("Elapsed", "[h]:mm:ss.000"));
              session.rawOp(numberFormat("Fixed", "0.00"));
              Map<String, Object> row = new LinkedHashMap<>();
              row.put(
                  "cells",
                  Arrays.asList(
                      Cell.string("007"),
                      Cell.number(1.5),
                      Cell.bool(true),
                      Cell.date("2026-12-15", "Day"),
                      Cell.time("09:05:07.250"),
                      Cell.datetime("2026-12-15T09:05:07"),
                      Cell.duration("36:15:00"),
                      Cell.duration(Duration.ofMillis(5_400_250)),
                      Cell.error("#N/A"),
                      Cell.value("a"),
                      Cell.formula("1+2", 3),
                      Cell.date("2026-12-15"),
                      Cell.time("09:05:07.250", "Clock"),
                      Cell.datetime("2026-12-15T09:05:07", "Moment"),
                      Cell.duration("36:15:00", "Elapsed"),
                      Cell.date("2026-12-15", "Fixed")));
              Map<String, Object> rows = new LinkedHashMap<>();
              rows.put("op", "rows");
              rows.put("sheet", "Sheet1");
              rows.put("rows", Collections.singletonList(row));
              session.rawOp(rows);
            });

    assertTrue(result.success(), String.valueOf(result.diagnostics()));
    List<List<Object>> values = new ArrayList<>();
    Book book = XlsxReader.open(output);
    try (Book open = book) {
      for (Row read : open.sheet("Sheet1").rows()) {
        List<Object> cells = new ArrayList<>();
        for (Object value : read.values()) {
          // A user cannot make a CellError to compare with, so the text is compared.
          cells.add(value instanceof CellError ? "error " + ((CellError) value).text() : value);
        }
        values.add(cells);
      }
    }
    assertEquals(
        Collections.singletonList(
            Arrays.<Object>asList(
                "007",
                1.5,
                true,
                LocalDate.of(2026, 12, 15),
                // A date, a time, a date-time and an elapsed time of a cell with no number format
                // are read as their serial numbers.
                0.37855613425925927,
                46371.37855324074,
                1.5104166666666667,
                0.06250289351851852,
                "error #N/A",
                "a",
                3.0,
                46371.0,
                LocalTime.of(9, 5, 7, 250_000_000),
                LocalDateTime.of(2026, 12, 15, 9, 5, 7),
                Duration.ofMinutes(2175),
                // A number format that is not one of a date, a time or a duration.
                46371.0)),
        values);
  }

  private void addSheet(WriteSession session) {
    session.rawOp(op("addSheet", "Sheet1"));
  }

  private void addData(WriteSession session) {
    session.rawOp(op("addSheet", "Data"));
  }

  // Stands for a function that reads its rows from a source that fails.
  private void fillFrom(WriteSession session, IOException failure) throws IOException {
    addData(session);
    throw failure;
  }

  private static Map<String, Object> numberFormat(String style, String format) {
    Map<String, Object> op = op("style", style);
    op.put("numberFormat", format);
    return op;
  }

  private static Map<String, Object> op(String name, String sheet) {
    Map<String, Object> op = new LinkedHashMap<>();
    op.put("op", name);
    op.put("name", sheet);
    return op;
  }

  private static List<String> messages(List<Diagnostic> diagnostics) {
    List<String> messages = new ArrayList<>();
    for (Diagnostic diagnostic : diagnostics) {
      messages.add(diagnostic.code() + ": " + diagnostic.message());
    }
    return messages;
  }
}
