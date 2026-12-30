<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Cli;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Processes;

/**
 * An application that forks while it reads a workbook, in the callback of
 * XlsxReader, between two rows or in a signal handler: a run of the CLI and
 * the temporary files are used by the process that started or wrote them
 * alone, and the forked process may read the workbook itself. In each test the
 * process that forks waits for the forked one to end, and goes on then.
 */
final class ForkedReadTest extends TestCase
{
    private const CLOSED = 'ClosedException this read belongs to the process that started it, not to this one, which was forked from it: call the method again here, or end this process with exit()';

    /** What a forked process prints that threw an exception of its own. */
    private const THROWN = 'DomainException of the forked process';

    /** Shell functions for a fake CLI, in whose directory it runs: `await <file>` waits for the file to exist. */
    private const AWAIT = 'here=$(dirname "$0"); await() { for n in $(seq 1000); do [ -e "$here/$1" ] && return; sleep 0.01; done; }; ';

    /** PHP code of a function that prints what the call `$call` came to, and how many temporary folders there are after it. */
    private const SHOW = <<<'PHP'
        function show(callable $call): void
        {
            try {
                $shown = json_encode($call());
            } catch (Exception $e) {
                $shown = basename(strtr(get_class($e), '\\', '/')).' '.$e->getMessage();
            }
            echo $shown, ' ', count(glob(sys_get_temp_dir().'/xlsx-graft-*')), "\n";
        }

        PHP;

    /** PHP code that forks at the first SIGUSR1. The forked process returns from the handler, or throws when `$argv[2]` is `throw`. */
    private const FORKING_HANDLER = <<<'PHP'
        $forked = null;
        pcntl_async_signals(true);
        pcntl_signal(SIGUSR1, function () use ($argv, &$forked) {
            if ($forked !== null) {
                return;
            }
            $forked = pcntl_fork();
            if ($forked !== 0) {
                pcntl_waitpid($forked, $ended);
                touch(sys_get_temp_dir().'/handled');
            } elseif ($argv[2] === 'throw') {
                throw new DomainException('of the forked process');
            }
        });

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

    /** @return iterable<string, array{string, string}> what the process forked in the callback does, and what it prints */
    public static function endsOfTheCallback(): iterable
    {
        yield 'returns' => ['return', '["forked",null] 1'];
        yield 'reads the rows itself and returns' => ['read', '[5,null] 1'];
        yield 'throws' => ['throw', self::THROWN.' 1'];
    }

    #[DataProvider('endsOfTheCallback')]
    public function testAProcessForkedInTheCallbackLeavesTheWorkbookToItsParent(string $end, string $printed): void
    {
        $this->assertPrints("{$printed}\n[[\"Data\",5],null] 0\n", self::SHOW.<<<'PHP'
            show(function () use ($argv) {
                $result = XlsxGraft\XlsxReader::openBytes(file_get_contents($argv[1]), function ($book) use ($argv) {
                    $forked = pcntl_fork();
                    if ($forked === 0) {
                        $argv[2] === 'throw' && throw new DomainException('of the forked process');

                        return $argv[2] === 'read' ? count(iterator_to_array($book->sheet()->rows())) : 'forked';
                    }
                    pcntl_waitpid($forked, $ended);

                    return [$book->sheets()[0]->name, count(iterator_to_array($book->sheet()->rows()))];
                });

                return [$result->value, $result->error];
            });
            PHP, $end);
    }

    /** @return iterable<string, array{string, string}> what the process forked between two rows does, and what it prints */
    public static function usesOfTheRows(): iterable
    {
        yield 'asks for the next row' => ['continue', self::CLOSED." 1\n"];
        yield 'stops the rows' => ['break', "[\"forked\",null] 1\n"];
        yield 'returns from the callback' => ['return', "[\"forked\",null] 1\n"];
        yield 'throws' => ['throw', self::THROWN." 1\n"];
        yield 'calls exit()' => ['exit', ''];
    }

