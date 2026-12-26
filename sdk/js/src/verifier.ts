/**
 * Verifies workbooks through the engine addon, under the host's policy and the
 * rules of the caller.
 */

import { type Addon, open as openAddon } from './addon.js';
import * as bytes from './bytes.js';
import { LibraryNotFoundError } from './errors.js';
import * as optionKeys from './optionKeys.js';
import { MAX_OPTIONS_BYTES } from './optionsLimit.js';
import * as pathInput from './pathInput.js';
import * as policyJson from './policyJson.js';
import type { Result } from './result.js';
import * as verifyReport from './verifyReport.js';
import type { VerifyRules } from './verifyRules.js';
import * as verifyRules from './verifyRules.js';

export interface VerifierOptions {
  /**
   * The host's policy: the engine's limits, `failOn`, `denyScheduled` and
   * `forbid` (`{ functions: [...], parts: [...] }`), written as the engine
   * names them (camelCase); no key is renamed and no value is changed. `null`
   * or left out is the engine's defaults, and a key whose value is `undefined`
   * is as if it were left out. The policy is copied as JSON when the verifier is
   * made: changing `policy` after changes nothing. It holds only the values JSON
   * has, in plain objects and arrays. A lone surrogate in a string of the policy
   * (a key too) is written as U+FFFD, and the engine checks that string as it
   * checks any other.
   */
  policy?: Readonly<Record<string, unknown>> | null;
  /** The engine addon's path, used when `XLSX_GRAFT_ADDON` is not set; `null` is as if left out. */
  addon?: string | null;
}

/** The keys of {@link VerifierOptions}. */
const KEYS: readonly (keyof VerifierOptions)[] = ['policy', 'addon'];

/**
 * Verifies workbooks under the host's policy (given to the constructor, which
 * has the engine check it) and the rules of the caller (given to each call).
 *
 * A verifier does not change once it is made, and a call keeps no state in
 * it. A worker thread makes its own verifier: an object is not shared between
 * threads.
 *
 * @example
 * ```ts
 * const verifier = new Verifier({ policy: { maxFormulaBytes: 32768 } });
 * const result = verifier.verify('book.xlsx', { targets: ['excel >= 2016'], allowParts: ['macro'] });
 * for (const d of result.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
 * if (result.error) console.error(result.error.message);
 * ```
 */
export class Verifier {
  readonly #addon: Addon;
  // The policy's JSON as the engine accepted it; the string `null` when no policy was given.
  readonly #policy: string;

  /**
   * Throws a {@link PolicyInvalidError} when the engine does not take the
   * policy, a {@link LibraryNotFoundError} when no engine addon is found or the
   * addon of an older engine lacks the verify functions, and a TypeError for
   * `options` or a policy that is not a plain object (for example a `Map`), for
   * a key of `options` that is not an option and for a policy that holds a
   * value of a type JSON does not have (a function, a BigInt, an instance of a
   * class such as a `Map` or a `Date`, `undefined` in an array), an object that
   * contains itself or an object with an enumerable key that is a symbol, and a
   * RangeError for a policy that holds NaN or an infinity or is nested more than
   * 100 objects and arrays deep. An `addon` that is not a string is a TypeError
   * too. It checks `options` and the values of the policy, then the type of
   * `addon`, and then looks for the addon, which checks the policy.
   */
  constructor(options: VerifierOptions = {}) {
    optionKeys.check(options, KEYS, 'options');
    const { policy, addon } = options;
    const json = policyJson.json(policy);
    const loaded = openAddon({ path: addon }).addon;
    if (
      typeof loaded.verifyPath !== 'function' ||
      typeof loaded.verifyBytes !== 'function' ||
      typeof loaded.checkPolicy !== 'function'
    ) {
      throw new LibraryNotFoundError(
        'the engine addon exports no `verifyPath`, `verifyBytes` or `checkPolicy`',
      );
    }
    this.#addon = loaded;
    this.#policy = policyJson.checked(loaded, json);
    Object.freeze(this);
  }

  /**
   * Verifies the workbook at `path`, a path or a `file:` URL.
   *
   * The result is successful when the engine's `ok` is true, and it has no
   * value (`value` is `null`). A file that cannot be read is an `io` `error`.
   * A fault of the rules is a `rules_invalid` or `target_invalid` diagnostic,
   * and the workbook is not opened. With `failOn: 'warn'` a result fails on a
   * warning with no error diagnostic. For a path that is not well-formed
   * UTF-16 (a lone surrogate) the engine cannot be given the name, so this
   * package reads the file and verifies its bytes: Node.js opens the name with
   * U+FFFD in place of the lone surrogate. If this package cannot read the
   * file, the result has an `io` `error` and the engine does not check the
   * rules.
   *
   * A lone surrogate in a string of the rules is written as U+FFFD, and the
   * engine checks that string as it checks any other.
   *
   * Throws a TypeError for `rules` that are not a plain object (for example a
   * `Map`), for a key of `rules` that is not a rule, for a rule that holds a
   * value of a type JSON does not have (as in the policy), an object that
   * contains itself or an object with an enumerable key that is a symbol, and for
   * a `path` that is neither a string nor a URL that Node.js makes a path of (one
   * that is not a `file:` URL is not), and a RangeError for a rule that holds NaN
   * or an infinity, for rules nested more than 100 objects and arrays deep and for
   * a policy and rules that make more than 2 MiB of JSON. When it throws one of
   * these errors, it has not opened the workbook.
   */
  verify(path: string | URL, rules: VerifyRules = {}): Result<null> {
    const options = this.#options(rules);
    return pathInput.call(
      path,
      (name) => verifyReport.call(this.#addon.verifyPath(name, options)),
      (data) => verifyReport.call(this.#addon.verifyBytes(data, options)),
    );
  }

  /**
   * As {@link Verifier.verify}, the workbook being the bytes of `data`, read
   * in place for the call and not copied: JavaScript waits on the call, so
   * `data` does not change during it. A `SharedArrayBuffer` another thread
   * writes during the call is the caller's to prevent.
   *
   * Throws as {@link Verifier.verify} does, and a TypeError for `data` that is
   * not a Uint8Array, once it has checked `rules`.
   */
  verifyBytes(data: Uint8Array, rules: VerifyRules = {}): Result<null> {
    const options = this.#options(rules);
    return verifyReport.call(this.#addon.verifyBytes(bytes.view(data), options));
  }

  // The options JSON: the policy and the rules the caller gave, by the
  // engine's names. Throws, in this order, a TypeError for rules that are not a
  // plain object or have a key that is not a rule (verifyRules.check), what
  // verifyRules.json throws, and a RangeError for more than MAX_OPTIONS_BYTES of
  // JSON.
  #options(rules: VerifyRules): string {
    verifyRules.check(rules);
    const options = `{"policy":${this.#policy},"rules":${verifyRules.json(rules)}}`;
    const size = Buffer.byteLength(options);
    if (size > MAX_OPTIONS_BYTES) {
      throw new RangeError(
        `the policy and the rules are ${size} bytes of JSON; the engine takes ${MAX_OPTIONS_BYTES}`,
      );
    }
    return options;
  }
}
