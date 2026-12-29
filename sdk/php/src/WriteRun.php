<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * One run of `xlsx-graft write`: writes the files the CLI reads, starts the
 * CLI, calls `build` with the session, saves, and reads the result. The
 * standard input of the CLI is closed, the CLI waited for and the files
 * removed however the run ends.
 *
 * The destructor does that too, because exit() in `build` runs no `finally`.
 * A process forked in `build` has a copy of the run, and leaves all of it to
 * the process that made the run.
 *
 * The handlers of the application are kept from running ({@see UserHandlers})
 * in all of it but `build` and the wait for the CLI to save.
 *
 * @internal
 */
final class WriteRun
{
    private readonly WriteFiles $files;

    /** The CLI, until it is waited for. */
    private ?CliChild $child = null;

    private ?WriteHandle $handle = null;

    /** What {@see self::processId()} returned in the process that made the run. */
    private readonly int|false|null $process;

    private function __construct(private readonly WritePlan $plan)
    {
        $this->process = self::processId();
        $this->files = new WriteFiles($plan);
    }

    public function __destruct()
    {
        try {
            $this->close();
        } finally {
            // Again, for the reason in call(): after exit() no other code cleans up.
            $this->close();
        }
    }

    /**
     * Runs the session of `$plan`. An exception of `build` is thrown as it is.
     * `build` is not called when a path is empty or holds a NUL, or when a
     * temporary file cannot be written, which are failed results, or when the
     * CLI cannot be run.
     *
     * @param callable(WriteSession): mixed $build
     *
     * @return Result<WriteOutput>
     *
     * @throws CliNotFoundException when the CLI cannot be run
     * @throws \InvalidArgumentException when `build` returned a generator or an object with a `then` method
     * @throws ClosedException when `build` caught the exception that interrupted the session
     * @throws \Throwable the exception that `$build` threw, the same instance
     */
    public static function call(WritePlan $plan, callable $build): Result
    {
        foreach ([$plan->input, $plan->output] as $path) {
            $problem = $path === null ? null : CliPath::problem($path);
            if ($problem !== null) {
                return Result::failure([], $problem);
            }
        }
        $run = new self($plan);
        try {
            $child = UserHandlers::aside($run->start(...));
            if ($child instanceof Diagnostic) {
                return Result::failure([], $child);
            }
            $lineLimit = OpsLineLimit::of($plan->policy);
            $run->handle = $handle = new WriteHandle(new WritePipe($child->stdin, $lineLimit), $plan->first);
            WriteBuild::check($build(new WriteSession(new OpSender($handle, $lineLimit))), $plan->entry);
            $handle->finish($plan->save);

            return $run->result($child, $handle);
        } finally {
            try {
                $run->close();
            } finally {
                // Again, for an exception of a signal handler that came before the first call held the signals.
                $run->close();
            }
        }
    }

    /** The CLI started, or why a file it reads cannot be written. */
    private function start(): CliChild|Diagnostic
    {
        return $this->files->write() ?? $this->child = CliChild::start($this->plan->cli, $this->files->arguments(), true);
    }

    /** @return Result<WriteOutput> */
    private function result(CliChild $child, WriteHandle $handle): Result
    {
        UserHandlers::aside($handle->close(...));
        // Not in aside(): the CLI may save for long, and a signal handler of
        // the application (a time limit that ends PHP, for example) runs
        // meanwhile. What it throws leaves wait(); close() then waits again.
        [$status, $signal, $stderr] = $child->wait();
        $this->child = null;

        return UserHandlers::aside(function () use ($child, $handle, $status, $signal, $stderr): Result {
            rewind($child->stdout);

            return WriteReport::read(
                $status,
                $signal,
                (string) stream_get_contents($child->stdout),
                $stderr,
                $this->files->workbook(),
                static fn(array $diagnostics): ?WriteOutputStop => WriteStop::of($diagnostics, $handle->originAt(...)),
            );
        });
    }

    /**
     * Closes the standard input of the CLI, waits for the CLI and removes the
     * temporary files, each only when that has not been done. Does nothing in
     * a process forked from the one that made the run, which it cannot tell
     * where getmypid() is disabled.
     *
     * No signal handler runs while it cleans up ({@see UserHandlers}), so an
     * exception of one does not leave it half done. It can be called again,
     * after an exception of a signal handler that came before aside() held the
     * signals left it with nothing done.
     */
    private function close(): void
    {
        $this->process === self::processId() && UserHandlers::aside(function (): void {
            $this->handle?->close();
            // $child is set here too when an exception of a signal handler left the wait() of result().
            $this->child?->wait();
            $this->child = null;
            $this->files->remove();
        });
    }

    /** The id of the process that runs this, or null where getmypid() is disabled (disable_functions). */
    private static function processId(): int|false|null
    {
        return function_exists('getmypid') ? getmypid() : null;
    }
}
