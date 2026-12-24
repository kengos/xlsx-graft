namespace XlsxGraft.Tests;

public sealed class PolicyJsonTests
{
    [Theory]
    [InlineData("null", null)]
    [InlineData("{}", null)]
    [InlineData("""{"maxEntries":1}""", null)]
    [InlineData("""{"maxOpsLineBytes":null}""", null)]
    [InlineData("""{"maxOpsLineBytes":0}""", 0L)]
    [InlineData("""{"maxOpsLineBytes":1000}""", 1000L)]
    [InlineData("""{"maxOpsLineBytes":1073741824}""", 1_073_741_824L)]
    public void MaxOpsLineBytes_reads_the_number_of_the_key_of_the_policy(string json, long? expected)
    {
        Assert.Equal(expected, PolicyJson.MaxOpsLineBytes(json));
    }
}
