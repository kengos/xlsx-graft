<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\Cli;
use XlsxGraft\Result;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SleepingCli;
use XlsxGraft\XlsxReader;

/**
 * The handlers of an application that calls version(), Verifier, Viewer or
 * XlsxReader: a signal handler that throws while the call runs, and an error
 * handler that throws for every warning. No CLI and no temporary file is left.
 * Also a signal that cuts a read of the CLI's output short, and a read of rows
 * that the caller stops.
 */
final class ReadSignalTest extends TestCase
{
    /** Calls that run the CLI once, each as PHP code. */
    private const VERSION = 'XlsxGraft\XlsxGraft::version()';
    private const VERIFY_BYTES = '(new XlsxGraft\Verifier(policy: ["maxEntries" => 5]))->verifyBytes("bytes")';
    private const TREE_BYTES = '(new XlsxGraft\Viewer())->treeBytes("bytes")';
    private const SHEETS = 'XlsxGraft\XlsxReader::openBytes("bytes", fn($book) => $book->sheets())';
    private const ROWS = 'XlsxGraft\XlsxReader::openBytes("bytes", fn($book) => iterator_to_array($book->sheet()->rows()))';

    /** Calls with the workbook at `$argv[1]`, each as PHP code. */
    private const VERIFY = '(new XlsxGraft\Verifier())->verify($argv[1])';
    private const SHEETS_OF_PATH = 'XlsxGraft\XlsxReader::open($argv[1], fn($book) => $book->sheets())';
    private const ROWS_OF_PATH = 'XlsxGraft\XlsxReader::open($argv[1], fn($book) => iterator_to_array($book->sheet()->rows()))';

    /** The end line of `read` for a sheet it read to its end. */
    private const END = '{"ok":true,"sheet":{"index":0,"name":"Data"},"rows":1,"error":null,"diagnostics":[]}';

    /** PHP code that sets an error handler that throws for every warning, one that `@` suppresses too. */
    private const THROWING_ERROR_HANDLER = 'set_error_handler(fn($level, $message) => throw new ErrorException($message));';

    private string $cli;

    private string $dir;

    protected function setUp(): void
    {
        $this->cli = Engine::cli();
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        putenv(Cli::ENV_VAR.'='.$this->cli);
        Engine::removeDir($this->dir);
    }

    /** @return iterable<string, array{string}> */
    public static function calls(): iterable
    {
        yield 'version' => [self::VERSION];
        yield 'verifyBytes' => [self::VERIFY_BYTES];
        yield 'treeBytes' => [self::TREE_BYTES];
        yield 'sheets' => [self::SHEETS];
    }

    #[DataProvider('calls')]
    public function testAnExceptionOfASignalHandlerWhileTheCliRunsEndsTheCliAndIsThrown(string $call): void
    {
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing($call);
    }

    public function testTheCliIsEndedInAnApplicationThatIgnoresSigterm(): void
    {
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(self::VERIFY_BYTES, 'pcntl_signal(SIGTERM, SIG_IGN);');
    }

    /** @return iterable<string, array{string}> */
    public static function callsAndRows(): iterable
    {
        yield from self::calls();
        yield 'rows' => [self::ROWS];
    }

    #[DataProvider('callsAndRows')]
    public function testAnErrorHandlerThatThrowsDoesNotHideThatTheCliCannotBeRun(string $call): void
    {
        putenv(Cli::ENV_VAR."={$this->dir}/missing");
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::THROWING_ERROR_HANDLER.<<<PHP
            try {
                {$call};
                echo 'no exception';
            } catch (Exception \$e) {
                echo json_encode([get_class(\$e), glob(sys_get_temp_dir().'/xlsx-graft-*')]);
            }
            PHP);

