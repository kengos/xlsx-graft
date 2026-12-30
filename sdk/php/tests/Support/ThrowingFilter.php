<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/**
 * A stream filter that throws an exception out of the next fwrite() to a
 * stream. It stands for an exception that a signal handler throws while the
 * package writes to the standard input of the CLI.
 */
final class ThrowingFilter extends \php_user_filter
{
    private const NAME = 'xlsxgraft.throwing';

    private static ?\Throwable $next = null;

    /**
     * Makes the next fwrite() to the standard input of a CLI throw `$next`.
     * That CLI is the one started after `$before` was taken from
     * get_resources('stream').
     *
     * @param array<resource> $before
     */
    public static function interruptCliStartedAfter(array $before, \Throwable $next): void
    {
        in_array(self::NAME, stream_get_filters(), true) || stream_filter_register(self::NAME, self::class);
        $found = [];
        foreach (array_diff_key(get_resources('stream'), $before) as $stream) {
            // The other streams of the CLI are temporary files, open to read and write.
            if (stream_get_meta_data($stream)['mode'] === 'w') {
                $found[] = $stream;
            }
        }
        count($found) === 1 || throw new \LogicException(count($found).' streams are open to write only, not 1');
        self::$next = $next;
        stream_filter_append($found[0], self::NAME, STREAM_FILTER_WRITE);
    }

    /**
     * @param resource $in
     * @param resource $out
     * @param int $consumed
     */
    public function filter($in, $out, &$consumed, bool $closing): int
    {
        while (($bucket = stream_bucket_make_writeable($in)) !== null) {
            $consumed += is_string($bucket->data) ? strlen($bucket->data) : 0;
            stream_bucket_append($out, $bucket);
        }
        if (self::$next !== null) {
            $next = self::$next;
            self::$next = null;

            throw $next;
        }

        return PSFS_PASS_ON;
    }
}
