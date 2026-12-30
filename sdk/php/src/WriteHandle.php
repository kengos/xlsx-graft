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
 * Only the process that made the session uses it. In one forked from it, each
 * method that `build` can reach, and {@see self::finish()}, throws a
 * {@see ClosedException} ({@see WritePipe::checkProcess()}), also when it would
 * only hold a line or answer what is known.
 *
 * @internal
 */
final class WriteHandle
{
    private const CHUNK_BYTES = 64 * 1024;

    /** The lines held, each with its line break. */
    private string $lines = '';

    /** @var list<LineOrigin> where each line held comes from */
    private array $origins = [];

    /** How many lines the CLI took, the blank ones included. */
    private int $sent = 0;

    /** @var list<LineOrigin> `$origins` of the lines of the send in which the session stopped */
    private array $stoppedOrigins = [];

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
        $this->hold($first, new LineOrigin(null, null));
    }

    /**
     * The number of this call of an op method, counted from 0.
     *
     * @throws ClosedException once the session has ended or was interrupted, while lines are held or sent, and in a forked process
     */
    public function nextNumber(): int
    {
        $this->check();

        return $this->calls++;
    }

    /**
     * Holds the line `$json` (without a line break) that the call `$number`
     * wrote, and sends the lines held when they are 64 KiB or more. Does
     * nothing when the engine has stopped the session. `$firstItem` is given for
     * a line of a row method, as {@see LineOrigin::$firstItem}.
     *
     * @throws ClosedException once the session has ended or was interrupted, while lines are held or sent, and in a forked process
     */
    public function line(string $json, ?int $number, ?int $firstItem = null): void
    {
        $this->run(function () use ($json, $number, $firstItem): void {
            if ($this->stopped) {
                return;
            }
            $this->hold($json, new LineOrigin($number, $firstItem));
            strlen($this->lines) < self::CHUNK_BYTES || $this->flush();
        });
    }

    /**
     * Whether the engine has stopped the session; the lines held are sent
     * first. Nothing is sent when the session was interrupted, for which the
     * answer is true, or while lines are held or sent, when a signal handler
     * asks: the answer is then what was known before.
     *
     * @throws ClosedException once the session has ended, and in a forked process
     */
    public function stopped(): bool
    {
        if ($this->running && !$this->ended()) {
            $this->pipe->checkProcess();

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
     * @throws ClosedException once the session has ended or was interrupted, while lines are held or sent, and in a forked process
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
     * Where line `$line` of the session comes from, counted from 1 as the
     * engine's diagnostics count it, the blank lines included. Null when the
     * line is not one of the lines of the send in which the session stopped.
     */
    public function originAt(int $line): ?LineOrigin
    {
        return $this->stoppedOrigins[$line - $this->sent - 1] ?? null;
    }

    private function ended(): bool
    {
        return $this->closed || $this->finished;
    }

    private function check(): void
    {
        $this->ended() && throw new ClosedException('the write session has ended: use it only inside build');
        $this->pipe->checkProcess();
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

    private function hold(string $json, LineOrigin $origin): void
    {
        $this->lines .= "{$json}\n";
        $this->origins[] = $origin;
    }

    /** Sends the lines held, if any. */
    private function flush(): void
    {
        if ($this->origins === []) {
            return;
        }
        if ($this->pipe->send($this->lines)) {
            $this->sent += count($this->origins) + $this->pipe->blankLines;
        } else {
            $this->stopped = true;
            $this->stoppedOrigins = $this->origins;
        }
        $this->lines = '';
        $this->origins = [];
    }
}
