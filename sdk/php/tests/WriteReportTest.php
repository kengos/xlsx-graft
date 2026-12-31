<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\WriteReport;

/** The Result made of what `xlsx-graft write --format json` ended with. */
final class WriteReportTest extends TestCase
{
    use SameValue;

    /** The keys of a result's JSON that say what was written, for a result that wrote nothing. */
    private const NOTHING_WRITTEN = '"carriedDiagnostics":[],"stylesPart":null,"sheets":[]';

    /** What the message of a run with no result says the JSON must hold. */
    private const EXPECTED = 'a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written';

    private const WARNING = '{"code":"w","severity":"warn","message":"m","args":{"n":1},"location":{"part":"/p"},"decidedBy":null,"fix":null}';

    public function testAnOkResultHoldsTheWorkbookOfASessionInMemory(): void
    {
        $warning = new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p']);
        $stdout = '{"ok":true,"error":null,"diagnostics":['.self::WARNING.'],'.self::NOTHING_WRITTEN.'}';

        self::assertSameValue(Result::ok(new WriteOutput('PK', [], null, [], null), [$warning]), WriteReport::read(0, null, $stdout, '', 'PK', self::noStop(...)));
        self::assertSameValue(Result::ok(new WriteOutput(null, [], null, [], null), [$warning]), WriteReport::read(0, null, $stdout, '', null, self::noStop(...)));
    }

