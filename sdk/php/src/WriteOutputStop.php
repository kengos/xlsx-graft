<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Where the engine stopped a write session: the call of an op method in
 * `build`, and the element of the rows that call was given. The package adds
 * it to the value of the result, not to the diagnostics, whose
 * `location['line']` is a line of what the package sent to the engine.
 */
final readonly class WriteOutputStop
{
    /**
     * @internal the package makes it
     *
     * @param int $call which call of the op methods in `build` wrote the op the session stopped at, counted
     *                  from 0; a call that threw an \InvalidArgumentException or an exception of the rows it
     *                  was given is counted too, and one that PHP refused itself (an argument missing, of a
     *                  wrong type or of an unknown name) is not
     * @param int|null $item which element of the rows given to a row method the session stopped at, counted
     *                       from 0; null for a call of another method, and when the diagnostic does not
     *                       point at a row or a value in one; always null in this version
     */
    public function __construct(
        public int $call,
        public ?int $item,
    ) {}
}
