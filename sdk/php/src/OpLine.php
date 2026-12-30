<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The line of an op, from its keys and the arguments that are given. A line has
 * no line break.
 *
 * @internal
 */
final class OpLine
{
    /**
     * The op `$op` as one line of JSON, with the keys `op`, those of
     * `$required` and those of `$given`, in that order. A null of `$required`
     * is written as null, and one of `$given` is left out. An array is written
     * as {@see OpJson::named()} does, as the value at the pointer of its key,
     * so it may nest as deep as one given to `named`. The keys are the
     * engine's names, already in camelCase.
     *
     * @param array<string, mixed> $required
     * @param array<string, mixed> $given
     *
     * @throws \InvalidArgumentException for a value that JSON cannot write, at the pointer of its key
     */
    public static function text(string $op, array $required, array $given = []): string
    {
        return self::head($op, $required, $given).'}';
    }

    /**
     * As {@see self::text()}, without the closing brace, for a caller that
     * writes more keys after these.
     *
     * @param array<string, mixed> $required
     * @param array<string, mixed> $given
     *
     * @throws \InvalidArgumentException as {@see self::text()} does
     */
    public static function head(string $op, array $required, array $given = []): string
    {
        $line = "{\"op\":\"{$op}\"";
        foreach ([...$required, ...array_filter($given, static fn(mixed $value): bool => $value !== null)] as $key => $value) {
            $line .= ','.(is_array($value) ? "\"{$key}\":".OpJson::named($value, "/{$key}") : OpJson::members([$key => $value], '')[$key]);
        }

        return $line;
    }
}
