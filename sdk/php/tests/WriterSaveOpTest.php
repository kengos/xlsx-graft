<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * `rawOp` takes no op `save`: the engine saves when its input ends after one,
 * so a `save` of the caller's would save also when `build` throws.
 */
final class WriterSaveOpTest extends TestCase
{
    private const REFUSED = 'the value at "/op" is save, which rawOp does not take: the writer saves when build returns';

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

    /** @return iterable<string, array{string}> */
    public static function entries(): iterable
    {
        foreach (['create', 'createBytes', 'open', 'openBytes'] as $entry) {
            yield $entry => [$entry];
        }
    }

    #[DataProvider('entries')]
    public function testASaveOfTheCallerDoesNotSaveWhenBuildThenThrows(string $entry): void
    {
        $before = (string) file_get_contents(Engine::fixture('chart.xlsx'));
        file_put_contents("{$this->dir}/out.xlsx", $before);
        $thrown = new \RuntimeException('mine');

        try {
            $this->write($entry, static function (WriteSession $book) use ($thrown): void {
                $book->rawOp(['op' => 'addSheet', 'name' => 'A']);
                try {
                    $book->rawOp(['op' => 'save']);
                } catch (\InvalidArgumentException) {
                }
                $book->stopped();

                throw $thrown;
            });
            self::fail('no exception');
        } catch (\RuntimeException $e) {
            self::assertSame($thrown, $e);
        }

        self::assertSame($before, file_get_contents("{$this->dir}/out.xlsx"));
    }

    #[DataProvider('entries')]
    public function testRawOpThrowsForASave(string $entry): void
    {
        $before = (string) file_get_contents(Engine::fixture('chart.xlsx'));
        file_put_contents("{$this->dir}/out.xlsx", $before);

        try {
            $this->write($entry, static function (WriteSession $book): void {
                $book->rawOp(['op' => 'addSheet', 'name' => 'A']);
                $book->rawOp(['properties' => ['modified' => '2026-11-30T12:00:00Z'], 'op' => 'save']);
            });
            self::fail('no exception');
        } catch (\InvalidArgumentException $e) {
            self::assertSame(self::REFUSED, $e->getMessage());
        }

        self::assertSame($before, file_get_contents("{$this->dir}/out.xlsx"));
    }

    public function testNothingOfARefusedSaveIsSent(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'A']);
            try {
                $book->rawOp(['op' => 'save']);
            } catch (\InvalidArgumentException) {
            }
            $book->rawOp(['op' => 'addSheet', 'name' => 'B']);
        });

        // A `save` sent here would be followed by another line, which the engine refuses.
        self::assertTrue($result->success);
        self::assertSame(['A', 'B'], array_column($result->value->sheets ?? [], 'name'));
    }

    public function testARefusedSaveIsCountedInTheStop(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            try {
                $book->rawOp(['op' => 'save']);
            } catch (\InvalidArgumentException) {
            }
            $book->rawOp(['op' => 'addSheet']);
        });

        self::assertSame(1, $result->value?->stop?->call);
    }

    public function testASaveIsRefusedAlsoOnceTheEngineStoppedTheSession(): void
    {
        $message = null;
        (new Writer())->createBytes(static function (WriteSession $book) use (&$message): void {
            $book->rawOp(['op' => 'nope']);
            self::assertTrue($book->stopped());
            try {
                $book->rawOp(['op' => 'save']);
            } catch (\InvalidArgumentException $e) {
                $message = $e->getMessage();
            }
        });

        self::assertSame(self::REFUSED, $message);
    }

    /** @return iterable<string, array{array<mixed>}> */
    public static function otherOps(): iterable
    {
        yield 'other letter case' => [['op' => 'Save']];
        yield 'a space after it' => [['op' => 'save ']];
        yield 'another key' => [['Op' => 'save']];
        yield 'true, which == takes for the string' => [['op' => true]];
        yield 'an array of it' => [['op' => ['save']]];
        yield 'an object' => [['op' => (object) ['save' => 'save']]];
        yield 'a list, which is no object' => [['save']];
    }

    /** @param array<mixed> $op */
    #[DataProvider('otherOps')]
    public function testAnOpThatIsNotASaveIsSentAndTheEngineRefusesIt(array $op): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use ($op): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'A']);
            $book->rawOp($op);
        });

        self::assertSame(['op_invalid'], array_column($result->diagnostics, 'code'));
        self::assertFileDoesNotExist("{$this->dir}/out.xlsx");
    }

    /** @return iterable<string, array{object}> */
    public static function objects(): iterable
    {
        yield 'a BackedEnum' => [SaveName::Save];
        yield 'a Stringable' => [new class implements \Stringable {
            public function __toString(): string
            {
                return 'save';
            }
        }];
        yield 'a JsonSerializable' => [new class implements \JsonSerializable {
            public function jsonSerialize(): string
            {
                return 'save';
            }
        }];
    }

    #[DataProvider('objects')]
    public function testAnObjectThatStandsForSaveIsNotWritten(object $name): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('which this package does not write as JSON');

        (new Writer())->createBytes(static fn(WriteSession $book) => $book->rawOp(['op' => $name]));
    }

    /**
     * Runs `$build` through the entry `$entry`, which writes, or opens and
     * writes, `out.xlsx` when it takes paths.
     *
     * @param callable(WriteSession): mixed $build
     */
    private function write(string $entry, callable $build): void
    {
        $writer = new Writer();
        $path = "{$this->dir}/out.xlsx";

        match ($entry) {
            'create' => $writer->create($path, $build),
            'createBytes' => $writer->createBytes($build),
            'open' => $writer->open($path, $path, $build),
            'openBytes' => $writer->openBytes((string) file_get_contents($path), $build),
            default => throw new \LogicException("no entry {$entry}"),
        };
    }
}

enum SaveName: string
{
    case Save = 'save';
}
