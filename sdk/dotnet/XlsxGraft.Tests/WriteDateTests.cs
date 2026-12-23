namespace XlsxGraft.Tests;

public sealed class WriteDateTests
{
    private static readonly DateTime Utc = new(2026, 12, 15, 23, 59, 59, 999, DateTimeKind.Utc);

    [Fact]
    public void Utc_writes_the_instant_in_UTC_with_the_fraction_of_a_second_cut_off()
    {
        WriteDate fromDateTime = Utc;
        WriteDate fromOffset = new DateTimeOffset(2027, 1, 1, 8, 0, 0, TimeSpan.FromHours(9));

        Assert.Equal("2026-12-15T23:59:59Z", fromDateTime.Utc("created"));
        Assert.Equal("2026-12-31T23:00:00Z", fromOffset.Utc("created"));
    }

    [Fact]
    public void Utc_converts_a_DateTime_of_Kind_Local_to_UTC()
    {
        var local = new DateTime(2026, 12, 17, 10, 2, 3, DateTimeKind.Local);
        // The precondition: the expected UTC time is that of the TZ that DOTNET_TEST in mk/sdk/dotnet.mk sets,
        // Asia/Tokyo (+09:00).
        Assert.Equal(TimeSpan.FromHours(9), TimeZoneInfo.Local.GetUtcOffset(local));

        Assert.Equal("2026-12-17T01:02:03Z", WriteDate.FromDateTime(local).Utc("created"));
    }

    [Fact]
    public void Utc_throws_ArgumentException_that_says_how_to_give_a_DateTime_of_an_unspecified_kind()
    {
        var unspecified = WriteDate.FromDateTime(new DateTime(2026, 12, 15));

        var error = Assert.Throws<ArgumentException>(() => unspecified.Utc("modified"));

        Assert.Equal("modified", error.ParamName);
        Assert.Equal(
            "the DateTime has DateTimeKind.Unspecified, which names no time zone; "
                + "give DateTime.SpecifyKind(value, DateTimeKind.Utc) or a DateTimeOffset. "
                + "A cell's DateTime is a wall-clock time, but created and modified are each one instant"
                + " (Parameter 'modified')",
            error.Message);
    }

    [Fact]
    public void A_date_equals_one_made_from_the_same_value_of_the_same_type_and_not_of_the_other_type()
    {
        WriteDate one = Utc;
        var same = WriteDate.FromDateTime(Utc);
        var offset = WriteDate.FromDateTimeOffset(new DateTimeOffset(Utc));

        Assert.True(one == same);
        Assert.False(one != same);
        Assert.True(one.Equals((object)same));
        Assert.Equal(one.GetHashCode(), same.GetHashCode());
        Assert.False(one == offset);
        Assert.True(offset == WriteDate.FromDateTimeOffset(new DateTimeOffset(Utc)));
        Assert.False(one.Equals((object)Utc));
        Assert.False(one.Equals(null));
    }

    [Fact]
    public void Dates_from_DateTimeOffsets_of_the_same_instant_are_equal_whatever_their_offsets()
    {
        WriteDate tokyo = new DateTimeOffset(2026, 12, 16, 9, 0, 0, TimeSpan.FromHours(9));
        WriteDate utc = new DateTimeOffset(2026, 12, 16, 0, 0, 0, TimeSpan.Zero);

        Assert.True(tokyo == utc);
        Assert.Equal(utc.GetHashCode(), tokyo.GetHashCode());
    }

    [Fact]
    public void A_DateTime_of_another_kind_or_another_instant_is_not_equal()
    {
        WriteDate one = Utc;
        WriteDate unspecified = DateTime.SpecifyKind(Utc, DateTimeKind.Unspecified);
        WriteDate later = Utc.AddSeconds(1);

        Assert.True(one != unspecified);
        Assert.True(one != later);
    }
}