    public function testAnOkResultWhoseWorkbookCannotBeReadIsAnIoErrorThatKeepsTheDiagnostics(): void
    {
        self::assertSameValue(
            Result::failure([new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p'])], new Diagnostic('io', 'the workbook could not be read from the temporary file the CLI wrote it to')),
            WriteReport::read(0, null, '{"ok":true,"error":null,"diagnostics":['.self::WARNING.'],'.self::NOTHING_WRITTEN.'}', '', false, self::noStop(...)),
        );
    }

    /** @return iterable<string, array{int, string|false|null}> */
    public static function failures(): iterable
    {
        yield 'exit status 1 and no file' => [1, false];
        yield 'exit status 2 and a session over paths' => [2, null];
        yield 'exit status 1 and a file the CLI left' => [1, 'partial'];
    }

    #[DataProvider('failures')]
    public function testAResultThatIsNotOkHasAValueWithNoWorkbook(int $status, string|false|null $workbook): void
    {
        self::assertSameValue(
            Result::failure([], new Diagnostic('io', 'gone'), new WriteOutput(null, [], null, [], null)),
            WriteReport::read($status, null, '{"ok":false,"error":{"code":"io","message":"gone","detail":null},"diagnostics":[],'.self::NOTHING_WRITTEN.'}', '', $workbook, self::noStop(...)),
        );
    }

    public function testAnEndWithNoResultHasNoValue(): void
    {
        self::assertSameValue(Result::failure([], new Diagnostic('exit_status', 'the CLI was killed by signal 9: e')), WriteReport::read(-1, 9, '', 'e', false, self::noStop(...)));
        self::assertSameValue(Result::failure([], new Diagnostic('exit_status', 'the CLI exited with status 3')), WriteReport::read(3, null, '{"ok":true,"error":null,"diagnostics":[]}', '', null, self::noStop(...)));
        self::assertSameValue(Result::failure([], new Diagnostic('invalid_output', 'the CLI printed no JSON object with '.self::EXPECTED)), WriteReport::read(0, null, '', '', 'PK', self::noStop(...)));
    }

    public function testEveryKeyOfAnOkResultIsRead(): void
    {
        $carried = '{"code":"d","severity":"error","message":"m","args":{},"location":{"part":"/q"},"decidedBy":{"kind":"default"},"fix":{"in":"template"}}';
        $stdout = '{"ok":true,"error":null,"diagnostics":['.self::WARNING.'],"carriedDiagnostics":['.$carried.'],"stylesPart":{"cellFormats":3,"cellFormatsAdded":2},'
            .'"sheets":[{"name":"New","added":true,"firstRow":null,"lastRow":null,"rowsOp":null},{"name":"Data","added":false,"firstRow":4,"lastRow":5,"rowsOp":"appendRows"}]}';

        self::assertSameValue(Result::ok(new WriteOutput(
            'PK',
            [new WriteOutputSheet('New', true, null, null, null), new WriteOutputSheet('Data', false, 4, 5, 'appendRows')],
            new WriteOutputStylesPart(3, 2),
            [new Diagnostic('d', 'm', 'error', [], ['part' => '/q'], ['kind' => 'default'], ['in' => 'template'])],
            null,
        ), [new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p'])]), WriteReport::read(0, null, $stdout, '', 'PK', self::noStop(...)));
    }

    public function testTheStopIsWhatIsMadeOfAllTheDiagnosticsOfTheResult(): void
    {
        $error = '{"code":"e","severity":"error","message":"m","args":{},"location":{"line":4},"decidedBy":null,"fix":null}';
        $stdout = '{"ok":false,"error":null,"diagnostics":['.self::WARNING.','.$error.'],'.self::NOTHING_WRITTEN.'}';
        $given = [];
        $stop = static function (array $diagnostics) use (&$given): WriteOutputStop {
            $given[] = $diagnostics;

            return new WriteOutputStop(6, null);
        };

        $diagnostics = [new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p']), new Diagnostic('e', 'm', 'error', [], ['line' => 4])];
        self::assertSameValue(
            Result::failure($diagnostics, null, new WriteOutput(null, [], null, [], new WriteOutputStop(6, null))),
            WriteReport::read(1, null, $stdout, '', null, $stop),
        );
        self::assertSameValue([$diagnostics], $given);
    }

    /** @return iterable<string, array{string}> the JSON of a result that does not say what was written */
    public static function wrongShapes(): iterable
    {
        $sheet = ['name' => 'S', 'added' => true, 'firstRow' => 1, 'lastRow' => 2, 'rowsOp' => null];
        $result = ['ok' => true, 'error' => null, 'diagnostics' => [], 'carriedDiagnostics' => [], 'stylesPart' => null, 'sheets' => []];
        $json = static fn(array $object): array => [(string) json_encode($object)];
        $without = static fn(array $object, string $key): array => array_diff_key($object, [$key => true]);

        foreach (['sheets', 'stylesPart', 'carriedDiagnostics'] as $key) {
            yield "no {$key}" => $json($without($result, $key));
        }
        yield 'sheets that is not an array' => $json([...$result, 'sheets' => null]);
        yield 'a sheet that is not an object' => $json([...$result, 'sheets' => ['S']]);
        foreach (['name' => 1, 'added' => 'true', 'firstRow' => '1', 'lastRow' => 2.5, 'rowsOp' => false] as $key => $value) {
            yield "a sheet with no {$key}" => $json([...$result, 'sheets' => [$without($sheet, $key)]]);
            yield "a sheet whose {$key} is of another type" => $json([...$result, 'sheets' => [[...$sheet, $key => $value]]]);
        }
        yield 'a styles part that is not an object' => $json([...$result, 'stylesPart' => 1]);
        yield 'a styles part with no cellFormats' => $json([...$result, 'stylesPart' => ['cellFormatsAdded' => 0]]);
        yield 'a styles part with no cellFormatsAdded' => $json([...$result, 'stylesPart' => ['cellFormats' => 1]]);
        yield 'a count of cell formats that is null' => $json([...$result, 'stylesPart' => ['cellFormats' => null, 'cellFormatsAdded' => 0]]);
        yield 'carried diagnostics that are not an array' => $json([...$result, 'carriedDiagnostics' => new \stdClass()]);
        yield 'a carried diagnostic that is not an object' => $json([...$result, 'carriedDiagnostics' => [1]]);
        yield 'a carried diagnostic with no code' => $json([...$result, 'carriedDiagnostics' => [['severity' => 'warn']]]);
        yield 'a diagnostic that is not an object' => $json([...$result, 'diagnostics' => [1]]);
    }

    #[DataProvider('wrongShapes')]
    public function testAResultThatDoesNotSayWhatWasWrittenHasNoValue(string $stdout): void
    {
        self::assertSameValue(
            Result::failure([], new Diagnostic('invalid_output', 'the CLI printed no JSON object with '.self::EXPECTED.': '.$stdout)),
            WriteReport::read(0, null, $stdout, '', 'PK', self::noStop(...)),
        );
        foreach ([1, 2] as $status) {
            self::assertSameValue(
                Result::failure([], new Diagnostic('exit_status', "the CLI exited with status {$status}: e")),
                WriteReport::read($status, null, $stdout, 'e', null, self::noStop(...)),
            );
        }
    }

    /** @param list<Diagnostic> $diagnostics */
    private static function noStop(array $diagnostics): null
    {
        return null;
    }
}
