<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CliNotFoundException;
use XlsxGraft\CliProcess;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;

final class CliProcessTest extends TestCase
{
    private string $dir;

    protected function setUp(): void
    {
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testReturnsTheStatusStdoutAndStderrApart(): void
    {
        $cli = Engine::fakeCli($this->dir, 'printf "%s|" "$@"; echo oops >&2; exit 3');

        self::assertSame([3, null, '--version|a b|$HOME|', "oops\n"], CliProcess::run($cli, ['--version', 'a b', '$HOME']));
    }

    public function testReadsALineAtATimeAndFinishesOnce(): void
    {
        $process = CliProcess::start(Engine::fakeCli($this->dir, 'echo one; echo two; echo err >&2; exit 4'), []);

        self::assertSame(["one\n", "two\n", null], [$process->line(), $process->line(), $process->line()]);
        self::assertSame([4, null, "err\n"], $process->finish());
        self::assertNull($process->line());
        self::assertSame([4, null, "err\n"], $process->finish());
    }

    #[RequiresPhpExtension('pcntl')]
    public function testALineIsWholeWhenSignalsCutItsReadShort(): void
    {
        $asyncSignals = pcntl_async_signals(true);
        pcntl_signal(SIGUSR1, static fn() => null, false);
        $process = null;
        try {
            $process = CliProcess::start(Engine::fakeCli($this->dir, 'printf one; for n in 1 2 3 4 5 6 7 8 9 10; do sleep 0.05; kill -USR1 $PPID; done; echo " line"; printf two'), []);
            // A warning of the application between two reads is not a failure of the next read.
            @unlink('/nonexistent/file');

            self::assertSame(["one line\n", 'two', null], [$process->line(), $process->line(), $process->line()]);
        } finally {
            // First, as the CLI sends its signals until it ends and one would end this PHP once the handler is gone.
            $process?->finish();
            pcntl_signal(SIGUSR1, SIG_DFL);
            pcntl_async_signals($asyncSignals);
        }
    }

    public function testFinishCanBeCalledAgainAfterAnExceptionLeftIt(): void
    {
        // The CLI sends the signal again and again, as one sent before finish() is called does not throw.
        $cli = Engine::fakeCli($this->dir, 'for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do sleep 0.02; kill -USR1 $PPID; done; exit 4');
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $throws = false;
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, function () use (&$throws) {
                if ($throws) {
                    $throws = false;
                    throw new DomainException('of a signal handler');
                }
            });
            $process = XlsxGraft\CliProcess::start($argv[1], []);
            try {
                $throws = true;
                $process->finish();
            } catch (DomainException $e) {
                echo $e->getMessage(), ' ';
            }
            echo json_encode($process->finish());
            PHP, [$cli]);

