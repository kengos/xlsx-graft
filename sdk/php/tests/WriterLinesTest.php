<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Cli;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * What Writer gives the CLI, seen by a fake CLI that records it: the
 * arguments, the files they name, and the lines on the standard input.
 */
final class WriterLinesTest extends TestCase
{
    private string $cli;

    private string $dir;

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

    public function testCreateWithNoOptionsSendsCreateAndSaveAlone(): void
    {
        $result = (new Writer(cli: WriteCli::recording($this->dir)))->create('-out.xlsx', static fn() => null);

        self::assertTrue($result->success);
        self::assertSame(['write', '--format', 'json', '--output=-out.xlsx'], WriteCli::arguments($this->dir));
        self::assertSame(['{"op":"create"}', '{"op":"save"}'], WriteCli::ops($this->dir));
    }

    public function testAPathThatIsNotUtf8ReachesTheCliAsItIs(): void
    {
        (new Writer(cli: WriteCli::recording($this->dir)))->open("in\xff.xlsx", "out\xff.xlsx", static fn() => null);

        self::assertSame(['write', '--format', 'json', "--output=out\xff.xlsx", '--', "in\xff.xlsx"], WriteCli::arguments($this->dir));
    }

    public function testCreateSendsItsOptionsInTheFirstAndTheLastLine(): void
    {
        (new Writer(cli: WriteCli::recording($this->dir)))->create(
            'out.xlsx',
            static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet', 'name' => 'S']),
            default: ['font' => ['name' => 'Yu Gothic', 'size' => 11], 'row_height' => 20],
            created: new \DateTimeImmutable('2024-01-31T09:00:00.999+09:00'),
            modified: new \DateTime('2024-02-29T23:59:59-01:00'),
            targets: ['k' => 'excel >= 2016', 7 => 'libreoffice 24.8'],
            bestEffort: [],
            allowFunctions: ['F/é'],
            allowParts: ['macro'],
            failOn: 'warn',
        );

        self::assertSame([
            '{"op":"create","default":{"font":{"name":"Yu Gothic","size":11},"rowHeight":20},"rules":{"targets":["excel >= 2016","libreoffice 24.8"],"bestEffort":[],"functions":{"allow":["F/é"]},"parts":{"allow":["macro"]},"failOn":"warn"}}',
            '{"op":"addSheet","name":"S"}',
            '{"op":"save","properties":{"created":"2024-01-31T00:00:00Z","modified":"2024-03-01T00:59:59Z"}}',
        ], WriteCli::ops($this->dir));
    }

    public function testAnEmptyDefaultIsSentAsAnObjectAndOnlyTheRulesGivenAreSent(): void
    {
        (new Writer(cli: WriteCli::recording($this->dir)))->createBytes(static fn() => null, default: [], failOn: '');

        self::assertSame(['{"op":"create","default":{},"rules":{"failOn":""}}', '{"op":"save"}'], WriteCli::ops($this->dir));
    }

    public function testOpenSendsOpenAndNamesTheInputAfterTheOptions(): void
    {
        (new Writer(cli: WriteCli::recording($this->dir)))->open('-in.xlsx', 'out.xlsx', static fn() => null, modified: new \DateTimeImmutable('@0'), allowParts: ['macro']);

        self::assertSame(['write', '--format', 'json', '--output=out.xlsx', '--', '-in.xlsx'], WriteCli::arguments($this->dir));
        self::assertSame(['{"op":"open","rules":{"parts":{"allow":["macro"]}}}', '{"op":"save","properties":{"modified":"1970-01-01T00:00:00Z"}}'], WriteCli::ops($this->dir));
    }

    public function testThePolicyTheInputAndTheOutputOfOpenBytesAreInOneFolderOnlyTheUserMayEnter(): void
    {
        $copy = 'cp "${4#--policy=}" "$here/policy"; cp "$7" "$here/input"; ls -ld "$(dirname "$7")" | cut -c1-10 > "$here/mode"; printf "%s" workbook > "${5#--output=}";';
        $policy = ['max_ops_line_bytes' => 65536, 'forbid' => []];
        $result = (new Writer($policy, WriteCli::recording($this->dir, $copy)))->openBytes('input bytes', static fn() => null);

        self::assertSame('workbook', $result->value?->workbook);
        $arguments = WriteCli::arguments($this->dir);
        $folder = dirname(substr($arguments[3], strlen('--policy=')));
        self::assertMatchesRegularExpression('#/xlsx-graft-[0-9a-f]{16}$#', $folder);
        self::assertSame(
            ['write', '--format', 'json', "--policy={$folder}/policy.json", "--output={$folder}/output.xlsx", '--', "{$folder}/input.xlsx"],
            $arguments,
        );
        self::assertSame(
            ['{"maxOpsLineBytes":65536,"forbid":[]}', 'input bytes', "drwx------\n"],
            array_map(fn(string $name): string => (string) file_get_contents("{$this->dir}/{$name}"), ['policy', 'input', 'mode']),
        );
        self::assertDirectoryDoesNotExist($folder);
    }

    public function testChangingTheArrayOfThePolicyAfterwardsChangesNothing(): void
    {
        $limit = 65536;
        $policy = ['max_ops_line_bytes' => &$limit];
        $writer = new Writer($policy, WriteCli::recording($this->dir, 'cp "${4#--policy=}" "$here/policy";'));
        $limit = 1;
        $writer->create('out.xlsx', static fn() => null);

        self::assertSame('{"maxOpsLineBytes":65536}', file_get_contents("{$this->dir}/policy"));
    }

    public function testNothingFollowsTheSaveLine(): void
    {
        (new Writer(cli: WriteCli::recording($this->dir)))->create('out.xlsx', static fn(WriteSession $book) => $book->stopped());

        self::assertStringEndsWith(" \n{\"op\":\"save\"}\n", (string) file_get_contents("{$this->dir}/ops"));
    }

    public function testRawOpSendsItsKeysAndValuesUnchanged(): void
    {
        $precision = (string) ini_set('serialize_precision', '5');
        try {
            (new Writer(cli: WriteCli::recording($this->dir)))->create('out.xlsx', static function (WriteSession $book): void {
                $book->rawOp([
                    'op' => 'x',
                    'snake_key' => "a/b é \u{2028} \"q\"",
                    'numbers' => [0.1 + 0.2, 3.0, 1e25, -0.0, 3],
                    'empty' => [],
                    'object' => new \stdClass(),
                ]);
                $book->rawOp([]);
            });
        } finally {
            ini_set('serialize_precision', $precision);
        }

        self::assertSame([
            '{"op":"create"}',
            '{"op":"x","snake_key":"a/b é \u2028 \"q\"","numbers":[0.30000000000000004,3.0,1.0e+25,-0.0,3],"empty":[],"object":{}}',
            '{}',
            '{"op":"save"}',
        ], WriteCli::ops($this->dir));
    }
}
