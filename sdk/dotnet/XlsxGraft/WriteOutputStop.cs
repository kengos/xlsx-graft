namespace XlsxGraft;

/// <summary>Where the engine stopped a write session: <see cref="WriteOutput.Stop"/>.</summary>
/// <remarks>
/// The package adds a <see cref="WriteOutputStop"/> to the value of the result, not to the diagnostics,
/// because the <c>line</c> in the <see cref="Diagnostic.Location"/> of a
/// diagnostic is the line of the NDJSON the package sent, not a call of
/// <c>build</c>.
/// </remarks>
/// <param name="Call">
/// Which call of the op methods of <c>build</c>'s <see cref="WriteSession"/>
/// wrote the op the session stopped at, counted from 0
/// (<see cref="WriteSession.RawOp"/> included, and a call that threw too).
/// </param>
/// <param name="Item">
/// Which element of the rows given to a row method the engine stopped the
/// session at. It is always <see langword="null"/>: no method of
/// <see cref="WriteSession"/> takes rows yet.
/// </param>
public sealed record WriteOutputStop(int Call, int? Item);
