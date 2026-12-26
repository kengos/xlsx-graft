<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes a key in camelCase, the form of the keys in the JSON the CLI reads.
 *
 * @internal
 */
final class CamelCase
{
    /**
     * `$key` with each `_` that a lower-case letter or a digit follows removed
     * and that letter made upper case (`max_entries` as `maxEntries`); a key
     * already in camelCase stays as it is.
     */
    public static function key(string $key): string
    {
        return preg_replace_callback('/_([a-z\d])/', static fn(array $m): string => strtoupper($m[1]), $key) ?? $key;
    }
}
