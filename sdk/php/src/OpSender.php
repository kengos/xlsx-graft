<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Gives each call of an op method its number and hands the line the call makes
 * to the handle of the session.
 *
 * @internal
 */
final class OpSender
{
    public function __construct(private readonly WriteHandle $handle) {}

    /** As {@see WriteHandle::stopped()}: the lines held are sent first. */
    public function stopped(): bool
    {
        return $this->handle->stopped();
    }

    /**
     * Sends the line `$make` returns, without a line break, as the op of one
     * call. The call is counted also when `$make` throws, and `$make` is called
     * also once the engine has stopped the session.
     *
     * @param \Closure(): string $make
     *
     * @throws \InvalidArgumentException as `$make` does
     * @throws ClosedException as {@see WriteHandle::nextNumber()} does, before `$make` is called
     */
    public function send(\Closure $make): void
    {
        $number = $this->handle->nextNumber();
        $this->handle->line($make(), $number);
    }
}
