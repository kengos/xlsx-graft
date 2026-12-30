<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Cell;
use XlsxGraft\Tests\Support\Engine;

/** The arrays the functions of Cell return, and what they refuse. */
final class CellTest extends TestCase
{
    /** @return iterable<string, array{array<string, mixed>, array<string, mixed>}> */
    public static function cells(): iterable
    {
        yield 'string' => [Cell::string('007'), ['string' => '007']];
        yield 'string with a style' => [Cell::string('007', 'Head'), ['string' => '007', 'style' => 'Head']];
        yield 'string with an empty style' => [Cell::string('a', ''), ['string' => 'a', 'style' => '']];
        yield 'string that is not UTF-8, which is refused when it is sent' => [Cell::string("\xff"), ['string' => "\xff"]];
        yield 'number, an int' => [Cell::number(3), ['number' => 3]];
        yield 'number, a float with a style' => [Cell::number(3.0, 'Head'), ['number' => 3.0, 'style' => 'Head']];
        yield 'bool' => [Cell::bool(false), ['bool' => false]];
        yield 'bool with a style' => [Cell::bool(true, 'Head'), ['bool' => true, 'style' => 'Head']];
        yield 'date' => [Cell::date('2024-01-31'), ['date' => '2024-01-31']];
        yield 'date with a style' => [Cell::date('2024-01-31', 'Day'), ['date' => '2024-01-31', 'style' => 'Day']];
        yield 'time' => [Cell::time('08:30'), ['time' => '08:30']];
        yield 'time with a style' => [Cell::time('08:30', 'Hour'), ['time' => '08:30', 'style' => 'Hour']];
        yield 'datetime' => [Cell::datetime('2024-01-31T08:30'), ['datetime' => '2024-01-31T08:30']];
        yield 'datetime with a style' => [Cell::datetime('2024-01-31T08:30', 'At'), ['datetime' => '2024-01-31T08:30', 'style' => 'At']];
        yield 'error' => [Cell::error('#N/A'), ['error' => '#N/A']];
        yield 'error with a style' => [Cell::error('#N/A', 'Bad'), ['error' => '#N/A', 'style' => 'Bad']];
        yield 'value, null' => [Cell::value(null), ['value' => null]];
        yield 'value with a style' => [Cell::value('a', 'Head'), ['value' => 'a', 'style' => 'Head']];
        yield 'value, a float' => [Cell::value(-0.5), ['value' => -0.5]];
        yield 'duration, its text not changed' => [Cell::duration('36:15'), ['duration' => '36:15']];
        yield 'duration with a style' => [Cell::duration('36:15:00', 'Long'), ['duration' => '36:15:00', 'style' => 'Long']];
        yield 'durationSeconds, an int' => [Cell::durationSeconds(130500), ['duration' => '36:15:00.000']];
        yield 'durationSeconds, a float with a style' => [Cell::durationSeconds(1.001, 'Long'), ['duration' => '0:00:01.001', 'style' => 'Long']];
        yield 'durationSeconds, -0.0' => [Cell::durationSeconds(-0.0), ['duration' => '0:00:00.000']];
        yield 'formula' => [Cell::formula('SUM(A1:A2)'), ['formula' => 'SUM(A1:A2)']];
        yield 'formula with everything' => [Cell::formula('A1:A2', 1.5, 'B1:B2', 'Head'), ['formula' => 'A1:A2', 'result' => 1.5, 'array' => 'B1:B2', 'style' => 'Head']];
        yield 'formula, the result 0' => [Cell::formula('A1', 0), ['formula' => 'A1', 'result' => 0]];
        yield 'formula, the result false' => [Cell::formula('A1', false), ['formula' => 'A1', 'result' => false]];
        yield 'formula, the result, the array and the style empty' => [Cell::formula('A1', '', '', ''), ['formula' => 'A1', 'result' => '', 'array' => '', 'style' => '']];
        yield 'formula with a style alone' => [Cell::formula('A1', style: 'Head'), ['formula' => 'A1', 'style' => 'Head']];
    }

    /**
     * @param array<string, mixed> $cell
     * @param array<string, mixed> $expected
     */
    #[DataProvider('cells')]
    public function testAFunctionReturnsTheTaggedCellWithoutTheKeysThatAreNull(array $cell, array $expected): void
    {
        self::assertSame($expected, $cell);
    }

    /** @return iterable<string, array{\Closure(): mixed, string}> */
    public static function refused(): iterable
    {
        yield 'number, NAN' => [static fn() => Cell::number(NAN), 'value is NAN, which no cell holds'];
        yield 'number, INF' => [static fn() => Cell::number(INF, 'Head'), 'value is INF, which no cell holds'];
        yield 'value, -INF' => [static fn() => Cell::value(-INF), 'value is -INF, which no cell holds'];
        yield 'formula, the result NAN' => [static fn() => Cell::formula('A1', NAN), 'result is NAN, which no cell holds'];
        yield 'durationSeconds, NAN' => [static fn() => Cell::durationSeconds(NAN), 'seconds is NAN, which is no length of time'];
        yield 'durationSeconds, too long' => [static fn() => Cell::durationSeconds(1e300), 'seconds is 1.0E+300, which is too long to write in milliseconds'];
    }

    /** @param \Closure(): mixed $make */
    #[DataProvider('refused')]
    public function testANumberNoCellHoldsIsRefused(\Closure $make, string $message): void
    {
        // The message writes a float with the digits of this setting.
        $precision = (string) ini_set('serialize_precision', '-1');
        try {
            $make();
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame([\InvalidArgumentException::class, $message], [$e::class, $e->getMessage()]);
        } finally {
            ini_set('serialize_precision', $precision);
        }
    }

    public function testNoCellIsMadeWithNew(): void
    {
        $class = new \ReflectionClass(Cell::class);
        // The constructor is called here alone, for the bar on line coverage.
        $class->getConstructor()?->invoke($class->newInstanceWithoutConstructor());

        self::assertFalse($class->isInstantiable());
    }

    /**
     * A file without strict_types, where PHP converts an argument: a text that
     * is a number is the seconds, and `36:15` is a TypeError, not 36 seconds.
     */
    public function testAFileWithoutStrictTypesGivesDurationSecondsOnlyATextThatIsANumber(): void
    {
        $dir = Engine::tempDir();
        file_put_contents("{$dir}/loose.php", "<?php\n\nreturn static fn(string \$text) => \\XlsxGraft\\Cell::durationSeconds(\$text);\n");
        try {
            $loose = require "{$dir}/loose.php";
            self::assertInstanceOf(\Closure::class, $loose);

            self::assertSame(['duration' => '0:00:36.500'], $loose('36.5'));
            try {
                $loose('36:15');
                self::fail('no TypeError');
            } catch (\TypeError $e) {
                self::assertSame([\TypeError::class, "XlsxGraft\\Cell::durationSeconds(): Argument #1 (\$seconds) must be of type int|float, string given, called in {$dir}/loose.php on line 3"], [$e::class, $e->getMessage()]);
            }
        } finally {
            Engine::removeDir($dir);
        }
    }
}
