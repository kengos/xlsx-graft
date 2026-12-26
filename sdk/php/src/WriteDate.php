<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes a date of the workbook's properties as the engine takes it.
 *
 * @internal
 */
final class WriteDate
{
    /**
     * `$date` in UTC as `YYYY-MM-DDThh:mm:ssZ`, the part of a second cut off;
     * null for null.
     *
     * @param string $name the argument that holds the date, quoted in the exception
     *
     * @throws \InvalidArgumentException when the year in UTC is not from 0 to 9999, which four digits cannot write
     */
    public static function text(?\DateTimeInterface $date, string $name): ?string
    {
        if ($date === null) {
            return null;
        }
        $utc = \DateTimeImmutable::createFromInterface($date)->setTimezone(new \DateTimeZone('UTC'));
        $year = (int) $utc->format('Y');
        $year >= 0 && $year <= 9999 || throw new \InvalidArgumentException("{$name} is in the year {$year} in UTC, which is not from 0 to 9999");

        return $utc->format('Y-m-d\TH:i:s\Z');
    }
}
