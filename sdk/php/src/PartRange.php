<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The range a part of a {@see CalendarDate} or a {@see TimeOfDay} is held to.
 *
 * @internal
 */
final class PartRange
{
    /**
     * @param string $of what `$max` depends on, put at the end of the message
     *
     * @throws \InvalidArgumentException when `$value` is not from `$min` to `$max`
     */
    public static function check(string $name, int $value, int $min, int $max, string $of = ''): void
    {
        if ($value < $min || $value > $max) {
            throw new \InvalidArgumentException("{$name} is {$value}, not from {$min} to {$max}{$of}");
        }
    }
}
