package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class ReportErrorsTest {

  @Test
  void aBugSaysTheStatusOfTheRefusedCall() {
    assertEquals(
        "the engine refused a call this package built (status 4): a bug of the package",
        ReportErrors.bug(4).getMessage());
  }

  @Test
  void anUnreadableResultIsAnErrorThatSaysWhyItCouldNotBeRead() {
    assertEquals(
        new Diagnostic(
            "diagnostics_unreadable", "error", "the engine's result could not be read: no `ok`"),
        ReportErrors.unreadable(new Json.UnreadableException("no `ok`")));
  }
}
