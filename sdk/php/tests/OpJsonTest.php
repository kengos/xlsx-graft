<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\OpJson;
use XlsxGraft\SheetState;

/**
 * OpJson: the JSON of a raw op, the JSON of an array whose keys are written in
 * camelCase, and the values that neither writes.
 */
final class OpJsonTest extends TestCase
{
    public function testLineWritesEachValueOfJsonAndChangesNoKey(): void
    {
        $object = (object) ['snake_key' => 1, '5' => [], 'inner' => (object) []];
        $op = ['op' => 'x', 'snake_key' => null, 7 => true, 'list' => ['a', false, -3], 'object' => $object, 'holes' => [1 => 'a', 3 => 'b']];

        self::assertSame(
            '{"op":"x","snake_key":null,"7":true,"list":["a",false,-3],"object":{"snake_key":1,"5":[],"inner":{}},"holes":{"1":"a","3":"b"}}',
            OpJson::line($op),
        );
        self::assertSame('{}', OpJson::line([]));
        self::assertSame('[1]', OpJson::line([1]));
        self::assertSame('{"a":[]}', OpJson::line(['a' => []]));
    }

    public function testTextIsWrittenOnOneLineWithSlashesAndNonAsciiAsTheyAre(): void
    {
        self::assertSame(
            '{"a/é":"/日本 😀\n\r\t\u0000\u2028\u2029\"\\\\"}',
            OpJson::line(['a/é' => "/日本 😀\n\r\t\0\u{2028}\u{2029}\"\\"]),
        );
    }

    public function testAFloatIsWrittenWithTheFewestDigitsThatReadBackAsItWhateverTheSettings(): void
    {
        $before = (string) ini_set('serialize_precision', '5');
        $precision = (string) ini_set('precision', '3');
        try {
            $json = OpJson::line(['v' => [0.1 + 0.2, 3.0, 1e25, -0.0, 1.5e-7, 1e15, 123456789012345680.0, PHP_FLOAT_MAX]]);
        } finally {
            ini_set('serialize_precision', $before);
            ini_set('precision', $precision);
        }

        self::assertSame('{"v":[0.30000000000000004,3.0,1.0e+25,-0.0,1.5e-7,1000000000000000.0,1.2345678901234568e+17,1.7976931348623157e+308]}', $json);
    }

    public function testNamedWritesStringKeysInCamelCaseAtEveryDepthAndEveryEmptyArrayAsAnObject(): void
    {
        self::assertSame(
            '{"numberFormat":"a_b","rowHeight":[{"innerKey":{}},1],"5":null}',
            OpJson::named(['number_format' => 'a_b', 'rowHeight' => [['inner_key' => []], 1], 5 => null], '/default'),
        );
        self::assertSame('{}', OpJson::named([], '/default'));
    }

    public function testNamedRefusesTwoKeysThatAreTheSameInCamelCase(): void
    {
        self::assertRefused('the value at "/default/a~1b" has two keys that are both numberFormat in camelCase', static fn() => OpJson::named(['a/b' => ['number_format' => 1, 'numberFormat' => 1]], '/default'));
        self::assertRefused('the value at "/default" has two keys that are both 1 in camelCase', static fn() => OpJson::named([1 => 'a', '_1' => 'b'], '/default'));
    }

    public function testArraysNested512DeepAreWrittenAnd513DeepAreNot(): void
    {
        self::assertSame(str_repeat('[', 511).'1'.str_repeat(']', 511), substr(OpJson::line(['a' => self::nested(511)]), 5, -1));
        self::assertStringContainsString('1', OpJson::named(['a' => self::nested(511)], '/default'));
        $objects = 1;
        for ($i = 0; $i < 512; $i++) {
            $objects = (object) ['a' => $objects];
        }
        self::assertRefused('the value at "/b" nests arrays and objects more than 512 deep', static fn() => OpJson::line(['a' => 1, 'b' => self::nested(512)]));
        self::assertRefused('the value at "/default/rowHeight" nests arrays and objects more than 512 deep', static fn() => OpJson::named(['row_height' => self::nested(512)], '/default'));
        self::assertRefused('the value at "/a~1b" nests arrays and objects more than 512 deep', static fn() => OpJson::line(['a/b' => $objects]));
    }

