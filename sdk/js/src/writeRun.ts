/**
 * One write session from its start to its result, for the synchronous entries
 * and the async ones. Not exported from the package.
 */

import type { AddonWrite } from './addon.js';
import { AsyncOpSender } from './asyncOpSender.js';
import { AsyncWriteSession } from './asyncWriteSession.js';
import { OpSender } from './opSender.js';
import { Result } from './result.js';
import * as statusDiagnostic from './statusDiagnostic.js';
import * as writeBuild from './writeBuild.js';
import { WriteHandle } from './writeHandle.js';
import type { WriteOutput } from './writeOutput.js';
import * as writeReport from './writeReport.js';
import { WriteSession } from './writeSession.js';
import type { Zone } from './zone.js';

/** A session ready to start, every argument of the call checked. */
export interface Plan {
  entry: writeBuild.Entry;
  start: () => AddonWrite;
  /** The zone in which a `Date` of a cell is written. */
  zone: Zone;
  /** The most bytes of an op line of more than one row. */
  lineBytes: number;
  /** The `create` or `open` line. */
  first: string;
  /** The `save` line. */
  save: string;
}

/**
 * Starts the session, calls `build` and saves when it returns. `build` is not
 * called when the engine made no session. The session is closed however this
 * function ends.
 */
export function sync(plan: Plan, build: (session: WriteSession) => unknown): Result<WriteOutput> {
  const handle = begin(plan);
  if (handle instanceof Result) {
    return handle;
  }
  try {
    const session = new WriteSession(
      new OpSender(handle, plan.zone, refusedAsyncRows(plan.entry), plan.lineBytes),
    );
    writeBuild.checkSynchronous(build(session), plan.entry);
    return end(handle, plan);
  } finally {
    handle.close();
  }
}

/** As {@link sync}, waiting for the promise `build` returns before it saves. */
export async function awaited(
  plan: Plan,
  build: writeBuild.AsyncBuild,
): Promise<Result<WriteOutput>> {
  const handle = begin(plan);
  if (handle instanceof Result) {
    return handle;
  }
  try {
    const refused = refusedAsyncRows(plan.entry);
    const ops = new AsyncOpSender(handle, plan.zone, refused, plan.lineBytes);
    const returned = build(new AsyncWriteSession(ops));
    writeBuild.checkPromise(returned, plan.entry);
    await returned;
    ops.checkRowsRead();
    return end(handle, plan);
  } finally {
    handle.close();
  }
}

// The end of the TypeError a synchronous session of `entry` throws for an async
// iterable of rows. An async session reads such rows instead.
function refusedAsyncRows(entry: writeBuild.Entry): string {
  return (
    'which a synchronous `build` cannot wait for: read it in the async `build` of ' +
    `\`${entry}Async\``
  );
}

function begin(plan: Plan): WriteHandle | Result<WriteOutput> {
  const write = plan.start();
  if (write.status !== statusDiagnostic.OK) {
    return writeReport.notStarted(write.status, write.message, write.detail);
  }
  return new WriteHandle(write, plan.first);
}

function end(handle: WriteHandle, plan: Plan): Result<WriteOutput> {
  return writeReport.call(handle.finish(plan.save));
}
