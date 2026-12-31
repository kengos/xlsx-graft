import * as opJson from './opJson.js';
import * as optionKeys from './optionKeys.js';

/**
 * One thing the engine reported about a call.
 *
 * The engine's own diagnostics (a read's `Result.diagnostics`) carry every
 * field of the JSON every host prints, keys as written there. One this
 * package makes from a C ABI status is an `error` with `args` and `location`
 * empty and no `decidedBy` or `fix`.
 *
 * It is frozen, with every object and array in it, before the constructor
 * returns, so a class that extends it can add no public field of its own.
 */
export class Diagnostic {
  /** The stable, machine-readable part. */
  readonly code: string;
  /** `error`, `warn` or `notice`. One this package does not know is kept as it is. */
  readonly severity: string;
  /** One short line for people. */
  readonly message: string;
  /**
   * The whole of what `message` says, line breaks included, when `message`
   * quotes a path, a name the caller gave or an error of the system in less
   * than the whole of it; otherwise `null`, so `detail ?? message` is the
   * fullest there is. It is `null` too where what `message` cuts is the
   * workbook's.
   */
  readonly detail: string | null;
  /** The values the message names, by name. */
  readonly args: Readonly<Record<string, unknown>>;
  /** Where in the workbook: its part, cell or row, as the engine says. */
  readonly location: Readonly<Record<string, unknown>>;
  /** The rule or the source the engine followed, when it says. */
  readonly decidedBy: Readonly<Record<string, unknown>> | null;
  /** How to resolve it, when the caller can. */
  readonly fix: Readonly<Record<string, unknown>> | null;

  /**
   * Throws a TypeError for a key of `fields` that is not one of
   * {@link DiagnosticFields}, for a `code`, `severity` or `message` that is not
   * a string, for a `detail` that is neither a string nor `null`, for `null` or
   * no argument, and for an `args`, `location`,
   * `decidedBy` or `fix` that is not a plain object (the last two may be `null`)
   * or that holds a value JSON does not have, an object with an enumerable
   * symbol key or an object that contains itself; a RangeError for one that holds
   * NaN or an infinity.
   *
   * The four are copied, without the keys whose value is `undefined`, and the
   * object given is not frozen. A Diagnostic given as `fields` is copied.
   */
  constructor(fields: DiagnosticFields) {
    if (fields === null || fields === undefined) {
      throw new TypeError(`\`fields\` is ${fields}, not an object`);
    }
    optionKeys.checkKeys(fields, KEYS, 'fields');
    const {
      code,
      severity,
      message,
      detail = null,
      args = {},
      location = {},
      decidedBy = null,
      fix = null,
    } = fields;
    for (const [name, value] of Object.entries({ code, severity, message })) {
      if (typeof value !== 'string') {
        throw new TypeError(`\`${name}\` is ${opJson.kind(value)}, not a string`);
      }
    }
    if (detail !== null && typeof detail !== 'string') {
      throw new TypeError(`\`detail\` is ${opJson.kind(detail)}, not a string or null`);
    }
    this.code = code;
    this.severity = severity;
    this.message = message;
    this.detail = detail;
    this.args = frozen('args', args);
    this.location = frozen('location', location);
    this.decidedBy = decidedBy === null ? null : frozen('decidedBy', decidedBy);
    this.fix = fix === null ? null : frozen('fix', fix);
    Object.freeze(this);
  }
}

/** What a {@link Diagnostic} is made of; `detail` and the last four may be left out. */
export interface DiagnosticFields {
  code: string;
  severity: string;
  message: string;
  detail?: string | null;
  args?: Record<string, unknown>;
  location?: Record<string, unknown>;
  decidedBy?: Record<string, unknown> | null;
  fix?: Record<string, unknown> | null;
}

/** The keys of {@link DiagnosticFields}. */
const KEYS: readonly (keyof DiagnosticFields)[] = [
  'code',
  'severity',
  'message',
  'detail',
  'args',
  'location',
  'decidedBy',
  'fix',
];

// A copy of `value`, the field `name`, frozen at every level.
function frozen(name: string, value: unknown): Readonly<Record<string, unknown>> {
  if (!opJson.isPlainObject(value)) {
    throw new TypeError(`\`${name}\` is ${opJson.kind(value)}, not a plain object`);
  }
  return ordinary(opJson.kept(value, `/${name}`)) as Readonly<Record<string, unknown>>;
}

// `copy`, which opJson made, frozen at every level, its objects made ordinary
// ones (they have no prototype) without the keys whose value is `undefined`.
function ordinary(copy: unknown): unknown {
  if (typeof copy !== 'object' || copy === null) {
    return copy;
  }
  if (Array.isArray(copy)) {
    return Object.freeze(copy.map(ordinary));
  }
  // Object.fromEntries defines each key, so `__proto__` is a key as any other.
  const entries = Object.entries(copy).filter(([, member]) => member !== undefined);
  return Object.freeze(Object.fromEntries(entries.map(([key, member]) => [key, ordinary(member)])));
}
