<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Gives each call of an op method its number and hands the line or lines the
 * call makes to the handle of the session. A line is made, and the rows of the
 * caller are read, outside {@see UserHandlers::aside()} and {@see WriteHandle},
 * so an exception of either does not interrupt the session.
 *
 * @internal
 */
final class OpSender
{
    /** @param int $lineLimit the most bytes of an op line of more than one row, its line break not counted */
    public function __construct(private readonly WriteHandle $handle, private readonly int $lineLimit) {}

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
     * Sends the rows of one call of a row method as the lines of one or more
     * ops `$op`, each line once it is complete. `$sheet` and `$columns` are
     * checked also once the engine has stopped the session, but `$rows` are
     * then not read: the lines held are sent before, to learn whether it has.
     * No more of `$rows` is read once the engine has stopped the session at a
     * line, and no reference to `$rows` is kept. Their keys are not used.
     *
     * @param iterable<mixed> $rows
     * @param array<mixed>|null $columns
     *
     * @throws \InvalidArgumentException as {@see RowsOp::head()} and {@see RowsOpLines::add()} do
     * @throws ClosedException as {@see WriteHandle::nextNumber()} does, before an argument is checked, and when the
     *                         session is interrupted while `$rows` are read
     * @throws \Throwable what reading `$rows` throws
     */
    public function sendRows(string $op, string $sheet, iterable $rows, ?array $columns): void
    {
        $number = $this->handle->nextNumber();
        $head = RowsOp::head($op, $sheet, $columns);
        if ($this->handle->stopped()) {
            return;
        }
        $lines = new RowsOpLines($head, $this->lineLimit);
        foreach ($rows as $row) {
            $line = $lines->add($row);
            if ($line !== null && $this->stopsAt($line, $number)) {
                return;
            }
        }
        $this->stopsAt($lines->end(), $number);
    }

    /** Sends `$line` of the call `$number`. True when the engine has stopped the session. */
    private function stopsAt(RowsLine $line, int $number): bool
    {
        $this->handle->line($line->json, $number, $line->firstItem);

        return $this->handle->stopped();
    }
}
