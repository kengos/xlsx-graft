// Checks the build function of a write session before the session starts.
// Writer calls build and saves the workbook when build returns; an async build
// returns at its first await, possibly before it has written all of its ops.

using System.Diagnostics.CodeAnalysis;
using System.Runtime.CompilerServices;

namespace XlsxGraft;

internal static class WriteBuild
{
    /// <summary>
    /// Throws <see cref="ArgumentNullException"/> for a null
    /// <paramref name="build"/>, and <see cref="ArgumentException"/> when an
    /// element of its invocation list is an async method or lambda. An async
    /// method called from inside a synchronous one is not detected.
    /// </summary>
    /// <param name="build">The caller's build function.</param>
    /// <exception cref="ArgumentNullException"><paramref name="build"/> is <see langword="null"/>.</exception>
    /// <exception cref="ArgumentException">An element of <paramref name="build"/>'s invocation list is an async method or lambda.</exception>
    internal static void Check([NotNull] Action<WriteSession>? build)
    {
        ArgumentNullException.ThrowIfNull(build);

        // Checks every delegate in the invocation list of build, since
        // build.Method names only the last delegate of a multicast delegate.
        if (build.GetInvocationList().Any(one => one.Method.IsDefined(typeof(AsyncStateMachineAttribute), inherit: false)))
        {
            throw new ArgumentException(
                "build is an async method or lambda, which Writer does not await: do the awaiting before the session and pass a synchronous Action<WriteSession>",
                nameof(build));
        }
    }
}
