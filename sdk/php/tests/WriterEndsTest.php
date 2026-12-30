<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\Cli;
use XlsxGraft\CliNotFoundException;
use XlsxGraft\ClosedException;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\SheetInfo;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Processes;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\WriteOutput;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;
use XlsxGraft\XlsxReader;

/**
 * How a call of Writer ends when the session is not saved: what `build` threw
 * or returned, exit(), a fatal error, a fork, a CLI that cannot start or gives no
 * result, and a user error handler that throws. No file or process is left, and
 * no temporary folder but by a fatal error.
 */
final class WriterEndsTest extends TestCase
{
    use SameValue;

    private const OF_ANOTHER_PROCESS = 'the write session belongs to the process that made it, not to this one, which was forked from it: end this process with exit()';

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

    public function testAnExceptionOfBuildIsThrownAsTheSameInstanceAndNothingIsSaved(): void
    {
        $thrown = new \DomainException('of the caller');
        try {
            (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use ($thrown): void {
                $book->rawOp(['op' => 'addSheet', 'name' => 'S']);

                throw $thrown;
            });
            self::fail('no exception');
        } catch (\DomainException $e) {
            self::assertSame($thrown, $e);
        }

        self::assertSame([], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    /** @return iterable<string, array{callable(WriteSession): mixed, string}> */
    public static function refusedBuilds(): iterable
    {
        yield 'a generator' => [
            static function (WriteSession $book): \Generator {
                $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
                yield 1;
            },
            'build returned a Generator, so nothing was saved: its body was not run, because create calls build as a plain function. Write the ops in a build without yield',
        ];
        yield 'an object with a then method' => [
            static fn(WriteSession $book): object => new class {
                public function then(): void {}
            },
            'build returned an object with a then method, so nothing was saved: create saves when build returns. Wait inside build for the work the object stands for',
        ];
    }

    /** @param callable(WriteSession): mixed $build */
    #[DataProvider('refusedBuilds')]
    public function testABuildWhoseWorkIsNotDoneWhenItReturnsThrowsAndNothingIsSaved(callable $build, string $message): void
    {
        try {
            (new Writer())->create("{$this->dir}/out.xlsx", $build);
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame($message, $e->getMessage());
        }

        self::assertSame([], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    public function testTheExceptionOfAGeneratorNamesTheEntry(): void
    {
        $writer = new Writer();
        $build = static fn(): \Generator => yield 1;
        foreach ([
            'createBytes' => static fn() => $writer->createBytes($build),
            'open' => static fn() => $writer->open('in.xlsx', 'out.xlsx', $build),
            'openBytes' => static fn() => $writer->openBytes('PK', $build),
        ] as $entry => $call) {
            try {
                $call();
                self::fail("{$entry} took a generator");
            } catch (\InvalidArgumentException $e) {
                self::assertStringContainsString("because {$entry} calls build as a plain function", $e->getMessage());
            }
        }
    }

    public function testASessionUsedAfterBuildReturnedThrows(): void
    {
        $kept = null;
        (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$kept): void {
            $kept = $book;
        });
        self::assertInstanceOf(WriteSession::class, $kept);

        foreach ([static fn() => $kept->rawOp(['op' => 'addSheet']), static fn() => $kept->stopped()] as $use) {
            try {
                $use();
                self::fail('no ClosedException');
            } catch (ClosedException $e) {
                self::assertSame('the write session has ended: use it only inside build', $e->getMessage());
                self::assertNull($e->getPrevious());
            }
        }
    }

    public function testExitInBuildSavesNothingAndLeavesNoFolderAndNoProcess(): void
    {
        mkdir("{$this->dir}/tmp");
        [$status, $stdout, $stderr] = ChildPhp::run("{$this->dir}/tmp", <<<'PHP'
            $in = file_get_contents($argv[1]);
            (new XlsxGraft\Writer(['max_entries' => 10000]))->openBytes($in, function ($book) {
                $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
                echo $book->stopped() ? 'stopped' : 'open', ' ', count(glob(sys_get_temp_dir().'/xlsx-graft-*/*')), ' files';
                exit(7);
            });
            PHP, [Engine::fixture('table.xlsx')]);

        self::assertSame([7, 'open 2 files', ''], [$status, $stdout, $stderr]);
        self::assertSame([], self::entries("{$this->dir}/tmp"));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    public function testAFatalErrorInBuildSavesNothingAndLeavesNoProcess(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            (new XlsxGraft\Writer())->create($argv[1], function ($book) {
                $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
                echo $book->stopped() ? 'stopped' : 'open';
                ini_set('memory_limit', '16M');
                str_repeat('x', 1 << 30);
            });
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([255, 'open'], [$status, $stdout]);
        self::assertStringContainsString('Allowed memory size of 16777216 bytes exhausted', $stderr);
        // Nothing waits for the CLI after a fatal error: it ends by itself when it finds its input closed.
        for ($i = 0; $i < 1000 && Processes::withArgument($this->dir) !== []; $i++) {
            usleep(10000);
        }
        self::assertSame([], Processes::withArgument($this->dir));
        self::assertSame([], self::entries($this->dir));
    }

    public function testAProcessForkedInBuildLeavesTheSessionToItsParentWhenItExits(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $result = (new XlsxGraft\Writer())->createBytes(function ($book) {
                $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
                $forked = pcntl_fork();
                $forked === 0 && exit(0);
                pcntl_waitpid($forked, $ended);
            });
            echo json_encode([$result->success, $result->error?->message, substr((string) $result->value?->workbook, 0, 2)]);
            PHP);

        self::assertSame([0, '[true,null,"PK"]', ''], [$status, $stdout, $stderr]);
        self::assertSame([], self::entries($this->dir));
    }

    /** @return iterable<string, array{string, string, string, string}> what the forked process does, how the parent's `build` ends, what the two print, and the sheets of the workbook after */
    public static function forkedProcesses(): iterable
    {
        $closed = 'ClosedException '.self::OF_ANOTHER_PROCESS."\n";
        foreach ([
            'returns from build' => ['return', "return {$closed}"],
            'writes an op' => ['addSheet', $closed],
            'asks stopped()' => ['stopped', $closed],
        ] as $name => [$use, $printed]) {
            yield "{$name}, and the parent throws" => [$use, 'throw', "{$printed}DomainException of the parent\n", 'Before'];
            yield "{$name}, and the parent returns" => [$use, 'return', "{$printed}saved\n", 'First,Second'];
        }
    }

    #[DataProvider('forkedProcesses')]
    public function testAProcessForkedInBuildCannotUseTheSessionOfItsParent(string $use, string $end, string $printed, string $sheets): void
    {
        $out = "{$this->dir}/out.xlsx";
        self::assertTrue((new Writer())->create($out, static fn(WriteSession $book) => $book->addSheet('Before'))->success);
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $forked = null;
            try {
                $result = (new XlsxGraft\Writer())->create($argv[1], function ($book) use ($argv, &$forked) {
                    $book->addSheet('First');
                    $book->stopped();
                    $forked = pcntl_fork();
                    if ($forked === 0) {
                        match ($argv[2]) {
                            'addSheet' => $book->addSheet('Forked'),
                            'stopped' => $book->stopped(),
                            'return' => null,
                        };
                        echo $argv[2], ' ';

                        return;
                    }
                    pcntl_waitpid($forked, $ended);
                    $argv[3] === 'throw' && throw new DomainException('of the parent');
                    $book->addSheet('Second');
                });
                echo $result->success ? 'saved' : 'failed', "\n";
            } catch (Exception $e) {
                echo basename(strtr(get_class($e), '\\', '/')), ' ', $e->getMessage(), "\n";
            }
            $forked === 0 && exit(0);
            PHP, [$out, $use, $end]);

        self::assertSame($sheets, self::sheets($out));
        self::assertSame([0, $printed, ''], [$status, $stdout, $stderr]);
        self::assertSame(['out.xlsx'], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    /** @return iterable<string, array{string}> PHP code after which `$signal()` is called in a step of the package */
    public static function stepsOfThePackage(): iterable
    {
        yield 'before the files are written and the CLI is started' => [<<<'PHP'
            spl_autoload_register(function ($name) use ($signal) {
                $name === 'XlsxGraft\WriteFiles' && $signal();
            }, prepend: true);

            PHP];
        yield 'while the CLI is started' => [<<<'PHP'
            spl_autoload_register(function ($name) use ($signal) {
                $name === 'XlsxGraft\CliChild' && $signal();
            }, prepend: true);

            PHP];
        yield 'while the last ops are sent' => [<<<'PHP'
            eval(<<<'CODE'
                namespace XlsxGraft;
                function fwrite($stream, string $data): int|false
                {
                    $GLOBALS['built'] && $GLOBALS['signal']();

                    return \fwrite($stream, $data);
                }
                CODE);

            PHP];
    }

    #[DataProvider('stepsOfThePackage')]
    public function testAProcessThatASignalHandlerForksCannotUseTheSessionOfItsParent(string $step): void
    {
        $out = "{$this->dir}/out.xlsx";
        self::assertTrue((new Writer())->create($out, static fn(WriteSession $book) => $book->addSheet('Before'))->success);
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $built = false;
            $forked = null;
            $signal = function () use (&$forked) {
                $forked === null && posix_kill(getmypid(), SIGUSR1);
            };
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, function () use (&$forked) {
                $forked = pcntl_fork();
                if ($forked !== 0) {
                    pcntl_waitpid($forked, $ended);
                    throw new DomainException('of the parent');
                }
            });

            PHP.$step.<<<'PHP'
            try {
                // The policy is a file of the run, in its temporary folder.
                $result = (new XlsxGraft\Writer(['max_entries' => 10000]))->create($argv[1], function ($book) use (&$built) {
                    $book->addSheet('New');
                    $built = true;
                });
                echo $result->success ? 'saved' : 'failed', "\n";
            } catch (Exception $e) {
                echo basename(strtr(get_class($e), '\\', '/')), ' ', $e->getMessage(), "\n";
            }
            $forked === 0 && exit(0);
            PHP, [$out]);

        self::assertSame('Before', self::sheets($out));
        self::assertSame([0, 'ClosedException '.self::OF_ANOTHER_PROCESS."\nDomainException of the parent\n", ''], [$status, $stdout, $stderr]);
        self::assertSame(['out.xlsx'], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    /** @return iterable<string, array{string}> PHP code after which `$signal()` is called once build has returned, outside the steps that hold the signals */
    public static function momentsAfterBuild(): iterable
    {
        yield 'as the step that sends the last ops starts' => [<<<'PHP'
            eval(<<<'CODE'
                namespace XlsxGraft;
                function function_exists(string $name): bool
                {
                    $GLOBALS['built'] && $name === 'pcntl_async_signals' && $GLOBALS['signal']();

                    return \function_exists($name);
                }
                CODE);

            PHP];
        yield 'while the CLI saves' => [<<<'PHP'
            eval(<<<'CODE'
                namespace XlsxGraft;
                function proc_get_status($process): array
                {
                    $GLOBALS['built'] && $GLOBALS['signal']();

                    return \proc_get_status($process);
                }
                // The package calls it before it reads what the CLI wrote.
                function rewind($stream): bool
                {
                    $GLOBALS['forked'] === 0 && print 'read ';

                    return \rewind($stream);
                }
                CODE);

            PHP];
    }

    #[DataProvider('momentsAfterBuild')]
    public function testAProcessThatASignalHandlerForksAfterBuildNeitherWritesNorGetsAResult(string $moment): void
    {
        $out = "{$this->dir}/out.xlsx";
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $built = false;
            $forked = null;
            $signal = function () use (&$forked) {
                $forked === null && posix_kill(getmypid(), SIGUSR1);
            };
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, function () use (&$forked) {
                $forked = pcntl_fork();
                $forked === 0 || pcntl_waitpid($forked, $ended);
            });

            PHP.$moment.<<<'PHP'
            try {
                $result = (new XlsxGraft\Writer())->createBytes(function ($book) use (&$built) {
                    $book->addSheet('New');
                    $built = true;
                });
                echo $result->success ? 'saved' : 'failed', "\n";
                file_put_contents($argv[1], $result->value?->workbook);
            } catch (Exception $e) {
                echo basename(strtr(get_class($e), '\\', '/')), ' ', $e->getMessage(), "\n";
            }
            $forked === 0 && exit(0);
            PHP, [$out]);

        self::assertSame([0, 'ClosedException '.self::OF_ANOTHER_PROCESS."\nsaved\n", ''], [$status, $stdout, $stderr]);
        self::assertSame('New', self::sheets($out));
        self::assertSame(['out.xlsx'], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    /** @return iterable<string, array{string}> */
    public static function usesInASignalHandler(): iterable
    {
        yield 'stopped()' => ['stopped'];
        yield 'an op' => ['addSheet'];
    }

    #[DataProvider('usesInASignalHandler')]
    public function testAProcessThatASignalHandlerForksWhileOpsAreSentCannotUseTheSessionInTheHandler(string $use): void
    {
        $out = "{$this->dir}/out.xlsx";
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $book = $forked = null;
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, function () use ($argv, &$forked, &$book) {
                $forked = pcntl_fork();
                if ($forked === 0) {
                    $argv[2] === 'stopped' ? $book->stopped() : $book->addSheet('Forked');
                    echo $argv[2], ' ';

                    return;
                }
                pcntl_waitpid($forked, $ended);
            });
            eval(<<<'CODE'
                namespace XlsxGraft;
                function fwrite($stream, string $data): int|false
                {
                    $GLOBALS['book'] && $GLOBALS['forked'] === null && posix_kill(getmypid(), SIGUSR1);

                    return \fwrite($stream, $data);
                }
                CODE);
            try {
                $result = (new XlsxGraft\Writer())->create($argv[1], function ($session) use (&$book) {
                    $session->addSheet('New');
                    $book = $session;
                    $session->stopped();
                });
                echo $result->success ? 'saved' : 'failed', "\n";
            } catch (Exception $e) {
                echo basename(strtr(get_class($e), '\\', '/')), ' ', $e->getMessage(), "\n";
            }
            $forked === 0 && exit(0);
            PHP, [$out, $use]);

        self::assertSame([0, 'ClosedException '.self::OF_ANOTHER_PROCESS."\nsaved\n", ''], [$status, $stdout, $stderr]);
        self::assertSame('New', self::sheets($out));
        self::assertSame(['out.xlsx'], self::entries($this->dir));
        self::assertSame([], Processes::withArgument($this->dir));
    }

    public function testAForkedProcessIsToldThatTheSessionIsNotItsOwnUntilTheSessionHasEnded(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $use = function ($book) {
                $forked = pcntl_fork();
                if ($forked === 0) {
                    try {
                        $book->addSheet('Forked');
                    } catch (XlsxGraft\ClosedException $e) {
                        echo $e->getMessage(), "\n";
                    }
                    exit(0);
                }
                pcntl_waitpid($forked, $ended);
            };
            $streams = get_resources('stream');
            try {
                (new XlsxGraft\Writer())->create($argv[1], function ($book) use ($streams, $use, &$kept) {
                    $kept = $book;
                    XlsxGraft\Tests\Support\ThrowingFilter::interruptCliStartedAfter($streams, new DomainException('interrupted'));
                    try {
                        $book->stopped();
                    } catch (DomainException $e) {
                        $use($book);
                        throw $e;
                    }
                });
            } catch (DomainException $e) {
                echo $e->getMessage(), "\n";
            }
            $use($kept);
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([0, self::OF_ANOTHER_PROCESS."\ninterrupted\nthe write session has ended: use it only inside build\n", ''], [$status, $stdout, $stderr]);
        self::assertSame([], self::entries($this->dir));
    }

    public function testAPhpWithGetmypidDisabledWritesAndLeavesNoTemporaryFolder(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $result = (new XlsxGraft\Writer())->createBytes(fn($book) => $book->rawOp(['op' => 'addSheet', 'name' => 'New']));
            echo json_encode([$result->success, $result->error?->message, substr((string) $result->value?->workbook, 0, 2)]);
            PHP, [], 'getmypid');

        self::assertSame([0, '[true,null,"PK"]', ''], [$status, $stdout, $stderr]);
        self::assertSame([], self::entries($this->dir));
    }

    public function testNoTemporaryFolderIsLeftHoweverACallEnds(): void
    {
        mkdir("{$this->dir}/tmp");
        [$status, $stdout, $stderr] = ChildPhp::run("{$this->dir}/tmp", <<<'PHP'
            $writer = new XlsxGraft\Writer(['max_entries' => 10000]);
            $add = fn($book) => $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
            $left = fn() => count(array_diff(scandir(sys_get_temp_dir()), ['.', '..']));
            $made = $writer->createBytes($add);
            echo 'createBytes ', json_encode($made->success), ' ', $left(), "\n";
            echo 'openBytes ', json_encode($writer->openBytes($made->value->workbook, $add)->failed()), ' ', $left(), "\n";
            try {
                $writer->openBytes($made->value->workbook, fn() => throw new DomainException());
            } catch (DomainException) {
                echo 'exception ', $left(), "\n";
            }
            try {
                $writer->createBytes(fn() => yield 1);
            } catch (InvalidArgumentException) {
                echo 'generator ', $left(), "\n";
            }
            putenv('XLSX_GRAFT_CLI='.sys_get_temp_dir().'/none');
            try {
                (new XlsxGraft\Writer(['max_entries' => 10000]))->openBytes('PK', fn() => print 'build was called');
            } catch (XlsxGraft\CliNotFoundException) {
                echo 'no CLI ', $left(), "\n";
            }
            PHP);

        self::assertSame([0, ''], [$status, $stderr]);
        self::assertSame("createBytes true 0\nopenBytes true 0\nexception 0\ngenerator 0\nno CLI 0\n", $stdout);
    }

    public function testATemporaryFolderThatCannotBeMadeIsAnIoErrorAndBuildIsNotCalled(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run('/nonexistent', <<<'PHP'
            $build = fn() => print 'build was called';
            foreach ([
                (new XlsxGraft\Writer())->createBytes($build),
                (new XlsxGraft\Writer())->openBytes('PK', $build),
                (new XlsxGraft\Writer([]))->create($argv[1], $build),
            ] as $result) {
                echo json_encode([$result->success, $result->value, $result->diagnostics, $result->error->code]), ' ';
                echo preg_replace('/[0-9a-f]{16}/', '<random>', $result->error->message), "\n";
            }
            try {
                (new XlsxGraft\Writer())->create($argv[1], $build);
            } catch (XlsxGraft\CliNotFoundException $e) {
                echo $e->getMessage(), "\n";
            }
            PHP, ["{$this->dir}/out.xlsx"]);

        self::assertSame([0, ''], [$status, $stderr]);
        self::assertSame(
            "[false,null,[],\"io\"] the workbook could not be written to a temporary file (/nonexistent/xlsx-graft-<random>: mkdir(): No such file or directory)\n"
            ."[false,null,[],\"io\"] the workbook could not be written to a temporary file (/nonexistent/xlsx-graft-<random>: mkdir(): No such file or directory)\n"
            ."[false,null,[],\"io\"] the policy could not be written to a temporary file (/nonexistent/xlsx-graft-<random>: mkdir(): No such file or directory)\n"
            ."this PHP cannot run the CLI: no temporary file can take its stderr (sys_temp_dir: /nonexistent)\n",
            $stdout,
        );
    }

    /** @return iterable<string, array{string, string, string}> */
    public static function endings(): iterable
    {
        yield 'exit 3 is exit_status' => ['echo oops >&2; exit 3', 'exit_status', 'the CLI exited with status 3: oops'];
        yield 'a signal is exit_status' => ['kill -9 $$', 'exit_status', 'the CLI was killed by signal 9'];
        yield 'exit 0 with no JSON is invalid_output' => ['echo nope', 'invalid_output', 'the CLI printed no JSON object with a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written: nope'];
        yield 'exit 0 with no ok is invalid_output' => ['echo "{}"', 'invalid_output', 'the CLI printed no JSON object with a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written: {}'];
        yield 'exit 0 with ok and nothing written is invalid_output' => ['echo \'{"ok":true,"error":null,"diagnostics":[]}\'', 'invalid_output', 'the CLI printed no JSON object with a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written: {"ok":true,"error":null,"diagnostics":[]}'];
        yield 'exit 1 with no JSON is exit_status' => ['echo "xlsx-graft: failed" >&2; exit 1', 'exit_status', 'the CLI exited with status 1: xlsx-graft: failed'];
        yield 'exit 2 with no stdout is exit_status' => ['echo "error: unexpected argument" >&2; exit 2', 'exit_status', 'the CLI exited with status 2: error: unexpected argument'];
    }

    #[DataProvider('endings')]
    public function testACliThatEndsWithNoResultFailsWithAnErrorAndNoValue(string $body, string $code, string $message): void
    {
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'cat > /dev/null; '.$body));

