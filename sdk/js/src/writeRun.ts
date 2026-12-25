/**
 * One write session from its start to its result, for the synchronous entries
 * and the async ones. Not exported from the package.
 */

import type { AddonWrite } from './addon.js';
import { AsyncWriteSession } from './asyncWriteSession.js';
import { Result } from './result.js';
import * as statusDiagnostic from './statusDiagnostic.js';
import * as writeBuild from './writeBuild.js';
import { WriteHandle } from './writeHandle.js';
import type { WriteOutput } from './writeOutput.js';
import * as writeReport from './writeReport.js';
import { WriteSession } from './writeSession.js';

/** A session ready to start, every argument of the call checked. */
export interface Plan {
  entry: writeBuild.Entry;
  start: () => AddonWrite;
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
    writeBuild.checkSynchronous(build(new WriteSession(handle)), plan.entry);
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
    const returned = build(new AsyncWriteSession(handle));
    writeBuild.checkPromise(returned, plan.entry);
    await returned;
    return end(handle, plan);
  } finally {
    handle.close();
  }
}

function begin(plan: Plan): WriteHandle | Result<WriteOutput> {
  const write = plan.start();
  if (write.status !== statusDiagnostic.OK) {
    return writeReport.notStarted(write.status, write.message);
  }
  return new WriteHandle(write, plan.first);
}

function end(handle: WriteHandle, plan: Plan): Result<WriteOutput> {
  return writeReport.call(handle.finish(plan.save));
}