        self::assertSame([0, '["XlsxGraft\\\\CliNotFoundException",[]]', ''], [$status, $stdout, $stderr]);
    }

    /** @return iterable<string, array{string}> */
    public static function callsThatStartTheCli(): iterable
    {
        yield 'verify' => [self::VERIFY];
        yield 'sheets' => [self::SHEETS];
        yield 'rows' => [self::ROWS];
    }

    #[DataProvider('callsThatStartTheCli')]
    public function testASignalWhileTheCliIsStartedEndsTheCli(string $call): void
    {
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, ''));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing($call, self::signalWhenLoaded('CliChild'));
    }

    public function testAnExceptionOfASignalHandlerOnceTheRowsWereReadEndsTheCli(): void
    {
        // The CLI closes its stdout first, so the package reads no more and waits for the CLI to end.
        $first = 'echo '.escapeshellarg(self::END).'; exec >&-; '.SleepingCli::SIGNAL;
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, $first));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(self::ROWS);
    }

    public function testAnExceptionOfASignalHandlerWhileTheRowsAfterALineThatIsNoJsonAreReadEndsTheCli(): void
    {
        // The package reads the output to its end after such a line. The CLI prints rows for 10 seconds.
        $row = '{"row":1,"cells":[]}';
        $first = 'echo starting; sleep 0.1; '.SleepingCli::SIGNAL." exec timeout 10 yes '{$row}';";
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, $first));

        // An exception of the type that the package catches for such a line.
        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(self::ROWS, "\$thrown = new UnexpectedValueException('time limit');");
    }

    public function testAnExceptionOfASignalHandlerThatCutsTheReadOfARowShortEndsTheCli(): void
    {
        $first = 'printf "{"; for n in 1 2 3 4 5 6 7 8 9 10; do '.SleepingCli::SIGNAL.' sleep 0.1; done;';
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, $first));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(
            self::ROWS,
            'pcntl_signal(SIGALRM, function () use (&$thrown) { throw $thrown; }, false);',
        );
    }

    /** @return iterable<string, array{string}> what the callback does with the rows it began */
    public static function endsOfACallback(): iterable
    {
        yield 'returns with the rows open' => ['keep'];
        yield 'stops the rows' => ['stop'];
    }

    #[DataProvider('endsOfACallback')]
    public function testAnExceptionOfASignalHandlerAsTheCallbackEndsLeavesNothing(string $rows): void
    {
        // Another process sends a signal at about the time when the callback ends, for each of 200 books. Some of the
        // signals come when the book starts to close and the signal handlers are not held yet.
        $seconds = '30.'.random_int(100_000, 999_999);
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, "echo '{\"row\":1,\"cells\":[]}'; exec sleep {$seconds}"));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $received = false;
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, function () use (&$received) {
                $received = true;
                throw new DomainException('time limit');
            });
            [$ours, $theirs] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
            $wait = function (int $nanoseconds) {
                for ($end = hrtime(true) + $nanoseconds; hrtime(true) < $end;);
            };
            $parent = getmypid();
            $sender = pcntl_fork();
            if ($sender === 0) {
                fclose($ours);
                // It reads without a wait, as a process that waits is woken long after the callback has ended.
                stream_set_blocking($theirs, false);
                while (!feof($theirs)) {
                    if (fread($theirs, 1) === 'x') {
                        $wait(random_int(0, 20_000));
                        posix_kill($parent, SIGUSR1);
                    }
                }
                posix_kill(getmypid(), SIGKILL);
            }
            fclose($theirs);
            $thrown = 0;
            $running = [];
            // The time limit is for a package that waits for each CLI to end by itself.
            for ($i = 0, $limit = hrtime(true) + 100e9; $i < 200 && $running === [] && hrtime(true) < $limit; $i++) {
                $received = false;
                try {
                    XlsxGraft\XlsxReader::openBytes('bytes', function ($book) use (&$rows, $ours, $wait, $argv) {
                        // Kept outside the callback, the generator is not dropped, so its CLI runs until the book closes.
                        $rows = $book->sheet()->rows();
                        $rows->current();
                        fwrite($ours, 'x');
                        $wait(20_000);
                        if ($argv[1] === 'stop') {
                            $rows = null;
                        }
                    });
                    for ($end = hrtime(true) + 10e9; !$received && hrtime(true) < $end;) {
                        usleep(100);
                    }
                } catch (DomainException) {
                    $thrown++;
                }
                $running = XlsxGraft\Tests\Support\Processes::withArgument("sleep\0{$argv[2]}");
            }
            fclose($ours);
            pcntl_waitpid($sender, $ended);
            echo json_encode([$thrown, count($running), count(glob(sys_get_temp_dir().'/xlsx-graft-*'))]);
            PHP, [$rows, $seconds]);

        self::assertSame([0, '[200,0,0]', ''], [$status, $stdout, $stderr]);
    }

    /** @return iterable<string, array{string, string, string}> the call, the class that signals when it is loaded, and the exception of the handler */
    public static function exceptionsThatThePackageCatchesAsItsOwn(): iterable
    {
        yield 'verifyBytes, writing the workbook' => [self::VERIFY_BYTES, 'TemporaryFolder', 'RuntimeException'];
        yield 'treeBytes, writing the workbook' => [self::TREE_BYTES, 'TemporaryFolder', 'RuntimeException'];
        yield 'openBytes, writing the workbook' => [self::SHEETS, 'TemporaryFolder', 'RuntimeException'];
        yield 'verify, reading the result' => [self::VERIFY, 'CliJson', 'UnexpectedValueException'];
        yield 'sheets, reading the result' => [self::SHEETS_OF_PATH, 'CliJson', 'UnexpectedValueException'];
        yield 'rows, reading a row' => [self::ROWS_OF_PATH, 'CellValues', 'UnexpectedValueException'];
    }

    #[DataProvider('exceptionsThatThePackageCatchesAsItsOwn')]
    public function testAnExceptionOfASignalHandlerIsNotReadAsAFailureOfThePackage(string $call, string $class, string $exception): void
    {
        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(
            $call,
            "\$thrown = new {$exception}('time limit'); ".self::signalWhenLoaded($class),
        );
    }

    /** @return iterable<string, array{string}> */
    public static function callsThatWriteAFile(): iterable
    {
        yield 'verifyBytes' => [self::VERIFY_BYTES];
        yield 'treeBytes' => [self::TREE_BYTES];
        yield 'sheets' => [self::SHEETS];
    }

    #[DataProvider('callsThatWriteAFile')]
    public function testAnErrorHandlerThatThrowsDoesNotStopTheRemovalOfTheFiles(string $call): void
    {
        // The CLI removes the workbook, so the package fails to remove it, which raises a warning.
        // Its result holds what verify, tree and sheets print.
        $result = '{"ok":true,"error":null,"diagnostics":[],"complete":true,"relationshipsKnown":true,"relationships":[],"parts":[],"sheets":[]}';
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'for path; do :; done; rm "$path" && echo '.escapeshellarg($result)));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::THROWING_ERROR_HANDLER.<<<PHP
            \$result = {$call};
            echo json_encode([\$result->success, \$result->error, glob(sys_get_temp_dir().'/xlsx-graft-*')]);
            PHP);

        self::assertSame([0, '[true,null,[]]', ''], [$status, $stdout, $stderr]);
    }

    public function testAnErrorHandlerThatThrowsDoesNotRunForADirectoryOfPathOutsideOpenBasedir(): void
    {
        putenv(Cli::ENV_VAR);
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::THROWING_ERROR_HANDLER.<<<'PHP'
            putenv('PATH=/usr/bin');
            ini_set('open_basedir', $argv[1].PATH_SEPARATOR.sys_get_temp_dir());
            try {
                new XlsxGraft\Verifier();
                echo 'no exception';
            } catch (Exception $e) {
                echo get_class($e);
            }
            PHP, [Engine::PACKAGE_ROOT]);

        self::assertSame([0, 'XlsxGraft\CliNotFoundException', ''], [$status, $stdout, $stderr]);
    }

    public function testSignalsThatCutTheReadOfARowShortDoNotFailIt(): void
    {
        // PHP goes on by itself with a read that one signal cut, so the row is longer than one read of PHP and the
        // CLI sends several signals in the middle of it.
        $row = '{"row":1,"cells":['.implode(',', array_fill(0, 2_000, '{"type":"number","value":1.5}'))."]}\n";
        putenv(Cli::ENV_VAR.'='.$this->cliThatSignalsInTheMiddleOf($row, self::END."\n"));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::signalsThatCutAReadShort().<<<'PHP'
            $result = XlsxGraft\XlsxReader::open('book.xlsx', fn($book) => iterator_to_array($book->sheet()->rows()));
            echo json_encode([$result->error, array_map(fn($row) => [count($row->values), array_sum($row->values)], $result->value ?? [])]);
            PHP);

        self::assertSame([0, '[null,[[2000,3000]]]', ''], [$status, $stdout, $stderr]);
    }

    public function testSignalsWhileTheVersionIsReadDoNotFailIt(): void
    {
        putenv(Cli::ENV_VAR.'='.$this->cliThatSignalsInTheMiddleOf('{"version":"1.2.3"}'));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::signalsThatCutAReadShort().<<<'PHP'
            $result = XlsxGraft\XlsxGraft::version();
            echo json_encode([$result->value, $result->diagnostics]);
            PHP);

        self::assertSame([0, '["1.2.3",[]]', ''], [$status, $stdout, $stderr]);
    }

    public function testStoppingEarlyEndsACliThatPrintsNothingMore(): void
    {
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, 'echo \'{"row":7,"cells":[]}\';'));
        $started = hrtime(true);
        $result = XlsxReader::open('book.xlsx', function (Book $book): int {
            foreach ($book->sheet()->rows() as $row) {
                break;
            }
            self::assertFalse(SleepingCli::runs($this->dir), 'the CLI ends before the callback goes on');

            return $row->number ?? 0;
        });

        self::assertLessThan(5e9, hrtime(true) - $started);
        self::assertEquals(Result::ok(7), $result);
        self::assertFalse(SleepingCli::runs($this->dir));
    }

    public function testStoppingEarlyWhereProcTerminateIsDisabledEndsACliThatStillPrints(): void
    {
        // The CLI prints rows for 10 seconds, or until it cannot write one.
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'exec timeout 10 yes \'{"row":7,"cells":[]}\''));
        $started = hrtime(true);
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $result = XlsxGraft\XlsxReader::open('book.xlsx', function ($book) {
                foreach ($book->sheet()->rows() as $row) {
                    return $row->number;
                }
            });
            echo json_encode([$result->value, $result->error]);
            PHP, disabled: 'proc_terminate');

        self::assertLessThan(5e9, hrtime(true) - $started);
        self::assertSame([0, '[7,null]', ''], [$status, $stdout, $stderr]);
    }

    /** PHP code that takes SIGUSR1 and has it cut a read short (`restart_syscalls` false). */
    private static function signalsThatCutAReadShort(): string
    {
        return 'pcntl_async_signals(true); pcntl_signal(SIGUSR1, fn() => null, false);';
    }

    /**
     * A CLI that prints the first half of `$text`, sends SIGUSR1 to the PHP
     * that reads it five times, and prints the second half and `$then`.
     */
    private function cliThatSignalsInTheMiddleOf(string $text, string $then = ''): string
    {
        $half = intdiv(strlen($text), 2);
        file_put_contents("{$this->dir}/first", substr($text, 0, $half));
        file_put_contents("{$this->dir}/second", substr($text, $half).$then);

        return Engine::fakeCli($this->dir, 'cd "$(dirname "$0")"; cat first; for n in 1 2 3 4 5; do sleep 0.05; kill -USR1 $PPID; done; sleep 0.05; cat second');
    }

    /** PHP code that sends SIGALRM to its own process while the class `$class` of the package is loaded. */
    private static function signalWhenLoaded(string $class): string
    {
        return "spl_autoload_register(function (\$name) { \$name === 'XlsxGraft\\{$class}' && posix_kill(getmypid(), SIGALRM); }, prepend: true);";
    }

    /**
     * Asserts that `$call` throws, before the CLI would end by itself, the
     * exception that the handler of SIGALRM throws, and that no CLI runs and
     * no temporary file is left then. The PHP code `$before` runs first, and
     * may set `$thrown`, that exception, to another one.
     */
    private function assertThrowsTheExceptionOfTheHandlerAndLeavesNothing(string $call, string $before = ''): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<PHP
            // The trace of an exception then holds the arguments of each call, the objects of the package among them.
            ini_set('zend.exception_ignore_args', '0');
            \$thrown = new DomainException('time limit');
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, function () use (&\$thrown) { throw \$thrown; });
            {$before}
            \$started = hrtime(true);
            try {
                {$call};
                echo 'no exception';
            } catch (Exception \$e) {
                echo json_encode([
                    'the exception of the handler' => \$e === \$thrown,
                    'under 5 seconds' => hrtime(true) - \$started < 5e9,
                    'the CLI runs' => XlsxGraft\\Tests\\Support\\SleepingCli::runs(sys_get_temp_dir()),
                    'folders' => count(glob(sys_get_temp_dir().'/xlsx-graft-*')),
                ]);
            }
            PHP, [Engine::fixture('table.xlsx')]);

        self::assertSame(
            [0, '{"the exception of the handler":true,"under 5 seconds":true,"the CLI runs":false,"folders":0}', ''],
            [$status, $stdout, $stderr],
        );
    }
}
