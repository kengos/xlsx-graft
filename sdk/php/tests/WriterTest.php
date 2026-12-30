<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\Cli;
use XlsxGraft\CliNotFoundException;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Row;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;
use XlsxGraft\XlsxReader;

/**
 * Writer with the engine's real CLI: the workbook that each entry writes, and
 * the whole Result of a session that is saved, stopped or refused.
 */
final class WriterTest extends TestCase
{
    use SameValue;

    private string $dir;

    protected function setUp(): void
    {
        Engine::cli();
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testCreateWritesAWorkbookToTheOutputPath(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", self::sheet1(...));

        self::assertSameValue(Result::ok(new WriteOutput(null, [new WriteOutputSheet('Sheet1', true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
        self::assertSame(['Sheet1' => [['a', 1.0]]], self::read("{$this->dir}/out.xlsx"));
    }

    public function testCreateTakesACreatedDateInTheYear1(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", self::sheet1(...), created: new \DateTimeImmutable('0001-01-01T00:00:00Z'));

        self::assertSameValue(Result::ok(new WriteOutput(null, [new WriteOutputSheet('Sheet1', true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
    }

    public function testCreateBytesReturnsTheWorkbookAsBytes(): void
    {
        $result = (new Writer())->createBytes(self::sheet1(...));

        $workbook = $result->value->workbook ?? '';
        self::assertStringStartsWith('PK', $workbook);
        self::assertSameValue(Result::ok(new WriteOutput($workbook, [new WriteOutputSheet('Sheet1', true, 1, 1, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
        file_put_contents("{$this->dir}/bytes.xlsx", $workbook);
        self::assertSame(['Sheet1' => [['a', 1.0]]], self::read("{$this->dir}/bytes.xlsx"));
    }

    public function testOpenKeepsTheSheetsOfTheInputAndMayWriteOverIt(): void
    {
        $path = "{$this->dir}/book.xlsx";
        $writer = new Writer();
        $writer->create($path, self::sheet1(...));
        $result = $writer->open($path, $path, static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet', 'name' => 'Second']));

        self::assertSameValue(Result::ok(new WriteOutput(null, [new WriteOutputSheet('Sheet1', false, null, null, null), new WriteOutputSheet('Second', true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
        self::assertSame(['Sheet1' => [['a', 1.0]], 'Second' => []], self::read($path));
    }

    public function testOpenBytesTakesAndReturnsBytes(): void
    {
        $writer = new Writer();
        $input = $writer->createBytes(self::sheet1(...))->value->workbook ?? '';
        $result = $writer->openBytes($input, static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet', 'name' => 'Second']));

        $workbook = $result->value->workbook ?? '';
        self::assertSameValue(Result::ok(new WriteOutput($workbook, [new WriteOutputSheet('Sheet1', false, null, null, null), new WriteOutputSheet('Second', true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
        file_put_contents("{$this->dir}/bytes.xlsx", $workbook);
        self::assertSame(['Sheet1' => [['a', 1.0]], 'Second' => []], self::read("{$this->dir}/bytes.xlsx"));
    }

    public function testTheDatesAreThoseOfTheWorkbooksProperties(): void
    {
        $path = "{$this->dir}/out.xlsx";
        $result = (new Writer())->create(
            $path,
            self::sheet1(...),
            created: new \DateTimeImmutable('2024-01-31T08:30:00+09:00'),
            modified: new \DateTime('2024-02-01T00:00:00Z'),
        );

        self::assertTrue($result->success);
        $zip = new \ZipArchive();
        self::assertTrue($zip->open($path));
        $properties = (string) $zip->getFromName('docProps/core.xml');
        self::assertMatchesRegularExpression('#<dcterms:created[^>]*>2024-01-30T23:30:00Z</dcterms:created>#', $properties);
        self::assertMatchesRegularExpression('#<dcterms:modified[^>]*>2024-02-01T00:00:00Z</dcterms:modified>#', $properties);
    }

    public function testBuildMayReturnFromTheMiddleAndMayReturnAValue(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book): string {
            self::sheet1($book);
            if (!$book->stopped()) {
                return 'a value the writer drops';
            }
            $book->rawOp(['op' => 'addSheet', 'name' => 'Never']);

            return '';
        });

        self::assertTrue($result->success);
        self::assertSame(['Sheet1' => [['a', 1.0]]], self::read("{$this->dir}/out.xlsx"));
    }

    public function testBuildMayRunAnotherSession(): void
    {
        $writer = new Writer();
        $inner = null;
        $outer = $writer->create("{$this->dir}/outer.xlsx", static function (WriteSession $book) use ($writer, &$inner): void {
            self::sheet1($book);
            $inner = $writer->createBytes(self::sheet1(...));
            $book->rawOp(['op' => 'addSheet', 'name' => 'Second']);
        });

        self::assertTrue($inner?->success);
        self::assertTrue($outer->success);
        self::assertSame(['Sheet1' => [['a', 1.0]], 'Second' => []], self::read("{$this->dir}/outer.xlsx"));
    }

    public function testAnOpThatIsNotValidFailsTheSessionAndNoFileIsWritten(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet']));

        self::assertSameValue(Result::failure([self::noName(2)], null, new WriteOutput(null, [], null, [], new WriteOutputStop(0, null))), $result);
        self::assertFileDoesNotExist("{$this->dir}/out.xlsx");
    }

    public function testAFailedSessionInMemoryHasNoWorkbook(): void
    {
        $result = (new Writer())->createBytes(static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet']));

        self::assertSameValue(Result::failure([self::noName(2)], null, new WriteOutput(null, [], null, [], new WriteOutputStop(0, null))), $result);
    }

    public function testAnInputThatIsNotThereIsAnIoErrorAndBuildIsCalled(): void
    {
        $called = false;
        $result = (new Writer())->open("{$this->dir}/none.xlsx", "{$this->dir}/out.xlsx", static function () use (&$called): void {
            $called = true;
        });

        $error = new Diagnostic('io', "{$this->dir}/none.xlsx could not be opened: No such file or directory (os error 2)");
        self::assertSameValue(Result::failure([], $error, new WriteOutput(null, [], null, [], null)), $result);
        self::assertTrue($called);
    }

    public function testAPolicyTheEngineDoesNotTakeIsADiagnosticAndBuildIsCalled(): void
    {
        $stopped = null;
        $result = (new Writer(policy: ['max_entries' => 'x']))->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$stopped): void {
            $stopped = $book->stopped();
        });

        $diagnostic = new Diagnostic(
            'policy_invalid',
            'the policy `maxEntries` is not a positive integer',
            'error',
            ['key' => 'maxEntries', 'reason' => 'wrong_type', 'hint' => 'a positive integer'],
        );
        self::assertSameValue(Result::failure([$diagnostic], null, new WriteOutput(null, [], null, [], null)), $result);
        self::assertTrue($stopped);
    }

    public function testAPolicyLimitsTheLengthOfAnOpLine(): void
    {
        $result = (new Writer(policy: ['max_ops_line_bytes' => 16]))->create("{$this->dir}/out.xlsx", self::sheet1(...));

        self::assertSameValue(Result::failure([new Diagnostic(
            'op_invalid',
            'the line is longer than the 16 bytes an op may take',
            'error',
            ['reason' => 'too_large', 'op' => '', 'hint' => '16'],
            ['line' => 2],
        )], null, new WriteOutput(null, [], null, [], new WriteOutputStop(0, null))), $result);
    }

    public function testADefaultTheEngineDoesNotTakeIsADiagnostic(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", self::sheet1(...), default: ['row_height' => -1]);

        self::assertSameValue(Result::failure([new Diagnostic(
            'op_invalid',
            'the op has a value that is out of range; it must be 0 to 409',
            'error',
            ['reason' => 'out_of_range', 'op' => 'create', 'hint' => '0 to 409'],
            ['line' => 1, 'pointer' => '/default/rowHeight'],
        )], null, new WriteOutput(null, [], null, [], null)), $result);
        self::assertFileDoesNotExist("{$this->dir}/out.xlsx");
    }

    public function testARuleTheEngineDoesNotTakeIsADiagnostic(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", self::sheet1(...), failOn: 'nope');

        self::assertSameValue(Result::failure([new Diagnostic(
            'rules_invalid',
            'the rules `failOn` is not a value it takes; it takes error, warn',
            'error',
            ['key' => 'failOn', 'reason' => 'unknown_value', 'hint' => 'error, warn'],
            ['line' => 1, 'pointer' => '/rules'],
            ['kind' => 'template'],
        )], null, new WriteOutput(null, [], null, [], null)), $result);
    }

    /** @return iterable<string, array{array<string, mixed>, string}> the arguments by name, and the message */
    public static function wrongArguments(): iterable
    {
        foreach (['targets', 'bestEffort', 'allowFunctions', 'allowParts'] as $name) {
            yield "a value of {$name} that is not a string" => [[$name => ['a', 1]], "{$name} holds a value that is not a string"];
        }
        yield 'a rule that is not UTF-8' => [['targets' => ["\xff"]], 'the value at "/rules/targets/0" is a string that is not UTF-8'];
        yield 'a failOn that is not UTF-8' => [['failOn' => "\xff"], 'the value at "/rules/failOn" is a string that is not UTF-8'];
        yield 'a created date after the year 9999' => [['created' => new \DateTimeImmutable('9999-12-31T23:00:00-05:00')], 'created is in the year 10000 in UTC, which is not from 1 to 9999'];
        yield 'a created date in the year 0' => [['created' => new \DateTimeImmutable('0000-06-01T00:00:00Z')], 'created is in the year 0 in UTC, which is not from 1 to 9999'];
        yield 'a modified date in the year -1' => [['modified' => new \DateTimeImmutable('-000001-12-31T00:00:00Z')], 'modified is in the year -1 in UTC, which is not from 1 to 9999'];
        yield 'a default that holds NAN' => [['default' => ['row_height' => NAN]], 'the value at "/default/rowHeight" is NAN, which JSON has no number for'];
        yield 'a default that holds an object' => [['default' => ['font' => new \stdClass()]], 'the value at "/default/font" is of the type stdClass, which this package does not write as JSON'];
        yield 'a default with two keys that are the same in camelCase' => [['default' => ['row_height' => 1, 'rowHeight' => 2]], 'the value at "/default" has two keys that are both rowHeight in camelCase'];
    }

    /** @param array<string, mixed> $arguments */
    #[DataProvider('wrongArguments')]
    public function testAWrongArgumentThrowsBeforeTheCliStarts(array $arguments, string $message): void
    {
        // Called by the name of the method, as PHPStan cannot tell the type of each argument.
        $this->assertRefusedBeforeTheCli('create', ['out.xlsx'], $arguments, $message);
        $this->assertRefusedBeforeTheCli('createBytes', [], $arguments, $message);
        if (array_intersect(['created', 'default'], array_keys($arguments)) === []) {
            $this->assertRefusedBeforeTheCli('open', ['in.xlsx', 'out.xlsx'], $arguments, $message);
            $this->assertRefusedBeforeTheCli('openBytes', ['PK'], $arguments, $message);
        }
    }

    public function testOpenTakesNoCreatedDateAndNoDefault(): void
    {
        $writer = new Writer();
        foreach (['created' => new \DateTimeImmutable(), 'default' => []] as $name => $value) {
            foreach (['open' => ['in.xlsx', 'out.xlsx'], 'openBytes' => ['PK']] as $entry => $books) {
                try {
                    (new \ReflectionMethod($writer, $entry))->invokeArgs($writer, [...$books, 'build' => static fn() => self::fail('build was called'), $name => $value]);
                    self::fail("{$entry} took {$name}");
                } catch (\Error $e) {
                    self::assertSame("Unknown named parameter \${$name}", $e->getMessage());
                }
            }
        }
    }

    public function testAPathWithANulIsInvalidArgAndBuildIsNotCalled(): void
    {
        $build = static fn() => self::fail('build was called');
        $writer = new Writer();
        $expected = Result::failure([], new Diagnostic('invalid_arg', 'a path must not hold a NUL'));

        self::assertSameValue($expected, $writer->create("out\0.xlsx", $build));
        self::assertSameValue($expected, $writer->open("in\0.xlsx", 'out.xlsx', $build));
        self::assertSameValue($expected, $writer->open('in.xlsx', "out\0.xlsx", $build));
    }

    public function testAnEmptyPathIsInvalidArgAndBuildIsNotCalled(): void
    {
        $build = static fn() => self::fail('build was called');
        $writer = new Writer();
        $expected = Result::failure([], new Diagnostic('invalid_arg', 'a path must not be empty'));

        self::assertSameValue($expected, $writer->create('', $build));
        self::assertSameValue($expected, $writer->open('', 'out.xlsx', $build));
        self::assertSameValue($expected, $writer->open('in.xlsx', '', $build));
    }

    public function testAPolicyThatCannotBeWrittenAsJsonThrows(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('the policy cannot be written as JSON: ');
        new Writer(['max_entries' => INF]);
    }

    public function testAWriterIsNotMadeWhenNoCliIsFound(): void
    {
        $cli = Engine::cli();
        $path = (string) getenv('PATH');
        putenv(Cli::ENV_VAR.'=');
        putenv("PATH={$this->dir}");
        try {
            new Writer();
            self::fail('no CliNotFoundException');
        } catch (CliNotFoundException $e) {
            self::assertStringStartsWith('no xlsx-graft CLI was found', $e->getMessage());
        } finally {
            putenv("PATH={$path}");
            putenv(Cli::ENV_VAR."={$cli}");
        }
    }

    /** Writes a sheet `Sheet1` whose first row is the string `a` and the number 1. */
    private static function sheet1(WriteSession $book): void
    {
        $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']);
        $book->rawOp(['op' => 'rows', 'sheet' => 'Sheet1', 'rows' => [['cells' => ['a', 1]]]]);
    }

    /** The diagnostic of an `addSheet` op without `name` at line `$line`. */
    private static function noName(int $line): Diagnostic
    {
        return new Diagnostic(
            'op_invalid',
            'the op has no `name`',
            'error',
            ['reason' => 'required', 'op' => 'addSheet', 'hint' => 'name'],
            ['line' => $line, 'pointer' => ''],
        );
    }

    /** @return array<string, list<list<mixed>>>|null the rows of each sheet of the workbook at `$path`, by the sheet's name */
    private static function read(string $path): ?array
    {
        return XlsxReader::open($path, static function (Book $book): array {
            $sheets = [];
            foreach ($book->sheets() as $sheet) {
                $sheets[$sheet->name] = array_map(static fn(Row $row): array => $row->values, iterator_to_array($book->sheet($sheet->name)->rows(), false));
            }

            return $sheets;
        })->value;
    }

    /**
     * @param list<string> $books the paths or the bytes that come before `build`
     * @param array<string, mixed> $arguments the arguments after `build`, by name
     */
    private function assertRefusedBeforeTheCli(string $entry, array $books, array $arguments, string $message): void
    {
        $real = Engine::cli();
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, 'touch "$(dirname "$0")/called"'));
        try {
            (new \ReflectionMethod(Writer::class, $entry))->invokeArgs(new Writer(), [...$books, 'build' => static fn() => self::fail('build was called'), ...$arguments]);
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame($message, $e->getMessage());
        } finally {
            putenv(Cli::ENV_VAR."={$real}");
        }
        self::assertFileDoesNotExist("{$this->dir}/called");
    }
}
