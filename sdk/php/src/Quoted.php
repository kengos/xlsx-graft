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
     * `$text` with each run of control and format characters and of line and
     * paragraph separators as one space. Text that is not UTF-8 keeps its
     * printable ASCII alone.
     */
    public static function oneLine(string $text): string
    {
        return preg_replace('/[\p{C}\p{Zl}\p{Zp}]+/u', ' ', $text) ?? (string) preg_replace('/[^\x20-\x7e]+/', ' ', $text);
    }

    /** The start of `$line`, which is UTF-8 and longer than the limit, and `...`; a shorter one as it is. The cut is never through a character. */
    public static function cut(string $line): string
    {
        return preg_match('/^.{'.self::LIMIT.'}(?=.)/su', $line, $head) === 1 ? $head[0].'...' : $line;
    }
}
