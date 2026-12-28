/**
 * Checks the arguments of one call of a `Writer`, all before the session is
 * started and `build` is called. Not exported from the package.
 */

import { fileURLToPath } from 'node:url';
import { types } from 'node:util';
import type { Addon, AddonWrite } from './addon.js';
import * as sessionLines from './sessionLines.js';
import * as writeBuild from './writeBuild.js';
import type { WriteCreateOptions, WriteOpenOptions } from './writeOptions.js';
import * as writeOptions from './writeOptions.js';
import type * as writeRun from './writeRun.js';
import { Zone } from './zone.js';

/** The arguments after the paths: `build` alone, or the options and `build`. */
export type Rest<O, B> = [B] | [O | undefined, B];

/** Gives the function that starts the session, once the path or the data is checked. */
export type Source = (engine: Engine) => () => AddonWrite;

/** The options and `build`; options that are left out, `undefined` or `null` are `{}`. */
export function split<O extends object, B>(rest: Rest<O, B>): [O, B] {
  return rest.length === 1 ? [{} as O, rest[0]] : [rest[0] ?? ({} as O), rest[1]];
}

/**
 * The plan of a call that creates a workbook; the session is not started. The
 * arguments are checked in turn: `build`, the keys of the options, the zone,
 * the path or the data, then the values of the options.
 */
export function create(
  engine: Engine,
  entry: writeBuild.Entry,
  options: WriteCreateOptions,
  build: unknown,
  source: Source,
): writeRun.Plan {
  writeBuild.checkFunction(build);
  const given = writeOptions.readCreate(options);
  const zone = zoneOf(given);
  const start = source(engine);
  const first = sessionLines.create(given);
  const save = sessionLines.save(given);
  return { entry, start, zone, lineBytes: engine.lineBytes, first, save };
}

/** As {@link create}, for a call that opens a workbook. */
export function open(
  engine: Engine,
  entry: writeBuild.Entry,
  options: WriteOpenOptions,
  build: unknown,
  source: Source,
): writeRun.Plan {
  writeBuild.checkFunction(build);
  const given = writeOptions.readOpen(options);
  const zone = zoneOf(given);
  const start = source(engine);
  const first = sessionLines.open(given);
  const save = sessionLines.save(given);
  return { entry, start, zone, lineBytes: engine.lineBytes, first, save };
}

/** The addon, and what the policy of a `Writer` gives each of its sessions. */
export interface Engine {
  readonly addon: Addon;
  /** The JSON `{"policy": ...}` the sessions are started with. */
  readonly options: string;
  /** The most bytes of an op line of more than one row. */
  readonly lineBytes: number;
}

/** The source of a session that creates a workbook in the file `output`. */
export function newFile(output: string | URL): Source {
  return ({ addon, options }) => {
    const to = pathName(output, 'output');
    return () => addon.Write.path(null, to, options);
  };
}

/** The source of a session that opens the workbook at `input` and writes the file `output`. */
export function file(input: string | URL, output: string | URL): Source {
  return ({ addon, options }) => {
    const from = pathName(input, 'input');
    const to = pathName(output, 'output');
    return () => addon.Write.path(from, to, options);
  };
}

/** The source of a session that creates a workbook in memory. */
export function newMemory(): Source {
  return ({ addon, options }) =>
    () =>
      addon.Write.bytes(null, options);
}

/** The source of a session that opens the workbook in `data` and writes one in memory. */
export function memory(data: Uint8Array): Source {
  return ({ addon, options }) => {
    if (!types.isUint8Array(data)) {
      throw new TypeError('`data` is not a Uint8Array');
    }
    // A view of the same memory, as the addon takes a Buffer.
    const buffer = Buffer.from(data.buffer, data.byteOffset, data.byteLength);
    return () => addon.Write.bytes(buffer, options);
  };
}

// The zone of the caller's `Date` values, one for the whole call: making one
// is expensive. A `timezone` that is left out or `undefined` is UTC; `null` is
// refused by `Zone`.
function zoneOf({ timezone }: WriteOpenOptions): Zone {
  return new Zone(timezone === undefined ? 'UTC' : timezone);
}

// The name of a path or a `file:` URL, which the engine must take as UTF-8.
function pathName(path: string | URL, what: string): string {
  const name = typeof path === 'string' ? path : fileURLToPath(path);
  if (!name.isWellFormed()) {
    throw new RangeError(`\`${what}\` holds a lone surrogate, which the engine takes in no path`);
  }
  return name;
}
