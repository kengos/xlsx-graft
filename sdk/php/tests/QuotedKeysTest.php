<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\Verifier;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * The keys of the caller's arrays in the message of a refused argument: on one
 * line, without control characters, and cut at 200 characters.
 */
final class QuotedKeysTest extends TestCase
{
    use Refusal;

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function ops(): iterable
    {
        $nan = 'is NAN, which JSON has no number for';
        $object = 'is of the type stdClass, which this package does not write as JSON';
        $date = 'is of the type XlsxGraft\CalendarDate, which a tagged cell does not take: give it as the cell itself, or write its text with Cell::date(\'2024-01-31\'), Cell::time, Cell::datetime or Cell::error';
        $deep = 'nests arrays and objects more than 512 deep';
        $long = str_repeat('表', 300);

        yield 'rawOp, a key with a line break and an escape of a terminal' => [static fn(WriteSession $book) => $book->rawOp(["a\r\nb\x1b[31mc" => NAN]), "the value at \"/a b [31mc\" {$nan}"];
        yield 'rawOp, a key with a character that turns the text around and a line separator' => [static fn(WriteSession $book) => $book->rawOp(["a\u{202E}b\u{2028}c" => NAN]), "the value at \"/a b c\" {$nan}"];
        yield 'rawOp, a key with spaces, which stay' => [static fn(WriteSession $book) => $book->rawOp([' a  b ' => NAN]), "the value at \"/ a  b \" {$nan}"];
        yield 'rawOp, a pointer of 200 characters' => [static fn(WriteSession $book) => $book->rawOp([str_repeat('é', 199) => NAN]), 'the value at "/'.str_repeat('é', 199)."\" {$nan}"];
        yield 'rawOp, a pointer of 201 characters' => [static fn(WriteSession $book) => $book->rawOp([str_repeat('é', 200) => NAN]), 'the value at "/'.str_repeat('é', 199)."...\" {$nan}"];
        yield 'rawOp, a pointer of many short keys' => [static fn(WriteSession $book) => $book->rawOp(self::under('ab', 100, NAN)), 'the value at "'.str_repeat('/ab', 66)."/a...\" {$nan}"];
        yield 'rawOp, arrays nested too deep under a long key' => [static fn(WriteSession $book) => $book->rawOp([$long => self::under('a', 512, 1)]), 'the value at "/'.str_repeat('表', 199)."...\" {$deep}"];
        yield 'rawOp, a key that is not UTF-8 under a long key' => [static fn(WriteSession $book) => $book->rawOp([$long => ["\xff" => 1]]), 'the value at "/'.str_repeat('表', 199).'..." has a key that is not UTF-8'];
        yield 'style, a long key' => [static fn(WriteSession $book) => $book->style('N', font: [$long => new \stdClass()]), 'the value at "/font/'.str_repeat('表', 194)."...\" {$object}"];
        yield 'style, two keys that are the same in camelCase, with a line break' => [static fn(WriteSession $book) => $book->style('N', font: ["a\n_b" => 1, "a\nB" => 1]), 'the value at "/font" has two keys that are both a B in camelCase'];
        yield 'style, two long keys that are the same in camelCase' => [static fn(WriteSession $book) => $book->style('N', font: ["{$long}_a" => 1, "{$long}A" => 1]), 'the value at "/font" has two keys that are both '.str_repeat('表', 200).'... in camelCase'];
        yield 'style, two long keys that are the same under a long key' => [static fn(WriteSession $book) => $book->style('N', font: [$long => ["{$long}_a" => 1, "{$long}A" => 1]]), 'the value at "/font/'.str_repeat('表', 194).'..." has two keys that are both '.str_repeat('表', 200).'... in camelCase'];
        yield 'protectSheet, a key with a control character' => [static fn(WriteSession $book) => $book->protectSheet('S', allow: ["a\x07b" => NAN]), "the value at \"/allow/a b\" {$nan}"];
        yield 'cell, a key with a line break' => [static fn(WriteSession $book) => $book->cell('S', 'A1', ['string' => 'x', "a\nb" => new CalendarDate(2024, 1, 31)]), "the value at \"/value/a b\" {$date}"];
        yield 'rows, a long key of a tagged cell' => [static fn(WriteSession $book) => $book->rows('S', [[[$long => new CalendarDate(2024, 1, 31)]]]), 'the value at "/rows/0/cells/0/'.str_repeat('表', 184)."...\" {$date}"];
        yield 'rows, a key of a row with a line break' => [static fn(WriteSession $book) => $book->rows('S', [["a\nb" => NAN, 'cells' => []]]), "the value at \"/rows/0/a b\" {$nan}"];
        yield 'rows, a key of a column with a line break' => [static fn(WriteSession $book) => $book->rows('S', [], columns: [["a\nb" => NAN]]), "the value at \"/columns/0/a b\" {$nan}"];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('ops')]
    public function testAKeyInTheMessageOfAnOpIsOnOneLineAndCut(callable $write, string $message): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book) use ($write, $message): void {
            self::assertRefused($message, static fn() => $write($book));
        });

        self::assertSame(['{"op":"create"}', '{"op":"save"}'], $lines);
    }

    public function testAKeyOfTheDefaultIsOnOneLineAndCut(): void
    {
        Engine::cli();

        self::assertRefused(
            'the value at "/default/a b'.str_repeat('x', 188).'..." is NAN, which JSON has no number for',
            static fn() => (new Writer())->create('out.xlsx', static fn() => null, default: ["a\nb".str_repeat('x', 300) => NAN]),
        );
    }

    /** @return iterable<string, array{array<mixed>, string}> */
    public static function policies(): iterable
    {
        $long = str_repeat('表', 300);

        yield 'a line break and an escape of a terminal' => [["a\n\x1b[31m_b" => 1, "a\n\x1b[31mB" => 1], 'a [31mB'];
        yield 'a character that turns the text around and a line separator' => [["a\u{202E}b\u{2028}_c" => 1, "a\u{202E}b\u{2028}C" => 1], 'a b C'];
        yield 'keys that are not UTF-8' => [["a\xff\xfe_b" => 1, "a\xff\xfeB" => 1], 'a B'];
        yield 'long keys that are not UTF-8' => [["\xff".str_repeat('x', 300).'_b' => 1, "\xff".str_repeat('x', 300).'B' => 1], ' '.str_repeat('x', 199).'...'];
        yield '200 characters' => [[str_repeat('表', 199).'_b' => 1, str_repeat('表', 199).'B' => 1], str_repeat('表', 199).'B'];
        yield '201 characters, in an array inside it' => [['forbid' => [str_repeat('表', 200).'_b' => 1, str_repeat('表', 200).'B' => 1]], str_repeat('表', 200).'...'];
        yield 'long keys' => [["{$long}_b" => 1, "{$long}B" => 1], str_repeat('表', 200).'...'];
    }

    /** @param array<mixed> $policy */
    #[DataProvider('policies')]
    public function testAKeyOfThePolicyIsOnOneLineAndCut(array $policy, string $key): void
    {
        Engine::cli();
        foreach ([Verifier::class, Writer::class] as $class) {
            self::assertRefused("the policy has two keys that are both {$key} in camelCase", static fn() => new $class($policy));
        }
    }

    /** @return array<mixed> `$value` under `$depth` arrays, each with the key `$key` alone */
    private static function under(string $key, int $depth, mixed $value): array
    {
        $array = [$key => $value];
        for ($i = 1; $i < $depth; $i++) {
            $array = [$key => $array];
        }

        return $array;
    }
}
