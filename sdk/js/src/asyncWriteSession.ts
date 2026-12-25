/** The session a `Writer` gives the `build` of one of its async calls. */

import { WriteSession } from './writeSession.js';

/**
 * The session an async entry of a {@link Writer} (`createAsync`, `openAsync`,
 * `createBytesAsync`, `openBytesAsync`) gives its `build`. It has the methods of a
 * {@link WriteSession}; a session used after the promise of `build` has
 * settled throws a {@link ClosedError}. The row methods take no async iterable
 * in this version: collect its rows in an array first.
 *
 * @example
 * ```ts
 * await new Writer().createAsync('out.xlsx', async (book) => {
 *   const orders = await loadOrders();
 *   book.addSheet('Orders');
 *   book.rows('Orders', orders.map((order) => [order.item, order.count]));
 * });
 * ```
 */
export class AsyncWriteSession extends WriteSession {}
