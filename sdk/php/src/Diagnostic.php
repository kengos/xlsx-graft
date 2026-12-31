<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * One thing the engine reported about a call.
 *
 * The engine's own diagnostics (a read's {@see Result::$diagnostics}) carry
 * every field of the JSON every host prints, keys as written there, JSON
 * objects as arrays. One this package makes itself, such as a CLI run that
 * failed, is an `error` with `args` and `location` empty and no `decidedBy`
 * or `fix`. It is the `error` of a result, but for the engine's version, whose
 * failure is in the diagnostics.
 *
 * `$message` is one short line when it quotes a path, a name, a time zone, the
 * operating system's words or what the CLI wrote. `$detail` is then the same
 * message with that text whole, line feeds and control characters included, so
 * `$detail ?? $message` is all there is to show. It is the engine's
 * `error.detail`, or this package's own for a diagnostic it makes, and always
 * valid UTF-8. It is null when `$message` is whole, when what it cuts may be
 * the workbook's (the CLI's output), and in each of the engine's diagnostics:
 * the `detail` in the `$args` of some is another thing, a text of the workbook
 * cut short.
 */
final readonly class Diagnostic
{
    /**
     * @param string $code the stable, machine-readable part
     * @param string $message for people, one short line
     * @param string $severity `error`, `warn` or `notice`
     * @param array<mixed> $args the values the message names, by name
     * @param array<mixed> $location where in the workbook: its part, cell or row, as the engine says
     * @param array<mixed>|null $decidedBy the rule or the source the engine followed, when it says
     * @param array<mixed>|null $fix how to resolve it, when the caller can
     * @param string|null $detail the whole of `$message`, when that says less
     */
    public function __construct(
        public string $code,
        public string $message,
        public string $severity = 'error',
        public array $args = [],
        public array $location = [],
        public ?array $decidedBy = null,
        public ?array $fix = null,
        public ?string $detail = null,
    ) {}
}
