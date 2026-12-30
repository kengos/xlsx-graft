<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * What a write session needs to start. Every argument of the call has been
 * checked, except that a path may still be empty or hold a NUL ({@see CliPath}).
 *
 * @internal
 */
final readonly class WritePlan
{
    /**
     * @param string|null $policy the policy as JSON, when there is one
     * @param string $entry the method of {@see Writer} that was called
     * @param string $first the `create` or `open` op, a line without its line break
     * @param string $save the `save` op, a line without its line break
     * @param string|null $output the path of the workbook to write; null returns its bytes
     * @param string|null $input the path of the workbook to open, when a path was given
     * @param string|null $data the bytes of the workbook to open, when bytes were given
     * @param string $dir where the temporary folder of the session goes
     */
    public function __construct(
        public string $cli,
        public ?string $policy,
        public string $entry,
        public string $first,
        public string $save,
        public ?string $output,
        public ?string $input,
        public ?string $data,
        public string $dir,
    ) {}
}
