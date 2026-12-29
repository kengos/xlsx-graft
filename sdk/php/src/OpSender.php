<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Gives each call of an op method its number and hands the line the call makes
 * to the handle of the session. The line is made outside
 * {@see UserHandlers::aside()} and {@see WriteHandle}, so an exception of what
 * makes it, the rows of the caller among them, does not interrupt the session.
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

    /**
     * Sends the rows of one call of a row method as one op `$op`. `$sheet` and
     * `$columns` are checked also once the engine has stopped the session, but
     * `$rows` are then not read: the lines held are sent before, to learn
     * whether it has.
     *
     * @param iterable<mixed> $rows
     * @param array<mixed>|null $columns
     *
     * @throws \InvalidArgumentException as {@see RowsOp::head()} and {@see RowsOp::line()} do
     * @throws ClosedException as {@see WriteHandle::nextNumber()} does, before an argument is checked
     * @throws \Throwable what reading `$rows` throws
     */
    public function sendRows(string $op, string $sheet, iterable $rows, ?array $columns): void
    {
        $number = $this->handle->nextNumber();
        $head = RowsOp::head($op, $sheet, $columns);
        if ($this->handle->stopped()) {
            return;
        }
        $this->handle->line(RowsOp::line($head, $rows), $number);
    }
}
