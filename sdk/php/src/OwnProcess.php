<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The process that made this object. A process forked from it has a copy of
 * the object, for which {@see self::isCurrent()} is false.
 *
 * @internal
 */
final class OwnProcess
{
    private readonly int|false|null $id;

    public function __construct()
    {
        $this->id = self::id();
    }

    /** Whether the process that runs this made the object. Always true where getmypid() is disabled. */
    public function isCurrent(): bool
    {
        return $this->id === self::id();
    }

    /** The id of the process that runs this, or null where getmypid() is disabled (disable_functions). */
    private static function id(): int|false|null
    {
        return function_exists('getmypid') ? getmypid() : null;
    }
}
