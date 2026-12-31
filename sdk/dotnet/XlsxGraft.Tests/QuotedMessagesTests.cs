using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

/// <summary>
/// What the framework says in the message of an exception of the package: on
/// one line, without control characters, and cut at 200 characters. The
/// package's own words stay as they are.
/// </summary>
public sealed class QuotedMessagesTests
{
    private const string Unwritable = "the value cannot be written as JSON: ";

    // What the framework says of a key given twice in a parsed object, around
    // the key: 55 characters before it and 18 after it.
    private const string Before = "An item with the same key has already been added. Key: ";
    private const string After = " (Parameter 'key')";

    // The first 200 characters of what the framework says of NaN.
    private const string NaN = ".NET number values such as positive and negative infinity cannot be written as valid JSON. To make it work when using 'JsonSerializer', consider specifying 'JsonNumberHandling.AllowNamedFloatingPointL";

    private readonly Writer writer = Writers.With(new SpyCall());

    public static TheoryData<string, string> Keys => new()
    {
        { "a\nb", Before + "a b" + After },
        { "a\u001b[31m\u202Eb\u2028c", Before + "a [31m b c" + After },
        { " a  b ", Before + " a  b " + After },
        { new string('x', 127), Before + new string('x', 127) + After },
        { new string('x', 128), Before + new string('x', 128) + After[..^1] + "..." },
        { new string('表', 300), Before + new string('表', 145) + "..." },
        { new string('x', 144) + "😀y", Before + new string('x', 144) + "😀..." },
    };

    [Theory]
    [MemberData(nameof(Keys))]
    public void A_key_given_twice_is_on_one_line_and_cut(string key, string said)
    {
        InSession(session =>
        {
            Refused(Unwritable + said, () => session.RawOp(Twice(key)));
            Refused(Unwritable + said, () => session.Cell("S", "A1", new JsonObject { ["formula"] = Twice(key) }));
            // Cell reads the keys of the object itself before it writes them.
            Refused(Unwritable + said, () => session.Cell("S", "A1", Twice(key)));
        });
    }

    [Fact]
    public void The_exception_of_the_framework_is_kept_with_its_whole_message()
    {
        var key = new string('x', 300);

        InSession(session =>
        {
            Action[] calls = [() => session.RawOp(Twice(key)), () => session.Cell("S", "A1", Twice(key))];

            Assert.All(calls, call => Assert.Equal(
                Before + key + After,
                Assert.Throws<ArgumentException>(call).InnerException?.Message));
        });
    }

    [Fact]
    public void A_parsed_key_with_a_lone_surrogate_is_refused_the_same_way_by_each_method()
    {
        InSession(session =>
        {
            Action[] calls =
            [
                () => session.RawOp(JsonNode.Parse("{\"a\\ud800\":1}")!.AsObject()),
                () => session.Cell("S", "A1", JsonNode.Parse("{\"a\\ud800\":1}")),
            ];

            Assert.All(calls, call =>
            {
                var error = Assert.Throws<ArgumentException>(call);
                Assert.IsType<InvalidOperationException>(error.InnerException);
                Assert.Equal(Unwritable + error.InnerException.Message, error.Message);
            });
        });
    }

    [Fact]
    public void A_message_of_the_package_is_not_cut()
    {
        var held = JsonValue.Create(new Dictionary<string, Dictionary<string, List<int>>>())!;
        var message = Unwritable + $"a JsonValue holds a {typeof(Dictionary<string, Dictionary<string, List<int>>>)}; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON";

        Assert.True(message.Length > Unwritable.Length + 200);
        InSession(session => Refused(message, () => session.RawOp(new JsonObject { ["v"] = held })));
    }

    [Fact]
    public void The_message_for_a_policy_that_cannot_be_written_is_cut_before_the_parameter()
    {
        var error = Assert.Throws<ArgumentException>(() => new Verifier(new JsonObject { ["v"] = double.NaN }));

        Assert.Equal("the policy cannot be written as JSON: " + NaN + "... (Parameter 'policy')", error.Message);
        Assert.Equal("policy", error.ParamName);
        Assert.Contains("jsonnumberhandling", error.InnerException?.Message, StringComparison.Ordinal);
    }

    private static void Refused(string message, Action call) =>
        Assert.Equal(message, Assert.Throws<ArgumentException>(call).Message);

    // A parsed object that has the key twice, which the framework finds when the
    // object is first read.
    private static JsonObject Twice(string key)
    {
        var name = JsonEncodedText.Encode(key);
        return JsonNode.Parse($"{{\"{name}\":1,\"{name}\":2}}")!.AsObject();
    }

    private void InSession(Action<WriteSession> calls) =>
        writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            calls(session);
        });
}
