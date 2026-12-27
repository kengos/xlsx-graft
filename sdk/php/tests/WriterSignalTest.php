<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Cli;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Processes;
use XlsxGraft\Tests\Support\WriteCli;

/**
 * A signal handler that runs while Writer is at work: while it writes the files
 * that the CLI reads, sends ops, waits for the CLI to save, and cleans up. The
 * handler throws, calls exit() or uses a Writer of its own.
 */
final class WriterSignalTest extends TestCase
{
    /**
     * PHP code for a child process: once $signalNow is true, the next aside()
     * of the package sends SIGALRM before it holds the signals, so the signal
     * handler runs at once. The package calls the function defined here in
     * place of PHP's own one, and aside() asks it for pcntl_async_signals first.
     */
    private const SIGNAL_NOW = <<<'PHP'
        $signalNow = false;
        eval(<<<'CODE'
            namespace XlsxGraft;
            function function_exists(string $name): bool
            {
                if ($GLOBALS['signalNow'] && $name === 'pcntl_async_signals') {
                    $GLOBALS['signalNow'] = false;
                    posix_kill(getmypid(), SIGALRM);
                }

                return \function_exists($name);
            }
            CODE);

        PHP;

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

    public function testAnExceptionWhileTheCliSavesIsThrownOnceTheCliHasEnded(): void
    {
        $this->useCliThatSignalsBeforeItSaves();
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $limit = new DomainException('time limit');
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, fn() => throw $limit);
            try {
                (new XlsxGraft\Writer())->create($argv[1], fn() => null);
            } catch (DomainException $e) {
                $running = XlsxGraft\Tests\Support\Processes::withArgument('--output='.$argv[1]);
                echo json_encode([$e === $limit, count($running), is_file($argv[1])]);
            }
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([0, '[true,0,true]', ''], [$status, $stdout, $stderr]);
    }

    public function testExitWhileTheCliSavesEndsPhpOnceTheCliHasEnded(): void
    {
        $this->useCliThatSignalsBeforeItSaves();
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, fn() => exit(5));
            (new XlsxGraft\Writer())->create($argv[1], fn() => null);
            echo 'create returned';
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([5, '', ''], [$status, $stdout, $stderr]);
        self::assertSame([], Processes::withArgument($this->dir));
        self::assertFileExists("{$this->dir}/out.xlsx");
    }

    public function testASignalHandlerRunsWhileTheCliSaves(): void
    {
        $this->useCliThatSignalsBeforeItSaves();
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $saved = null;
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, function () use ($argv, &$saved) {
                $saved = is_file($argv[1]);
            });
            (new XlsxGraft\Writer())->create($argv[1], fn() => null);
            echo json_encode([$saved, is_file($argv[1])]);
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([0, '[false,true]', ''], [$status, $stdout, $stderr]);
    }

    public function testAnExceptionOfASignalHandlerWhileTheCleanupWaitsIsThrownOnceTheCliHasEndedAndTheFolderIsRemoved(): void
    {
        putenv(Cli::ENV_VAR.'='.WriteCli::recording($this->dir, 'kill -ALRM $PPID; sleep 1; exit 1;'));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            // The trace of the exception that the handler makes then holds the arguments of each call, the run of
            // the session among them. The destructor of the run, which cleans up too, does not run while $e is held.
            ini_set('zend.exception_ignore_args', '0');
            $ofBuild = new LogicException('of build');
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, fn() => throw new DomainException('time limit'));
            try {
                (new XlsxGraft\Writer())->createBytes(fn() => throw $ofBuild);
            } catch (Exception $e) {
                $running = XlsxGraft\Tests\Support\Processes::withArgument(getenv('XLSX_GRAFT_CLI'));
                $folders = glob(sys_get_temp_dir().'/xlsx-graft-*');
                echo json_encode([$e->getMessage(), $e->getPrevious() === $ofBuild, count($running), count($folders)]);
            }
            PHP);

        self::assertSame([0, '["time limit",true,0,0]', ''], [$status, $stdout, $stderr]);
    }

    /** @return iterable<string, array{string, string|null}> how the session ends, and the message of the exception that `build` throws */
    public static function endsOfASession(): iterable
    {
        yield 'build throws' => ['throw', 'of build'];
        yield 'the CLI saves the workbook' => ['save', null];
    }

    #[DataProvider('endsOfASession')]
    public function testAnExceptionOfASignalHandlerBeforeTheCleanupHoldsTheSignalsLeavesNothing(string $end, ?string $ofBuild): void
    {
        putenv(Cli::ENV_VAR.'='.WriteCli::recording($this->dir));
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, self::SIGNAL_NOW.<<<'PHP'
            // The trace of the exception then holds the run of the session, so the destructor of the run, which cleans
            // up too, does not run while $e is held.
            ini_set('zend.exception_ignore_args', '0');
            // The package loads this class when it reads the result of a session, its last step before the cleanup.
            spl_autoload_register(function ($name) use (&$signalNow) {
                if ($name === 'XlsxGraft\WriteReport') {
                    $signalNow = true;
                }
            }, prepend: true);
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, fn() => throw new DomainException('time limit'));
            try {
                (new XlsxGraft\Writer())->createBytes(function () use ($argv, &$signalNow) {
                    if ($argv[1] === 'throw') {
                        // The cleanup is the next step of the package.
                        $signalNow = true;
                        throw new LogicException('of build');
                    }
                });
                echo 'createBytes returned';
            } catch (Exception $e) {
                $running = XlsxGraft\Tests\Support\Processes::withArgument(getenv('XLSX_GRAFT_CLI'));
                $folders = glob(sys_get_temp_dir().'/xlsx-graft-*');
                echo json_encode([$e->getMessage(), $e->getPrevious()?->getMessage(), count($running), count($folders)]);
            }
            PHP, [$end]);

        self::assertSame([0, json_encode(['time limit', $ofBuild, 0, 0]), ''], [$status, $stdout, $stderr]);
    }

    public function testAnExceptionOfASignalHandlerBeforeTheCleanupAfterExitInBuildLeavesNothing(): void
    {
        putenv(Cli::ENV_VAR.'='.WriteCli::recording($this->dir));
        [$status, $stdout] = ChildPhp::run($this->dir, self::SIGNAL_NOW.<<<'PHP'
            // After exit() only the destructor of the run cleans up.
            pcntl_async_signals(true);
            pcntl_signal(SIGALRM, function () {
                echo 'time limit';
                throw new DomainException('time limit');
            });
            (new XlsxGraft\Writer())->createBytes(function () use (&$signalNow) {
                $signalNow = true;
                exit(5);
            });
            PHP);

        // PHP reports the exception as uncaught, with the status 255.
        self::assertSame([255, 'time limit'], [$status, $stdout]);
        self::assertSame([], Processes::withArgument("{$this->dir}/"));
        self::assertSame([], glob("{$this->dir}/xlsx-graft-*"));
    }

    public function testASignalHandlerThatUsesAnotherWriterWhileASendWaitsDoesNotStopTheSession(): void
    {
        // The CLI reads nothing before its last signal, so the send waits until then.
        $slow = Engine::fakeCli($this->dir, 'for n in 1 2 3 4; do sleep 0.15; kill -USR1 $PPID; done; sleep 0.15; exec '.escapeshellarg($this->cli).' "$@"');
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $other = new XlsxGraft\Writer();
            putenv("XLSX_GRAFT_CLI={$argv[1]}");
            $writer = new XlsxGraft\Writer();
            $stoppedInHandler = null;
            pcntl_async_signals(true);
            // With restart_syscalls false, a signal can end an fwrite() that has written nothing.
            pcntl_signal(SIGUSR1, function () use ($other, $argv, &$stoppedInHandler) {
                $other->create($argv[2], function ($book) use (&$stoppedInHandler) {
                    $book->rawOp(['op' => 'nope']);
                    $stoppedInHandler = $book->stopped();
                });
            }, false);
            $result = $writer->create($argv[3], function ($book) use (&$stopped) {
                $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
                $stopped = $book->stopped();
            });
            echo json_encode([$stoppedInHandler, $stopped, $result->success, is_file($argv[3])]);
            PHP, [$slow, "{$this->dir}/other.xlsx", "{$this->dir}/out.xlsx"]);

        self::assertSame([0, '[true,false,true,true]', ''], [$status, $stdout, $stderr]);
    }

    public function testAnExceptionWhileATemporaryFileIsWrittenIsThrownAndNotAnIoError(): void
    {
        // PHP's temporary directory is on a stream wrapper, whose write throws an exception that is not the package's own.
        [$status, $stdout, $stderr] = ChildPhp::run('throwing://tmp', <<<'PHP'
            stream_wrapper_register('throwing', get_class(new class {
                public $context;
                public function mkdir() { return true; }
                public function stream_open() { return true; }
                public function stream_write() { throw new RuntimeException('of a signal handler'); }
                public function dir_opendir() { return false; }
                public function rmdir($path) { echo 'removed ', strlen($path), ' '; return true; }
            }));
            try {
                (new XlsxGraft\Writer())->openBytes('PK', fn() => print 'build was called');
                echo 'openBytes returned';
            } catch (RuntimeException $e) {
                echo get_class($e), ' ', $e->getMessage();
            }
            PHP);

        // The path removed is throwing://tmp/xlsx-graft- and 16 random digits.
        self::assertSame([0, 'removed 42 RuntimeException of a signal handler', ''], [$status, $stdout, $stderr]);
    }

    /**
     * A CLI that reads its whole input, sends SIGALRM to the PHP that waits for
     * it, and writes the workbook a second later.
     */
    private function useCliThatSignalsBeforeItSaves(): void
    {
        putenv(Cli::ENV_VAR.'='.WriteCli::recording($this->dir, 'kill -ALRM $PPID; sleep 1; echo saved > "${4#--output=}";'));
    }
}
