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
 * comes while `$body` runs has its handler run once `$body` has ended, or where
 * `$body` calls {@see self::dispatch()}: what the handler throws leaves
 * {@see self::aside()} then, and exit() in it ends PHP then.
 *
 * The code that writes a workbook keeps these rules:
 *
 * - Code that uses a file, a pipe or a process, and a `catch` of its failures,
 *   runs in `$body`. The one wait outside is the wait for the CLI to save
 *   ({@see WriteRun}), which only asks whether the CLI still runs
 *   ({@see CliChild::running()}), and the one `catch` around a call of aside()
 *   is that of {@see WriteHandle}, which records the exception that interrupts
 *   a session.
 * - {@see WriteRun} and {@see WritePipe} call {@see OwnProcess::aside()} and
 *   {@see OwnProcess::cleanUp()}, never aside() itself: a signal handler may
 *   fork wherever it runs, and the forked process goes on from there. It is
 *   refused at the next step that uses what belongs to the session.
 * - `$body` calls no code of the application, such as `build`.
 * - An op method makes the JSON of its op outside aside(): an exception of a
 *   signal handler then reaches `build` with nothing of that op sent. A row
 *   method does so for each of its op lines: the lines before are sent or held
 *   then, and the one being made is dropped.
 *
 * The code that reads a workbook (the version, a verification, the views, and
 * the sheets and rows of a book) keeps these rules instead:
 *
 * - Each step runs in one `$body`, whole: writing the temporary files, starting
 *   the CLI, waiting for it, reading its output, and the cleanup.
 * - Where `$body` waits for the CLI ({@see CliChild::wait()} with true,
 *   {@see CliProcess::drain()}, and {@see CliProcess::line()} for a read that
 *   a signal cut short), it calls {@see CliChild::dispatch()}, never
 *   dispatch() itself: a signal handler may fork there, and the forked process
 *   is refused as the handler returns. No `catch` of the package is around such
 *   a call, only a `finally`.
 * - A run of the CLI and a temporary file know the process they belong to
 *   ({@see OwnProcess}), as a forked process may start runs of its own beside
 *   them. In another process a read of the run throws, and the cleanup of
 *   either does nothing.
 * - What `$body` returns is a value, or is kept before `$body` returns by the
 *   object that cleans up: an exception of a signal handler at the end of
 *   aside() drops what `$body` returned.
 *
 * An exception of a signal handler can also leave aside() before `$body`
 * starts. So, in the code that writes and in the code that reads, an aside()
 * that only cleans up has a second call that cleans up then:
 * {@see XlsxReader} calls {@see BookCore::close()} twice, and
 * {@see WriteRun::call()} and the destructor of the run call the close() of the
 * run twice.
 *
 * Code of the application that runs in `$body` all the same: a class that
 * extends DateTimeZone, an autoloader, and a stream wrapper registered for
 * `file://`. Its warnings do not reach the application's error handler.
 *
 * Not kept from running: a signal handler where pcntl_signal_dispatch() alone
 * is disabled, a destructor of the application that PHP's garbage collector
 * calls, and a handler of sapi_windows_set_ctrl_handler(). When two signals
 * wait and the handler of the first throws, PHP drops the second. When a
 * signal handler calls pcntl_async_signals(true) in {@see self::dispatch()},
 * and the handler of a second signal does so too and throws as dispatch()
 * turns them off again, the handler of a third signal runs in the cleanup of
 * `$body`: what it throws may leave the CLI and the temporary files.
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
            // Again when a signal handler that runs as this call returns turned them on.
            while (pcntl_async_signals(false));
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
            try {
                // A signal handler may have turned them on, also one that runs as this call returns.
                while (pcntl_async_signals(false));
            } finally {
                set_error_handler(static fn(): bool => false);
                self::$inside = self::$held = true;
            }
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
