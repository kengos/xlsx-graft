<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\CliChild;
use XlsxGraft\Tests\Support\Engine;

/**
 * CliChild::wait(): it closes the standard input that the caller left open, and
 * it can be called again.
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
}
