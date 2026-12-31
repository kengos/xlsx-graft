package io.github.kengos.xlsxgraft;

import java.nio.file.Path;
import java.util.Map;
import java.util.Objects;

/**
 * Writes workbooks through the C ABI, under the host's policy (given to the constructor, and
 * checked there) and the rules of the caller (given to each call, in its options).
 *
 * <p>A call of {@code create}, {@code createBytes}, {@code open} or {@code openBytes} is one write
 * session: it calls a {@link WriteBuild} with a {@link WriteSession} on which the function writes
 * the ops. When the function returns, the SDK saves the workbook; when the function throws, nothing
 * is saved and the method throws the same exception instance, not wrapped. When an {@code Error}
 * interrupted the session (see {@link WriteSession}) and the function caught the {@code Error} and
 * returned, nothing is saved and the method throws {@link IllegalStateException} whose cause is the
 * {@code Error}.
 *
 * <p>A writer does not change once it is made, so one may be shared by any number of threads, and
 * their sessions may run at once.
 *
 * <pre>{@code
 * Writer writer = new Writer();
 * Result<WriteOutput> result =
 *     writer.create(
 *         Paths.get("out.xlsx"),
 *         session -> {
 *           session.addSheet("Sheet1");
 *           session.cell("Sheet1", "A1", "Total");
 *         });
 * for (Diagnostic d : result.diagnostics()) {
 *   System.err.println(d.severity() + " " + d.code() + ": " + d.message());
 * }
 * }</pre>
 *
 * <p>The result of a session is a {@code Result<WriteOutput>}: it succeeds when the engine's {@code
 * ok} is true. A session the engine stopped, or whose workbook did not verify, fails with the
 * engine's diagnostics and no {@link Result#error()}, and writes no file. {@code error()} is set
 * only when the host or the engine failed ({@code io}, {@code panic}, {@code null_arg}, {@code
 * unknown_status}, {@code diagnostics_unreadable}). The value is null only when the package got no
 * result from the engine that it could read, or when the session could not start (then the function
 * is not called). An input file that cannot be read is an {@code io} error after the function was
 * called, because the engine opens the input when it receives the {@code open} line, which the SDK
 * sends after it calls the function. A call that the engine refuses as wrongly built by this
 * package throws {@link XlsxGraftException}.
 */
public final class Writer {

  private final WriteCall call;

  // {"policy":<the JSON the engine checked, or null>} as UTF-8.
  private final byte[] options;

  // The most bytes an op line of a row method may have, except a line of a single row.
  private final int lineBytes;

  /** A writer under the engine's default policy, over the engine library the package finds. */
  public Writer() {
    this(null);
  }

  /**
   * A writer under {@code policy}, over the engine library the package finds.
   *
   * @param policy the host's policy, as for {@link Verifier#Verifier(Map, String)}; null for the
   *     engine's defaults
   * @throws PolicyInvalidException the engine does not take the policy
   * @throws IllegalArgumentException the policy holds a value JSON cannot write
   * @throws LibraryNotFoundException no engine library was found or loaded, or it lacks a function
   */
  public Writer(Map<String, ?> policy) {
    this(policy, (String) null);
  }

  /**
   * As {@link #Writer(Map)}, from the engine library at {@code library}.
   *
   * <p>The keys are the engine's, in camelCase, and are not changed. The policy is written to JSON
   * now, so changing the Map after changes nothing.
   *
   * @param policy the host's policy; null for the engine's defaults
   * @param library the engine library's path, used when {@code XLSX_GRAFT_LIBRARY} is not set; may
   *     be null
   * @throws PolicyInvalidException the engine does not take the policy
   * @throws IllegalArgumentException the policy holds a value JSON cannot write
   * @throws LibraryNotFoundException no engine library was found or loaded, or it lacks a function
   */
  public Writer(Map<String, ?> policy, String library) {
    this(policy, library, System.getenv());
  }

  Writer(Map<String, ?> policy, String library, Map<String, String> env) {
    this(policy, Library.open(library, env));
  }

  private Writer(Map<String, ?> policy, Library library) {
    this(policy, new VerifyCall(library), new WriteCall(library));
  }

