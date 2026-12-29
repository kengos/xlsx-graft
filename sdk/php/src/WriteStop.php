<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Which call of `build` the diagnostics of a write result say the engine
 * stopped the session at (docs/sdk.md § Writing in an SDK).
 *
 * @internal
 */
final class WriteStop
{
    /**
     * The stop at the call that wrote the line of the first diagnostic whose
     * severity is `error`.
     *
     * @param list<Diagnostic> $diagnostics the `diagnostics` of the result
     * @param callable(int): ?LineOrigin $originAt as {@see WriteHandle::originAt()}
     */
    public static function of(array $diagnostics, callable $originAt): ?WriteOutputStop
    {
        foreach ($diagnostics as $diagnostic) {
            if ($diagnostic->severity === 'error') {
                $line = $diagnostic->location['line'] ?? null;
                $call = is_int($line) ? $originAt($line)?->call : null;

                return $call === null ? null : new WriteOutputStop($call, null);
            }
        }

        return null;
    }
}
