<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes workbooks through the engine's CLI, under the host's policy (given to
 * the constructor) and the rules of the caller (given to each call).
 *
 * A writer does not change once it is made. The policy is kept as JSON, so
 * changing the array it was made from afterwards changes nothing.
 *
 * ```php
 * $writer = new Writer();
 * $result = $writer->create('out.xlsx', function (WriteSession $book): void {
 *     $book->addSheet('Sheet1');
 *     $book->rows('Sheet1', [['tea', 3]]);
 * }, created: new DateTimeImmutable());
 * foreach ($result->diagnostics as $d) {
 *     fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
 * }
 * if ($result->error !== null) {
 *     fwrite(STDERR, "{$result->error->code}: {$result->error->message}\n");
 * }
 * ```
 *
 * Each method starts one session, calls `build` with it, and saves the
 * workbook when `build` returns, also with a `return` from the middle of it;
 * the value it returns is dropped. The workbook is written when every op was
 * valid and the workbook verifies. When `build` throws, nothing is saved and
 * the method throws the same exception. A `build` that returns a generator or
 * an object with a `then` method saves nothing and throws an
 * \InvalidArgumentException, because its ops may not be written yet.
 *
 * The result is successful when the engine's `ok` is true. Its value is a
 * {@see WriteOutput}, also when it failed. An op that is not valid, a fault of
 * the policy (`policy_invalid`) or of the rules, and what the engine found when
 * it verified the workbook are in the diagnostics, and `error` is null. `error`
 * is set, with a value, when the engine could not read or write a file (`io`):
 * `build` is called also for an input that cannot be read, since the session
 * reads it.
 * The value is null in these cases alone: a path is empty or holds a NUL
 * (`invalid_arg`) or a temporary file cannot be written (`io`), and `build` is
 * not called; the CLI gave no result (`exit_status`, `invalid_output`); or the
 * workbook the CLI wrote cannot be read from its temporary file (`io`).
 *
 * An exception that a signal handler throws while the package sends the ops
 * saves nothing ({@see WriteSession}). One that comes once the `save` op is
 * sent, or while the method waits for the CLI to save, is thrown after the CLI
 * has ended; the workbook may then be saved, whole.
 *
 * The policy, and for `createBytes` and `openBytes` the workbooks too, are in
 * a temporary folder that only your user may enter (on Windows, the folder
 * takes the access list of PHP's temporary directory), removed when the call
 * ends, also by an exception or exit(). A fatal error leaves it.
 */
final class Writer
{
    private readonly string $cli;

    private readonly ?string $policy;

    /**
     * @param array<mixed>|null $policy the host's policy, as {@see Verifier::__construct()} takes it. It is not
     *                                  checked here: a policy the engine does not take stops each session at
     *                                  its first send, with `policy_invalid` diagnostics in the result
     * @param string|null $cli the CLI's path, used when `XLSX_GRAFT_CLI` is not set
     *
     * @throws CliNotFoundException when no CLI is found
     * @throws \InvalidArgumentException when the policy cannot be written as JSON or has two keys of one array that are the same in camelCase
     */
    public function __construct(?array $policy = null, ?string $cli = null)
    {
        $this->cli = Cli::find($cli, Cli::environment());
        $this->policy = $policy === null ? null : VerifierPolicy::json($policy);
    }

    /**
     * Creates a workbook and writes it to the file at `$output`, replaced
     * whole or not at all. Give the arguments after `$build` by name.
     *
     * @param callable(WriteSession): mixed $build writes the ops of the session
     * @param array<mixed>|null $default the font and the row height of the workbook
     *                                   (`['font' => ['name' => 'Yu Gothic', 'size' => 11], 'row_height' => 20]`),
     *                                   its keys snake_case or camelCase
     * @param \DateTimeInterface|null $created the created date of the workbook's properties, written in UTC to the second
     * @param \DateTimeInterface|null $modified the modified date, written as `$created` is
     * @param array<string>|null $targets the versions the workbook must run in (`'excel >= 2016'`); a problem with one is an error
     * @param array<string>|null $bestEffort the versions it should run in; a problem with one is a warning
     * @param array<string>|null $allowFunctions functions refused by default to let through (without an `_xlfn.` prefix)
     * @param array<string>|null $allowParts kinds of part refused by default to let through, as {@see Verifier::verify()} takes them
     * @param string|null $failOn `'warn'` to fail on a warning too; the stricter of this and the policy's `fail_on` counts
     *
     * @return Result<WriteOutput>
     *
     * @throws \InvalidArgumentException before the CLI starts, for a rule that is not a string or not UTF-8, a
     *                                   date whose year in UTC is not from 1 to 9999, and a `$default` that
     *                                   cannot be written as JSON or has two keys that are the same in
     *                                   camelCase; and for a `$build` that returned a generator or an object
     *                                   with a `then` method
     * @throws CliNotFoundException when the CLI cannot be run; `$build` is not called
     * @throws ClosedException when `$build` caught the exception that interrupted the session, and in a process forked while the session is open (see {@see WriteSession})
     * @throws \Throwable the exception that `$build` threw, the same instance
     */
    public function create(
        string $output,
        callable $build,
        ?array $default = null,
        ?\DateTimeInterface $created = null,
        ?\DateTimeInterface $modified = null,
        ?array $targets = null,
        ?array $bestEffort = null,
        ?array $allowFunctions = null,
        ?array $allowParts = null,
        ?string $failOn = null,
    ): Result {
        $first = SessionLines::create($default, SessionLines::rules($targets, $bestEffort, $allowFunctions, $allowParts, $failOn));

        return $this->run('create', $build, $first, $created, $modified, output: $output);
    }

    /**
     * As {@see self::create()}, but returns the workbook as bytes, the
     * `workbook` of the result's value.
     *
     * @param callable(WriteSession): mixed $build
     * @param array<mixed>|null $default
     * @param array<string>|null $targets
     * @param array<string>|null $bestEffort
     * @param array<string>|null $allowFunctions
     * @param array<string>|null $allowParts
     *
     * @return Result<WriteOutput>
     *
     * @throws \InvalidArgumentException as {@see self::create()} does
     * @throws CliNotFoundException when the CLI cannot be run; `$build` is not called
     * @throws ClosedException when `$build` caught the exception that interrupted the session, and in a process forked while the session is open
     * @throws \Throwable the exception that `$build` threw, the same instance
     */
    public function createBytes(
        callable $build,
        ?array $default = null,
        ?\DateTimeInterface $created = null,
        ?\DateTimeInterface $modified = null,
        ?array $targets = null,
        ?array $bestEffort = null,
        ?array $allowFunctions = null,
        ?array $allowParts = null,
        ?string $failOn = null,
    ): Result {
        $first = SessionLines::create($default, SessionLines::rules($targets, $bestEffort, $allowFunctions, $allowParts, $failOn));

        return $this->run('createBytes', $build, $first, $created, $modified);
    }

    /**
     * Opens the workbook at `$input` and writes the changed one to the file at
     * `$output`, replaced whole or not at all; the two may be the same path.
     * The workbook keeps its created date.
     *
     * @param callable(WriteSession): mixed $build
     * @param array<string>|null $targets
     * @param array<string>|null $bestEffort
     * @param array<string>|null $allowFunctions
     * @param array<string>|null $allowParts
     *
     * @return Result<WriteOutput>
     *
     * @throws \InvalidArgumentException as {@see self::create()} does
     * @throws CliNotFoundException when the CLI cannot be run; `$build` is not called
     * @throws ClosedException when `$build` caught the exception that interrupted the session, and in a process forked while the session is open
     * @throws \Throwable the exception that `$build` threw, the same instance
     */
    public function open(
        string $input,
        string $output,
        callable $build,
        ?\DateTimeInterface $modified = null,
        ?array $targets = null,
        ?array $bestEffort = null,
        ?array $allowFunctions = null,
        ?array $allowParts = null,
        ?string $failOn = null,
    ): Result {
        $first = SessionLines::open(SessionLines::rules($targets, $bestEffort, $allowFunctions, $allowParts, $failOn));

        return $this->run('open', $build, $first, null, $modified, output: $output, input: $input);
    }

    /**
     * As {@see self::open()}, but opens the workbook whose bytes `$data` holds
     * and returns the workbook written as bytes, the `workbook` of the
     * result's value.
     *
     * @param callable(WriteSession): mixed $build
     * @param array<string>|null $targets
     * @param array<string>|null $bestEffort
     * @param array<string>|null $allowFunctions
     * @param array<string>|null $allowParts
     *
     * @return Result<WriteOutput>
     *
     * @throws \InvalidArgumentException as {@see self::create()} does
     * @throws CliNotFoundException when the CLI cannot be run; `$build` is not called
     * @throws ClosedException when `$build` caught the exception that interrupted the session, and in a process forked while the session is open
     * @throws \Throwable the exception that `$build` threw, the same instance
     */
    public function openBytes(
        string $data,
        callable $build,
        ?\DateTimeInterface $modified = null,
        ?array $targets = null,
        ?array $bestEffort = null,
        ?array $allowFunctions = null,
        ?array $allowParts = null,
        ?string $failOn = null,
    ): Result {
        $first = SessionLines::open(SessionLines::rules($targets, $bestEffort, $allowFunctions, $allowParts, $failOn));

        return $this->run('openBytes', $build, $first, null, $modified, data: $data);
    }

    /**
     * @param callable(WriteSession): mixed $build
     *
     * @return Result<WriteOutput>
     */
    private function run(
        string $entry,
        callable $build,
        string $first,
        ?\DateTimeInterface $created,
        ?\DateTimeInterface $modified,
        ?string $output = null,
        ?string $input = null,
        ?string $data = null,
    ): Result {
        $save = SessionLines::save(WriteDate::text($created, 'created'), WriteDate::text($modified, 'modified'));

        return WriteRun::call(new WritePlan($this->cli, $this->policy, $entry, $first, $save, $output, $input, $data, sys_get_temp_dir()), $build);
    }
}
