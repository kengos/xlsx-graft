<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The process that made this object, the only one that uses what belongs to
 * it: the files, the pipes and the CLI of a write session. A process forked
 * from it has a copy of the object, and is refused.
 *
 * @internal
 */
final class OwnProcess
{
    private const FORKED = 'the write session belongs to the process that made it, not to this one, which was forked from it: end this process with exit() in build';

    private readonly int|false|null $id;

    public function __construct()
    {
        $this->id = self::id();
    }

    /**
     * Calls `$body`, which uses what belongs to the process, in
     * {@see UserHandlers::aside()}. The process is checked there, so no signal
     * handler can fork between the check and `$body`.
     *
     * @template T
     *
     * @param callable(): T $body
     *
     * @return T
     *
     * @throws ClosedException as {@see self::check()} does, with `$body` not called
     */
    public function aside(callable $body): mixed
    {
        return UserHandlers::aside(function () use ($body): mixed {
            $this->check();

            return $body();
        });
    }

    /**
     * As {@see self::aside()} for a `$body` that cleans up: in a process forked
     * from the one that made this, `$body` is not called and no
     * {@see ClosedException} is thrown.
     *
     * @param callable(): void $body
     */
    public function cleanUp(callable $body): void
    {
        UserHandlers::aside(function () use ($body): void {
            $this->isCurrent() && $body();
        });
    }

    /** @throws ClosedException in a process forked from the one that made this */
    public function check(): void
    {
        $this->isCurrent() || throw new ClosedException(self::FORKED);
    }

    /** Whether the process that runs this made the object. Always true where getmypid() is disabled. */
    private function isCurrent(): bool
    {
        return $this->id === self::id();
    }

    /** The id of the process that runs this, or null where getmypid() is disabled (disable_functions). */
    private static function id(): int|false|null
    {
        return function_exists('getmypid') ? getmypid() : null;
    }
}
