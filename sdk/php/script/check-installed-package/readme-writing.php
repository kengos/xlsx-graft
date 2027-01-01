<?php

declare(strict_types=1);

// Runs the examples of the installed README's § Writing a workbook and checks
// what they return, print and write. The ```php blocks run as one file, in the
// README's order, so a later example uses what an earlier one imported and
// declared. check.php calls it, once the package's autoloader is loaded.

namespace ReadmeWriting;

use XlsxGraft\Book;
use XlsxGraft\CalendarDate;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Row;
use XlsxGraft\WriteOutput;
use XlsxGraft\XlsxReader;

const SECTION = '## Writing a workbook';

/**
 * Runs the README of the package installed into `$project` in a temporary
 * directory.
 *
 * @throws \RuntimeException when an example does not do what this file expects
 */
function run(string $project): void
{
    $directory = sys_get_temp_dir().'/readme-writing-'.bin2hex(random_bytes(8));
    check(mkdir($directory), "{$directory} cannot be made");
    try {
        $readme = (string) file_get_contents("{$project}/vendor/kengos/xlsx-graft/README.md");
        file_put_contents("{$directory}/example.php", exampleProgram($readme, "{$project}/vendor/autoload.php"));
        file_put_contents("{$directory}/items.csv", "a,1\nb,2\n");
        [$stdout, $stderr] = runProgram($directory);
        $results = unserialize((string) file_get_contents("{$directory}/results"));
        check(is_array($results), 'the examples ended before their last line');
        foreach (['result', 'edited', 'imported', 'linked'] as $name) {
            $saved = result($results, $name);
            equal([$saved->success, $saved->error, $saved->diagnostics], [true, null, []], "\${$name}");
        }
        // The style that `styleCell` gives C4, which the values below do not show.
        $edited = result($results, 'edited')->value;
        equal($edited instanceof WriteOutput ? $edited->stylesPart?->cellFormatsAdded : null, 1, 'the number of cell formats $edited adds');
        checkWorkbooks($directory);
        $refused = result($results, 'refused');
        checkRefused($refused);
        check(!file_exists("{$directory}/refused.xlsx"), 'the refused example wrote refused.xlsx');
        equal($stdout, "saved\n", 'what the examples print');
        equal(
            $stderr,
            "error op_invalid: {$refused->diagnostics[0]->message}\nstopped at call 1\nthe row of 2026/01/16\n",
            'what the examples write to stderr',
        );
    } finally {
        array_map(unlink(...), glob("{$directory}/*") ?: []);
        rmdir($directory);
    }
}

/**
 * The README as a PHP file: only the lines inside its ```php blocks are kept,
 * each at its line number in the README, so that an error of PHP names the
 * README's line. The other lines are empty, but for the first, which loads the
 * package, and one added at the end, which writes the five results to a file.
 * A ```text block holds no code to run and is skipped. A code block that starts
 * any other way (```PHP, ~~~, an indented ```php) fails the check: it may hold
 * an example, which would not be run.
 */
function exampleProgram(string $readme, string $autoload): string
{
    $lines = explode("\n", $readme);
    $heading = array_search(SECTION, $lines, true);
    check($heading !== false, 'the README has no such section');
    $code = array_fill(0, count($lines), '');
    $code[0] = '<?php declare(strict_types=1); require '.var_export($autoload, true).';';
    $blocks = 0;
    // The line that ends the open block, and whether the block's lines are run.
    $end = null;
    $run = false;
    for ($at = $heading + 1; $at < count($lines); $at++) {
        $line = $lines[$at];
        $number = $at + 1;
        if ($end === null && str_starts_with($line, '## ')) {
            break;
        }
        if (preg_match('/^\s*(```|~~~)/', $line) !== 1) {
            if ($end !== null && $run) {
                $code[$at] = $line;
            }
        } elseif ($end !== null) {
            check($line === $end, "line {$number} does not end the code block: {$line}");
            $end = null;
        } elseif ($line === '```php') {
            $end = '```';
            $run = true;
            $blocks++;
        } else {
            check(trim($line) === '```text', "line {$number} starts a block that is not run: {$line}");
            $end = str_replace('text', '', $line);
            $run = false;
        }
    }
    check($end === null, 'a code block does not end');
    check($blocks === 5, "it has {$blocks} ```php blocks, not 5");
    $code[] = "file_put_contents('results', serialize(['result' => \$result, 'edited' => \$edited, 'imported' => \$imported, 'linked' => \$linked, 'refused' => \$refused]));";

    return implode("\n", $code)."\n";
}