    public function testAnObjectThatContainsItselfIsRefused(): void
    {
        $object = new \stdClass();
        $object->self = $object;

        self::assertRefused('the value at "/a" nests arrays and objects more than 512 deep', static fn() => OpJson::line(['a' => $object]));
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function refusedValues(): iterable
    {
        yield 'NAN' => [NAN, 'the value at "/a~1b~0/0" is NAN, which JSON has no number for'];
        yield 'INF' => [INF, 'the value at "/a~1b~0/0" is INF, which JSON has no number for'];
        yield '-INF' => [-INF, 'the value at "/a~1b~0/0" is -INF, which JSON has no number for'];
        yield 'a string that is not UTF-8' => ["\xff", 'the value at "/a~1b~0/0" is a string that is not UTF-8'];
        yield 'a key that is not UTF-8' => [["\xff" => 1], 'the value at "/a~1b~0/0" has a key that is not UTF-8'];
        yield 'a date' => [new \DateTimeImmutable(), 'the value at "/a~1b~0/0" is of the type DateTimeImmutable, which this package does not write as JSON'];
        yield 'a calendar date' => [new CalendarDate(2024, 1, 31), 'the value at "/a~1b~0/0" is of the type XlsxGraft\CalendarDate, which this package does not write as JSON'];
        yield 'an enum' => [SheetState::Visible, 'the value at "/a~1b~0/0" is of the type XlsxGraft\SheetState, which this package does not write as JSON'];
        yield 'an ArrayObject' => [new \ArrayObject(), 'the value at "/a~1b~0/0" is of the type ArrayObject, which this package does not write as JSON'];
        yield 'a closure' => [static fn() => 1, 'the value at "/a~1b~0/0" is of the type Closure, which this package does not write as JSON'];
        yield 'a resource' => [STDIN, 'the value at "/a~1b~0/0" is of the type resource (stream), which this package does not write as JSON'];
    }

    #[DataProvider('refusedValues')]
    public function testAValueThatJsonHasNoFormForIsRefusedWithItsPlace(mixed $value, string $message): void
    {
        self::assertRefused($message, static fn() => OpJson::line(['a/b~' => [$value]]));
        self::assertRefused($message, static fn() => OpJson::named(['a/b~' => [$value]], ''));
    }

    public function testNamedRefusesAStdClass(): void
    {
        self::assertRefused('the value at "/default/font" is of the type stdClass, which this package does not write as JSON', static fn() => OpJson::named(['font' => new \stdClass()], '/default'));
    }

    public function testAnObjectOfAClassThatExtendsStdClassIsRefused(): void
    {
        $object = new class extends \stdClass {};

        $this->expectException(\InvalidArgumentException::class);
        OpJson::line(['a' => $object]);
    }

    public function testMembersWritesEachMemberOfNamedByItsKeyInCamelCase(): void
    {
        self::assertSame(
            ['numberFormat' => '"numberFormat":"a_b"', 5 => '"5":null', 'a/é' => '"a/é":[{"innerKey":{}},1]'],
            OpJson::members(['number_format' => 'a_b', 5 => null, 'a/é' => [['inner_key' => []], 1]], '/x'),
        );
        self::assertSame([], OpJson::members([], '/x'));
    }

    public function testMembersRefusesWhatNamedRefusesWithItsPlace(): void
    {
        self::assertRefused('the value at "/x/a~1b~0" is NAN, which JSON has no number for', static fn() => OpJson::members(['a/b~' => NAN], '/x'));
        self::assertRefused('the value at "/x" has two keys that are both numberFormat in camelCase', static fn() => OpJson::members(['number_format' => 1, 'numberFormat' => 1], '/x'));
        self::assertRefused('the value at "/x/a" nests arrays and objects more than 512 deep', static fn() => OpJson::members(['a' => self::nested(512)], '/x'));
        self::assertSame(['a' => '"a":'.str_repeat('[', 511).'1'.str_repeat(']', 511)], OpJson::members(['a' => self::nested(511)], '/x'));
    }

    /** @return iterable<string, array{mixed, string|null}> */
    public static function plainValues(): iterable
    {
        yield 'null' => [null, 'null'];
        yield 'true' => [true, 'true'];
        yield 'false' => [false, 'false'];
        yield 'an int' => [-3, '-3'];
        yield 'a float' => [3.0, '3.0'];
        yield 'a string' => ['é/', '"é/"'];
        yield 'an empty string' => ['', '""'];
        yield 'NAN' => [NAN, null];
        yield '-INF' => [-INF, null];
        yield 'a string that is not UTF-8' => ["\xff", null];
        yield 'an array' => [[], null];
        yield 'an object' => [new \stdClass(), null];
        yield 'a resource' => [STDIN, null];
    }

    #[DataProvider('plainValues')]
    public function testPlainWritesAValueThatIsNotAnArrayOrAnObject(mixed $value, ?string $json): void
    {
        self::assertSame($json, OpJson::plain($value));
    }

    /** An array nested `$depth` deep around the number 1. */
    private static function nested(int $depth): mixed
    {
        $value = 1;
        for ($i = 0; $i < $depth; $i++) {
            $value = [$value];
        }

        return $value;
    }

    private static function assertRefused(string $message, \Closure $write): void
    {
        try {
            $write();
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame($message, $e->getMessage());
        }
    }
}
