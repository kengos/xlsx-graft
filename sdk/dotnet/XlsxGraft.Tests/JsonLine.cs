// What the tests of the writers of cells and rows share: the text a
// Utf8JsonWriter made with OpJson.Options writes.

using System.Buffers;
using System.Text;
using System.Text.Json;

namespace XlsxGraft.Tests;

internal static class JsonLine
{
    internal static string Of(Action<Utf8JsonWriter> write)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, OpJson.Options))
        {
            write(writer);
        }

        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }
}
