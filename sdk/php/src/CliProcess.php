<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Runs the engine's CLI with nothing to give it on stdin
 * (docs/sdk.md § Running the CLI): at once and whole ({@see self::run()}), or
 * started and read a line at a time ({@see self::start()}). {@see CliChild}
 * starts the process and waits for it.
 *
 * stdin is closed at once, so a CLI that ever asked for input reads its end
 * rather than waiting.
 *
 * Only the process that started the CLI reads it, waits for it and ends it
 * ({@see CliChild::check()}). In a process forked from it a read throws, and
 * {@see self::stop()} does nothing.
 *
 * @internal
 */
final class CliProcess
{
    /** Whether stdout is closed, as {@see self::finish()} and {@see self::stop()} close it. */
    private bool $closed = false;

    /** @var array{int, int|null, string}|null what {@see self::finish()} returns, once the CLI has ended */
    private ?array $ended = null;

    private function __construct(
        private readonly CliChild $child,
    ) {}

    /**
     * Runs the CLI to its end. Its stdout goes to a temporary file, read once
     * the CLI has ended: a read of a pipe would keep the signal handlers of
     * the application from running until then. When one of them throws, the CLI
     * is killed first.
     *
     * @param list<string> $args
     *
     * @return array{int, int|null, string, string} the exit status (-1 when killed by a signal or when it could not be read), the
     *                                               signal that killed it, stdout and stderr
     *
     * @throws CliNotFoundException when the CLI cannot be run, or no
     *                              temporary file can take its stderr or stdout
     * @throws ClosedException in a process that a signal handler forks while the CLI runs
     */
    public static function run(string $cli, array $args): array
    {
        return UserHandlers::aside(static function () use ($cli, $args): array {
            $child = CliChild::start($cli, $args, true);
            try {
                [$status, $signal, $stderr] = $child->wait(true);
                rewind($child->stdout);

                return [$status, $signal, (string) stream_get_contents($child->stdout), $stderr];
            } finally {
                // Does nothing once the CLI was waited for.
                $child->kill();
                fclose($child->stdout);
            }
        });
    }

    /**
     * The CLI started, its stdout to be read a line at a time.
     *
     * @param list<string> $args
     *
     * @throws CliNotFoundException when the CLI cannot be run, or no
     *                              temporary file can take its stderr
     */
    public static function start(string $cli, array $args): self
    {
        $child = CliChild::start($cli, $args);
        fclose($child->stdin);

        return new self($child);
    }

    /**
     * The next line of stdout, its line feed kept; null at its end, or once
     * {@see self::finish()} or {@see self::stop()} closed it.
     *
     * @throws ClosedException as {@see CliChild::check()} does
     */
    public function line(): ?string
    {
        if ($this->closed) {
            return null;
        }
        $this->child->check();
        // A signal can cut a read short (pcntl_signal() with restart_syscalls
        // false): fgets() then returns the start of a line, or false with no
        // error and stdout not at its end. The line is whole once it ends with
        // a line feed or stdout is at its end.
        for ($line = ''; !str_ends_with($line, "\n");) {
            error_clear_last();
            $part = @fgets($this->child->stdout);
            if ($part !== false) {
                $line .= $part;
            } elseif (feof($this->child->stdout) || error_get_last() !== null) {
                break;
            } else {
                $this->child->dispatch();
            }
        }

        return $line === '' ? null : $line;
    }

    /**
     * Reads stdout to its end, each line dropped. The signal handlers of the application run after each line.
     *
     * @throws ClosedException as {@see CliChild::check()} does
     */
    public function drain(): void
    {
        while ($this->line() !== null) {
            $this->child->dispatch();
        }
    }

    /**
     * Closes stdout, waits for the CLI to end and frees the run; a second
     * call returns what the first did, or goes on where an exception of a
     * signal handler left the first. A CLI still writing stops at the next
     * output it flushes, finding stdout closed.
     *
     * @return array{int, int|null, string} the exit status (-1 when killed by a signal or when it could not be read), the
     *                                      signal that killed it, and stderr
     *
     * @throws ClosedException as {@see CliChild::check()} does, unless an earlier call returned
     */
    public function finish(): array
    {
        if ($this->ended !== null) {
            return $this->ended;
        }
        $this->child->check();
        $this->closed = true;
        is_resource($this->child->stdout) && fclose($this->child->stdout);

        return $this->ended = $this->child->wait(true);
    }

    /**
     * Closes stdout and ends the CLI, for a caller that takes no more rows and
     * does not read what the run comes to. Does nothing once the run has
     * ended, and in a process forked from the one that started the CLI.
     */
    public function stop(): void
    {
        if ($this->child->isOwn()) {
            $this->closed = true;
            is_resource($this->child->stdout) && fclose($this->child->stdout);
            $this->child->kill();
            $this->ended = $this->child->wait();
        }
    }
}
