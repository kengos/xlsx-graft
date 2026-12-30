<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes lines to the standard input of the CLI, and tells whether the CLI
 * has read them (docs/sdk.md § Writing in an SDK).
 *
 * Lines the CLI has not read yet stay in the pipe or in the CLI's read
 * buffer, so a write that succeeds does not tell that the engine took them.
 * {@see self::send()} therefore writes more white space after the lines than
 * the pipe (64 KiB on Linux with pages of 4 KiB) and the read buffer (8 KiB)
 * hold together: that write ends only when the CLI has read past the lines,
 * and fails when the engine stopped at one of them and the CLI ended. The
 * engine skips a line of white space alone, and counts it.
 *
 * Only the process that made the session writes. One forked from it has the
 * same pipe, and {@see self::checkProcess()} refuses it.
 *
 * @internal
 */
final class WritePipe
{
    /** How many bytes of white space, line breaks included, follow the lines of a send. */
    private const BLANK_BYTES = 72 * 1024 + 2;

    /** How many blank lines follow the lines of each {@see self::send()}. */
    public readonly int $blankLines;

    private readonly string $blank;

    /**
     * @param resource $stream the standard input of the CLI
     * @param int $lineLimit the most bytes of a line, its line break not counted; the engine
     *                       refuses a longer line, also one of white space alone
     * @param OwnProcess $process the process that made the session, the only one that writes here
     */
    public function __construct(private $stream, int $lineLimit, private readonly OwnProcess $process)
    {
        $full = intdiv(self::BLANK_BYTES, $lineLimit + 1);
        $rest = self::BLANK_BYTES % ($lineLimit + 1);
        $this->blank = str_repeat(str_repeat(' ', $lineLimit)."\n", $full).($rest === 0 ? '' : str_repeat(' ', $rest - 1)."\n");
        $this->blankLines = $full + ($rest === 0 ? 0 : 1);
    }

    /** @throws ClosedException in a process forked from the one that made the session */
    public function checkProcess(): void
    {
        $this->process->isCurrent() || throw new ClosedException('the write session belongs to the process that made it, not to this one, which was forked from it: end this process with exit() in build');
    }

    /**
     * Writes `$lines`, each with its line break, and the blank lines after
     * them. True when the CLI took them all, false when it reads no more.
     *
     * @throws ClosedException as {@see self::checkProcess()} does
     */
    public function send(string $lines): bool
    {
        return $this->write($lines.$this->blank);
    }

    /**
     * Writes `$line`, the last one, given without its line break. No blank
     * line follows it: the engine saves when its input ends, which
     * {@see self::close()} makes it.
     *
     * @throws ClosedException as {@see self::checkProcess()} does
     */
    public function last(string $line): void
    {
        $this->write("{$line}\n");
    }

    /** Closes the standard input of the CLI; a second call does nothing. */
    public function close(): void
    {
        is_resource($this->stream) && fclose($this->stream);
    }

    /**
     * Whether every byte of `$data` was written. fwrite() may take a part of
     * it, so the rest is written again until a call fails or takes nothing.
     *
     * A signal can interrupt a write that has taken nothing yet (a handler set
     * with `restart_syscalls` false). fwrite() then returns false, as for a
     * write that fails, but raises no error, and the CLI still reads: the write
     * is tried again. Nothing of the application runs between
     * error_clear_last() and error_get_last() ({@see UserHandlers}), so an error
     * there is the one of fwrite(). The last error is cleared before each write
     * because a write that failed in an earlier session left one.
     *
     * The process is checked for each write, not only when the session is used:
     * a signal handler may fork between two writes of one call. No handler runs
     * between the check and the write.
     */
    private function write(string $data): bool
    {
        return UserHandlers::aside(function () use ($data): bool {
            $this->checkProcess();
            for ($written = 0; $written < strlen($data); $written += (int) $taken) {
                error_clear_last();
                $taken = @fwrite($this->stream, $written === 0 ? $data : substr($data, $written));
                if ($taken === 0 || ($taken === false && error_get_last() !== null)) {
                    return false;
                }
            }

            return true;
        });
    }
}