    #[DataProvider('usesOfTheRows')]
    public function testAProcessForkedBetweenTwoRowsLeavesTheRowsAndTheDiagnosticsToItsParent(string $use, string $printed): void
    {
        // The CLI writes the rest of the rows and of its stderr once a process asks for a row, or has stderr at its start.
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, self::AWAIT.<<<'SH'
            printf 'first ' >&2
            echo '{"row":1,"cells":[]}'
            await go
            printf 'last' >&2
            touch "$here/wrote"
            echo '{"row":2,"cells":[]}'
            echo '{"row":3,"cells":[]}'
            exit 3
            SH));

        $this->assertPrints($printed.'[[1,2,3],null,"the CLI exited with status 3: first last"] 0'."\n", self::SHOW.<<<'PHP'
            $forked = null;
            eval(<<<'CODE'
                namespace XlsxGraft;
                // The package calls it before it reads the stderr of the CLI.
                function rewind($stream): bool
                {
                    $done = \rewind($stream);
                    if ($GLOBALS['forked'] === 0) {
                        touch(sys_get_temp_dir().'/go');
                        for ($end = hrtime(true) + 10e9; !file_exists(sys_get_temp_dir().'/wrote') && hrtime(true) < $end;) {
                            usleep(1000);
                            clearstatcache();
                        }
                    }

                    return $done;
                }
                CODE);
            show(function () use ($argv, &$forked) {
                $numbers = [];
                $result = XlsxGraft\XlsxReader::openBytes('bytes', function ($book) use ($argv, &$forked, &$numbers) {
                    foreach ($book->sheet()->rows() as $row) {
                        $numbers[] = $row->number;
                        if ($forked === null) {
                            $forked = pcntl_fork();
                            $forked === 0 || pcntl_waitpid($forked, $ended);
                            $forked === 0 && $argv[2] !== 'continue' || touch(sys_get_temp_dir().'/go');
                        }
                        if ($forked === 0) {
                            switch ($argv[2]) {
                                case 'break': break 2;
                                case 'return': return 'forked';
                                case 'throw': throw new DomainException('of the forked process');
                                case 'exit': exit(0);
                            }
                        }
                    }

                    return 'forked';
                });

                return $forked === 0 ? [$result->value, $result->error] : [$numbers, $result->value, $result->error?->message];
            });
            PHP, $use);
    }

    public function testAProcessForkedBetweenTwoRowsMayReadTheWorkbookItself(): void
    {
        $this->assertPrints("[\"Data\",5,5]\n[[\"Data\",5,5],null] 0\n", self::SHOW.<<<'PHP'
            show(function () use ($argv) {
                $result = XlsxGraft\XlsxReader::openBytes(file_get_contents($argv[1]), function ($book) {
                    $unread = $book->sheet()->rows();
                    $forked = null;
                    $read = 0;
                    foreach ($book->sheet()->rows() as $row) {
                        $read++;
                        if ($forked === null) {
                            $forked = pcntl_fork();
                            if ($forked === 0) {
                                echo json_encode([
                                    $book->sheets()[0]->name,
                                    count(iterator_to_array($book->sheet()->rows())),
                                    count(iterator_to_array($unread)),
                                ]), "\n";
                                exit(0);
                            }
                            pcntl_waitpid($forked, $ended);
                        }
                    }

                    return [$book->sheets()[0]->name, $read, count(iterator_to_array($unread))];
                });

                return [$result->value, $result->error];
            });
            PHP);
    }

    /** @return iterable<string, array{string, string, int}> PHP code that calls the package and gives its result, what that shows, and how many temporary folders the call has while its first CLI runs */
    private static function calls(): iterable
    {
        yield 'version' => ['XlsxGraft\XlsxGraft::version()', '["'.Engine::version().'",[],null]', 0];
        yield 'verify' => ['(new XlsxGraft\Verifier(["max_entries" => 10000]))->verify($argv[1])', '[null,[],null]', 1];
        yield 'verifyBytes' => ['(new XlsxGraft\Verifier(["max_entries" => 10000]))->verifyBytes($bytes)', '[null,[],null]', 2];
        yield 'tree' => ['(new XlsxGraft\Viewer())->tree($argv[1])', '["Tree",[],null]', 0];
        yield 'treeBytes' => ['(new XlsxGraft\Viewer())->treeBytes($bytes)', '["Tree",[],null]', 1];
        yield 'describeSheet' => ['(new XlsxGraft\Viewer())->describeSheet($argv[1])', '["Grid",[],null]', 0];
        yield 'describeSheetBytes' => ['(new XlsxGraft\Viewer())->describeSheetBytes($bytes)', '["Grid",[],null]', 1];
        $read = 'fn($book) => count($book->sheets()) + count(iterator_to_array($book->sheet()->rows()))';
        yield 'open' => ["XlsxGraft\\XlsxReader::open(\$argv[1], {$read})", '[6,[],null]', 0];
        yield 'openBytes' => ["XlsxGraft\\XlsxReader::openBytes(\$bytes, {$read})", '[6,[],null]', 1];
    }

    /** @return iterable<string, array{string, string, string, string}> the call, what the forked process does in the handler, and what the two print */
    public static function callsThatWait(): iterable
    {
        foreach (self::calls() as $name => [$call, $shown, $folders]) {
            yield "{$name}, returns" => [$call, 'return', self::CLOSED." {$folders}", "{$shown} 0"];
            yield "{$name}, throws" => [$call, 'throw', self::THROWN." {$folders}", "{$shown} 0"];
        }
    }

    #[DataProvider('callsThatWait')]
    public function testAProcessThatASignalHandlerForksWhileTheCliRunsLeavesTheCallToItsParent(string $call, string $end, string $forked, string $parent): void
    {
        // The CLI goes on once the signal handler has returned in the process that started it.
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, self::AWAIT.'kill -USR1 $PPID; await handled; exec '.escapeshellarg((string) realpath($this->cli)).' "$@"'));

        $this->assertPrints("{$forked}\n{$parent}\n", self::SHOW.self::FORKING_HANDLER.self::showing($call), $end);
    }

    /** @return iterable<string, array{string, string, string, string}> the class whose loading sends the signal, the call, and what the two processes print */
    public static function callsThatDoNotWait(): iterable
    {
        foreach (self::calls() as $name => [$call, $shown]) {
            // The first class of a call that is loaded with the signal handlers of the application still running.
            yield "{$name}, before the CLI is started" => ['UserHandlers', $call, "{$shown} 0", "{$shown} 0"];
            // Loaded once the CLI was waited for. The workbook of openBytes stays until the callback has returned.
            yield "{$name}, once the CLI has ended" => ['CliEnd', $call, $shown.($name === 'openBytes' ? ' 1' : ' 0'), "{$shown} 0"];
        }
    }

    #[DataProvider('callsThatDoNotWait')]
    public function testAProcessThatASignalHandlerForksWhileNoCliRunsGetsAResultToo(string $class, string $call, string $forked, string $parent): void
    {
        $this->assertPrints("{$forked}\n{$parent}\n", self::SHOW.self::FORKING_HANDLER.<<<PHP
            spl_autoload_register(function (\$name) {
                \$name === 'XlsxGraft\\{$class}' && posix_kill(getmypid(), SIGUSR1);
            }, prepend: true);

            PHP.self::showing($call), 'return');
    }

    /** @return iterable<string, array{string, string, string}> what the CLI does before and after the handler has returned, and PHP code that runs first */
    public static function waitsOfRows(): iterable
    {
        yield 'for the CLI to end' => ['exec >&-; kill -USR1 $PPID', '', ''];
        yield 'for the lines after one that is no JSON' => ['kill -USR1 $PPID; echo "no JSON"; echo "no JSON"', 'echo "no JSON"', ''];
        yield 'for the rest of a line that a signal cut short' => ['', 'echo "no JSON"', <<<'PHP'
            eval(<<<'CODE'
                namespace XlsxGraft;
                function fgets($stream): string|false
                {
                    if ($GLOBALS['forked'] === null) {
                        posix_kill(getmypid(), SIGUSR1);

                        return false;
                    }
                    $GLOBALS['forked'] === 0 && print 'read ';

                    return \fgets($stream);
                }
                CODE);

            PHP];
    }

    #[DataProvider('waitsOfRows')]
    public function testAProcessThatASignalHandlerForksWhileRowsAreWaitedForLeavesThemToItsParent(string $first, string $then, string $before): void
    {
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, self::AWAIT."{$first}\nawait handled\n{$then}\necho broken >&2; exit 3"));

        $this->assertPrints(
            self::CLOSED." 1\n".'[null,[],"the CLI exited with status 3: broken"] 0'."\n",
            self::SHOW.self::FORKING_HANDLER.$before.self::showing('XlsxGraft\XlsxReader::openBytes($bytes, fn($book) => iterator_to_array($book->sheet()->rows()))'),
            'return',
        );
    }

    /** PHP code that prints the value, or its class, the diagnostics and the error of the result of `$call`. */
    private static function showing(string $call): string
    {
        return <<<PHP
            \$bytes = file_get_contents(\$argv[1]);
            show(function () use (\$argv, \$bytes) {
                \$result = {$call};
                \$value = \$result->value;

                return [is_object(\$value) ? basename(strtr(get_class(\$value), '\\\\', '/')) : \$value, \$result->diagnostics, \$result->error?->message];
            });
            PHP;
    }

    /** Asserts that a PHP that runs `$code` prints `$printed`, and that no CLI runs then. `$argv` holds the path of a workbook and `$argument`. */
    private function assertPrints(string $printed, string $code, string $argument = ''): void
    {
        self::assertSame([0, $printed, ''], ChildPhp::run($this->dir, $code, [Engine::fixture('table.xlsx'), $argument]));
        self::assertSame([], Processes::withArgument($this->dir));
    }
}
