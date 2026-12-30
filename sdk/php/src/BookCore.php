<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The state of one open book that {@see Book} and {@see Sheet} share: the
 * workbook's path, the runs of the CLI reading it, and what each run came
 * to.
 *
 * Every list of the sheets and every sheet's rows is a run of the CLI of
 * its own, which opens the workbook again. So each reports the problems of
 * opening it again; a diagnostic is kept as many times as one run gave it. PHP runs the
 * caller's code and this on one thread. While a step runs, a signal handler of
 * the application runs only where the step waits for the CLI
 * ({@see UserHandlers}), so nothing here takes a lock.
 *
 * @internal
 */
final class BookCore
{
    private const CLOSED = "the book is closed: use it inside XlsxReader::open's callback";

    /** @var array<int, ReadRun> the runs open, by object id: each is stopped by its sheet's read or by the book's close */
    private array $runs = [];

    /** A file of this book's own, removed when it closes. */
    private ?TemporaryFile $temporary = null;

    /** The first thing that stopped a call short. */
    private ?Diagnostic $error = null;

    /** @var list<Diagnostic> the engine's diagnostics */
    private array $diagnostics = [];

    /** @var array<string, int> how many times one run gave the diagnostic of each JSON, at most */
    private array $kept = [];

    /** @var list<SheetInfo>|null the sheets, once listed */
    private ?array $sheets = null;

    private bool $closed = false;

    /** @param string $path the workbook's path, or '' when {@see self::stage()} writes it */
    public function __construct(
        private readonly string $cli,
        private string $path,
        private readonly Zone $zone,
    ) {}

    /**
     * Writes the workbook `$data` holds to a file of the book's own (the CLI
     * reads a path) in a directory of its own in `$dir` that only this user
     * may enter, and reads that file from then on; or says why it cannot be
     * written.
     */
    public function stage(string $data, string $dir): ?Diagnostic
    {
        return UserHandlers::aside(function () use ($data, $dir): ?Diagnostic {
            try {
                $this->temporary = TemporaryFile::write($dir, '.xlsx', $data);
                $this->path = $this->temporary->path;
            } catch (\RuntimeException $e) {
                return CliDiagnostic::notWritten('the workbook', $e);
            }

            return null;
        });
    }

    /** @throws ClosedException once the book is closed */
    public function check(): void
    {
        $this->closed && throw new ClosedException(self::CLOSED);
    }

    /**
     * The sheets, listed by one run of `xlsx-graft sheets`; none when it
     * failed, which the result says.
     *
     * @return list<SheetInfo>
     */
    public function sheets(): array
    {
        $this->check();

        return $this->sheets ??= UserHandlers::aside($this->listSheets(...));
    }

    /**
     * The run reading the sheet `$which` names; null when this package
     * refuses the name, which the result says.
     */
    public function openRows(string|int $which): ?ReadRun
    {
        $this->check();
        if (is_string($which) && (!mb_check_encoding($which, 'UTF-8') || str_contains($which, "\0"))) {
            $this->fail(new Diagnostic('invalid_arg', 'a sheet name must be UTF-8 text and must not hold a NUL'));

            return null;
        }

        return UserHandlers::aside(function () use ($which): ReadRun {
            $run = ReadRun::start($this->cli, $this->path, $which);
            // Kept before aside() ends, where an exception of a signal handler drops what it returns.
            $this->runs[spl_object_id($run)] = $run;

            return $run;
        });
    }

    /**
     * The next row of `$run`; null at the end of the sheet, or when reading
     * it stopped short, which the result says. A run read to its end is kept
     * until {@see self::closeRows()} or {@see self::close()}, which end its CLI
     * when an exception of a signal handler leaves the wait for it.
     *
     * @throws ClosedException once the book is closed, and in a process forked from the one that started `$run`
     */
    public function nextRow(ReadRun $run): ?Row
    {
        $this->check();

        return UserHandlers::aside(fn(): ?Row => $this->advance($run));
    }

