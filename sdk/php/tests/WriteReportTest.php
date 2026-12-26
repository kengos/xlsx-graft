<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteReport;

/** The Result made of what `xlsx-graft write --format json` ended with. */
final class WriteReportTest extends TestCase
{
    private const WARNING = '{"code":"w","severity":"warn","message":"m","args":{"n":1},"location":{"part":"/p"},"decidedBy":null,"fix":null}';

    public function testAnOkResultHoldsTheWorkbookOfASessionInMemory(): void
    {
        $warning = new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p']);
        $stdout = '{"ok":true,"error":null,"diagnostics":['.self::WARNING.']}';

        self::assertEquals(Result::ok(new WriteOutput('PK', [], null, [], null), [$warning]), WriteReport::read(0, null, $stdout, '', 'PK'));
        self::assertEquals(Result::ok(new WriteOutput(null, [], null, [], null), [$warning]), WriteReport::read(0, null, $stdout, '', null));
    }

    public function testAnOkResultWhoseWorkbookCannotBeReadIsAnIoErrorThatKeepsTheDiagnostics(): void
    {
        self::assertEquals(
            Result::failure([new Diagnostic('w', 'm', 'warn', ['n' => 1], ['part' => '/p'])], new Diagnostic('io', 'the workbook could not be read from the temporary file the CLI wrote it to')),
            WriteReport::read(0, null, '{"ok":true,"error":null,"diagnostics":['.self::WARNING.']}', '', false),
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
        self::assertEquals(
            Result::failure([], new Diagnostic('io', 'gone'), new WriteOutput(null, [], null, [], null)),
            WriteReport::read($status, null, '{"ok":false,"error":{"code":"io","message":"gone"},"diagnostics":[]}', '', $workbook),
        );
    }

    public function testAnEndWithNoResultHasNoValue(): void
    {
        self::assertEquals(Result::failure([], new Diagnostic('exit_status', 'the CLI was killed by signal 9: e')), WriteReport::read(-1, 9, '', 'e', false));
        self::assertEquals(Result::failure([], new Diagnostic('exit_status', 'the CLI exited with status 3')), WriteReport::read(3, null, '{"ok":true,"error":null,"diagnostics":[]}', '', null));
        self::assertEquals(Result::failure([], new Diagnostic('invalid_output', 'the CLI printed no JSON object with a boolean "ok"')), WriteReport::read(0, null, '', '', 'PK'));
    }
}
