<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Workbook;

/**
 * What the calls return in an application that takes the exit status of the
 * CLI: PHP cannot read how the CLI ended when the application ignores SIGCHLD
 * or waits for its child processes itself (docs/sdk.md § Running the CLI).
 */
final class UnreadEndTest extends TestCase
{
    private const IGNORES_SIGCHLD = 'pcntl_signal(SIGCHLD, SIG_IGN);';

    private const UNREAD = "the CLI's exit status could not be read (the application ignores SIGCHLD, or waits for its child processes itself)";

    private string $dir;

    protected function setUp(): void
    {
        Engine::cli();
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testAResultTheCliPrintedWholeIsTheResultWhenSigchldIsIgnored(): void
    {
        $path = Workbook::write($this->dir, [Workbook::worksheet('Data', '<row r="1"><c r="A1"><v>3</v></c></row>')]);
        $results = $this->results(self::IGNORES_SIGCHLD.<<<'PHP'
            echo json_encode([
                XlsxGraft\XlsxGraft::version(),
                (new XlsxGraft\Verifier())->verify($argv[1]),
                (new XlsxGraft\Viewer())->tree($argv[1])->success,
                (new XlsxGraft\Viewer())->describeSheet($argv[1], range: 'A1')->value->rows[0]->cells[0]->value,
                XlsxGraft\XlsxReader::open($argv[1], fn($book) => array_column($book->sheets(), 'name')),
                XlsxGraft\XlsxReader::open($argv[1], fn($book) => array_column(iterator_to_array($book->sheet()->rows(), false), 'values')),
                str_starts_with((new XlsxGraft\Writer())->createBytes(fn($book) => $book->rawOp(['op' => 'addSheet', 'name' => 'S']))->value->workbook, 'PK'),
            ], JSON_PRESERVE_ZERO_FRACTION);
            PHP, [$path]);

        self::assertSame([
            self::ok(Engine::version()),
            self::ok(null),
            true,
            3.0,
            self::ok(['Data']),
            self::ok([[3.0]]),
            true,
        ], $results);
    }

    public function testAFailureTheEnginePrintedIsTheResultWhenSigchldIsIgnored(): void
    {
        $results = $this->results(self::IGNORES_SIGCHLD.<<<'PHP'
            $verified = (new XlsxGraft\Verifier())->verifyBytes('not a zip');
            $read = XlsxGraft\XlsxReader::openBytes('not a zip', fn($book) => $book->sheets());
            echo json_encode([$verified->success, $verified->error, array_column($verified->diagnostics, 'code'), $read->success, $read->error?->code]);
            PHP);

        self::assertSame([false, null, ['not_a_zip'], false, 'workbook_unreadable'], $results);
    }

    public function testAResultIsTheResultWhenAHandlerOfSigchldWaitsForTheCliFirst(): void
    {
        $results = $this->results(<<<'PHP'
            $reaped = 0;
            pcntl_async_signals(true);
            pcntl_signal(SIGCHLD, function () use (&$reaped) {
                while (pcntl_waitpid(-1, $status, WNOHANG) > 0) {
                    $reaped++;
                }
            });
            $verifier = new XlsxGraft\Verifier();
            $succeeded = 0;
            for ($i = 0; $i < 10; $i++) {
                $succeeded += (int) $verifier->verify($argv[1])->success;
            }
            // Not always 10: proc_get_status() can read the exit status before the handler runs.
            echo json_encode([$succeeded, $reaped > 0]);
            PHP, [Engine::fixture('table.xlsx')]);

        self::assertSame([10, true], $results);
    }

    /** @return iterable<string, array{0: string, 1: string, 2?: string}> what the CLI runs, the message and the detail */
    public static function withoutAResult(): iterable
    {
        yield 'nothing' => ['exit 0', self::UNREAD];
        yield 'nothing but a reason on stderr' => ['echo "xlsx-graft: broken" >&2; exit 1', self::UNREAD.': xlsx-graft: broken'];
        yield 'a reason on two lines' => ['printf "a\nb\n" >&2; exit 1', self::UNREAD.': a b', self::UNREAD.": a\nb"];
        yield 'an object cut short' => ['printf \'{"version":"0.0.0","ok":true,"error":nu\'', self::UNREAD];
    }

    #[DataProvider('withoutAResult')]
    public function testACliThatPrintedNoWholeResultIsExitStatusThatSaysTheStatusCouldNotBeRead(string $body, string $message, ?string $detail = null): void
    {
        $results = $this->results(self::IGNORES_SIGCHLD.<<<'PHP'
            putenv("XLSX_GRAFT_CLI={$argv[1]}");
            echo json_encode([
                XlsxGraft\XlsxGraft::version()->diagnostics,
                (new XlsxGraft\Verifier())->verify('book.xlsx')->error,
                (new XlsxGraft\Viewer())->tree('book.xlsx')->error,
                XlsxGraft\XlsxReader::open('book.xlsx', fn($book) => $book->sheets())->error,
                XlsxGraft\XlsxReader::open('book.xlsx', fn($book) => iterator_to_array($book->sheet()->rows()))->error,
            ]);
            PHP, [Engine::fakeCli($this->dir, $body)]);

        $expected = self::exitStatus($message, $detail);
        self::assertSame([[$expected], $expected, $expected, $expected, $expected], $results);
    }

    public function testARequestTheCliRefusesIsExitStatusWhenSigchldIsIgnored(): void
    {
        $results = $this->results(self::IGNORES_SIGCHLD.<<<'PHP'
            $error = (new XlsxGraft\Viewer())->describeSheet($argv[1], range: 'nope')->error;
            echo json_encode([$error->code, $error->message]);
            PHP, [Engine::fixture('table.xlsx')]);

        self::assertSame(['exit_status', self::UNREAD.': xlsx-graft: --range "nope" is not a range of cells such as A1:H50 (columns A to XFD, rows 1 to 1048576)'], $results);
    }

    /**
     * The JSON array that `$code` prints in a PHP process of its own.
     *
     * @param list<string> $arguments
     *
     * @return list<mixed>
     */
    private function results(string $code, array $arguments = []): array
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, $code, $arguments);
        self::assertSame([0, ''], [$status, $stderr]);

        /** @var list<mixed> */
        return json_decode($stdout, true, flags: JSON_THROW_ON_ERROR);
    }

    /** @return array<string, mixed> a successful result as JSON */
    private static function ok(mixed $value): array
    {
        return ['success' => true, 'value' => $value, 'diagnostics' => [], 'error' => null];
    }

    /** @return array<string, mixed> an `exit_status` diagnostic as JSON */
    private static function exitStatus(string $message, ?string $detail): array
    {
        return ['code' => 'exit_status', 'message' => $message, 'severity' => 'error', 'args' => [], 'location' => [], 'decidedBy' => null, 'fix' => null, 'detail' => $detail];
    }
}