/**
 * Runs example.php in `$directory` with a PHP of its own, whose warnings and
 * deprecations go to stderr too.
 *
 * @return array{string, string} what it wrote to stdout and to stderr
 */
function runProgram(string $directory): array
{
    $process = proc_open(
        [PHP_BINARY, '-d', 'error_reporting=-1', '-d', 'display_errors=stderr', '-d', 'log_errors=0', 'example.php'],
        [['file', '/dev/null', 'r'], ['file', "{$directory}/stdout", 'w'], ['file', "{$directory}/stderr", 'w']],
        $pipes,
        $directory,
    );
    check($process !== false, 'PHP cannot be started');
    $status = proc_close($process);
    $stderr = (string) file_get_contents("{$directory}/stderr");
    check($status === 0, "the examples ended with the status {$status}: {$stderr}");

    return [(string) file_get_contents("{$directory}/stdout"), $stderr];
}

/**
 * @param array<mixed> $results
 *
 * @return Result<mixed>
 */
function result(array $results, string $name): Result
{
    $result = $results[$name] ?? null;
    check($result instanceof Result, "\${$name} is not a Result");

    return $result;
}

function checkWorkbooks(string $directory): void
{
    $header = [1, ['Item', 'Day', 'Total']];
    $first = new CalendarDate(2026, 1, 15);
    $second = [3, ['b', new CalendarDate(2026, 1, 16), 2.0]];
    $total = [4, [null, null, 3.0]];
    equal(contents("{$directory}/out.xlsx"), [['Report', [$header, [2, ['a', $first, 1.0]], $second, $total]]], 'out.xlsx');
    // The edit gives C4 a style alone, so C4 still reads as the result the first
    // example gave its formula, also after C2 changed.
    equal(contents("{$directory}/edited.xlsx"), [['Report', [$header, [2, ['a', $first, 4200.0]], $second, $total]]], 'edited.xlsx');
    equal(contents("{$directory}/imported.xlsx"), [['Items', [[1, ['a', 1.0]], [2, ['b', 2.0]]]]], 'imported.xlsx');
    equal(contents("{$directory}/linked.xlsx"), [['Sales', [[1, ['Item', 'Amount']], [2, ['tea', 3.0]], [3, ['coffee', 5.0]]]]], 'linked.xlsx');
}

/** Each sheet of the workbook at `$path` as its name and, for each of its rows, the row's number and values. */
function contents(string $path): mixed
{
    $read = XlsxReader::open($path, static function (Book $book): array {
        $sheets = [];
        foreach ($book->sheets() as $sheet) {
            $rows = iterator_to_array($book->sheet($sheet->name)->rows(), false);
            $sheets[] = [$sheet->name, array_map(static fn(Row $row): array => [$row->number, $row->values], $rows)];
        }

        return $sheets;
    });
    check($read->success, "{$path} cannot be read: ".var_export([$read->error, $read->diagnostics], true));

    return $read->value;
}

/** @param Result<mixed> $refused */
function checkRefused(Result $refused): void
{
    $stop = $refused->value instanceof WriteOutput ? $refused->value->stop : null;
    equal(
        [
            $refused->success,
            $refused->error,
            array_map(static fn(Diagnostic $d): array => [$d->severity, $d->code], $refused->diagnostics),
            [$stop?->call, $stop?->item],
        ],
        [false, null, [['error', 'op_invalid']], [1, 1]],
        '$refused',
    );
}

/** Compares the types of the values too: 1 is not 1.0. */
function equal(mixed $actual, mixed $expected, string $what): void
{
    check(serialize($actual) === serialize($expected), "{$what} is ".var_export($actual, true).', not '.var_export($expected, true));
}

/** @phpstan-assert true $ok */
function check(bool $ok, string $message): void
{
    if (!$ok) {
        throw new \RuntimeException('README '.SECTION.": {$message}");
    }
}
