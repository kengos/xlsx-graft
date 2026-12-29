<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\CellError;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\TimeOfDay;
use XlsxGraft\WriteSession;

/** The line `cell` and `styleCell` send, seen by a CLI that records it. */
final class WriteSessionCellTest extends TestCase
{
    use Refusal;

    /** @return iterable<string, array{callable(WriteSession): void, string}> the call, and its line after `at` */
    public static function cells(): iterable
    {
        yield 'null' => [static fn(WriteSession $book) => $book->cell('S', 'A1', null), '"value":null'];
        yield 'a string' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 'a/é'), '"value":"a/é"'];
        yield 'an int' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 3), '"value":3'];
        yield 'a float' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 3.0), '"value":3.0'];
        yield 'a bool' => [static fn(WriteSession $book) => $book->cell('S', 'A1', false), '"value":false'];
        yield 'a date' => [static fn(WriteSession $book) => $book->cell('S', 'A1', new CalendarDate(2024, 1, 31)), '"date":"2024-01-31"'];
        yield 'a time of day' => [static fn(WriteSession $book) => $book->cell('S', 'A1', new TimeOfDay(8, 30, 0, 500)), '"time":"08:30:00.500"'];
        yield 'a date-time' => [static fn(WriteSession $book) => $book->cell('S', 'A1', new \DateTimeImmutable('2024-01-31T08:30:00.123+09:00')), '"datetime":"2024-01-31T08:30:00.123"'];
        yield 'an error value' => [static fn(WriteSession $book) => $book->cell('S', 'A1', new CellError('#N/A')), '"error":"#N/A"'];
        yield 'what Cell returns' => [static fn(WriteSession $book) => $book->cell('S', 'A1', Cell::formula('SUM(B1:B2)', 3, style: 'Head')), '"formula":"SUM(B1:B2)","result":3,"style":"Head"'];
        yield 'a style' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 'a', style: 'Head'), '"value":"a","style":"Head"'];
        yield 'null with a style' => [static fn(WriteSession $book) => $book->cell('S', 'A1', null, style: 'Head'), '"value":null,"style":"Head"'];
        yield 'an empty style, which is sent' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 'a', style: ''), '"value":"a","style":""'];
        yield 'a style on what Cell returns' => [static fn(WriteSession $book) => $book->cell('S', 'A1', Cell::string('007'), style: 'Head'), '"string":"007","style":"Head"'];
        yield 'every argument' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 5, style: 'Head', replaceFormat: true), '"value":5,"style":"Head","replaceFormat":true'];
        yield 'a false replaceFormat, which is sent' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 5, replaceFormat: false), '"value":5,"replaceFormat":false'];
        yield 'an array with replace_format, sent where it is' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['replace_format' => true, 'number' => 5, 'style' => 'Head']), '"replaceFormat":true,"number":5,"style":"Head"'];
        yield 'an array with replaceFormat and the argument, which is sent in its place' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['replaceFormat' => true, 'number' => 5, 'style' => 'Head'], replaceFormat: false), '"number":5,"style":"Head","replaceFormat":false'];
        yield 'an array with replace_format and the argument' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['replace_format' => null, 'number' => 5], replaceFormat: true), '"number":5,"replaceFormat":true'];
        yield 'an array with a key of its own, which is sent in camelCase' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['no_such' => []]), '"noSuch":{}'];
        yield 'styleCell' => [static fn(WriteSession $book) => $book->styleCell('S', 'A1', 'Head'), '"style":"Head"'];
        yield 'styleCell with replaceFormat' => [static fn(WriteSession $book) => $book->styleCell('S', 'A1', 'Head', replaceFormat: true), '"style":"Head","replaceFormat":true'];
        yield 'styleCell with a false replaceFormat' => [static fn(WriteSession $book) => $book->styleCell('S', 'A1', 'Head', replaceFormat: false), '"style":"Head","replaceFormat":false'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('cells')]
    public function testACellIsSentAsOneOp(callable $write, string $rest): void
    {
        self::assertSame(['{"op":"create"}', '{"op":"cell","sheet":"S","at":"A1",'.$rest.'}', '{"op":"save"}'], WriteCli::sent($write));
    }

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function refused(): iterable
    {
        $key = static fn(string $key): string => "the value at \"/value\" has the key {$key}, which the method sets from its own argument: leave it out of the cell";
        $twice = 'the value at "/value" has the key style, and the argument style is given too: give the style once';

        yield 'the key op' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['number' => 1, 'op' => 'cell']), $key('op')];
        yield 'the key sheet' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['number' => 1, 'sheet' => null]), $key('sheet')];
        yield 'the key at' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['number' => 1, 'at' => 'B1']), $key('at')];
        yield 'two of these keys, op before sheet before at' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['at' => 'B1', 'sheet' => 'S']), $key('sheet')];
        yield 'a style given twice' => [static fn(WriteSession $book) => $book->cell('S', 'A1', Cell::string('a', 'x'), style: 'y'), $twice];
        yield 'a style given twice and the key at' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['at' => 'B1', 'style' => null], style: 'y'), $twice];
        yield 'an empty array' => [static fn(WriteSession $book) => $book->cell('S', 'A1', []), 'the value at "/value" is an empty array, which is no cell value: null empties the cell'];
        yield 'a list array' => [static fn(WriteSession $book) => $book->cell('S', 'A1', [1, 2]), 'the value at "/value" is a list array, which is no cell: a cell is one value, or a tagged cell such as [\'string\' => \'007\']'];
        yield 'NAN' => [static fn(WriteSession $book) => $book->cell('S', 'A1', NAN), 'the value at "/value" is NAN, which JSON has no number for'];
        yield 'a style that is not UTF-8' => [static fn(WriteSession $book) => $book->cell('S', 'A1', 1, style: "\xff"), 'the value at "/style" is a string that is not UTF-8'];
        yield 'a reference that is not UTF-8' => [static fn(WriteSession $book) => $book->cell('S', "\xff", 1), 'the value at "/at" is a string that is not UTF-8'];
        yield 'a reference that is not UTF-8 with a value that is no cell, the reference first' => [static fn(WriteSession $book) => $book->cell('S', "\xff", NAN), 'the value at "/at" is a string that is not UTF-8'];
        yield 'a style of styleCell that is not UTF-8' => [static fn(WriteSession $book) => $book->styleCell('S', 'A1', "\xff"), 'the value at "/style" is a string that is not UTF-8'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('refused')]
    public function testACellThatIsRefusedThrowsAndSendsNothing(callable $write, string $message): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book) use ($write, $message): void {
            self::assertRefused($message, static fn() => $write($book));
            $book->styleCell('S', 'B2', 'Head');
        });

        self::assertSame(['{"op":"create"}', '{"op":"cell","sheet":"S","at":"B2","style":"Head"}', '{"op":"save"}'], $lines);
    }
}
