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
     * @param string|null $list the key of `$required` or `$given` whose array is a JSON array, which has to be a
     *                          list array; an empty one is written as `[]`
     *
     * @throws \InvalidArgumentException for a value that JSON cannot write, at the pointer of its key, and for an
     *                                   array of `$list` that is not a list array
     */
    public static function text(string $op, array $required, array $given = [], ?string $list = null): string
    {
        return self::head($op, $required, $given, $list).'}';
    }

    /**
     * As {@see self::text()}, without the closing brace, for a caller that
     * writes more keys after these.
     *
     * @param array<string, mixed> $required
     * @param array<string, mixed> $given
     * @param string|null $list as that of {@see self::text()}
     *
     * @throws \InvalidArgumentException as {@see self::text()} does
     */
    public static function head(string $op, array $required, array $given = [], ?string $list = null): string
    {
        $line = "{\"op\":\"{$op}\"";
        foreach ([...$required, ...array_filter($given, static fn(mixed $value): bool => $value !== null)] as $key => $value) {
            $line .= ','.match (true) {
                !is_array($value) => OpJson::members([$key => $value], '')[$key],
                $key === $list => "\"{$key}\":".self::list($value, "/{$key}"),
                default => "\"{$key}\":".OpJson::named($value, "/{$key}"),
            };
        }

        return $line;
    }

    /**
     * The list array `$values` as a JSON array.
     *
     * @param array<mixed> $values
     *
     * @throws \InvalidArgumentException for an array that is not a list array, and as {@see OpJson::named()} does
     */
    private static function list(array $values, string $pointer): string
    {
        array_is_list($values) || throw OpJson::refused($pointer, OpJson::NOT_IN_ORDER.", but it has to be a list array, such as ['Item', 'Amount']");

        return $values === [] ? '[]' : OpJson::named($values, $pointer);
    }
}
