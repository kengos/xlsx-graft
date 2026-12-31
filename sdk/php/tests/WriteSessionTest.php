<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\OpSender;
use XlsxGraft\OwnProcess;
use XlsxGraft\Tests\Support\WrittenStream;
use XlsxGraft\WriteHandle;
use XlsxGraft\WritePipe;
use XlsxGraft\WriteSession;

/** The numbers WriteSession gives the calls of its op methods. */
final class WriteSessionTest extends TestCase
{
    public function testACallOfRawOpThatThrewIsCountedAndStoppedIsNot(): void
    {
        $handle = new WriteHandle(new WritePipe(WrittenStream::open(static fn(string $data): int => 0), 65536, new OwnProcess(OwnProcess::WRITE_SESSION)), 'first');
        $session = new WriteSession(new OpSender($handle, 65536));
        $session->rawOp(['op' => 'a']);
        try {
            $session->rawOp(['op' => NAN]);
            self::fail('NAN was written');
        } catch (\InvalidArgumentException) {
        }
        $session->rawOp(['op' => 'b']);
        self::assertTrue($session->stopped());

        self::assertSame([null, 0, 2], [$handle->originAt(1)?->call, $handle->originAt(2)?->call, $handle->originAt(3)?->call]);
        self::assertSame(3, $handle->nextNumber());
    }
}
