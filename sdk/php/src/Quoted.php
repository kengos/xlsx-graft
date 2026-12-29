<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * How a message quotes text this package did not write: on one line, without
 * control characters, and no longer than {@see self::LIMIT}.
 *
 * @internal
 */
final class Quoted
{
    /** How much of a text a message quotes, in characters. */
    private const LIMIT = 200;

    /** `$text` on one line and cut, for a message that quotes it as it is. */
    public static function of(string $text): string
    {
        return self::cut(self::oneLine($text));
    }

    /**
     * `$text` with each run of the characters of the general category C
     * (control, format, private-use and those the PCRE library has no character
     * for) and of line and paragraph separators as one space. Text that is not
     * UTF-8 keeps its printable ASCII alone.
     */
    public static function oneLine(string $text): string
    {
        return preg_replace('/[\p{C}\p{Zl}\p{Zp}]+/u', ' ', $text) ?? (string) preg_replace('/[^\x20-\x7e]+/', ' ', $text);
    }

    /**
     * The start of `$line` and `...` when it is longer than the limit, a
     * shorter one as it is. The cut is never through a character; a line that
     * is not UTF-8, which {@see self::oneLine()} never returns, is cut in bytes.
     */
    public static function cut(string $line): string
    {
        return match (preg_match('/^.{'.self::LIMIT.'}(?=.)/su', $line, $head)) {
            1 => $head[0].'...',
            0 => $line,
            default => strlen($line) > self::LIMIT ? substr($line, 0, self::LIMIT).'...' : $line,
        };
    }
}
