<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\CliEnd;

final class CliEndTest extends TestCase
{
    public function testOnlyTheStatusMinus1WithoutASignalIsAnEndThatCouldNotBeRead(): void
    {
        self::assertSame(
            [true, false, false, false],
            [CliEnd::unread(-1, null), CliEnd::unread(-1, 9), CliEnd::unread(-2, null), CliEnd::unread(0, null)],
        );
    }

    public function testAnEndMayHoldAResultWithAStatusFrom0ToTheLastOrWhenItCouldNotBeRead(): void
    {
        self::assertSame(
            [true, true, true, false, false, false],
            [
                CliEnd::mayHoldResult(0, null, 1),
                CliEnd::mayHoldResult(1, null, 1),
                CliEnd::mayHoldResult(-1, null, 1),
                CliEnd::mayHoldResult(2, null, 1),
                CliEnd::mayHoldResult(-1, 9, 1),
                CliEnd::mayHoldResult(-2, null, 1),
            ],
        );
    }
}
