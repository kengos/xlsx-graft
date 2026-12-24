using System.ComponentModel;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class WriterTests : IDisposable
{
    private const string RefusedMessage =
        "Writer does not await build: do the awaiting before the session and pass a synchronous Action<WriteSession>. "
        + "A synchronous lambda that always throws needs a cast: (Action<WriteSession>)(s => throw ...).";

    private const string EveryRule =
        "\"rules\":{\"targets\":[\"excel >= 2016\"],\"bestEffort\":[\"excel 2019\"],"
        + "\"functions\":{\"allow\":[\"SEQUENCE\"]},\"parts\":{\"allow\":[\"macro\"]},\"failOn\":\"warn\"}";

    private const string CreateLineWithEverything =
        "{\"op\":\"create\",\"default\":{\"rowHeight\":20,\"font\":{\"name\":\"游ゴシック\",\"eastAsia\":{\"fontName\":\"游明朝\"}}},"
        + EveryRule + "}";

    private const string OpenLineWithEveryRule = "{\"op\":\"open\"," + EveryRule + "}";

    private static readonly string Table = VerifyCallTests.Fixture("table.xlsx");
    private static readonly DateTimeOffset Dec15 = new(2026, 12, 15, 0, 0, 0, TimeSpan.Zero);

    private readonly DirectoryInfo directory = Directory.CreateTempSubdirectory("xlsx-graft-");
    private readonly SpyCall spy = new();
    private readonly Writer writer;

    public WriterTests()
    {
        writer = WriterWith(spy);
    }

    private delegate Result<WriteOutput> OpenBytesWithTask(
        ReadOnlySpan<byte> data,
        Func<WriteSession, Task> build,
        WriteDate? modified,
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn);

    private string Output => Path.Combine(directory.FullName, "out.xlsx");

    public void Dispose() => directory.Delete(recursive: true);

    [Fact]
    public void Create_sends_the_create_line_the_ops_and_the_save_line_in_one_chunk_and_writes_the_file()
    {
        var result = writer.Create(Output, AddSheetAndRow, created: Dec15);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [new WriteOutputSheet("Sheet1", true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
        Assert.Equal(
            ["{\"op\":\"create\"}\n"
                + "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}\n"
                + "{\"op\":\"rows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"a\",1]}]}\n"
                + "{\"op\":\"save\",\"properties\":{\"created\":\"2026-12-15T00:00:00Z\"}}\n"],
            spy.Chunks);
        Assert.Equal(["path"], spy.Made);
        Assert.Equal(["finish", "close"], spy.Events);
        Assert.Equal(["a", 1.0], Assert.Single(RowsOf(XlsxReader.Open(Output))));
    }

    [Fact]
    public void Create_stops_sending_once_the_engine_ended_the_session_and_Stopped_returns_true()
    {
        var stopped = new List<bool>();

        var result = writer.Create(Output, session =>
        {
            stopped.Add(session.Stopped());
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
            stopped.Add(session.Stopped());
            AddSheetAndRow(session);
            stopped.Add(session.Stopped());
        });

        Assert.Equal([false, true, true], stopped);
        Assert.Equal(["{\"op\":\"create\"}\n", "{\"op\":\"addSheet\"}\n"], spy.Chunks);
        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [OpInvalid("the op has no `name`", "{\"hint\":\"name\",\"op\":\"addSheet\",\"reason\":\"required\"}", "{\"line\":2,\"pointer\":\"\"}")],
            result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [], null, [], new WriteOutputStop(0, null)),
            result.Value);
        Assert.False(File.Exists(Output));
    }

    [Fact]
    public void CreateBytes_returns_the_workbook_as_bytes_in_the_value()
    {
        var result = writer.CreateBytes(AddSheetAndRow);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        var workbook = result.Value!.Workbook!;
        Assert.Equal(
            new WriteOutput(workbook, [new WriteOutputSheet("Sheet1", true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
        Assert.Equal("PK"u8.ToArray(), workbook[..2]);
        Assert.Equal(["a", 1.0], Assert.Single(RowsOf(XlsxReader.OpenBytes(workbook))));
        Assert.Equal(["bytes"], spy.Made);
    }

    [Fact]
    public void Open_opens_the_workbook_at_a_path_and_saves_it_to_the_output_file()
    {
        var result = writer.Open(Table, Output, Nothing, modified: Dec15);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [new WriteOutputSheet("Data", false, null, null, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
        Assert.Equal(["{\"op\":\"open\"}\n{\"op\":\"save\",\"properties\":{\"modified\":\"2026-12-15T00:00:00Z\"}}\n"], spy.Chunks);
        Assert.Equal("PK"u8.ToArray(), File.ReadAllBytes(Output)[..2]);
    }

    [Fact]
    public void OpenBytes_opens_a_workbook_in_memory_and_returns_the_saved_bytes()
    {
        var result = writer.OpenBytes(File.ReadAllBytes(Table), Nothing);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        var workbook = result.Value!.Workbook!;
        Assert.Equal(
            new WriteOutput(workbook, [new WriteOutputSheet("Data", false, null, null, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
        Assert.Equal("PK"u8.ToArray(), workbook[..2]);
        Assert.Equal(["{\"op\":\"open\"}\n{\"op\":\"save\"}\n"], spy.Chunks);
    }

    [Fact]
    public void Open_calls_build_and_fails_with_an_io_error_for_an_input_that_cannot_be_read()
    {
        var called = 0;

        var result = writer.Open("/nowhere/in.xlsx", Output, _ => called++);

        Assert.Equal(1, called);
        Assert.False(result.Success);
        Assert.Equal(
            new Diagnostic("io", "error", "/nowhere/in.xlsx could not be opened: No such file or directory (os error 2)"),
            result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [], null, [], null),
            result.Value);
        Assert.False(File.Exists(Output));
    }

    [Fact]
    public void Stop_names_the_call_whose_op_the_engine_stopped_at_counting_from_0()
    {
        var result = writer.CreateBytes(session =>
        {
            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" });
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet2" });
        });

        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [OpInvalid("the op has no `name`", "{\"hint\":\"name\",\"op\":\"addSheet\",\"reason\":\"required\"}", "{\"line\":3,\"pointer\":\"\"}")],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(1, null)), result.Value);
    }

    [Fact]
    public void Stop_counts_a_call_of_RawOp_that_threw()
    {
        var result = writer.CreateBytes(session =>
        {
            Assert.Throws<ArgumentException>(() => session.RawOp(new JsonObject { ["v"] = double.NaN }));
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
        });

        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(1, null)), result.Value);
    }

    [Fact]
    public void RawOp_throws_ArgumentException_for_a_JsonValue_holding_a_decimal()
    {
        var called = false;

        writer.CreateBytes(session =>
        {
            called = true;
            var error = Assert.Throws<ArgumentException>(() => session.RawOp(new JsonObject { ["v"] = 1.5m }));

            Assert.Equal(
                "the value cannot be written as JSON: a JsonValue holds a System.Decimal; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON; convert a decimal with (double)",
                error.Message);
        });

        Assert.True(called);
    }

    [Fact]
    public void Stop_is_null_when_the_engine_stopped_at_the_create_line()
    {
        var limited = new Writer(new JsonObject { ["maxOpsLineBytes"] = 10 }, Repo.EngineLibrary);

        var result = limited.CreateBytes(AddSheetAndRow);

        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [OpInvalid("the line is longer than the 10 bytes an op may take", "{\"hint\":\"10\",\"op\":\"\",\"reason\":\"too_large\"}", "{\"line\":1}")],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
    }

    [Fact]
    public void Stop_is_null_for_a_fault_the_engine_finds_when_the_session_ends()
    {
        var result = writer.CreateBytes(session =>
        {
            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" });
            session.RawOp(new JsonObject { ["op"] = "merge", ["sheet"] = "Sheet1", ["range"] = "A1:B2" });
            session.RawOp(new JsonObject { ["op"] = "merge", ["sheet"] = "Sheet1", ["range"] = "B2:C3" });
        });

        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [new Diagnostic("op_refused", "error", "the range overlaps the range `A1:B2`, which is merged before it")
            {
                Args = JsonElement.Parse("{\"reason\":\"merge_overlap\",\"op\":\"merge\",\"hint\":\"A1:B2\"}"),
                Location = JsonElement.Parse("{\"line\":4,\"pointer\":\"/range\"}"),
            }],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
    }

    [Fact]
    public void Stop_is_null_when_the_session_is_not_stopped_and_the_workbook_written_fails_verification()
    {
        var stopped = new List<bool>();

        var result = writer.CreateBytes(
            session =>
            {
                session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" });
                session.RawOp(new JsonObject { ["op"] = "cell", ["sheet"] = "Sheet1", ["at"] = "A1", ["formula"] = "SEQUENCE(3)" });
                stopped.Add(session.Stopped());
            },
            targets: ["excel 2016"]);

        Assert.Equal([false], stopped);
        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [
                new Diagnostic(
                    "target_function_unsupported",
                    "error",
                    "a formula calls SEQUENCE; targets lists excel versions that lack it (2016); "
                        + "where it is missing, if it is, the formula evaluates to #NAME?; 1 time(s), the first here")
                {
                    Args = JsonElement.Parse(
                        "{\"name\":\"SEQUENCE\",\"app\":\"excel\",\"unsupported\":\"2016\",\"unverified\":\"\","
                        + "\"requires\":\"\",\"fallback\":\"name_error\",\"count\":1}"),
                    Location = JsonElement.Parse("{\"part\":\"/xl/worksheets/sheet2.xml\",\"place\":\"A1\"}"),
                    DecidedBy = JsonElement.Parse("{\"kind\":\"template\"}"),
                    Fix = JsonElement.Parse(
                        "{\"in\":\"workbook\",\"text\":\"call a function other than SEQUENCE so the workbook works in excel\"}"),
                },
                new Diagnostic(
                    "target_feature_unsupported",
                    "error",
                    "the workbook uses dynamic_array; targets lists excel versions that lack it (2016); "
                        + "where it is missing, if it is, it is a legacy array formula of a fixed size; in 1 part(s), the first here")
                {
                    Args = JsonElement.Parse(
                        "{\"name\":\"dynamic_array\",\"app\":\"excel\",\"unsupported\":\"2016\",\"unverified\":\"\","
                        + "\"requires\":\"\",\"fallback\":\"legacy_array\",\"count\":1}"),
                    Location = JsonElement.Parse("{\"part\":\"/xl/metadata.xml\"}"),
                    DecidedBy = JsonElement.Parse("{\"kind\":\"template\"}"),
                    Fix = JsonElement.Parse(
                        "{\"in\":\"workbook\",\"text\":\"leave dynamic_array out of the workbook so it works in excel\"}"),
                },
            ],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
    }

    [Fact]
    public void The_constructor_throws_PolicyInvalidException_for_a_policy_the_engine_does_not_take()
    {
        var error = Assert.Throws<PolicyInvalidException>(() => new Writer(new JsonObject { ["maxOpsLineBytes"] = 0 }, Repo.EngineLibrary));

        Assert.Equal("the policy is not valid: the policy `maxOpsLineBytes` is out of range; it must be 1 to 1073741824", error.Message);
        Assert.Equal(
            [new Diagnostic("policy_invalid", "error", "the policy `maxOpsLineBytes` is out of range; it must be 1 to 1073741824")
            {
                Args = JsonElement.Parse("{\"key\":\"maxOpsLineBytes\",\"reason\":\"out_of_range\",\"hint\":\"1 to 1073741824\"}"),
            }],
            error.Diagnostics);
    }

    [Fact]
    public void The_session_is_saved_when_build_returns_from_the_middle_of_it()
    {
        var result = writer.Create(Output, session =>
        {
            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" });
            if (!session.Stopped())
            {
                return;
            }

            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Never" });
        });

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [new WriteOutputSheet("Sheet1", true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}", "{\"op\":\"save\"}"], spy.Lines);
        Assert.Equal(["finish", "close"], spy.Events);
        Assert.True(File.Exists(Output));
    }

    [Fact]
    public void An_exception_build_throws_is_rethrown_unchanged_and_nothing_is_saved()
    {
        var thrown = new InvalidOperationException("boom");

        var caught = Assert.Throws<InvalidOperationException>(() => writer.Create(Output, (Action<WriteSession>)(session =>
        {
            AddSheetAndRow(session);
            throw thrown;
        })));

        Assert.Same(thrown, caught);
        Assert.Empty(spy.Chunks);
        Assert.Equal(["close"], spy.Events);
        Assert.False(File.Exists(Output));
    }

    [Fact]
    public void An_async_build_held_as_an_Action_throws_ArgumentException_and_makes_no_handle()
    {
        Action<WriteSession> lambda = async _ => await Task.Yield();
        Action<WriteSession> asyncFirst = lambda + Nothing;
        Action<WriteSession> asyncLast = (Action<WriteSession>)Nothing + lambda;

        foreach (var build in new[] { lambda, AsyncVoid, asyncFirst, asyncLast })
        {
            Action[] calls =
            [
                () => writer.Create(Output, build),
                () => writer.CreateBytes(build),
                () => writer.Open(Table, Output, build),
                () => writer.OpenBytes([], build),
            ];
            foreach (var call in calls)
            {
                var error = Assert.Throws<ArgumentException>(call);
                Assert.Equal("build", error.ParamName);
                Assert.StartsWith("build is an async method or lambda, which Writer does not await: ", error.Message, StringComparison.Ordinal);
            }
        }

        Assert.Empty(spy.Made);
    }

    [Fact]
    public void Each_overload_that_takes_a_Task_build_is_a_compile_error_and_throws_when_called_by_reflection()
    {
        var overloads = typeof(Writer).GetMethods()
            .Where(method => method.GetParameters().Any(p => p.ParameterType == typeof(Func<WriteSession, Task>)))
            .OrderBy(method => method.Name, StringComparer.Ordinal)
            .ToList();
        Func<WriteSession, Task> build = _ => Task.CompletedTask;

        Assert.Equal(["Create", "CreateBytes", "Open", "OpenBytes"], overloads.Select(method => method.Name));
        Assert.All(overloads, method =>
        {
            var obsolete = method.GetCustomAttribute<ObsoleteAttribute>()!;
            Assert.True(obsolete.IsError);
            Assert.Equal(RefusedMessage, obsolete.Message);
            Assert.Equal(EditorBrowsableState.Never, method.GetCustomAttribute<EditorBrowsableAttribute>()!.State);
        });
        Action[] calls =
        [
            () => overloads[0].Invoke(writer, [Output, build, null, null, null, null, null, null, null, null]),
            () => overloads[1].Invoke(writer, [build, null, null, null, null, null, null, null, null]),
            () => overloads[2].Invoke(writer, [Table, Output, build, null, null, null, null, null, null]),
        ];
        var thrown = calls.Select(call => Assert.Throws<TargetInvocationException>(call).InnerException).ToList();
        var openBytes = overloads[3].CreateDelegate<OpenBytesWithTask>(writer);
        thrown.Add(Assert.Throws<ArgumentException>(() => openBytes([], build, null, null, null, null, null, null)));
        Assert.All(thrown, error =>
        {
            var argument = Assert.IsType<ArgumentException>(error);
            Assert.Equal("build", argument.ParamName);
            Assert.StartsWith(RefusedMessage, argument.Message, StringComparison.Ordinal);
        });
        Assert.Empty(spy.Made);
    }

    [Fact]
    public void A_null_build_output_or_input_throws_ArgumentNullException_and_makes_no_handle()
    {
        (string Name, Action Call)[] calls =
        [
            ("build", () => writer.Create(Output, (Action<WriteSession>)null!)),
            ("build", () => writer.CreateBytes((Action<WriteSession>)null!)),
            ("build", () => writer.Open(Table, Output, (Action<WriteSession>)null!)),
            ("build", () => writer.OpenBytes([], (Action<WriteSession>)null!)),
            ("output", () => writer.Create(null!, Nothing)),
            ("output", () => writer.Open(Table, null!, Nothing)),
            ("input", () => writer.Open(null!, Output, Nothing)),
        ];

        Assert.All(calls, call =>
        {
            var error = Assert.Throws<ArgumentNullException>(call.Call);
            Assert.Equal(call.Name, error.ParamName);
            Assert.Equal($"Value cannot be null. (Parameter '{call.Name}')", error.Message);
        });
        Assert.Empty(spy.Made);
    }

    [Fact]
    public void A_date_of_an_unspecified_kind_throws_ArgumentException_before_a_handle_is_made()
    {
        var unspecified = new DateTime(2026, 12, 15, 0, 0, 0, DateTimeKind.Unspecified);
        var built = 0;
        void Build(WriteSession session) => built++;

        (string Name, Action Call)[] calls =
        [
            ("created", () => writer.Create(Output, Build, created: unspecified)),
            ("modified", () => writer.Create(Output, Build, modified: default(WriteDate))),
            ("created", () => writer.CreateBytes(Build, created: default(WriteDate))),
            ("modified", () => writer.CreateBytes(Build, modified: unspecified)),
            ("modified", () => writer.Open(Table, Output, Build, modified: unspecified)),
            ("modified", () => writer.OpenBytes([], Build, modified: unspecified)),
        ];

        Assert.All(calls, call =>
        {
            var error = Assert.Throws<ArgumentException>(call.Call);
            Assert.Equal(call.Name, error.ParamName);
            Assert.StartsWith("the DateTime has DateTimeKind.Unspecified, which names no time zone; ", error.Message, StringComparison.Ordinal);
        });
        Assert.Empty(spy.Made);
        Assert.Equal(0, built);
    }

    [Fact]
    public void The_save_line_holds_each_given_date_in_UTC_to_the_second()
    {
        var offset = new DateTimeOffset(2026, 12, 15, 9, 30, 15, 987, TimeSpan.FromHours(9));
        var utc = new DateTime(2026, 12, 16, 0, 0, 0, DateTimeKind.Utc);
        var local = new DateTime(2026, 12, 17, 10, 2, 3, DateTimeKind.Local);
        // The precondition: the expected UTC time is that of the TZ that DOTNET_TEST in mk/sdk/dotnet.mk sets,
        // Asia/Tokyo (+09:00).
        Assert.Equal(TimeSpan.FromHours(9), TimeZoneInfo.Local.GetUtcOffset(local));

        writer.CreateBytes(Nothing, created: offset, modified: utc);
        writer.CreateBytes(Nothing, modified: local);
        writer.CreateBytes(Nothing);

        Assert.Equal(
            [
                "{\"op\":\"save\",\"properties\":{\"created\":\"2026-12-15T00:30:15Z\",\"modified\":\"2026-12-16T00:00:00Z\"}}",
                "{\"op\":\"save\",\"properties\":{\"modified\":\"2026-12-17T01:02:03Z\"}}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines.Where(line => line.StartsWith("{\"op\":\"save\"", StringComparison.Ordinal)));
    }

    [Theory]
    [InlineData(3, "io", "no thread")]
    [InlineData(2, "panic", "the engine panicked; the call did not complete")]
    public void A_handle_that_cannot_be_made_is_a_failure_with_no_value_and_build_is_not_called(int status, string code, string message)
    {
        var failing = new SpyCall { MakeStatus = status };
        var built = 0;

        var result = WriterWith(failing).Create(Output, _ => built++);

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic(code, "error", message), result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
        Assert.Equal(0, built);
        Assert.Empty(failing.Events);
    }

    [Fact]
    public void A_finish_that_is_not_OK_is_a_failure_with_no_value_and_nothing_is_written()
    {
        var failing = new SpyCall { FinishStatus = 2 };

        var result = WriterWith(failing).Create(Output, Nothing);

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic("panic", "error", "the engine panicked; the call did not complete"), result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
        Assert.Equal(["finish", "close"], failing.Events);
        Assert.False(File.Exists(Output));
    }

    [Fact]
    public void An_invalid_arg_making_the_handle_throws_XlsxGraftException()
    {
        var failing = new SpyCall { MakeStatus = 4 };
        var target = WriterWith(failing);
        var built = 0;
        void Build(WriteSession session) => built++;

        Action[] calls =
        [
            () => target.Create(Output, Build),
            () => target.CreateBytes(Build),
            () => target.Open(Table, Output, Build),
            () => target.OpenBytes([], Build),
        ];

        Assert.All(calls, call => Assert.Equal(
            "the engine refused a call this package built (status 4): a bug of the package",
            Assert.Throws<XlsxGraftException>(call).Message));
        Assert.Equal(0, built);
        Assert.Empty(failing.Events);
    }

    [Fact]
    public void A_session_used_after_build_returned_throws_ObjectDisposedException_whose_message_asks_about_an_async_call_not_awaited()
    {
        var sessions = new List<WriteSession>();

        writer.CreateBytes(sessions.Add);

        Action[] calls =
        [
            () => sessions[0].RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" }),
            () => sessions[0].Stopped(),
        ];
        Assert.All(calls, call =>
        {
            var error = Assert.Throws<ObjectDisposedException>(call);
            Assert.Equal("WriteSession", error.ObjectName);
            Assert.StartsWith(
                "the write session has ended; check whether build called an async function without awaiting it",
                error.Message,
                StringComparison.Ordinal);
        });
    }

    [Fact]
    public void Create_sends_the_default_in_camelCase_and_every_rule_in_the_create_line()
    {
        writer.Create(
            Output,
            Nothing,
            @default: DefaultWithSnakeCaseKeys(),
            targets: ["excel >= 2016"],
            bestEffort: ["excel 2019"],
            allowFunctions: ["SEQUENCE"],
            allowParts: ["macro"],
            failOn: "warn");

        Assert.Equal(CreateLineWithEverything, spy.Lines[0]);
    }

    [Fact]
    public void CreateBytes_sends_the_default_in_camelCase_and_every_rule_in_the_create_line()
    {
        writer.CreateBytes(
            Nothing,
            @default: DefaultWithSnakeCaseKeys(),
            targets: ["excel >= 2016"],
            bestEffort: ["excel 2019"],
            allowFunctions: ["SEQUENCE"],
            allowParts: ["macro"],
            failOn: "warn");

        Assert.Equal(CreateLineWithEverything, spy.Lines[0]);
    }

    [Fact]
    public void Open_sends_every_rule_in_the_open_line()
    {
        writer.Open(
            Table,
            Output,
            Nothing,
            targets: ["excel >= 2016"],
            bestEffort: ["excel 2019"],
            allowFunctions: ["SEQUENCE"],
            allowParts: ["macro"],
            failOn: "warn");

        Assert.Equal(OpenLineWithEveryRule, spy.Lines[0]);
    }

    [Fact]
    public void OpenBytes_sends_every_rule_in_the_open_line()
    {
        writer.OpenBytes(
            File.ReadAllBytes(Table),
            Nothing,
            targets: ["excel >= 2016"],
            bestEffort: ["excel 2019"],
            allowFunctions: ["SEQUENCE"],
            allowParts: ["macro"],
            failOn: "warn");

        Assert.Equal(OpenLineWithEveryRule, spy.Lines[0]);
    }

    [Fact]
    public void RawOp_sends_the_keys_as_given_and_the_text_as_UTF_8()
    {
        writer.CreateBytes(session => session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "売上", ["row_height"] = 1 }));

        Assert.Equal("{\"op\":\"addSheet\",\"name\":\"売上\",\"row_height\":1}", spy.Lines[1]);
    }

    [Fact]
    public void RawOp_of_null_sends_a_null_line_which_the_engine_refuses()
    {
        var result = writer.CreateBytes(session => session.RawOp(null!));

        Assert.Equal("null", spy.Lines[1]);
        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [OpInvalid("the op is not a JSON object", "{\"reason\":\"not_object\",\"op\":\"\",\"hint\":\"\"}", "{\"line\":2,\"pointer\":\"\"}")],
            result.Diagnostics);
        Assert.Equal(
            new WriteOutput(null, [], null, [], new WriteOutputStop(0, null)),
            result.Value);
    }

    [Fact]
    public void RawOp_throws_ArgumentException_for_an_op_that_JSON_cannot_write()
    {
        Assert.All(ObjectsJsonCannotWrite(), op =>
        {
            var error = Assert.Throws<ArgumentException>(() => writer.Create(Output, session => session.RawOp(op)));
            Assert.Null(error.ParamName);
            Assert.StartsWith("the value cannot be written as JSON: ", error.Message, StringComparison.Ordinal);
        });
        Assert.False(File.Exists(Output));
    }

    [Fact]
    public void A_default_that_JSON_cannot_write_throws_ArgumentException_and_makes_no_handle()
    {
        var built = 0;
        void Build(WriteSession session) => built++;

        Assert.All(ObjectsJsonCannotWrite(), value =>
        {
            Action[] calls =
            [
                () => writer.Create(Output, Build, @default: value),
                () => writer.CreateBytes(Build, @default: value),
            ];
            Assert.All(calls, call =>
            {
                var error = Assert.Throws<ArgumentException>(call);
                Assert.Null(error.ParamName);
                Assert.StartsWith("the value cannot be written as JSON: ", error.Message, StringComparison.Ordinal);
            });
        });
        Assert.Empty(spy.Made);
        Assert.Equal(0, built);
    }

    [Fact]
    public void A_default_with_a_JsonValue_holding_a_decimal_throws_ArgumentException_and_makes_no_handle()
    {
        var value = new JsonObject { ["row_height"] = 15.5m };
        var built = 0;
        void Build(WriteSession session) => built++;
        Action[] calls =
        [
            () => writer.Create(Output, Build, @default: value),
            () => writer.CreateBytes(Build, @default: value),
        ];

        Assert.All(calls, call => Assert.Equal(
            "the value cannot be written as JSON: a JsonValue holds a System.Decimal; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON; convert a decimal with (double)",
            Assert.Throws<ArgumentException>(call).Message));
        Assert.Empty(spy.Made);
        Assert.Equal(0, built);
    }

    [Fact]
    public void The_constructor_throws_ArgumentException_for_a_policy_that_JSON_cannot_write()
    {
        JsonObject[] policies =
        [
            new() { ["maxEntries"] = double.NaN },
            new() { ["maxEntries"] = JsonValue.Create(typeof(int)) },
            Nested(1001),
        ];

        Assert.All(policies, policy =>
        {
            var error = Assert.Throws<ArgumentException>(() => new Writer(policy, Repo.EngineLibrary));
            Assert.Equal("policy", error.ParamName);
            Assert.StartsWith("the policy cannot be written as JSON: ", error.Message, StringComparison.Ordinal);
        });
    }

    [Fact]
    public void A_path_that_is_not_Unicode_throws_ArgumentException_and_makes_no_handle()
    {
        (string Name, Action Call)[] calls =
        [
            ("output", () => writer.Create("\uD800.xlsx", Nothing)),
            ("output", () => writer.Open(Table, "\uD800.xlsx", Nothing)),
            ("input", () => writer.Open("\uD800.xlsx", Output, Nothing)),
        ];

        Assert.All(calls, call =>
        {
            var error = Assert.Throws<ArgumentException>(call.Call);
            Assert.Equal(call.Name, error.ParamName);
            Assert.StartsWith("the path is not Unicode (it holds a lone surrogate), which the engine needs", error.Message, StringComparison.Ordinal);
        });
        Assert.Empty(spy.Made);
    }

    [Fact]
    public void The_public_constructor_loads_the_engine_library_and_writes_a_workbook()
    {
        var result = new Writer(library: Repo.EngineLibrary).CreateBytes(AddSheetAndRow);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal("PK"u8.ToArray(), result.Value!.Workbook![..2]);
        Assert.Equal(
            new WriteOutput(result.Value!.Workbook, [new WriteOutputSheet("Sheet1", true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null),
            result.Value);
    }

    [Fact]
    public void The_constructor_throws_LibraryNotFoundException_for_a_library_that_cannot_be_used()
    {
        var missing = Assert.Throws<LibraryNotFoundException>(() => new Writer(null, "/elsewhere.so", _ => null));
        // libc.so.6 loads and exports none of the engine's functions.
        var lacking = Assert.Throws<LibraryNotFoundException>(() => new Writer(null, "libc.so.6", _ => null));

        Assert.StartsWith("/elsewhere.so could not be loaded (", missing.Message, StringComparison.Ordinal);
        Assert.StartsWith("libc.so.6 exports no `xlsx_graft_", lacking.Message, StringComparison.Ordinal);
    }

    private static Writer WriterWith(WriteCall call) =>
        new(null, new VerifyCall(Library.Open(Repo.EngineLibrary, _ => null)), call);

    // east_asia.font_name and others are not keys of the engine's; the tests
    // compare only the line sent.
    private static JsonObject DefaultWithSnakeCaseKeys() => new()
    {
        ["row_height"] = 20,
        ["font"] = new JsonObject { ["name"] = "游ゴシック", ["east_asia"] = new JsonObject { ["font_name"] = "游明朝" } },
    };

    // Objects holding a value JSON cannot write (NaN, an infinity, a lone
    // surrogate, a JsonValue holding a Type, the same key twice in a parsed
    // object), and an object nested 1001 deep.
    private static JsonObject[] ObjectsJsonCannotWrite() =>
    [
        new() { ["v"] = double.NaN },
        new() { ["v"] = double.PositiveInfinity },
        new() { ["v"] = "\uD800" },
        new() { ["v"] = JsonValue.Create(typeof(int)) },
        new() { ["v"] = JsonNode.Parse("{\"a\":1,\"a\":2}") },
        Nested(1001),
    ];

    // `depth` objects, each but the innermost holding the next.
    private static JsonObject Nested(int depth)
    {
        var value = new JsonObject();
        for (var level = 1; level < depth; level++)
        {
            value = new JsonObject { ["v"] = value };
        }

        return value;
    }

    private static void Nothing(WriteSession session)
    {
    }

    private static async void AsyncVoid(WriteSession session) => await Task.Yield();

    private static void AddSheetAndRow(WriteSession session)
    {
        session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "Sheet1" });
        session.RawOp(new JsonObject
        {
            ["op"] = "rows",
            ["sheet"] = "Sheet1",
            ["rows"] = new JsonArray(new JsonObject { ["cells"] = new JsonArray("a", 1) }),
        });
    }

    private static List<IReadOnlyList<object?>> RowsOf(Book book)
    {
        using (book)
        {
            return [.. book.Sheet("Sheet1").Rows().Select(row => row.Values)];
        }
    }

    private static Diagnostic OpInvalid(string message, string args, string location) =>
        new("op_invalid", "error", message) { Args = JsonElement.Parse(args), Location = JsonElement.Parse(location) };
}
