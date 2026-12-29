<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The session a {@see Writer} gives the `build` of a call: the ops of the
 * write are written on it. It has no way to save or close the session: the
 * writer saves when `build` returns. The package makes it, not its caller.
 *
 * In this version of the package, {@see self::rawOp()} is the one method that
 * writes an op.
 *
 * A method does not check what the engine takes: an op that is not valid, or
 * that the engine refuses, stops the session, and the {@see Result} of the
 * writer's call says why. Once the session has stopped, an op is still checked
 * for what cannot be written as JSON, and is not sent.
 *
 * Every method throws a {@see ClosedException} once `build` has ended. An
 * exception that leaves the package while it holds or sends an op, such as one
 * a signal handler throws, interrupts the session: nothing is saved, and an op
 * written after that throws a {@see ClosedException} whose previous exception
 * is the one that interrupted the session.
 *
 * A signal handler must not write ops: one written while the package holds or
 * sends an op throws a {@see ClosedException} with no previous exception.
 */
final class WriteSession
{
    private readonly OpSender $ops;

    /** @internal the package makes it */
    public function __construct(WriteHandle $handle)
    {
        $this->ops = new OpSender($handle);
    }

    /**
     * Writes one op with the engine's own names, given as an array:
     * `['op' => 'addSheet', 'name' => 'Sheet1']`. No key is renamed and no
     * value is changed.
     *
     * An array whose keys are 0, 1, 2 and so on, in that order, is a JSON
     * array, any other an object, and an empty one inside `$op` is `[]`; a
     * stdClass is an object, so `new \stdClass()` writes `{}`. The other values
     * are null, a string, an int, a float and a bool.
     *
     * @param array<mixed> $op
     *
     * @throws \InvalidArgumentException for a value that is not one of those above, NAN, INF, a string or a key
     *                                   that is not UTF-8, and arrays nested more than 512 deep
     * @throws ClosedException once `build` has ended, once the session was interrupted, and in a signal handler
     *                         that runs while the package holds or sends an op
     */
    public function rawOp(array $op): void
    {
        $this->ops->send(static fn(): string => OpJson::line($op));
    }

    /**
     * Whether the engine has stopped the session, as it does at the first op
     * that is not valid or is refused.
     *
     * `stopped()` first sends the ops written so far and answers once the
     * engine has read them, so it is true right after the op that stopped the
     * session. A `true` is always right. Where the pipe to the CLI holds more
     * than 64 KiB (Linux with a page size above 4 KiB), `stopped()` may still be
     * false right after that op, and is true at a later call; the result of the
     * session is the same either way, except that its `stop` is then null.
     *
     * It is true too once the CLI has ended for another reason, and, with
     * nothing sent, once the session was interrupted. In a signal handler that
     * runs while the package holds or sends an op, it sends nothing and returns
     * the answer known so far.
     *
     * @throws ClosedException once `build` has ended
     */
    public function stopped(): bool
    {
        return $this->ops->stopped();
    }
}
