<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\CellError;
use XlsxGraft\CellJson;
use XlsxGraft\Row;
use XlsxGraft\SheetState;
use XlsxGraft\TimeOfDay;

/**
 * CellJson: the JSON of one cell of a row, the members of a `cell` op, and the
 * values that are no cell. What CellJson makes of a tagged cell's values is
 * OpJson's, and is tested there.
 */
final class CellJsonTest extends TestCase
{
    /** The place of the cell in the messages of {@see self::refusedCells()}. */
    private const AT = 'the value at "/rows/3/cells/2"';

    /** @return iterable<string, array{mixed, string}> */
    public static function plainCells(): iterable
    {
        yield 'null' => [null, 'null'];
        yield 'true' => [true, 'true'];
        yield 'false' => [false, 'false'];
        yield 'an int' => [-12, '-12'];
        yield '0' => [0, '0'];
        yield 'an int no float holds' => [PHP_INT_MAX, '9223372036854775807'];
        yield 'a float' => [3.0, '3.0'];
        yield 'a string' => ["日本/\"\n", '"日本/\"\n"'];
        yield 'an empty string' => ['', '""'];
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function taggedCells(): iterable
    {
        yield 'a CalendarDate' => [new CalendarDate(2024, 1, 31), '{"date":"2024-01-31"}'];
        yield 'a TimeOfDay' => [new TimeOfDay(8, 30, 0, 500), '{"time":"08:30:00.500"}'];
        yield 'a CellError' => [new CellError('#N/A'), '{"error":"#N/A"}'];
        yield 'a DateTimeImmutable in UTC' => [new \DateTimeImmutable('2024-01-31T08:30:00.123Z'), '{"datetime":"2024-01-31T08:30:00.123"}'];
        yield 'a DateTime' => [new \DateTime('2024-01-31T08:30:00Z'), '{"datetime":"2024-01-31T08:30:00.000"}'];
        yield 'a date-time with an offset, as its own clock shows it' => [new \DateTimeImmutable('2024-01-01T08:30:00+09:00'), '{"datetime":"2024-01-01T08:30:00.000"}'];
        yield 'a date-time in a named zone' => [new \DateTime('2024-07-01 12:00', new \DateTimeZone('America/New_York')), '{"datetime":"2024-07-01T12:00:00.000"}'];
        yield 'the part of a millisecond cut off' => [new \DateTimeImmutable('2024-01-31T23:59:59.999999Z'), '{"datetime":"2024-01-31T23:59:59.999"}'];
        yield 'the part of a millisecond cut off before 1970' => [new \DateTimeImmutable('1969-12-31T23:59:58.000999Z'), '{"datetime":"1969-12-31T23:59:58.000"}'];
        yield 'the first date-time of the year 1' => [new \DateTimeImmutable('0001-01-01T00:00:00Z'), '{"datetime":"0001-01-01T00:00:00.000"}'];
        yield 'the year 1 in its own zone, 0 in UTC' => [new \DateTimeImmutable('0001-01-01T00:00:00+09:00'), '{"datetime":"0001-01-01T00:00:00.000"}'];
        yield 'the last date-time of the year 9999' => [new \DateTimeImmutable('9999-12-31T23:59:59.999999Z'), '{"datetime":"9999-12-31T23:59:59.999"}'];
        yield 'a class that extends DateTimeImmutable, its format() not called' => [
            new class ('2024-01-31T08:30:00.123999+09:00') extends \DateTimeImmutable {
                public function format(string $format): string
                {
                    return '"';
                }
            },
            '{"datetime":"2024-01-31T08:30:00.123"}',
        ];
        yield 'a class that extends DateTime, its format() not called' => [
            new class ('2024-07-01 12:00:00.999999', new \DateTimeZone('America/New_York')) extends \DateTime {
                public function format(string $format): string
                {
                    return '"';
                }
            },
            '{"datetime":"2024-07-01T12:00:00.999"}',
        ];
        yield 'a tagged cell' => [['string' => '007', 'style' => 'Head'], '{"string":"007","style":"Head"}'];
        yield 'a tagged cell of Cell' => [Cell::formula('SUM(A1:A2)', 6, style: 'Head'), '{"formula":"SUM(A1:A2)","result":6,"style":"Head"}'];
        yield 'keys in snake_case and in camelCase' => [['some_key' => 1, 'otherKey' => ['inner_key' => []]], '{"someKey":1,"otherKey":{"innerKey":{}}}'];
        yield 'an int key, sent as it is' => [[1 => 'x'], '{"1":"x"}'];
        yield 'an int key beside a tag' => [['string' => 'a', 0 => 'b'], '{"string":"a","0":"b"}'];
        yield 'a row in the place of a cell' => [['cells' => [1, 2]], '{"cells":[1,2]}'];
        yield 'a style that is null' => [['string' => 'a', 'style' => null], '{"string":"a","style":null}'];
    }

    #[DataProvider('plainCells')]
    #[DataProvider('taggedCells')]
    public function testACellOfARowIsWrittenAsJson(mixed $value, string $json): void
    {
        self::assertSame($json, CellJson::of($value, '/rows/3/cells', 2));
    }

    #[DataProvider('plainCells')]
    public function testAPlainValueIsTheMemberValueOfACellOp(mixed $value, string $json): void
    {
        self::assertSame(['value' => "\"value\":{$json}"], CellJson::members($value, null));
        self::assertSame(['value' => "\"value\":{$json}", 'style' => '"style":"Head"'], CellJson::members($value, 'Head'));
    }

    #[DataProvider('taggedCells')]
    public function testTheMembersOfATaggedCellAreThoseOfACellOp(mixed $value, string $json): void
    {
        self::assertSame($json, '{'.implode(',', CellJson::members($value, null)).'}');
    }

    public function testAFloatIsWrittenWithAllItsDigitsWhateverTheSettings(): void
    {
        $precision = (string) ini_set('serialize_precision', '5');
        try {
            $written = [CellJson::of(0.1 + 0.2, '/rows/3/cells', 2), CellJson::of(Cell::number(0.1 + 0.2), '/rows/3/cells', 2), CellJson::members(0.1 + 0.2, null)];
        } finally {
            ini_set('serialize_precision', $precision);
        }

        self::assertSame(['0.30000000000000004', '{"number":0.30000000000000004}', ['value' => '"value":0.30000000000000004']], $written);
    }

    /** @return iterable<string, array{mixed, string|null, array<array-key, string>}> */
    public static function members(): iterable
    {
        yield 'a CalendarDate and a style' => [new CalendarDate(2024, 1, 31), 'Day', ['date' => '"date":"2024-01-31"', 'style' => '"style":"Day"']];
        yield 'an empty style' => ['a', '', ['value' => '"value":"a"', 'style' => '"style":""']];
        yield 'keys in camelCase' => [['string' => 'a', 'replace_format' => true], null, ['string' => '"string":"a"', 'replaceFormat' => '"replaceFormat":true']];
        yield 'an int key and a style' => [[1 => 'x'], 'Head', [1 => '"1":"x"', 'style' => '"style":"Head"']];
        yield 'the style of the cell' => [['style' => 'Own', 'string' => 'a'], null, ['style' => '"style":"Own"', 'string' => '"string":"a"']];
    }

    /** @param array<array-key, string> $expected */
    #[DataProvider('members')]
    public function testTheMembersOfACellOpAreByTheirKeysWithTheStyleLast(mixed $value, ?string $style, array $expected): void
    {
        self::assertSame($expected, CellJson::members($value, $style));
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function refusedCells(): iterable
    {
        $taken = 'which is no cell value: a cell takes null, a string, a bool, an int, a float, a CalendarDate, a TimeOfDay, a DateTimeInterface, a CellError or a tagged cell';
        $tagged = 'which a tagged cell does not take: give it as the cell itself, or write its text with Cell::date(\'2024-01-31\'), Cell::time, Cell::datetime or Cell::error';
        $utc = new \DateTimeImmutable('2024-01-31T00:00:00Z');

        yield 'NAN' => [NAN, self::AT.' is NAN, which JSON has no number for'];
        yield 'INF' => [INF, self::AT.' is INF, which JSON has no number for'];
        yield 'a string that is not UTF-8' => ["\xff", self::AT.' is a string that is not UTF-8'];
        yield 'a CellError that is not UTF-8' => [new CellError("\xff"), 'the value at "/rows/3/cells/2/error" is a string that is not UTF-8'];
        yield 'the year 0' => [$utc->setDate(0, 12, 31), self::AT.' is a date-time in the year 0, which is not from 1 to 9999'];
        yield 'the year -1' => [$utc->setDate(-1, 1, 1), self::AT.' is a date-time in the year -1, which is not from 1 to 9999'];
        yield 'the year 10000' => [$utc->setDate(10000, 1, 1), self::AT.' is a date-time in the year 10000, which is not from 1 to 9999'];
        yield 'the year 10000 in its own zone, 9999 in UTC' => [new \DateTime('+010000-01-01T00:30:00+01:00'), self::AT.' is a date-time in the year 10000, which is not from 1 to 9999'];
        yield 'a list array' => [[1, 2], self::AT.' is a list array, which is no cell: a cell is one value, or a tagged cell such as [\'string\' => \'007\']'];
        yield 'a DateInterval' => [new \DateInterval('PT1H'), self::AT.' is a DateInterval, which has no fixed length: give Cell::durationSeconds($end->getTimestamp() - $start->getTimestamp()) for the time between two instants, or Cell::duration(\'36:15:00\') for a fixed length'];
        yield 'an enum with values' => [SheetState::Visible, self::AT.' is of the enum XlsxGraft\SheetState, which is no cell value: give its ->value'];
        yield 'an enum without values' => [Support\Suit::Hearts, self::AT.' is of the enum XlsxGraft\Tests\Support\Suit, which is no cell value'];
        yield 'a stdClass' => [new \stdClass(), self::AT.' is of the type stdClass, '.$taken];
        yield 'a Row' => [new Row(1, []), self::AT.' is of the type XlsxGraft\Row, '.$taken];
        yield 'an ArrayObject' => [new \ArrayObject(), self::AT.' is of the type ArrayObject, '.$taken];
        yield 'a closure' => [static fn() => 1, self::AT.' is of the type Closure, '.$taken];
        yield 'a Stringable' => [new \Exception('a'), self::AT.' is of the type Exception, '.$taken];
        yield 'a resource' => [STDIN, self::AT.' is of the type resource (stream), '.$taken];
        yield 'a CalendarDate in a tagged cell' => [['date' => new CalendarDate(2024, 1, 31)], 'the value at "/rows/3/cells/2/date" is of the type XlsxGraft\CalendarDate, '.$tagged];
        yield 'a TimeOfDay in a tagged cell' => [['time' => new TimeOfDay(8, 0, 0, 0)], 'the value at "/rows/3/cells/2/time" is of the type XlsxGraft\TimeOfDay, '.$tagged];
        yield 'a CellError in a tagged cell, its key in snake_case' => [['style' => 'Head', 'some_key' => new CellError('#N/A')], 'the value at "/rows/3/cells/2/someKey" is of the type XlsxGraft\CellError, '.$tagged];
        yield 'a DateTimeImmutable in a tagged cell, its key escaped' => [['a/b~' => $utc], 'the value at "/rows/3/cells/2/a~1b~0" is of the type DateTimeImmutable, '.$tagged];
        yield 'a DateTime in a tagged cell' => [['datetime' => new \DateTime('2024-01-31T00:00:00Z')], 'the value at "/rows/3/cells/2/datetime" is of the type DateTime, '.$tagged];
        yield 'a closure in a tagged cell' => [['string' => static fn() => 1], 'the value at "/rows/3/cells/2/string" is of the type Closure, which this package does not write as JSON'];
        yield 'a CalendarDate deeper in a tagged cell' => [['a' => ['b' => new CalendarDate(2024, 1, 31)]], 'the value at "/rows/3/cells/2/a/b" is of the type XlsxGraft\CalendarDate, which this package does not write as JSON'];
        yield 'two keys that are the same in camelCase' => [['some_key' => 1, 'someKey' => 2], self::AT.' has two keys that are both someKey in camelCase'];
        yield 'a key that is not UTF-8' => [["\xff" => 1], self::AT.' has a key that is not UTF-8'];
        yield 'a CalendarDate under a key that is not UTF-8' => [["date\xff" => new CalendarDate(2024, 1, 31)], self::AT.' has a key that is not UTF-8'];
    }

    #[DataProvider('refusedCells')]
    public function testAValueThatIsNoCellIsRefusedWithItsPlace(mixed $value, string $message): void
    {
        self::assertRefused($message, static fn() => CellJson::of($value, '/rows/3/cells', 2));
        self::assertRefused(str_replace('"/rows/3/cells/2', '"/value', $message), static fn() => CellJson::members($value, 'Head'));
    }

    public function testAnEmptyArrayIsRefusedWithWhatNullDoesThere(): void
    {
        self::assertRefused(self::AT.' is an empty array, which is no cell: give null to write no cell, or Cell::value(null) for an empty cell', static fn() => CellJson::of([], '/rows/3/cells', 2));
        self::assertRefused('the value at "/value" is an empty array, which is no cell value: null empties the cell', static fn() => CellJson::members([], null));
    }

    public function testAStyleGivenTwiceOrNotUtf8IsRefused(): void
    {
        $twice = 'the value at "/value" has the key style, and the argument style is given too: give the style once';

        self::assertRefused($twice, static fn() => CellJson::members(['string' => 'a', 'style' => 'Head'], 'Head'));
        self::assertRefused($twice, static fn() => CellJson::members(['string' => 'a', 'style' => null], 'Head'));
        self::assertRefused('the value at "/style" is a string that is not UTF-8', static fn() => CellJson::members('a', "\xff"));
    }

    /** @param \Closure(): mixed $write */
    private static function assertRefused(string $message, \Closure $write): void
    {
        try {
            $write();
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame([\InvalidArgumentException::class, $message], [$e::class, $e->getMessage()]);
        }
    }
}