  // The functions given, for a test that records or answers in place of the engine.
  Writer(Map<String, ?> policy, VerifyCall verify, WriteCall call) {
    this.call = call;
    this.options = PolicyJson.utf8("{\"policy\":" + PolicyJson.checked(verify, policy) + "}");
    this.lineBytes = RowsOpLines.limit(policy);
  }

  /**
   * Creates a workbook from the engine's built-in blank one, with no options.
   *
   * @param <E> the checked exception {@code build} throws
   * @param output the file to write, replaced whole or not at all; a relative path is taken from
   *     the working directory as Java takes it ({@code user.dir})
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws, after which nothing is saved
   * @throws NullPointerException {@code output} or {@code build} is null
   * @throws IllegalArgumentException {@code output} cannot be encoded as UTF-8 (it holds an
   *     unpaired surrogate)
   */
  public <E extends Exception> Result<WriteOutput> create(Path output, WriteBuild<E> build)
      throws E {
    return create(output, WriteCreateOptions.none(), build);
  }

  /**
   * Creates a workbook from the engine's built-in blank one, calls {@code build} to write the ops,
   * and saves the workbook to the file at {@code output}.
   *
   * @param <E> the checked exception {@code build} throws
   * @param output the file to write, as for {@link #create(Path, WriteBuild)}
   * @param options the optional arguments
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws, after which nothing is saved
   * @throws NullPointerException {@code output}, {@code options} or {@code build} is null
   * @throws IllegalArgumentException {@code output} cannot be encoded as UTF-8, or a rule or the
   *     font name holds text that cannot
   */
  public <E extends Exception> Result<WriteOutput> create(
      Path output, WriteCreateOptions options, WriteBuild<E> build) throws E {
    Objects.requireNonNull(output, "output");
    Objects.requireNonNull(options, "options");
    Objects.requireNonNull(build, "build");
    byte[] target = utf8(output, "output");
    return session(
        handle -> handle.startPath(new byte[0], target, this.options),
        SessionLines.create(options),
        SessionLines.save(options.created, options.modified),
        build);
  }

  /**
   * As {@link #create(Path, WriteBuild)}, the workbook being returned in memory, as the value's
   * {@link WriteOutput#workbook()}.
   *
   * @param <E> the checked exception {@code build} throws
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws
   * @throws NullPointerException {@code build} is null
   */
  public <E extends Exception> Result<WriteOutput> createBytes(WriteBuild<E> build) throws E {
    return createBytes(WriteCreateOptions.none(), build);
  }

  /**
   * As {@link #create(Path, WriteCreateOptions, WriteBuild)}, the workbook being returned in
   * memory, as the value's {@link WriteOutput#workbook()}.
   *
   * @param <E> the checked exception {@code build} throws
   * @param options the optional arguments
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws
   * @throws NullPointerException {@code options} or {@code build} is null
   * @throws IllegalArgumentException a rule or the font name holds text that cannot be encoded as
   *     UTF-8
   */
  public <E extends Exception> Result<WriteOutput> createBytes(
      WriteCreateOptions options, WriteBuild<E> build) throws E {
    Objects.requireNonNull(options, "options");
    Objects.requireNonNull(build, "build");
    return session(
        handle -> handle.startBytes(new byte[0], this.options),
        SessionLines.create(options),
        SessionLines.save(options.created, options.modified),
        build);
  }

  /**
   * Opens the workbook at {@code input}, with no options.
   *
   * @param <E> the checked exception {@code build} throws
   * @param input the workbook to open
   * @param output the file to write
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws, after which nothing is saved
   * @throws NullPointerException {@code input}, {@code output} or {@code build} is null
   * @throws IllegalArgumentException {@code input} or {@code output} cannot be encoded as UTF-8
   */
  public <E extends Exception> Result<WriteOutput> open(
      Path input, Path output, WriteBuild<E> build) throws E {
    return open(input, output, WriteOpenOptions.none(), build);
  }

