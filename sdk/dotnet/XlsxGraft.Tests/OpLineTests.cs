using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class OpLineTests
{
    private const string Surrogate = "a string holds a lone surrogate, which UTF-8 cannot encode";

    [Fact]
    public void Required_writes_the_value_and_null_as_null()
    {
        var written = Written(writer =>
        {
            OpLine.Required(writer, "s", "a");
            OpLine.Required(writer, "ns", (string?)null);
            OpLine.Required(writer, "i", 2);
            OpLine.Required(writer, "d", 1.5, "a width");
            OpLine.Required(writer, "nd", null, "a width");
        });

        Assert.Equal("{\"s\":\"a\",\"ns\":null,\"i\":2,\"d\":1.5,\"nd\":null}", written);
    }

    [Fact]
    public void Optional_writes_a_value_and_leaves_out_null()
    {
        var written = Written(writer =>
        {
            OpLine.Optional(writer, "s", "a");
            OpLine.Optional(writer, "ns", (string?)null);
            OpLine.Optional(writer, "i", (int?)2);
            OpLine.Optional(writer, "ni", (int?)null);
            OpLine.Optional(writer, "b", (bool?)false);
            OpLine.Optional(writer, "nb", (bool?)null);
            OpLine.Optional(writer, "o", new JsonObject { ["a_b"] = new JsonObject { ["c_d"] = 1 } });
            OpLine.Optional(writer, "no", (JsonObject?)null);
        });

        Assert.Equal("{\"s\":\"a\",\"i\":2,\"b\":false,\"o\":{\"aB\":{\"cD\":1}}}", written);
    }

    [Fact]
    public void Required_and_Optional_throw_ArgumentException_for_a_value_JSON_cannot_write()
    {
        Assert.Equal(
            "a width is NaN or an infinity, which JSON cannot write",
            Assert.Throws<ArgumentException>(() => Written(writer => OpLine.Required(writer, "d", double.NaN, "a width"))).Message);
        Assert.Equal(Surrogate, Assert.Throws<ArgumentException>(() => Written(writer => OpLine.Required(writer, "s", "\uD800"))).Message);
        Assert.Equal(Surrogate, Assert.Throws<ArgumentException>(() => Written(writer => OpLine.Optional(writer, "s", "\uD800"))).Message);
    }

    [Fact]
    public void Send_takes_the_call_number_before_the_members_are_written()
    {
        var call = new SpyCall();
        using var handle = new WriteHandle(call, "{\"op\":\"create\"}"u8.ToArray());
        Assert.Equal(StatusDiagnostic.Ok, handle.Start(How.Bytes, [], [], "null"u8.ToArray()));

        Assert.Throws<InvalidOperationException>(() => OpLine.Send(handle, "a", _ => throw new InvalidOperationException()));
        OpLine.Send(handle, "addSheet", writer => OpLine.Required(writer, "name", "S"));
        Assert.False(handle.Stopped());
        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}"], call.Lines);
        Assert.Equal(2, handle.NextNumber());
    }

    private static string Written(Action<Utf8JsonWriter> members) => JsonLine.Of(writer =>
    {
        writer.WriteStartObject();
        members(writer);
        writer.WriteEndObject();
    });
}
