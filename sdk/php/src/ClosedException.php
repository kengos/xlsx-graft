<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * A {@see Book} or its rows used after the callback of
 * {@see XlsxReader::open()} returned, which closed it, or a
 * {@see WriteSession} used after its `build` ended, or by a signal handler
 * that writes an op while the package holds or sends one. A mistake in the
 * code calling this package, so it is thrown rather than returned in a
 * {@see Result}.
 *
 * It is thrown too for a write session that an exception interrupted while the
 * package held or sent an op, when `build` caught that exception: by each op
 * after it, and by the method of {@see Writer} when `build` returns. The
 * previous exception is then the one that interrupted the session, and the
 * whole write is to be run again. It has no previous exception otherwise, also
 * when a signal handler writes an op while the package holds or sends one.
 *
 * Only the process that made a write session uses it. In a process forked from
 * it while the session is open, by `build` or by a signal handler, each method
 * of the session throws this exception, and so does the method of
 * {@see Writer}, also when the fork came once `build` had returned, while the
 * CLI saves. The session of the process that made it goes on.
 *
 * Only the process that started the CLI for a call that reads uses that run. In
 * a process forked from it, the next row of a {@see Sheet::rows()} whose first
 * row was asked for before the fork throws this exception, and so does a call
 * during whose wait for the CLI a signal handler forked. The read of the
 * process that started it goes on, and the forked process may call the method
 * again.
 */
final class ClosedException extends XlsxGraftException {}
