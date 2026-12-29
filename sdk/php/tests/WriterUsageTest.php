<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/** The value of a write result as a caller reads it, with the public names alone. */
final class WriterUsageTest extends TestCase
{
    protected function setUp(): void
    {
        Engine::cli();
    }

    public function testACallerReadsTheSheetsWrittenAndTheCallTheSessionStoppedAt(): void
    {
        $writer = new Writer();
        $written = $writer->createBytes(static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet', 'name' => 'Sales']));
        $stopped = $writer->createBytes(static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet']));

        $names = [];
        foreach ($written->value->sheets ?? [] as $sheet) {
            $names[] = $sheet->name;
        }
        self::assertSame(['Sales'], $names);
        self::assertNull($written->value?->stop?->call);
        self::assertSame(1, $written->value?->stylesPart?->cellFormats);
        self::assertSame(0, $stopped->value?->stop?->call);
    }
}
