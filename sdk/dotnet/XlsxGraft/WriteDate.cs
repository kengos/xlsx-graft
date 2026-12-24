// A date a write session saves in a workbook (the created and modified
// dates): an instant, given as a DateTime or a DateTimeOffset. A DateTime that
// does not say which time zone it is in makes the Writer method given it throw
// ArgumentException before it makes a handle; the conversion to WriteDate never
// throws.

using System.Globalization;

namespace XlsxGraft;

/// <summary>
/// A workbook's created or modified date: a <see cref="DateTime"/> of
/// <see cref="DateTimeKind.Utc"/> or <see cref="DateTimeKind.Local"/>, or a
/// <see cref="DateTimeOffset"/>, each converting implicitly. It is saved in
/// UTC to the second (anything finer is cut off).
/// </summary>
/// <remarks>
/// A <see cref="DateTime"/> of <see cref="DateTimeKind.Unspecified"/>, and
/// <see langword="default"/>, convert too, and the <see cref="Writer"/> method
/// given one throws <see cref="ArgumentException"/>.
/// </remarks>
public readonly struct WriteDate : IEquatable<WriteDate>
{
    // The value of a date made from a DateTime; default for one made from a
    // DateTimeOffset.
    private readonly DateTime dateTime;
    private readonly DateTimeOffset? offset;

    private WriteDate(DateTime dateTime, DateTimeOffset? offset)
    {
        this.dateTime = dateTime;
        this.offset = offset;
    }

    /// <summary>The date of <paramref name="value"/>.</summary>
    /// <param name="value">A <see cref="DateTime"/> of <see cref="DateTimeKind.Utc"/> or <see cref="DateTimeKind.Local"/>.</param>
    public static implicit operator WriteDate(DateTime value) => FromDateTime(value);

    /// <summary>The date of <paramref name="value"/>.</summary>
    /// <param name="value">The instant.</param>
    public static implicit operator WriteDate(DateTimeOffset value) => FromDateTimeOffset(value);

    /// <summary>Whether the two dates are equal, as <see cref="Equals(WriteDate)"/> says.</summary>
    /// <param name="left">A date.</param>
    /// <param name="right">A date.</param>
    /// <returns>Whether they are equal.</returns>
    public static bool operator ==(WriteDate left, WriteDate right) => left.Equals(right);

    /// <summary>Whether the two dates are not equal.</summary>
    /// <param name="left">A date.</param>
    /// <param name="right">A date.</param>
    /// <returns>Whether they are not equal.</returns>
    public static bool operator !=(WriteDate left, WriteDate right) => !left.Equals(right);

    /// <summary>The date of <paramref name="value"/>.</summary>
    /// <param name="value">A <see cref="DateTime"/> of <see cref="DateTimeKind.Utc"/> or <see cref="DateTimeKind.Local"/>.</param>
    /// <returns>The date.</returns>
    public static WriteDate FromDateTime(DateTime value) => new(value, null);

    /// <summary>The date of <paramref name="value"/>.</summary>
    /// <param name="value">The instant.</param>
    /// <returns>The date.</returns>
    public static WriteDate FromDateTimeOffset(DateTimeOffset value) => new(default, value);

    /// <summary>
    /// Whether both were made from a <see cref="DateTime"/> of the same kind
    /// and ticks, or both from a <see cref="DateTimeOffset"/> of the same
    /// instant.
    /// </summary>
    /// <param name="other">The other date.</param>
    /// <returns>Whether they are equal.</returns>
    public bool Equals(WriteDate other) =>
        dateTime == other.dateTime && dateTime.Kind == other.dateTime.Kind && offset == other.offset;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is WriteDate other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => HashCode.Combine(dateTime, dateTime.Kind, offset);

    /// <summary>The date as the engine takes it, <c>YYYY-MM-DDThh:mm:ssZ</c>.</summary>
    /// <param name="name">The name of the caller's parameter, for the exception.</param>
    /// <exception cref="ArgumentException">The date is a <see cref="DateTime"/> of <see cref="DateTimeKind.Unspecified"/>.</exception>
    internal string Utc(string name)
    {
        if (offset is null && dateTime.Kind == DateTimeKind.Unspecified)
        {
            throw new ArgumentException(
                "the DateTime has DateTimeKind.Unspecified, which names no time zone; "
                + "give DateTime.SpecifyKind(value, DateTimeKind.Utc) or a DateTimeOffset. "
                + "A cell's DateTime is a wall-clock time, but created and modified are each one instant",
                name);
        }

        var utc = offset?.UtcDateTime ?? dateTime.ToUniversalTime();
        return utc.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", CultureInfo.InvariantCulture);
    }
}
