<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The files of one write session that the CLI reads or writes by their paths:
 * the policy, and for a session in memory the workbook to open and the
 * workbook written. They are in one temporary folder that only this user may
 * enter, made when one of them is needed.
 *
 * @internal
 */
final class WriteFiles
{
    private const POLICY = 'policy.json';

    private const INPUT = 'input.xlsx';

    private const OUTPUT = 'output.xlsx';

    /** The path of the folder while it exists. */
    private ?string $folder = null;

    public function __construct(private readonly WritePlan $plan) {}

    /**
     * Makes the folder and writes the files the CLI reads. Returns null when
     * every file was written, and a diagnostic with the reason when the folder
     * or a file could not be. {@see self::remove()} removes what was made in
     * both cases.
     */
    public function write(): ?Diagnostic
    {
        $plan = $this->plan;
        if ($plan->policy === null && $plan->output !== null) {
            return null;
        }
        $what = $plan->output === null ? 'the workbook' : 'the policy';
        try {
            $this->folder = TemporaryFolder::make($plan->dir);
            $plan->data === null || TemporaryFolder::write($this->folder, self::INPUT, $plan->data);
            $what = 'the policy';
            $plan->policy === null || TemporaryFolder::write($this->folder, self::POLICY, $plan->policy);
        } catch (FileNotWrittenException $e) {
            return CliDiagnostic::notWritten($what, $e);
        }

        return null;
    }

    /** @return list<string> the arguments of the CLI, each option one argument, so a value that starts with `-` is not read as a flag */
    public function arguments(): array
    {
        $arguments = ['write', '--format', 'json'];
        $this->plan->policy === null || $arguments[] = '--policy='.$this->path(self::POLICY);
        $arguments[] = '--output='.($this->plan->output ?? $this->path(self::OUTPUT));
        $input = $this->plan->data === null ? $this->plan->input : $this->path(self::INPUT);

        return $input === null ? $arguments : [...$arguments, '--', $input];
    }

    /**
     * The bytes of the workbook that a session in memory wrote, false when
     * they cannot be read (the session wrote none, for example), and null for
     * a session that writes to a path of the caller.
     */
    public function workbook(): string|false|null
    {
        return $this->plan->output === null ? @file_get_contents($this->path(self::OUTPUT)) : null;
    }

    /**
     * Removes the folder and every file in it, also one the CLI left when it
     * was killed. A second call does nothing.
     */
    public function remove(): void
    {
        if ($this->folder === null) {
            return;
        }
        foreach (array_diff(@scandir($this->folder) ?: [], ['.', '..']) as $name) {
            @unlink($this->path($name));
        }
        @rmdir($this->folder);
        $this->folder = null;
    }

    private function path(string $name): string
    {
        return $this->folder.DIRECTORY_SEPARATOR.$name;
    }
}
