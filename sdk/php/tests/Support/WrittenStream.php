<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/**
 * A stream wrapper that stands for the standard input of the CLI. It keeps
 * the bytes written to it, and a test decides what each write returns or
 * throws. It does not stand for a broken pipe: PHP raises no error for a
 * wrapper that returns false.
 */
final class WrittenStream
{
    private const SCHEME = 'xlsxgraftwritten';

    /** The bytes the stream took. */
    public static string $written = '';

    /** How many times PHP asked the stream to write. */
    public static int $calls = 0;

    /**
     * Returns how many bytes of its argument the stream takes, or throws;
     * without a closure it takes them all. Null is a write that a signal
     * interrupted before it took a byte: fwrite() then returns false and raises
     * no error.
     *
     * @var (\Closure(string): (int|null))|null
     */
    public static ?\Closure $takes = null;

    /** @var resource|null set by PHP */
    public $context;

    /**
     * A new stream that has taken no bytes.
     *
     * @param (\Closure(string): (int|null))|null $takes
     *
     * @return resource
     */
    public static function open(?\Closure $takes = null)
    {
        self::$written = '';
        self::$calls = 0;
        self::$takes = $takes;
        in_array(self::SCHEME, stream_get_wrappers(), true) || stream_wrapper_register(self::SCHEME, self::class);
        $stream = fopen(self::SCHEME.'://stdin', 'w');

        $stream !== false || throw new \LogicException('the stream did not open');
        // One fwrite() of up to 1 MiB is one call of stream_write; PHP splits it every 8 KiB by default.
        stream_set_chunk_size($stream, 1024 * 1024);

        return $stream;
    }

    public function stream_open(string $path, string $mode, int $options, ?string &$openedPath): bool
    {
        return true;
    }

    public function stream_write(string $data): int|false
    {
        self::$calls++;
        $taken = self::$takes === null ? strlen($data) : (self::$takes)($data);
        self::$written .= substr($data, 0, (int) $taken);

        return $taken ?? false;
    }
}
