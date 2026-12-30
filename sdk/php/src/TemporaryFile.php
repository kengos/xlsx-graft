<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes bytes to a file in a directory that only this user may enter, for the
 * CLI to read by its path (docs/sdk.md § Running the CLI), and removes both.
 * Each file has a directory of its own, made by {@see TemporaryFolder}. Only
 * the process that wrote the file removes it.
 *
 * @internal
 */
final class TemporaryFile
{
    /** The process that wrote the file. */
    private readonly OwnProcess $owner;

    private function __construct(public readonly string $path)
    {
        $this->owner = new OwnProcess(OwnProcess::READ);
    }

    /**
     * Makes a new directory in `$dir` ({@see TemporaryFolder::make()}), writes
     * `$data` to a new file named `xlsx-graft` followed by `$suffix` in it,
     * and returns the file. When the write fails, it removes only what it made:
     * the file if it was opened, then the directory.
     *
     * @throws \RuntimeException when the file cannot be written, its message the reason
     */
    public static function write(string $dir, string $suffix, string $data): self
    {
        $folder = TemporaryFolder::make($dir);
        try {
            return new self(TemporaryFolder::write($folder, 'xlsx-graft'.$suffix, $data));
        } catch (\RuntimeException $e) {
            @rmdir($folder);

            throw $e;
        }
    }

    /**
     * Removes the file and the directory `write` made for it, if they exist.
     * Does nothing in a process forked from the one that wrote the file.
     */
    public function remove(): void
    {
        if ($this->owner->isCurrent()) {
            @unlink($this->path);
            @rmdir(dirname($this->path));
        }
    }
}
