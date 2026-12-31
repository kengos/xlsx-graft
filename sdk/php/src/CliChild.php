<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Starts the engine's CLI as a child process and waits for it to end
 * (docs/sdk.md § Running the CLI). Its stdin is a pipe, which the caller writes
 * and closes. Its stdout is a pipe the caller reads while the CLI runs, or a
 * temporary file the caller reads once the CLI has ended. Its stderr is read
 * when it has ended.
 *
 * The command is an array, so `proc_open` starts the CLI itself and no shell
 * reads the arguments. stderr goes to a temporary file rather than a second
 * pipe: reading two pipes one after the other stops the moment the unread one
 * fills, and polling both is what `stream_select` cannot do on Windows. The
 * run is waited for with `proc_get_status`, the one place that tells a CLI
 * killed by a signal from one that exited: `proc_close` returns the signal's
 * number as if it were a status.
 *
 * Only the process that started the CLI uses the run: its pipes, its files and
 * its end. In a process forked from it, {@see self::check()} throws, and
 * {@see self::kill()} does nothing. {@see self::running()} does not ask which
 * process calls it: {@see WriteRun}, its one caller elsewhere, asks after it.
 *
 * @internal
 */
final class CliChild
{
    /** @var array{int, int|null, string}|null what {@see self::wait()} returns, once the CLI has ended */
    private ?array $ended = null;

    /**
     * The exit status and the signal of {@see self::wait()}, once the CLI was
     * seen to have ended. Kept then, as proc_get_status() tells the signal once.
     *
     * @var array{int, int|null}|null
     */
    private ?array $exit = null;

    /**
     * @param resource $process
     * @param resource $stdin
     * @param resource $stdout
     * @param resource $stderr
     */
    private function __construct(
        private $process,
        public readonly mixed $stdin,
        public readonly mixed $stdout,
        private $stderr,
        private readonly OwnProcess $owner,
    ) {}

    /**
     * @param list<string> $args
     * @param bool $stdoutToFile whether stdout goes to a temporary file rather than a pipe. A caller that writes
     *                           stdin needs the file: a CLI that fills a pipe nobody reads stops reading its
     *                           stdin, and each would wait for the other
     *
     * @throws CliNotFoundException when the CLI cannot be run, or no
     *                              temporary file can take its stderr or stdout
     */
    public static function start(string $cli, array $args, bool $stdoutToFile = false): self
    {
        // A disabled function does not exist in PHP 8, so calling it would
        // throw an Error. The PHP that runs the suite has proc_open, so this
        // throw sits on its condition's line and a test runs it in a child PHP
        // that disables the function.
        function_exists('proc_open') || throw new CliNotFoundException('this PHP cannot run the CLI: proc_open() is disabled (disable_functions)');
        $owner = new OwnProcess(OwnProcess::READ);
        $stderr = self::temporaryFile('stderr');
        $file = $stdoutToFile ? self::temporaryFile('stdout') : null;
        $pipes = [];
        error_clear_last();
        $process = @proc_open([$cli, ...$args], [['pipe', 'r'], $file ?? ['pipe', 'w'], $stderr], $pipes);
        if ($process === false) {
            $why = error_get_last()['message'] ?? 'proc_open() failed';
            fclose($stderr);

            throw new CliNotFoundException(Cli::installHint("{$cli} could not be run ({$why})"));
        }

        return new self($process, $pipes[0], $file ?? $pipes[1], $stderr, $owner);
    }

    /** Whether the process that runs this started the CLI. */
    public function isOwn(): bool
    {
        return $this->owner->isCurrent();
    }

    /** @throws ClosedException in a process forked from the one that started the CLI */
    public function check(): void
    {
        $this->owner->check();
    }

    /**
     * Runs the signal handlers of the application that wait, as
     * {@see UserHandlers::dispatch()} does. One of them may fork, and the forked
     * process goes on from there, so the process is checked after it.
     *
     * @throws ClosedException as {@see self::check()} does
     */
    public function dispatch(): void
    {
        UserHandlers::dispatch();
        $this->check();
    }

    /**
     * Waits for the CLI to end and frees the process and its stderr. It first
     * closes stdin when the caller left it open: `xlsx-graft write` reads its
     * input to the end before it ends, so the wait would never be over. A
     * caller that reads stdout from a pipe closes that pipe before.
     *
     * It can be called again, also after an exception of a signal handler left
     * it before it returned: it goes on where that call stopped, and returns
     * the same once the CLI has ended.
     *
     * @param bool $handlersRun whether the signal handlers of the application run about every millisecond of the wait
     *                          when the caller is in {@see UserHandlers::aside()}. What one throws leaves this call,
     *                          with the CLI still running. A cleanup waits without them
     *
     * @return array{int, int|null, string} the exit status (-1 when killed by a signal or when it could not be read), the
     *                                      signal that killed it, and stderr
     *
     * @throws ClosedException as {@see self::check()} does, with nothing closed or read
     */
    public function wait(bool $handlersRun = false): array
    {
        $this->check();
        is_resource($this->stdin) && fclose($this->stdin);
        if ($this->ended === null) {
            // stdout closes before the CLI exits, so its status may not be in yet.
            while (($exit = $this->poll()) === null) {
                usleep(1000);
                $handlersRun && $this->dispatch();
            }
            rewind($this->stderr);
            // Kept before the process and the file are freed, as neither can be read after that.
            $this->ended = [...$exit, (string) stream_get_contents($this->stderr)];
        }
        is_resource($this->process) && proc_close($this->process);
        is_resource($this->stderr) && fclose($this->stderr);

        return $this->ended;
    }

    /**
     * Whether the CLI still runs, for a caller that waits outside
     * {@see UserHandlers::aside()}. It reads nothing that the CLI wrote and
     * frees nothing, which {@see self::wait()} does.
     *
     * @phpstan-impure
     */
    public function running(): bool
    {
        return $this->poll() === null;
    }

    /**
     * Ends a CLI that still runs with SIGKILL, waits for it and frees the run.
     * For a command that only reads, which leaves nothing half done, and never
     * for `write`. SIGTERM would not do: the CLI inherits it ignored from an
     * application that ignores it. The signal is sent only while
     * proc_get_status() says that the CLI runs, so never to another process
     * that got its id. Where proc_terminate() is disabled, this waits for the
     * CLI to end by itself. When the CLI is a script that runs the engine
     * without `exec`, the script is killed and the engine goes on. Does nothing
     * in a process forked from the one that started the CLI.
     */
    public function kill(): void
    {
        if ($this->isOwn()) {
            if ($this->ended === null && function_exists('proc_terminate') && $this->running()) {
                proc_terminate($this->process, 9);
            }
            $this->wait();
        }
    }

    /** @return array{int, int|null}|null the exit status and the signal, or null while the CLI runs */
    private function poll(): ?array
    {
        if ($this->exit === null) {
            $state = proc_get_status($this->process);
            $state['running'] || $this->exit = [$state['exitcode'], $state['signaled'] ? $state['termsig'] : null];
        }

        return $this->exit;
    }

    /**
     * A temporary file that PHP removes when it is closed.
     *
     * @return resource
     */
    private static function temporaryFile(string $output)
    {
        // The PHP that runs the suite can make the file, so the throw sits on
        // its condition's line and a test runs it in a child PHP whose
        // temporary directory does not exist.
        return @tmpfile() ?: throw new CliNotFoundException("this PHP cannot run the CLI: no temporary file can take its {$output} (sys_temp_dir: ".sys_get_temp_dir().')');
    }
}
