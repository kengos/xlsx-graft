<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Cli;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SleepingCli;

/**
 * The handlers of an application that calls version(), Verifier, Viewer or
 * XlsxReader: a signal handler that throws while the call runs, and an error
 * handler that throws for every warning. No CLI and no temporary file is left.
 */
final class ReadSignalTest extends TestCase
{
    /** Calls that run the CLI once, each as PHP code. */
    private const VERSION = 'XlsxGraft\XlsxGraft::version()';
    private const VERIFY_BYTES = '(new XlsxGraft\Verifier(policy: ["maxEntries" => 5]))->verifyBytes("bytes")';
    private const TREE_BYTES = '(new XlsxGraft\Viewer())->treeBytes("bytes")';
    private const SHEETS = 'XlsxGraft\XlsxReader::openBytes("bytes", fn($book) => $book->sheets())';

    /** A call with the workbook at `$argv[1]`, as PHP code. */
    private const VERIFY = '(new XlsxGraft\Verifier())->verify($argv[1])';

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

    #[DataProvider('calls')]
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
    }

    #[DataProvider('callsThatStartTheCli')]
    public function testASignalWhileTheCliIsStartedEndsTheCli(string $call): void
    {
        putenv(Cli::ENV_VAR.'='.SleepingCli::make($this->dir, ''));

        $this->assertThrowsTheExceptionOfTheHandlerAndLeavesNothing($call, self::signalWhenLoaded('CliChild'));
    }

    /** @return iterable<string, array{string, string, string}> the call, the class that signals when it is loaded, and the exception of the handler */
    public static function exceptionsThatThePackageCatchesAsItsOwn(): iterable
    {
        yield 'verifyBytes, writing the workbook' => [self::VERIFY_BYTES, 'TemporaryFolder', 'RuntimeException'];
        yield 'treeBytes, writing the workbook' => [self::TREE_BYTES, 'TemporaryFolder', 'RuntimeException'];
        yield 'verify, reading the result' => [self::VERIFY, 'CliJson', 'UnexpectedValueException'];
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
    }

    #[DataProvider('callsThatWriteAFile')]
    public function testAnErrorHandlerThatThrowsDoesNotStopTheRemovalOfTheFiles(string $call): void
    {
        // The CLI removes the workbook, so the package fails to remove it, which raises a warning.
        // Its result holds what verify and tree print.
        $result = '{"ok":true,"error":null,"diagnostics":[],"complete":true,"relationshipsKnown":true,"relationships":[],"parts":[]}';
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