        self::assertSame([0, 'of a signal handler [4,null,""]', ''], [$status, $stdout, $stderr]);
    }

    public function testClosesStdin(): void
    {
        // `cat` would wait for ever on an open stdin.
        $cli = Engine::fakeCli($this->dir, 'cat; echo done');

        self::assertSame([0, null, "done\n", ''], CliProcess::run($cli, []));
    }

    public function testDrainsAStderrLargerThanAPipeHolds(): void
    {
        $cli = Engine::fakeCli($this->dir, 'head -c 200000 /dev/zero >&2; echo out');

        [$status, $signal, $stdout, $stderr] = CliProcess::run($cli, []);
        self::assertSame([0, null, "out\n", 200000], [$status, $signal, $stdout, strlen($stderr)]);
    }

    public function testWaitsForTheStatusOfACliThatClosesStdoutFirst(): void
    {
        $cli = Engine::fakeCli($this->dir, 'exec >&-; sleep 0.2; exit 5');

        self::assertSame([5, null, '', ''], CliProcess::run($cli, []));
    }

    public function testTellsASignalFromAStatus(): void
    {
        $killed = Engine::fakeCli($this->dir, 'kill -9 $$');
        $exited = Engine::fakeCli($this->dir, 'exit 9', 'exits-9');

        self::assertSame([-1, 9, '', ''], CliProcess::run($killed, []));
        self::assertSame([9, null, '', ''], CliProcess::run($exited, []));
    }

    public function testAPhpWithProcOpenDisabledThrows(): void
    {
        self::assertSame(
            'this PHP cannot run the CLI: proc_open() is disabled (disable_functions)',
            self::runInChildPhp('disable_functions=proc_open'),
        );
    }

    public function testAPhpWithNoTemporaryFileThrows(): void
    {
        self::assertSame(
            'this PHP cannot run the CLI: no temporary file can take its stderr (sys_temp_dir: /nonexistent)',
            self::runInChildPhp('sys_temp_dir=/nonexistent'),
        );
    }

    /**
     * Runs CliProcess::run in a PHP started with `-d $ini`, and returns the
     * message of the CliNotFoundException it throws there.
     */
    private static function runInChildPhp(string $ini): string
    {
        $code = 'require $argv[1]; try { XlsxGraft\CliProcess::run("/bin/true", []); echo "ran"; } catch (XlsxGraft\CliNotFoundException $e) { echo $e->getMessage(); }';
        [$status, , $stdout, $stderr] = CliProcess::run(PHP_BINARY, ['-d', $ini, '-r', $code, Engine::PACKAGE_ROOT.'/vendor/autoload.php']);
        self::assertSame([0, ''], [$status, $stderr]);

        return $stdout;
    }

    public function testANameWithNoDirectoryIsLookedUpOnPathBySystem(): void
    {
        self::assertSame([0, null, "on path\n", ''], CliProcess::run('sh', ['-c', 'echo on path']));
        $this->expectException(CliNotFoundException::class);
        CliProcess::run('no-such-xlsx-graft', []);
    }

    public function testACliThatCannotBeRunThrows(): void
    {
        $plain = Engine::fakeCli($this->dir, 'exit 0', 'xlsx-graft', 0o644);

        foreach ([$plain, "{$this->dir}/missing", $this->dir] as $cli) {
            try {
                CliProcess::run($cli, ['--version']);
                self::fail("{$cli} ran");
            } catch (CliNotFoundException $e) {
                self::assertStringStartsWith("{$cli} could not be run (", $e->getMessage());
                self::assertStringContainsString('set XLSX_GRAFT_CLI', $e->getMessage());
            }
        }
    }

    public function testStopEndsTheCliAndGivesNoMoreLines(): void
    {
        $process = CliProcess::start(Engine::fakeCli($this->dir, 'echo one; echo two; exec sleep 5'), []);
        self::assertSame("one\n", $process->line());
        $process->stop();
        $process->stop();

        self::assertNull($process->line());
    }

    public function testEachReadInAForkedProcessThrowsAndTheRunStaysTheOneOfItsParent(): void
    {
        $cli = Engine::fakeCli($this->dir, 'echo one; echo two; echo err >&2; exit 4');
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $process = XlsxGraft\CliProcess::start($argv[1], []);
            echo $process->line();
            $forked = pcntl_fork();
            $forked === 0 || pcntl_waitpid($forked, $ended);
            // The order is one in which a read that changed the run would show in the one after it.
            foreach (['finish', 'line', 'drain', 'stop', 'line'] as $read) {
                try {
                    $forked === 0 && print json_encode([$read, $process->{$read}()])."\n";
                } catch (XlsxGraft\ClosedException) {
                    echo "{$read} is refused\n";
                }
            }
            $forked === 0 && exit(0);
            echo $process->line(), json_encode($process->finish()), "\n";
            PHP, [$cli]);

        self::assertSame(
            [0, "one\nfinish is refused\nline is refused\ndrain is refused\n[\"stop\",null]\nline is refused\ntwo\n[4,null,\"err\\n\"]\n", ''],
            [$status, $stdout, $stderr],
        );
    }
}
