<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\Cli;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\Tests\Support\Workbook;
use XlsxGraft\Verifier;
use XlsxGraft\VerifyRun;
use XlsxGraft\Viewer;
use XlsxGraft\Writer;
use XlsxGraft\XlsxGraft;
use XlsxGraft\XlsxReader;

/**
 * The `detail` of a diagnostic: the engine's `error.detail`, and this
 * package's own for the messages that quote a path, a time zone, the operating
 * system's words or the CLI's stderr.
 */
final class DetailTest extends TestCase
{
    use SameValue;

    private const NOT_THERE = ': No such file or directory (os error 2)';

    private string $cli;

    private string $dir;

    protected function setUp(): void
    {
        $this->cli = Engine::cli();
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        putenv(Cli::ENV_VAR.'='.$this->cli);
        Engine::removeDir($this->dir);
    }

    /** @return iterable<string, array{string, string, string|null}> stderr, what the message says of it, and what the detail does */
    public static function stderrs(): iterable
    {
        $x = str_repeat('x', 200);

        yield 'nothing' => ['', '', null];
        yield 'white space alone' => [" \n\t\r\v\f ", '', null];
        yield 'a line' => ["oops\n", ': oops', null];
        yield 'spaces at the ends' => ["  oops  \n", ': oops', null];
        yield 'a no-break space at the ends is text' => ["\u{a0}oops\u{a0}\n", ": \u{a0}oops\u{a0}", null];
        yield '200 characters' => ["{$x}\n", ": {$x}", null];
        yield '201 characters' => ["{$x}y\n", ": {$x}...", ": {$x}y"];
        yield 'two lines' => ["a\nb\n", ': a b', ": a\nb"];
        yield 'an escape of a terminal at the end' => ["\n{$x}y\x1b\n", ": {$x}...", ": {$x}y\x1b"];
        yield 'a NUL' => ["a\0b", ': a b', ": a\0b"];
        yield 'a NUL at the end is no white space' => ["a\0", ': a', ": a\0"];
        yield 'what HTML writes otherwise' => ["<a> & \"b\" 'c' &amp; &lt;\nd", ": <a> & \"b\" 'c' &amp; &lt; d", ": <a> & \"b\" 'c' &amp; &lt;\nd"];
        yield 'bytes that are not UTF-8' => ["a\xff\xfeb", ': a b', ": a\u{FFFD}\u{FFFD}b"];
        yield 'one such byte alone' => ["\xff", '', ": \u{FFFD}"];
    }

    #[DataProvider('stderrs')]
    public function testTheDetailOfAFailedRunIsTheWholeOfStderr(string $stderr, string $said, ?string $whole): void
    {
        foreach (['exit 3' => 'the CLI exited with status 3', 'kill -9 $$' => 'the CLI was killed by signal 9'] as $end => $reason) {
            $expected = new Diagnostic('exit_status', $reason.$said, detail: $whole === null ? null : $reason.$whole);

            self::assertSameValue($expected, $this->failedRun($stderr, $end));
        }
    }

    public function testADetailIsThereOnlyWhenTheMessageSaysLess(): void
    {
        $pieces = ['a' => 'a', ' ' => ' ', 'é' => 'é', '表' => '表', '😀' => '😀', '&' => '&', "\n" => "\n", "\u{202E}" => "\u{202E}", "\0" => "\0", "\xff" => "\u{FFFD}"];
        $random = new \Random\Randomizer(new \Random\Engine\Mt19937(428));
        $reason = 'the CLI exited with status 1';
        $seen = [true => 0, false => 0];
        for ($run = 0; $run < 200; $run++) {
            // Starts and ends with a letter, so that no end is trimmed.
            [$stderr, $whole] = ['b', 'b'];
            for ($length = $random->getInt(0, 1) === 0 ? $random->getInt(0, 5) : $random->getInt(190, 210); $length > 0; $length--) {
                $piece = $random->pickArrayKeys($pieces, 1)[0];
                // Plain text more often, so that a long text can be whole.
                $piece = $random->getInt(0, 60) === 0 ? $piece : '表';
                $stderr .= $piece;
                $whole .= $pieces[$piece];
            }
            $got = $this->failedRun("{$stderr}b", 'exit 1');
            $whole = "{$reason}: {$whole}b";

            self::assertSame(1, preg_match('/^[^\p{C}\p{Zl}\p{Zp}]+$/Du', $got->message), json_encode($got->message) ?: '');
            self::assertSame($whole, $got->detail ?? $got->message);
            self::assertNotSame($got->message, $got->detail);
            $seen[$got->detail === null]++;
        }
        // Neither case was left out.
        self::assertGreaterThan(20, min($seen));
    }