        self::assertSameValue(Result::failure([], new Diagnostic($code, $message)), (new Writer())->createBytes(static fn() => null));
    }

    public function testStoppedIsTrueOnceTheCliHasEndedWithNoResult(): void
    {
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'kill -9 $$'));
        $stopped = null;
        $result = (new Writer())->create('out.xlsx', static function (WriteSession $book) use (&$stopped): void {
            $stopped = $book->stopped();
        });

        self::assertTrue($stopped);
        self::assertSameValue(Result::failure([], new Diagnostic('exit_status', 'the CLI was killed by signal 9')), $result);
    }

    public function testAWorkbookThatTheCliDidNotLeaveIsAnIoError(): void
    {
        putenv(Cli::ENV_VAR.'='.WriteCli::recording($this->dir));

        self::assertSameValue(
            Result::failure([], new Diagnostic('io', 'the workbook could not be read from the temporary file the CLI wrote it to')),
            (new Writer())->createBytes(static fn() => null),
        );
    }

    public function testACliThatPrintsMoreThanAPipeHoldsBeforeItReadsItsInputDoesNotBlock(): void
    {
        // The CLI prints the whole result first and reads its input after.
        $body = 'printf "%s" \'{"ok":false,"error":null,"diagnostics":[{"code":"c","severity":"error","message":"\'; head -c 300000 /dev/zero | tr "\0" x; '
            .'echo \'","args":{},"location":{},"decidedBy":null,"fix":null}],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}\'; cat > /dev/null; exit 1';
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, $body));
        $result = (new Writer())->create('out.xlsx', static function (WriteSession $book): void {
            for ($i = 0; $i < 10; $i++) {
                $book->rawOp(['op' => 'x', 'text' => str_repeat('y', 50000)]);
            }
        });

        $diagnostic = new Diagnostic('c', str_repeat('x', 300000));
        self::assertSameValue(Result::failure([$diagnostic], null, new WriteOutput(null, [], null, [], null)), $result);
    }

    public function testAUserErrorHandlerThatThrowsIsNotCalledByThePackageAndIsSetAgainAfterwards(): void
    {
        $handler = static fn(int $level, string $message): bool => throw new \ErrorException($message);
        $writer = new Writer(['max_entries' => 10000]);
        putenv(Cli::ENV_VAR."={$this->dir}/none");
        $missing = new Writer();
        $inBuild = null;
        set_error_handler($handler);
        try {
            // The write to the CLI that ended raises a warning.
            $stopped = $writer->createBytes(static function (WriteSession $book) use (&$inBuild): void {
                $book->rawOp(['op' => 'nope']);
                $book->stopped();
                $inBuild = self::currentErrorHandler();
            });
            $afterResult = self::currentErrorHandler();
            try {
                $missing->create("{$this->dir}/out.xlsx", static fn() => null);
                self::fail('no CliNotFoundException');
            } catch (CliNotFoundException) {
                $afterThrow = self::currentErrorHandler();
            }
            try {
                $writer->createBytes(static fn() => trigger_error('raised by build', E_USER_WARNING));
                self::fail('no ErrorException');
            } catch (\ErrorException $e) {
                $ofBuild = $e->getMessage();
            }
            $afterBuild = self::currentErrorHandler();
        } finally {
            restore_error_handler();
        }

        self::assertSame('op_invalid', $stopped->diagnostics[0]->code ?? null);
        self::assertSame('raised by build', $ofBuild);
        self::assertSame([$handler, $handler, $handler, $handler], [$inBuild, $afterResult, $afterThrow, $afterBuild]);
    }

    public function testAWarningOfTheCleanupIsNotGivenToAUserErrorHandlerThatThrows(): void
    {
        // The CLI removes the temporary folder itself, so the package fails to read and to remove what was in it.
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'cat > /dev/null; rm -r "$(dirname "${4#--output=}")"; exit 3'));
        set_error_handler(static fn(int $level, string $message): bool => throw new \ErrorException($message));
        try {
            $result = (new Writer())->createBytes(static fn() => null);
        } finally {
            restore_error_handler();
        }

        self::assertSameValue(Result::failure([], new Diagnostic('exit_status', 'the CLI exited with status 3')), $result);
    }

    private static function currentErrorHandler(): ?callable
    {
        $current = set_error_handler(null);
        restore_error_handler();

        return $current;
    }

    /** The names of the sheets of the workbook at `$path`, with a comma between them. */
    private static function sheets(string $path): string
    {
        $names = XlsxReader::open($path, static fn(Book $book): string => implode(',', array_map(static fn(SheetInfo $sheet): string => $sheet->name, $book->sheets())));

        return $names->value ?? 'no workbook';
    }

    /** @return list<string> the names in `$dir`, those that start with a dot included */
    private static function entries(string $dir): array
    {
        return array_values(array_diff(scandir($dir) ?: [], ['.', '..']));
    }
}
