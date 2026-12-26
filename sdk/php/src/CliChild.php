<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Starts the engine's CLI as a child process and waits for it to end
 * (docs/sdk.md § Running the CLI). Its stdin and stdout are pipes, which the
 * caller writes, reads and closes; its stderr is read when it has ended.
 *
 * The command is an array, so `proc_open` starts the CLI itself and no shell
 * reads the arguments. stderr goes to a temporary file rather than a second
 * pipe: reading two pipes one after the other stops the moment the unread one
 * fills, and polling both is what `stream_select` cannot do on Windows. The
 * run is waited for with `proc_get_status`, the one place that tells a CLI
 * killed by a signal from one that exited: `proc_close` returns the signal's
 * number as if it were a status.
 *
 * @internal
 */
final class CliChild
{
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
    ) {}

    /**
     * @param list<string> $args
     *
     * @throws CliNotFoundException when the CLI cannot be run, or no
     *                              temporary file can take its stderr
     */
    public static function start(string $cli, array $args): self
    {
        // A disabled function does not exist in PHP 8, so calling it would
        // throw an Error. Neither throw can happen in the suite's own PHP, so
        // each sits on its condition's line and a test runs it in a child PHP
        // set up to fail it.
        function_exists('proc_open') || throw new CliNotFoundException('this PHP cannot run the CLI: proc_open() is disabled (disable_functions)');
        $stderr = @tmpfile() ?: throw new CliNotFoundException('this PHP cannot run the CLI: no temporary file can take its stderr (sys_temp_dir: '.sys_get_temp_dir().')');
        $pipes = [];
        error_clear_last();
        $process = @proc_open([$cli, ...$args], [['pipe', 'r'], ['pipe', 'w'], $stderr], $pipes);
        if ($process === false) {
            $why = error_get_last()['message'] ?? 'proc_open() failed';
            fclose($stderr);

            throw new CliNotFoundException(Cli::installHint("{$cli} could not be run ({$why})"));
        }

        return new self($process, $pipes[0], $pipes[1], $stderr);
    }

    /**
     * Waits for the CLI to end and frees the process and its stderr. It is
     * called once, after the caller has closed both pipes.
     *
     * @return array{int, int|null, string} the exit status (-1 when killed by a signal), the
     *                                      signal that killed it, and stderr
     */
    public function wait(): array
    {
        // stdout closes before the CLI exits, so its status may not be in yet.
        while (($state = proc_get_status($this->process))['running']) {
            usleep(1000);
        }
        proc_close($this->process);

        rewind($this->stderr);
        $errors = (string) stream_get_contents($this->stderr);
        fclose($this->stderr);

        return [$state['exitcode'], $state['signaled'] ? $state['termsig'] : null, $errors];
    }
}