    /** The CLI's `sheets` and `read` say on stderr why a file cannot be opened. */
    public function testAFileThatWillNotOpenHasTheReasonInTheDetail(): void
    {
        $before = 'the CLI exited with status 1: ';
        foreach (['book.xlsx', "a\nb.xlsx"] as $name) {
            $path = $this->long($name);
            $why = "xlsx-graft: failed to open {$path}".self::NOT_THERE;
            $expected = new Diagnostic('exit_status', $before.substr($why, 0, 200).'...', detail: $before.$why);

            self::assertSameValue($expected, XlsxReader::open($path, static fn(Book $book): array => $book->sheets())->error);
            self::assertSameValue($expected, XlsxReader::open($path, self::rows(...))->error);
        }

        $why = "{$before}xlsx-graft: failed to open missing.xlsx".self::NOT_THERE;
        self::assertSameValue(new Diagnostic('exit_status', $why), XlsxReader::open('missing.xlsx', self::rows(...))->error);
    }

    /** The engine's `error.detail`, from each command that prints a result. */
    public function testTheDetailOfTheEnginesErrorIsTheDiagnostics(): void
    {
        $long = $this->long("a\nb.xlsx");
        $why = ' could not be opened'.self::NOT_THERE;
        foreach ([
            static fn(string $path): Result => (new Verifier())->verify($path),
            static fn(string $path): Result => (new Viewer())->tree($path),
            static fn(string $path): Result => (new Viewer())->describeSheet($path),
            fn(string $path): Result => (new Writer())->open($path, "{$this->dir}/out.xlsx", static fn() => null),
        ] as $call) {
            // The engine marks a cut with `…`, this package with `...`.
            self::assertSameValue(new Diagnostic('io', substr($long, 0, 200)."…{$why}", detail: $long.$why), $call($long)->error);
            self::assertSameValue(new Diagnostic('io', "ab.xlsx{$why}", detail: "a\nb.xlsx{$why}"), $call("a\nb.xlsx")->error);
            self::assertSameValue(new Diagnostic('io', "missing.xlsx{$why}"), $call('missing.xlsx')->error);
        }
    }

    public function testASheetNameOfTheCallerIsWholeInTheDetailAndOneOfTheWorkbookIsNot(): void
    {
        $name = str_repeat('n', 201);
        $cut = substr($name, 0, 200).'…';
        $path = Workbook::write($this->dir, [Workbook::worksheet('Data'), Workbook::chartsheet($name)]);

        self::assertSameValue(
            new Diagnostic('sheet_not_found', "no sheet is named \"{$cut}\"", detail: "no sheet is named \"{$name}x\""),
            XlsxReader::open($path, static fn(Book $book): array => iterator_to_array($book->sheet("{$name}x")->rows()))->error,
        );
        self::assertSameValue(
            new Diagnostic('sheet_not_worksheet', "sheet \"{$cut}\" is a chartsheet, which holds no cells"),
            XlsxReader::open($path, static fn(Book $book): array => iterator_to_array($book->sheet(1)->rows()))->error,
        );
    }

    /** @return iterable<string, array{string}> */
    public static function errorsOutOfTheContract(): iterable
    {
        yield 'no detail' => ['{"code":"io","message":"m"}'];
        yield 'a detail that is no string' => ['{"code":"io","message":"m","detail":1}'];
    }

    #[DataProvider('errorsOutOfTheContract')]
    public function testAnErrorOfTheEngineWithNoDetailKeyIsInvalidOutput(string $error): void
    {
        $end = "{\"ok\":false,\"sheet\":null,\"rows\":0,\"error\":{$error},\"diagnostics\":[]}";
        $this->fake('echo '.escapeshellarg($end));

        self::assertSameValue(
            Result::failure([], new Diagnostic('invalid_output', "the CLI printed no JSON object with the end line last: {$end}")),
            XlsxReader::open('book.xlsx', self::rows(...)),
        );
    }