  /**
   * Opens the workbook at {@code input}, calls {@code build} to write the ops, and saves the
   * workbook to the file at {@code output}. The workbook keeps its created date.
   *
   * @param <E> the checked exception {@code build} throws
   * @param input the workbook to open
   * @param output the file to write
   * @param options the optional arguments
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws, after which nothing is saved
   * @throws NullPointerException {@code input}, {@code output}, {@code options} or {@code build} is
   *     null
   * @throws IllegalArgumentException {@code input} or {@code output} cannot be encoded as UTF-8, or
   *     a rule holds text that cannot
   */
  public <E extends Exception> Result<WriteOutput> open(
      Path input, Path output, WriteOpenOptions options, WriteBuild<E> build) throws E {
    Objects.requireNonNull(input, "input");
    Objects.requireNonNull(output, "output");
    Objects.requireNonNull(options, "options");
    Objects.requireNonNull(build, "build");
    byte[] source = utf8(input, "input");
    byte[] target = utf8(output, "output");
    return session(
        handle -> handle.startPath(source, target, this.options),
        SessionLines.open(options),
        SessionLines.save(null, options.modified),
        build);
  }

  /**
   * As {@link #open(Path, Path, WriteBuild)}, the workbook being the bytes of {@code data} and the
   * workbook written being returned in memory.
   *
   * @param <E> the checked exception {@code build} throws
   * @param data the workbook's bytes, which the engine copies before {@code build} is called
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws
   * @throws NullPointerException {@code data} or {@code build} is null
   */
  public <E extends Exception> Result<WriteOutput> openBytes(byte[] data, WriteBuild<E> build)
      throws E {
    return openBytes(data, WriteOpenOptions.none(), build);
  }

  /**
   * As {@link #open(Path, Path, WriteOpenOptions, WriteBuild)}, the workbook being the bytes of
   * {@code data} and the workbook written being returned in memory.
   *
   * @param <E> the checked exception {@code build} throws
   * @param data the workbook's bytes, which the engine copies before {@code build} is called
   * @param options the optional arguments
   * @param build writes the ops
   * @return the result (see the class description)
   * @throws E what {@code build} throws
   * @throws NullPointerException {@code data}, {@code options} or {@code build} is null
   * @throws IllegalArgumentException a rule holds text that cannot be encoded as UTF-8
   */
  public <E extends Exception> Result<WriteOutput> openBytes(
      byte[] data, WriteOpenOptions options, WriteBuild<E> build) throws E {
    Objects.requireNonNull(data, "data");
    Objects.requireNonNull(options, "options");
    Objects.requireNonNull(build, "build");
    return session(
        handle -> handle.startBytes(data, this.options),
        SessionLines.open(options),
        SessionLines.save(null, options.modified),
        build);
  }

  /** Makes the engine's handle of one session. */
  private interface Start {
    WriteCall.Started on(WriteHandle handle);
  }

  // One write session. The handle is closed however the session ends, and a close before the
  // finish saves nothing. Nothing is caught: an exception build throws is thrown to the caller as
  // the same instance, and an exception of the close is then suppressed in it.
  private <E extends Exception> Result<WriteOutput> session(
      Start start, byte[] first, byte[] save, WriteBuild<E> build) throws E {
    WriteHandle.Finished finished;
    try (WriteHandle handle = new WriteHandle(call, first)) {
      WriteCall.Started started = start.on(handle);
      if (started.status != StatusDiagnostic.OK) {
        return WriteReport.notStarted(started.status, started.message, started.detail);
      }
      build.write(new WriteSession(handle, lineBytes));
      finished = handle.finish(save);
    }
    // The result is parsed after the handle is closed, because finish has copied the JSON and the
    // workbook.
    return WriteReport.call(finished);
  }

  // The engine takes no path that cannot be encoded as UTF-8, and the output is a file to be
  // written, so the package cannot give bytes in place of the path. An input path that cannot be
  // encoded throws too: xlsx_graft_write_path takes the input as a path only, and
  // xlsx_graft_write_bytes, which takes bytes, writes no file.
  private static byte[] utf8(Path path, String name) {
    byte[] bytes = Capi.utf8(path.toAbsolutePath().toString());
    if (bytes == null) {
      throw new IllegalArgumentException(
          "`"
              + name
              + "` holds an unpaired surrogate, so it cannot be encoded as UTF-8, which the engine"
              + " needs");
    }
    return bytes;
  }
}
