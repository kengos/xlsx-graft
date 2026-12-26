<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The state of one write session: it holds the lines of the session, sends
 * them to the CLI in one chunk when 64 KiB are held, when {@see self::stopped()}
 * is asked and when the session is finished, and records whether the engine
 * stopped the session.
 *
 * An exception that leaves the code that holds or sends lines (of a signal
 * handler, for example) interrupts the session: the handle cannot tell then
 * whether the CLI took the lines, so it never sends them again and saves
 * nothing. `$running` is set before that code and cleared after it. No op is
 * taken and nothing is saved while it is set, so no code has to run after the
 * exception for that. The exception is kept too, as `$interrupt`: without it
 * the code is still running, and what uses the session then is a signal handler
 * (or a second exception came before the first was kept, and nothing is saved
 * either).
 *
 * @internal
 */
final class WriteHandle
{
    private const CHUNK_BYTES = 64 * 1024;

    /** The lines held, each with its line break. */
    private string $lines = '';

    /** @var list<int|null> the number of the call that wrote each line held; null for a line no call wrote */
    private array $numbers = [];

    /** How many lines the CLI took, the blank ones included. */
    private int $sent = 0;

    /** @var list<int|null> `$numbers` of the lines of the send in which the session stopped */
    private array $stoppedNumbers = [];

    private bool $stopped = false;

    private bool $finished = false;

    private bool $closed = false;

    /** Whether code that holds or sends lines is running, or was left by an exception. */
    private bool $running = false;

    private ?\Throwable $interrupt = null;

    private int $calls = 0;

    /** @param string $first the `create` or `open` op, without a line break */
    public function __construct(private readonly WritePipe $pipe, string $first)
    {
        $this->hold($first, null);
    }

    /**
     * The number of this call of an op method, counted from 0.
     *
     * @throws ClosedException once the session has ended or was interrupted, and while lines are held or sent
     */
    public function nextNumber(): int
    {
        $this->check();

        return $this->calls++;
    }

    /**
     * Holds the line `$json` (without a line break) that the call `$number`
     * wrote, and sends the lines held when they are 64 KiB or more. Does
     * nothing when the engine has stopped the session.
     *
     * @throws ClosedException once the session has ended or was interrupted, and while lines are held or sent
     */
    public function line(string $json, ?int $number): void
    {
        $this->run(function () use ($json, $number): void {
            if ($this->stopped) {
                return;
            }
            $this->hold($json, $number);
            strlen($this->lines) < self::CHUNK_BYTES || $this->flush();
        });
    }

    /**
     * Whether the engine has stopped the session; the lines held are sent
     * first. Nothing is sent when the session was interrupted, for which the
     * answer is true, or while lines are held or sent, when a signal handler
     * asks: the answer is then what was known before.
     *
     * @throws ClosedException once the session has ended
     */
    public function stopped(): bool
    {
        if ($this->running && !$this->ended()) {
            return $this->interrupt !== null || $this->stopped;
        }

        return $this->run(function (): bool {
            $this->flush();

            return $this->stopped;
        });
    }

    /**
     * Ends the session: sends the lines held, then the `save` op `$save`
     * unless the engine has stopped the session. The two are apart so that a
     * fault the engine finds when it saves does not count as a stop at one of
     * the lines held.
     *
     * @throws ClosedException once the session has ended or was interrupted, and while lines are held or sent
     */
    public function finish(string $save): void
    {
        $this->run(function () use ($save): void {
            $this->finished = true;
            $this->flush();
            $this->stopped || $this->pipe->last($save);
        });
    }

    /**
     * Closes the standard input of the CLI, which saves nothing when the
     * session was not finished. A second call does nothing.
     */
    public function close(): void
    {
        $this->closed = true;
        $this->pipe->close();
    }

    /**
     * The number of the call that wrote line `$line` of the session, counted
     * from 1 as the engine's diagnostics count it, the blank lines included.
     * Null when the line is not in the send in which the session stopped, and
     * when no call wrote it.
     */
    public function callAt(int $line): ?int
    {
        return $this->stoppedNumbers[$line - $this->sent - 1] ?? null;
    }

    private function ended(): bool
    {
        return $this->closed || $this->finished;
    }

    private function check(): void
    {
        $this->ended() && throw new ClosedException('the write session has ended: use it only inside build');
        $this->running && $this->interrupt === null && throw new ClosedException('the write session is holding or sending an op, so another cannot be written now: a signal handler must not write ops');
        $this->running && throw new ClosedException('an exception interrupted the write session while it held or sent an op, so nothing is saved; run the whole write again', 0, $this->interrupt);
    }

    /**
     * Runs `$body`, which holds or sends lines. When an exception leaves
     * `$body`, `$running` stays true, so no later `$body` runs.
     *
     * @template T
     *
     * @param callable(): T $body
     *
     * @return T
     */
    private function run(callable $body): mixed
    {
        $this->check();
        try {
            $this->running = true;
            $value = $body();
            $this->running = false;

            return $value;
        } catch (\Throwable $e) {
            $this->interrupt = $e;

            throw $e;
        }
    }

    private function hold(string $json, ?int $number): void
    {
        $this->lines .= "{$json}\n";
        $this->numbers[] = $number;
    }

    /** Sends the lines held, if any. */
    private function flush(): void
    {
        if ($this->numbers === []) {
            return;
        }
        if ($this->pipe->send($this->lines)) {
            $this->sent += count($this->numbers) + $this->pipe->blankLines;
        } else {
            $this->stopped = true;
            $this->stoppedNumbers = $this->numbers;
        }
        $this->lines = '';
        $this->numbers = [];
    }
}
