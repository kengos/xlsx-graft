<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\CliNotFoundException;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\WritePlan;
use XlsxGraft\WriteRun;

/**
 * The temporary folder of a write session, made in a directory of the test's
 * own: {@see WritePlan}'s `$dir`, which {@see \XlsxGraft\Writer} always sets to
 * PHP's temporary directory.
 */
final class WriteRunTest extends TestCase
{
    private string $dir;

    protected function setUp(): void
    {
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testFilesThatTheCliLeftInTheFolderAreRemovedWithIt(): void
    {
        mkdir("{$this->dir}/tmp");
        $cli = Engine::fakeCli($this->dir, 'cat > /dev/null; cd "$(dirname "${5#--output=}")"; touch .hidden left; ls -A | wc -l | tr -d " " > ../../left; kill -9 $$');
        $result = WriteRun::call($this->plan($cli, "{$this->dir}/tmp"), static fn() => null);

        self::assertSame('exit_status', $result->error?->code);
        self::assertSame("4\n", file_get_contents("{$this->dir}/left"));
        self::assertSame(['.', '..'], scandir("{$this->dir}/tmp"));
    }

    public function testNoFolderIsLeftWhenTheCliCannotStart(): void
    {
        $cli = "{$this->dir}/none";
        try {
            WriteRun::call($this->plan($cli, $this->dir), static fn() => self::fail('build was called'));
            self::fail('no CliNotFoundException');
        } catch (CliNotFoundException $e) {
            self::assertStringStartsWith("{$cli} could not be run (", $e->getMessage());
        }

        self::assertSame(['.', '..'], scandir($this->dir));
    }

    public function testADirectoryThatIsNotThereIsAnIoErrorThatNamesWhatWasToBeWritten(): void
    {
        $build = static fn() => self::fail('build was called');
        $none = "{$this->dir}/none";
        $workbook = WriteRun::call($this->plan('unused', $none), $build);
        $policy = WriteRun::call(new WritePlan('unused', '{}', 'create', '{"op":"create"}', '{"op":"save"}', 'out.xlsx', null, null, $none), $build);

        self::assertSame(['io', 'io'], [$workbook->error?->code, $policy->error?->code]);
        self::assertStringStartsWith("the workbook could not be written to a temporary file ({$none}/xlsx-graft-", $workbook->error->message ?? '');
        self::assertStringStartsWith("the policy could not be written to a temporary file ({$none}/xlsx-graft-", $policy->error->message ?? '');
        self::assertNull($workbook->value);
    }

    /** The plan of `openBytes` with a policy, its folder made in `$dir`. */
    private function plan(string $cli, string $dir): WritePlan
    {
        return new WritePlan($cli, '{}', 'openBytes', '{"op":"open"}', '{"op":"save"}', null, null, 'input', $dir);
    }
}
