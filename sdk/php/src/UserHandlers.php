<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Runs code of this package while the handlers of the application are kept
 * from running: its error handler and its signal handlers.
 *
 * PHP calls the error handler for a warning that `@` suppresses too, and a
 * handler may throw (many frameworks turn every warning into an exception). An
 * exception out of an `unlink` or an `fwrite` whose failure the package
 * handles itself would leave a file or a session half done.
 *
 * With pcntl_async_signals() on, PHP runs a signal handler between any two
 * statements. It could raise a warning between an fwrite() and the reading of
 * its error, throw out of the removal of the temporary files, or throw an
 * exception of a type that the package catches as its own. So a signal that
 * comes while `$body` runs has its handler run once `$body` has ended: what the
 * handler throws leaves {@see self::aside()} then, and exit() in it ends PHP
 * then.
 *
 * The code that writes a workbook keeps these rules:
 *
 * - Code that uses a file, a pipe or a process, and a `catch` of its failures,
 *   runs in `$body`. The one wait outside is the wait for the CLI to save
 *   ({@see WriteRun}), and the one `catch` around a call of aside() is that of
 *   {@see WriteHandle}, which records the exception that interrupts a session.
 * - `$body` calls no code of the application, such as `build`.
 * - An op method makes the JSON of its op outside aside(): an exception of a
 *   signal handler then reaches `build` with nothing of that op sent.
 *
 * Not kept from running: a signal handler where pcntl_signal_dispatch() alone
 * is disabled, a destructor of the application that PHP's garbage collector
 * calls, and a handler of sapi_windows_set_ctrl_handler(). When two signals
 * wait and the handler of the first throws, PHP drops the second.
 *
 * @internal
 */
final class UserHandlers
{
    /** Whether `$body` of {@see self::aside()} runs now, with the application's error handler set aside. */
    private static bool $inside = false;

    /** Whether that aside() holds the signals too. */
    private static bool $held = false;

    /**
     * Calls `$body` with PHP's own error handling and the signals held, and
     * gives both back to the application however `$body` ends. PHP's own error
     * handling obeys `@` and keeps the message for error_get_last(), so `$body`
     * puts `@` before each call that may raise a warning.
     *
     * @template T
     *
     * @param callable(): T $body
     *
     * @return T
     */
    public static function aside(callable $body): mixed
    {
        if (self::$inside) {
            // An aside() inside another: the outer one set the handlers aside, and gives them back.
            return $body();
        }
        if (!self::signalsRunAtOnce()) {
            return self::withoutErrorHandler($body);
        }
        try {
            // In the try: a signal handler can throw as this call returns, when the signals are held already.
            pcntl_async_signals(false);
            self::$held = true;

            return self::withoutErrorHandler($body);
        } finally {
            self::$held = false;
            // After the application's error handler is set again, which gets the warnings of a signal handler.
            pcntl_async_signals(true);
            pcntl_signal_dispatch();
        }
    }

    /**
     * Runs the signal handlers of the application whose signals wait, for
     * `$body` to call where it waits for the CLI. The application's error
     * handler is set again for them. What a handler throws leaves this method,
     * and `$body` cleans up in a `finally`, in which no handler runs. Does
     * nothing outside aside(), and where aside() does not hold the signals.
     */
    public static function dispatch(): void
    {
        if (!self::$held) {
            return;
        }
        self::$inside = self::$held = false;
        restore_error_handler();
        try {
            pcntl_signal_dispatch();
        } finally {
            set_error_handler(static fn(): bool => false);
            self::$inside = self::$held = true;
            // A signal handler may have turned them on.
            pcntl_async_signals(false);
        }
    }

    /**
     * @template T
     *
     * @param callable(): T $body
     *
     * @return T
     */
    private static function withoutErrorHandler(callable $body): mixed
    {
        try {
            // The first statement of the try, so an exception of a signal
            // handler right after it still restores the application's handler.
            // A handler that returns false passes the error to PHP's own one.
            set_error_handler(static fn(): bool => false);
            self::$inside = true;

            return $body();
        } finally {
            self::$inside = false;
            restore_error_handler();
        }
    }

    /**
     * Whether PHP runs the signal handlers between any two statements now.
     * False for an application that calls pcntl_signal_dispatch() itself or
     * declares ticks, in a signal handler that {@see self::dispatch()} runs,
     * and where PHP lacks one of the two functions (no pcntl extension, or
     * disable_functions).
     */
    private static function signalsRunAtOnce(): bool
    {
        return function_exists('pcntl_async_signals') && function_exists('pcntl_signal_dispatch') && pcntl_async_signals();
    }
}
