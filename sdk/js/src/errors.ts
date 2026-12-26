/**
 * What this package throws.
 *
 * A call into the engine never throws; it returns a `Result`. What throws is a
 * setup that cannot reach the engine ({@link LibraryNotFoundError}), a policy
 * the engine does not take, given to a `Verifier` or a `Writer` when it is made
 * ({@link PolicyInvalidError}), a book or a write session used after its
 * callback or a write session that was interrupted ({@link ClosedError}), and
 * a call this package built wrongly, which the engine refuses (an
 * {@link XlsxGraftError}: a bug of the package). A call made wrongly by the
 * caller throws JavaScript's own errors: a RangeError for a policy and rules of
 * more than 2 MiB of JSON given to a `Verifier`, a RangeError too for a value
 * of a sheet request that the engine refuses (`maxRows: 0`), a string with a lone
 * surrogate in one or sheet request options of more than 2 MiB, and a TypeError
 * for the other mistakes, such as a value of a type JSON does not have, a URL that
 * Node.js makes no path of, or a key that the object given does not take.
 * {@link Writer} lists what its calls throw.
 * NaN or an infinity in a policy, in rules or in a sheet request is a RangeError,
 * and so are a policy and rules nested more than 100 objects and arrays deep.
 */

import type { Diagnostic } from './diagnostic.js';

/** The root of what this package throws. */
export class XlsxGraftError extends Error {
  override name = 'XlsxGraftError';
}

/**
 * No engine addon could be found or loaded, or the one found lacks a function
 * this package calls.
 *
 * A configuration mistake, not a failed call, so it is thrown rather than
 * returned as a `Result`.
 */
export class LibraryNotFoundError extends XlsxGraftError {
  override name = 'LibraryNotFoundError';
}

/**
 * A book or a write session used after its callback ended, when it is closed.
 *
 * A mistake in the caller's code, not a failed call, so it is thrown.
 *
 * It is also thrown by a write session that an exception interrupted while the
 * package held or sent an op (a stack overflow), when the caller's `build`
 * caught that exception: by each later op, and by the writer's call in place of
 * a result. `cause` is then that exception, and nothing is saved.
 */
export class ClosedError extends XlsxGraftError {
  override name = 'ClosedError';
}

/**
 * The engine does not take the policy given to a `Verifier` or a `Writer`.
 *
 * A mistake in the caller's policy, not a failed call, so it is thrown. It is
 * thrown too when the check of the policy itself fails: then the first of
 * `diagnostics` is that failure's error, its code `panic`, `null_arg`,
 * `unknown_status` or `diagnostics_unreadable`.
 */
export class PolicyInvalidError extends XlsxGraftError {
  override name = 'PolicyInvalidError';
  /**
   * What is wrong, a `policy_invalid` diagnostic for each key, and the
   * engine's `error` first when it gave one.
   */
  readonly diagnostics: readonly Diagnostic[];

  constructor(diagnostics: readonly Diagnostic[]) {
    super(`the policy is not valid: ${diagnostics.map((d) => d.message).join('; ')}`);
    this.diagnostics = Object.freeze([...diagnostics]);
  }
}
