namespace XlsxGraft.Tests;

public sealed class WriteBuildTests
{
    [Fact]
    public void Check_accepts_a_synchronous_build_and_a_multicast_of_synchronous_ones()
    {
        Action<WriteSession> build = _ => { };

        Assert.Null(Record.Exception(() => WriteBuild.Check(build)));
        Assert.Null(Record.Exception(() => WriteBuild.Check(build + build)));
    }

    [Fact]
    public void Check_throws_ArgumentNullException_for_a_null_build()
    {
        Assert.Equal("build", Assert.Throws<ArgumentNullException>(() => WriteBuild.Check(null)).ParamName);
    }

    [Fact]
    public void Check_throws_ArgumentException_for_an_async_build()
    {
        Action<WriteSession> build = async _ => await Task.Yield();

        var error = Assert.Throws<ArgumentException>(() => WriteBuild.Check(build));

        Assert.Equal("build", error.ParamName);
        Assert.Equal(
            "build is an async method or lambda, which Writer does not await: "
                + "do the awaiting before the session and pass a synchronous Action<WriteSession> (Parameter 'build')",
            error.Message);
    }
}