    public function testATemporaryFolderThatCannotBeMadeIsWholeInTheDetail(): void
    {
        $temp = $this->long('tmp');
        [$status, $stdout, $stderr] = ChildPhp::run($temp, <<<'PHP'
            $never = function () { echo 'the callback ran '; };
            foreach ([
                XlsxGraft\XlsxReader::openBytes('x', $never),
                (new XlsxGraft\Verifier())->verifyBytes('x'),
                (new XlsxGraft\Viewer())->treeBytes('x'),
                (new XlsxGraft\Writer())->createBytes($never),
                (new XlsxGraft\Verifier([]))->verify('book.xlsx'),
                (new XlsxGraft\Writer([]))->create('out.xlsx', $never),
            ] as $result) {
                echo json_encode([$result->error->code, $result->error->message, preg_replace('/[0-9a-f]{16}(?=:)/', '<random>', $result->error->detail)], JSON_UNESCAPED_SLASHES), "\n";
            }
            PHP);

        $line = static fn(string $what): string => json_encode([
            'io',
            "{$what} could not be written to a temporary file (".substr($temp, 0, 200).'...)',
            "{$what} could not be written to a temporary file ({$temp}/xlsx-graft-<random>: mkdir(): No such file or directory)",
        ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)."\n";
        self::assertSame([0, ''], [$status, $stderr]);
        self::assertSame(str_repeat($line('the workbook'), 4).str_repeat($line('the policy'), 2), $stdout);
    }

    public function testAFolderNameOnMoreThanOneLineIsOnOneInTheMessageAlone(): void
    {
        $before = 'the workbook could not be written to a temporary file (';
        $after = ': mkdir(): No such file or directory)';
        foreach (["a\nb" => ['a b', "a\nb"], "a\xffb" => ['a b', "a\u{FFFD}b"], 'a b' => ['a b', null]] as $folder => [$shown, $whole]) {
            // `none` is not there, so its folder cannot be made.
            $error = VerifyRun::bytes($this->cli, null, 'x', [], "/none/{$folder}")->error;

            self::assertInstanceOf(Diagnostic::class, $error);
            self::assertSame("{$before}/none/{$shown}/xlsx-graft-<random>{$after}", self::unnamed($error->message));
            self::assertSame($whole === null ? null : "{$before}/none/{$whole}/xlsx-graft-<random>{$after}", $error->detail === null ? null : self::unnamed($error->detail));
        }
    }

    /**
     * PHP's own zones have short names. A class of the application's may give
     * another, which the message quotes; the detail keeps the row too.
     */
    public function testTheNameOfAZoneIsWholeInTheDetail(): void
    {
        $path = Workbook::write($this->dir, [Workbook::worksheet('Data', '<row r="2"><c t="d"><v>2024-03-10T02:30:00</v></c></row>')]);
        $before = 'row 2: 2024-03-10 02:30:00.000 cannot be placed in ';
        $after = ': its daylight saving skips it';
        $x = str_repeat('z', 200);
        foreach ([[$x, $x, null], ["{$x}y", "{$x}...", "{$x}y"], ["a\nb", 'a b', "a\nb"], ["a\xffb", 'a b', "a\u{FFFD}b"]] as [$name, $shown, $whole]) {
            $zone = new class ('America/New_York') extends \DateTimeZone {
                public string $name = '';

                public function getName(): string
                {
                    return $this->name;
                }
            };
            $zone->name = $name;

            self::assertSameValue(
                Result::failure([], new Diagnostic('datetime_unrepresentable', $before.$shown.$after, detail: $whole === null ? null : $before.$whole.$after)),
                XlsxReader::open($path, self::rows(...), $zone),
            );
        }
    }

    /** What the CLI printed may hold the workbook's words: a message that quotes it has no detail. */
    public function testWhatTheCliPrintedIsQuotedWithNoDetail(): void
    {
        $k = str_repeat('k', 200);
        foreach (["{$k}y" => "{$k}...", 'a\nb' => 'a b'] as $type => $shown) {
            $this->fake('printf "%s\n" '.escapeshellarg("{\"row\":4,\"cells\":[{\"type\":\"{$type}\",\"value\":1}]}"));

            self::assertSameValue(
                Result::failure([], new Diagnostic('unknown_value', "row 4: the CLI returned a value of type {$shown}, which this package does not know")),
                XlsxReader::open('book.xlsx', self::rows(...)),
            );
        }

        $this->fake("printf 'a\\nb{$k}'");
        self::assertSameValue(
            Result::failure([new Diagnostic('invalid_output', 'the CLI printed no JSON object with a string "version": a b'.substr($k, 0, 197).'...')]),
            XlsxGraft::version(),
        );
    }

    /** The error of a run of a CLI that writes `$stderr` to its stderr and then runs `$end`. */
    private function failedRun(string $stderr, string $end): Diagnostic
    {
        file_put_contents("{$this->dir}/stderr", $stderr);
        $this->fake("cat '{$this->dir}/stderr' >&2; {$end}");
        $error = (new Verifier())->verify('book.xlsx')->error;
        self::assertInstanceOf(Diagnostic::class, $error);

        return $error;
    }

    /** Makes a CLI that runs `$body` the one every call uses. */
    private function fake(string $body): void
    {
        putenv(Cli::ENV_VAR.'='.Engine::fakeCli($this->dir, $body));
    }

    /** The path of `$name` in a folder that is not there, whose first 200 characters are the folder's. */
    private function long(string $name): string
    {
        return "{$this->dir}/".str_repeat('x', 200)."/{$name}";
    }

    /** @return list<\XlsxGraft\Row> the rows of the first sheet */
    private static function rows(Book $book): array
    {
        return iterator_to_array($book->sheet()->rows(), false);
    }

    /** `$text` without the random part of the name of a temporary folder. */
    private static function unnamed(string $text): string
    {
        return (string) preg_replace('/[0-9a-f]{16}(?=:)/', '<random>', $text);
    }
}