    private function advance(ReadRun $run): ?Row
    {
        $next = $run->next($this->zone);
        if ($next instanceof Row) {
            return $next;
        }
        if ($next instanceof Diagnostic) {
            $this->fail($next);
            $this->closeRows($run);

            return null;
        }
        $this->record($run->outcome());

        return null;
    }

    /** Stops `$run`, unless its end or the book's close did. */
    public function closeRows(ReadRun $run): void
    {
        UserHandlers::aside(function () use ($run): void {
            if (isset($this->runs[spl_object_id($run)])) {
                unset($this->runs[spl_object_id($run)]);
                $run->stop();
            }
        });
    }

    /**
     * Stops every run still open and removes the book's own file. It can be
     * called again, after an exception of a signal handler that came before
     * aside() held the signals left it with nothing done.
     */
    public function close(): void
    {
        UserHandlers::aside(function (): void {
            $this->closed = true;
            foreach ($this->runs as $run) {
                $run->stop();
            }
            $this->runs = [];
            $this->temporary?->remove();
        });
    }

    /**
     * `$value` on success: no error, and no diagnostic an error.
     *
     * @template T
     *
     * @param T $value
     *
     * @return Result<T>
     */
    public function result(mixed $value): Result
    {
        $diagnostics = $this->diagnostics;
        $errors = array_filter($diagnostics, static fn(Diagnostic $d): bool => $d->severity === 'error');
        if ($this->error !== null || $errors !== []) {
            return Result::failure($diagnostics, $this->error);
        }

        return Result::ok($value, $diagnostics);
    }

    /** @return list<SheetInfo> */
    private function listSheets(): array
    {
        [$status, $signal, $stdout, $stderr] = CliProcess::run($this->cli, ['sheets', '--format', 'json', '--', $this->path]);
        if (CliEnd::mayHoldResult($status, $signal, 1)) {
            try {
                $listing = CliJson::object($stdout);
                $report = CliJson::report($listing);
                $sheets = array_map(self::sheet(...), CliJson::objects($listing, 'sheets'));
                $this->record($report);

                return $sheets;
            } catch (\UnexpectedValueException) {
                // Exit 1 with no object is the host failing, below.
            }
        }
        $this->fail(CliDiagnostic::noResult($status, $signal, 'the sheets', trim($stdout), $stderr));

        return [];
    }

    private static function sheet(\stdClass $sheet): SheetInfo
    {
        return new SheetInfo(
            CliJson::int($sheet, 'index'),
            CliJson::string($sheet, 'name'),
            SheetKind::tryFrom(CliJson::string($sheet, 'kind')) ?? SheetKind::Unknown,
            SheetState::tryFrom(CliJson::string($sheet, 'state')) ?? SheetState::Unknown,
        );
    }

    /**
     * Keeps a run's error, unless one is kept, and its diagnostics but
     * those an earlier run gave as often.
     *
     * @param array{Diagnostic|null, list<array{string, Diagnostic}>}|Diagnostic $outcome a run's end, or why it has none
     */
    private function record(array|Diagnostic $outcome): void
    {
        if ($outcome instanceof Diagnostic) {
            $this->fail($outcome);

            return;
        }
        [$error, $diagnostics] = $outcome;
        if ($error !== null) {
            $this->fail($error);
        }
        $counted = [];
        foreach ($diagnostics as [$json, $diagnostic]) {
            $counted[$json] = ($counted[$json] ?? 0) + 1;
            if ($counted[$json] > ($this->kept[$json] ?? 0)) {
                $this->kept[$json] = $counted[$json];
                $this->diagnostics[] = $diagnostic;
            }
        }
    }

    /** The first failure is the one kept. */
    private function fail(Diagnostic $diagnostic): void
    {
        $this->error ??= $diagnostic;
    }
}
