<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Checks a list of rule values a caller gave (`targets`, `allowParts`).
 *
 * @internal
 */
final class RuleValues
{
    /**
     * The values of `$values` in order, its keys not looked at; null when
     * `$values` is null.
     *
     * @param string $name the argument's name, quoted in the exception
     * @param array<mixed>|null $values
     *
     * @return list<string>|null
     *
     * @throws \InvalidArgumentException when a value is not a string
     */
    public static function strings(string $name, ?array $values): ?array
    {
        if ($values === null) {
            return null;
        }
        $strings = [];
        foreach ($values as $value) {
            is_string($value) || throw new \InvalidArgumentException("{$name} holds a value that is not a string");
            $strings[] = $value;
        }

        return $strings;
    }
}
