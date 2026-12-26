<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Makes a directory that only this user may enter, and writes new files in it
 * (docs/sdk.md § Running the CLI). The caller removes the files and the
 * directory.
 *
 * @internal
 */
final class TemporaryFolder
{
    /**
     * Makes the directory `xlsx-graft-<random>` in `$dir` and returns its path.
     *
     * @throws FileNotWrittenException when it cannot be made, its message the path and the reason
     */
    public static function make(string $dir): string
    {
        $folder = $dir.DIRECTORY_SEPARATOR.'xlsx-graft-'.bin2hex(random_bytes(8));
        error_clear_last();
        // mkdir fails for a name that exists, so this package never uses or
        // removes what another user made. Mode 0700 is only lowered by the
        // umask, never raised, so only this user may enter the directory
        // whatever the mode of a file in it. The process's umask is left
        // alone, so a file another thread creates (PHP built with ZTS) is not
        // affected. A file is not created with fopen and then chmod'ed to 0600
        // with the umask left alone: a descriptor another user opened on the
        // file before the chmod could still read what is written later. On
        // Windows mkdir ignores the mode, and the directory takes the access
        // list of `$dir`.
        if (!@mkdir($folder, 0o700)) {
            throw new FileNotWrittenException("{$folder}: ".(error_get_last()['message'] ?? 'mkdir failed'));
        }

        return $folder;
    }

    /**
     * Writes `$data` to a new file named `$name` in `$folder`, as `make`
     * returned it, and returns the file's path. When the write fails, it
     * removes the file if it opened it; the folder stays.
     *
     * @throws FileNotWrittenException when the file cannot be written, its message the reason
     */
    public static function write(string $folder, string $name, string $data): string
    {
        $path = $folder.DIRECTORY_SEPARATOR.$name;
        error_clear_last();
        $file = @fopen($path, 'x');
        $written = $file !== false && @fwrite($file, $data) === strlen($data);
        $file === false || fclose($file);
        if (!$written) {
            $why = error_get_last()['message'] ?? 'a short write';
            $file === false || @unlink($path);

            throw new FileNotWrittenException($why);
        }

        return $path;
    }
}
