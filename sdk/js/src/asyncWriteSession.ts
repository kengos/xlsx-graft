/** The session a `Writer` gives the `build` of one of its async calls. */

import { WriteSession } from './writeSession.js';

/**
 * The session an async entry of a {@link Writer} (`createAsync`, `openAsync`,
 * `createBytesAsync`, `openBytesAsync`) gives its `build`. It has the methods of a
 * {@link WriteSession}; a session used after the promise of `build` has
 * settled throws a {@link ClosedError}.
 */
export class AsyncWriteSession extends WriteSession {}
