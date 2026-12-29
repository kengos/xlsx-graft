<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Which call of `build`, and which element of the rows given to it, the
 * diagnostics of a write result say the engine stopped the session at
 * (docs/sdk.md § Writing in an SDK).
 *
 * @internal
 */
final class WriteStop
{
    /** A pointer at a row of an op or under it; the group is the number of the row. */
    private const ROWS_POINTER = '~^/rows/([0-9]+)(?:/.*)?$~Ds';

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
                $origin = is_int($line) ? $originAt($line) : null;

                return $origin?->call === null ? null : new WriteOutputStop($origin->call, self::item($diagnostic->location['pointer'] ?? null, $origin->firstItem));
            }
        }

        return null;
    }

    /**
     * The element of the rows of the call that `$pointer` is at or under, in a
     * line whose first row is the element `$firstItem`. Null for a line of no
     * row method and for a pointer that is not at a row or under one.
     */
    private static function item(mixed $pointer, ?int $firstItem): ?int
    {
        if ($firstItem === null || !is_string($pointer) || preg_match(self::ROWS_POINTER, $pointer, $found) !== 1) {
            return null;
        }
        // A sum past PHP_INT_MAX is a float, and no element has such a number.
        $item = $firstItem + $found[1];

        return is_int($item) ? $item : null;
    }
}
