// Rows (or columns) that record how a write session read them.

using System.Collections;

namespace XlsxGraft.Tests;

/// <summary>A sequence that counts the calls of <c>GetEnumerator</c>, <c>MoveNext</c> and <c>Dispose</c> made on it.</summary>
internal sealed class Counted<T>(IEnumerable<T> source) : IEnumerable<T>
{
    internal int Enumerations { get; private set; }

    /// <summary>The calls of <c>MoveNext</c>, the last one that returns false included.</summary>
    internal int Moves { get; private set; }

    internal int Disposals { get; private set; }

    public IEnumerator<T> GetEnumerator()
    {
        Enumerations++;
        return new Enumerator(this, source.GetEnumerator());
    }

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

    private sealed class Enumerator(Counted<T> counted, IEnumerator<T> inner) : IEnumerator<T>
    {
        public T Current => inner.Current;

        object? IEnumerator.Current => Current;

        public bool MoveNext()
        {
            counted.Moves++;
            return inner.MoveNext();
        }

        public void Reset() => throw new NotSupportedException();

        public void Dispose()
        {
            counted.Disposals++;
            inner.Dispose();
        }
    }
}
