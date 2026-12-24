// Builds tagged cells: the JsonObject a caller gives as a cell's value to say
// its type, its style or its formula. The functions convert nothing but the
// TimeSpan of Duration. Value and the result of Formula refuse a type outside
// null, string, bool, the integers, double, float and JsonNode. No function
// checks the text or the number under a tag: OpJson refuses NaN, an infinity
// and a lone surrogate when the cell is written, and the engine checks the rest.

using System.Diagnostics.CodeAnalysis;
using System.Text.Json.Nodes;

namespace XlsxGraft;

/// <summary>
/// Tagged cells: a cell value that says its type, such as
/// <c>{"date":"2026-12-15","style":"Day"}</c>. Each function returns a new
/// <see cref="JsonObject"/>.
/// </summary>
/// <remarks>
/// <para>A date with a style can be written in three ways:</para>
/// <list type="bullet">
/// <item><description>give a <see cref="DateOnly"/> to the op method and name the style in its <c>style</c> argument;</description></item>
/// <item><description><c>Cell.Date(date.ToString("O", CultureInfo.InvariantCulture), style: "Day")</c>;</description></item>
/// <item><description>give the column <c>{"type":"date","style":"Day"}</c> in the <c>columns</c> of a row method.</description></item>
/// </list>
/// </remarks>
public static class Cell
{
    /// <summary>A string.</summary>
    /// <param name="value">The text.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    [SuppressMessage("Naming", "CA1720:Identifiers should not contain type names", Justification = "Named as the cell tag string, as Cell.string in the Ruby and Python SDKs")]
    public static JsonObject String(string value, string? style = null) => Tagged("string", JsonValue.Create(value), style);

    /// <summary>A number.</summary>
    /// <param name="value">The number.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Number(double value, string? style = null) => Tagged("number", JsonValue.Create(value), style);

    /// <summary>A boolean.</summary>
    /// <param name="value">The boolean.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Bool(bool value, string? style = null) => Tagged("bool", JsonValue.Create(value), style);

    /// <summary>A date.</summary>
    /// <param name="value">The date as <c>YYYY-MM-DD</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Date(string value, string? style = null) => Tagged("date", JsonValue.Create(value), style);

    /// <summary>A time of day.</summary>
    /// <param name="value">The time as <c>hh:mm:ss.sss</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Time(string value, string? style = null) => Tagged("time", JsonValue.Create(value), style);

    /// <summary>A date and time.</summary>
    /// <param name="value">The date and time as <c>YYYY-MM-DDThh:mm:ss.sss</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject DateTime(string value, string? style = null) => Tagged("datetime", JsonValue.Create(value), style);

    /// <summary>An elapsed time.</summary>
    /// <param name="value">The elapsed time as <c>h:mm:ss.sss</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Duration(string value, string? style = null) => Tagged("duration", JsonValue.Create(value), style);

    /// <summary>An elapsed time.</summary>
    /// <param name="value">The elapsed time, truncated toward zero to milliseconds.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Duration(TimeSpan value, string? style = null) => Tagged("duration", JsonValue.Create(CellJson.DurationText(value)), style);

    /// <summary>An error value.</summary>
    /// <param name="value">The error as the workbook writes it, such as <c>#N/A</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    public static JsonObject Error(string value, string? style = null) => Tagged("error", JsonValue.Create(value), style);

    /// <summary>A value read by the type of its column.</summary>
    /// <param name="value">
    /// Null, a string, a bool, an integer from sbyte to ulong, a double, a
    /// float or a <see cref="JsonNode"/>, of which a copy is held. Whether each
    /// <see cref="JsonValue"/> inside a node holds a JSON value is checked when
    /// the op method writes the cell (<see cref="ArgumentException"/>). The
    /// engine refuses a <see cref="JsonArray"/> or a <see cref="JsonObject"/>
    /// as the value (<c>wrong_type</c>).
    /// </param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    /// <exception cref="ArgumentException">The value is of another type.</exception>
    public static JsonObject Value(object? value, string? style = null) =>
        Tagged("value", Node(value, "Cell.Value takes", "; give the value to the op method, or use Cell.Date and the like"), style);

    /// <summary>A formula.</summary>
    /// <param name="text">The formula.</param>
    /// <param name="result">
    /// The formula's result, of a type <see cref="Value"/> takes;
    /// <see langword="null"/> writes no <c>result</c> key. Whether each
    /// <see cref="JsonValue"/> inside a node holds a JSON value is checked when
    /// the op method writes the cell (<see cref="ArgumentException"/>). The
    /// engine refuses a <see cref="JsonArray"/> or a <see cref="JsonObject"/>
    /// as the result (<c>wrong_type</c>).
    /// </param>
    /// <param name="array">The range of an array formula; <see langword="null"/> writes no <c>array</c> key.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <returns>A new tagged cell.</returns>
    /// <exception cref="ArgumentException">The result is of a type <see cref="Value"/> does not take.</exception>
    public static JsonObject Formula(string text, object? result = null, string? array = null, string? style = null)
    {
        var cell = new JsonObject { ["formula"] = text };
        if (result is not null)
        {
            // The message for the result has no hint to use Cell.Date: the engine
            // does not take a tagged cell as the result of a formula.
            cell["result"] = Node(result, "the result of Cell.Formula is", "");
        }

        if (array is not null)
        {
            cell["array"] = array;
        }

        return Styled(cell, style);
    }

    private static JsonObject Tagged(string tag, JsonNode? value, string? style) => Styled(new JsonObject { [tag] = value }, style);

    private static JsonObject Styled(JsonObject cell, string? style)
    {
        if (style is not null)
        {
            cell["style"] = style;
        }

        return cell;
    }

    // subject and hint are the start and the end of the message for a value of another type.
    private static JsonNode? Node(object? value, string subject, string hint) => value switch
    {
        null => null,
        string text => JsonValue.Create(text),
        bool flag => JsonValue.Create(flag),
        sbyte number => JsonValue.Create(number),
        byte number => JsonValue.Create(number),
        short number => JsonValue.Create(number),
        ushort number => JsonValue.Create(number),
        int number => JsonValue.Create(number),
        uint number => JsonValue.Create(number),
        long number => JsonValue.Create(number),
        ulong number => JsonValue.Create(number),
        double number => JsonValue.Create(number),
        float number => JsonValue.Create(number),
        JsonNode node => node.DeepClone(),
        _ => throw new ArgumentException($"{subject} null, a string, a bool, an integer from sbyte to ulong, a double, a float or a JsonNode, not {value.GetType()}{hint}"),
    };
}
