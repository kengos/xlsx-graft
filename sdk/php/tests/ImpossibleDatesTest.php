<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cli;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Row;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\TimeOfDay;
use XlsxGraft\XlsxReader;

/**
 * What a read makes of a date, a time or a date-time that has the contract's
 * form but does not exist, which the real CLI never gives, from a fake CLI
 * printing it.
 */
final class ImpossibleDatesTest extends TestCase
{
    private string $cli;

    private string $dir;

    /** @var list<Row> the rows the last read gave */
    private array $rows = [];

    protected function setUp(): void
    {
        $this->cli = Engine::cli();
        $this->dir = Engine::tempDir();
        putenv(Cli::ENV_VAR.'=');
    }

    protected function tearDown(): void
    {
        putenv(Cli::ENV_VAR.'='.$this->cli);
        Engine::removeDir($this->dir);
    }

    /** @return iterable<string, array{string, string}> */
    public static function impossible(): iterable
    {
        foreach ([
            'date' => ['2024-13-01', '2024-00-01', '0000-01-01', '2024-02-30', '2023-02-29', '2024-01-00'],
            'time' => ['25:00:00.000', '24:00:00.000', '23:60:00.000', '23:59:60.000'],
            'datetime' => [
                '2024-02-30T00:00:00.000',
                '2024-13-01T00:00:00.000',
                '0000-01-01T00:00:00.000',
                '2024-01-01T25:00:00.000',
                '2024-01-01T24:00:00.000',
                '2024-01-01T23:60:00.000',
                '2024-01-01T23:59:60.000',
            ],
        ] as $type => $values) {
            foreach ($values as $value) {
                yield "{$type} {$value}" => [$type, $value];
            }
        }
    }

    #[DataProvider('impossible')]
    public function testOneThatDoesNotExistIsInvalidOutput(string $type, string $value): void
    {
        $line = "{\"row\":2,\"cells\":[{\"type\":\"{$type}\",\"value\":\"{$value}\"}]}";
        // New York has two offsets, so its Zone reads the wall clock twice.
        foreach (['UTC', '+09:00', 'America/New_York'] as $timezone) {
            $result = $this->read(['{"row":1,"cells":[]}', $line, '{"row":3,"cells":[]}'], $timezone);

            self::assertEquals(Result::failure([], new Diagnostic('invalid_output', "the CLI printed no JSON object with the end line last: {$line}")), $result);
            self::assertEquals([new Row(1, [])], $this->rows);
        }
    }

    public function testTheFirstAndLastOfEachAreRead(): void
    {
        $cells = static fn(string $date, string $time): string => "{\"type\":\"date\",\"value\":\"{$date}\"},{\"type\":\"time\",\"value\":\"{$time}\"},{\"type\":\"datetime\",\"value\":\"{$date}T{$time}\"}";
        $result = $this->read([
            '{"row":1,"cells":['.$cells('0001-01-01', '00:00:00.000').']}',
            '{"row":2,"cells":['.$cells('9999-12-31', '23:59:59.999').']}',
            '{"row":3,"cells":['.$cells('2024-02-29', '08:30:00.500').']}',
        ]);

        self::assertEquals(Result::ok(null), $result);
        $utc = new \DateTimeZone('UTC');
        self::assertEquals([
            new Row(1, [new CalendarDate(1, 1, 1), new TimeOfDay(0, 0, 0, 0), new \DateTimeImmutable('0001-01-01 00:00:00', $utc)]),
            new Row(2, [new CalendarDate(9999, 12, 31), new TimeOfDay(23, 59, 59, 999), new \DateTimeImmutable('9999-12-31 23:59:59.999', $utc)]),
            new Row(3, [new CalendarDate(2024, 2, 29), new TimeOfDay(8, 30, 0, 500), new \DateTimeImmutable('2024-02-29 08:30:00.500', $utc)]),
        ], $this->rows);
    }

    /**
     * Reads the first sheet's rows from a fake CLI that prints `$rows` and
     * an end line.
     *
     * @param list<string> $rows
     *
     * @return Result<null>
     */
    private function read(array $rows, string $timezone = 'UTC'): Result
    {
        $end = '{"ok":true,"sheet":{"index":0,"name":"Data"},"rows":1,"error":null,"diagnostics":[]}';
        $printed = implode(' ', array_map(escapeshellarg(...), [...$rows, $end]));
        $cli = Engine::fakeCli($this->dir, "[ \"\$1\" = read ] || exit 99\nprintf '%s\\n' {$printed}");
        $this->rows = [];

        return XlsxReader::open('book.xlsx', function (Book $book): null {
            foreach ($book->sheet()->rows() as $row) {
                $this->rows[] = $row;
            }

            return null;
        }, $timezone, $cli);
    }
}
