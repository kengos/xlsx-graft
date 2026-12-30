<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/** Rows of one number each for the tests of the row methods, and the JSON of the ops they make. */
final class Rows
{
    /**
     * The rows `[$from]`, `[$from + 1]` and so on, `$count` of them.
     *
     * @return \Generator<int, list<int>>
     */
    public static function numbers(int $count, int $from = 0): \Generator
    {
        for ($number = $from; $number < $from + $count; $number++) {
            yield [$number];
        }
    }

    /**
     * `$rows`, with how many of them were read and whether the `finally` of
     * this generator ran.
     *
     * @param iterable<mixed> $rows
     *
     * @return \Generator<int, mixed>
     */
    public static function counted(iterable $rows, int &$read, bool &$ended = false): \Generator
    {
        try {
            foreach ($rows as $row) {
                $read++;
                yield $row;
            }
        } finally {
            $ended = true;
        }
    }

    /** The JSON of a row of one number for each of `$values`. */
    public static function cells(int ...$values): string
    {
        return implode(',', array_map(static fn(int $value): string => "{\"cells\":[{$value}]}", $values));
    }

    /** The line of a `rows` op whose rows are the JSON `$rows`. */
    public static function op(string $rows, string $sheet = 'S', string $op = 'rows'): string
    {
        return "{\"op\":\"{$op}\",\"sheet\":\"{$sheet}\",\"rows\":[{$rows}]}";
    }

    /**
     * For each op line: the first cell of its first row, and how many rows it
     * holds.
     *
     * @param list<string> $lines lines of rows of one number each
     *
     * @return list<array{int|null, int}>
     */
    public static function firstCellsAndSizes(array $lines): array
    {
        return array_map(static function (string $line): array {
            $numbers = self::numbersOf($line);

            return [$numbers[0] ?? null, count($numbers)];
        }, $lines);
    }

    /** @return list<int> the numbers of the rows of the op line `$line`, whose rows hold one number each */
    public static function numbersOf(string $line): array
    {
        preg_match_all('/\{"cells":\[([0-9]+)\]\}/', $line, $found);

        return array_map(intval(...), $found[1]);
    }
}
