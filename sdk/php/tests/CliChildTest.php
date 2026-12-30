<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\CliChild;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;

/**
 * CliChild::wait(): it closes the standard input that the caller left open, and
 * it can be called again. CliChild::running(): wait() still returns the signal
 * and stderr after it. CliChild::kill(): it ends a CLI that still runs. In a
 * process forked from the one that started the CLI, wait() throws.
 */
final class CliChildTest extends TestCase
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

    public function testWaitEndsWhenTheCallerLeftTheStandardInputOpenAndASecondCallReturnsTheSame(): void
    {
        $child = CliChild::start(Engine::fakeCli($this->dir, 'cat; echo oops >&2; exit 4'), [], true);
        fwrite($child->stdin, 'given');

        self::assertSame([[4, null, "oops\n"], [4, null, "oops\n"]], [$child->wait(), $child->wait()]);
        rewind($child->stdout);
        self::assertSame('given', stream_get_contents($child->stdout));
    }

    public function testWaitTakesAStandardInputThatTheCallerClosed(): void
    {
        $child = CliChild::start(Engine::fakeCli($this->dir, 'cat; kill -9 $$'), [], true);
        fclose($child->stdin);

        self::assertSame([-1, 9, ''], $child->wait());
    }

    public function testRunningTellsWhetherTheCliHasEndedAndWaitReturnsTheSameAfterIt(): void
    {
        $child = CliChild::start(Engine::fakeCli($this->dir, 'cat; echo oops >&2; kill -9 $$'), [], true);
        self::assertTrue($child->running());

        fclose($child->stdin);
        while ($child->running()) {
            usleep(1000);
        }
        self::assertFalse($child->running());
        self::assertSame([-1, 9, "oops\n"], $child->wait());
        self::assertFalse($child->running());
    }

    public function testKillEndsACliThatRunsAndDoesNothingOnceItHasEnded(): void
    {
        $sleeps = CliChild::start(Engine::fakeCli($this->dir, 'exec sleep 10'), [], true);
        $sleeps->kill();
        self::assertSame([-1, 9, ''], $sleeps->wait());
        $sleeps->kill();
        self::assertSame([-1, 9, ''], $sleeps->wait());

        $exited = CliChild::start(Engine::fakeCli($this->dir, 'exit 3', 'exits-3'), [], true);
        $exited->wait();
        $exited->kill();
        self::assertSame([3, null, ''], $exited->wait());
    }

    public function testKillWaitsWhereProcTerminateIsDisabled(): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $child = XlsxGraft\CliChild::start($argv[1], [], true);
            $child->kill();
            echo json_encode($child->wait());
            PHP, [Engine::fakeCli($this->dir, 'sleep 0.3; exit 4')], 'proc_terminate');

        self::assertSame([0, '[4,null,""]', ''], [$status, $stdout, $stderr]);
    }

    public function testWaitInAForkedProcessThrowsAndTheRunStaysTheOneOfItsParent(): void
    {
        $cli = Engine::fakeCli($this->dir, 'cat; echo oops >&2; exit 4');
        [$status, $stdout, $stderr] = ChildPhp::run($this->dir, <<<'PHP'
            $child = XlsxGraft\CliChild::start($argv[1], [], true);
            $forked = pcntl_fork();
            $forked === 0 || pcntl_waitpid($forked, $ended);
            try {
                echo json_encode($child->wait()), "\n";
            } catch (XlsxGraft\ClosedException) {
                echo json_encode(['closed', is_resource($child->stdin)]), "\n";
            }
            PHP, [$cli]);

        self::assertSame([0, "[\"closed\",true]\n[4,null,\"oops\\n\"]\n", ''], [$status, $stdout, $stderr]);
    }
}
