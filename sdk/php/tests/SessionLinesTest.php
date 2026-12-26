<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\SessionLines;

/** The first line and the `save` line of a write session. */
final class SessionLinesTest extends TestCase
{
    public function testARuleThatIsNullIsLeftOutAndAnEmptyListIsSent(): void
    {
        self::assertSame([], SessionLines::rules(null, null, null, null, null));
        self::assertSame('{"op":"open"}', SessionLines::open([]));
        self::assertSame(
            '{"op":"open","rules":{"targets":[],"bestEffort":[],"functions":{"allow":[]},"parts":{"allow":[]}}}',
            SessionLines::open(SessionLines::rules([], [], [], [], null)),
        );
        self::assertSame('{"op":"open","rules":{"bestEffort":["a"],"failOn":"warn"}}', SessionLines::open(SessionLines::rules(null, ['a'], null, null, 'warn')));
    }

    public function testCreateLeavesOutADefaultThatIsNullAndSendsAnEmptyOneAsAnObject(): void
    {
        self::assertSame('{"op":"create"}', SessionLines::create(null, []));
        self::assertSame('{"op":"create","default":{}}', SessionLines::create([], []));
        self::assertSame('{"op":"create","default":{"font":{},"rowHeight":18.5},"rules":{"failOn":"error"}}', SessionLines::create(['font' => [], 'row_height' => 18.5], ['failOn' => 'error']));
    }

    public function testSaveHoldsTheDatesGiven(): void
    {
        self::assertSame('{"op":"save"}', SessionLines::save(null, null));
        self::assertSame('{"op":"save","properties":{"created":"C"}}', SessionLines::save('C', null));
        self::assertSame('{"op":"save","properties":{"modified":"M"}}', SessionLines::save(null, 'M'));
        self::assertSame('{"op":"save","properties":{"created":"C","modified":"M"}}', SessionLines::save('C', 'M'));
    }
}
