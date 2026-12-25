import { describe, expect, it, vi } from 'vitest';
import type { AddonWrite } from '../src/addon.js';
import { ClosedError } from '../src/errors.js';
import { WriteHandle } from '../src/writeHandle.js';

const WRITE_ENDED = 12;

/** A write session of the addon that records its chunks and returns `statuses` in turn. */
function fake(...statuses: number[]) {
  const chunks: string[] = [];
  return {
    chunks,
    status: 0,
    send: vi.fn((chunk: Buffer) => {
      chunks.push(chunk.toString('utf8'));
      return statuses.shift() ?? 0;
    }),
    finish: vi.fn(() => ({ status: 0, result: '{}' })),
    close: vi.fn(),
  } satisfies AddonWrite & { chunks: string[] };
}

/**
 * A string whose line, with the line of `first`, takes `bytes` bytes in all,
 * both line breaks included.
 */
function filling(first: string, bytes: number): string {
  return 'x'.repeat(bytes - Buffer.byteLength(first) - 2);
}

function thrownBy(call: () => unknown): unknown {
  try {
    call();
  } catch (error) {
    return error;
  }
  throw new Error('nothing was thrown');
}

describe('WriteHandle#line', () => {
  it('holds 65,535 bytes, line breaks included, and sends at 65,536', () => {
    const write = fake();
    const handle = new WriteHandle(write, 'first');
    handle.line(filling('first', 65_535), 0);
    expect(write.send).not.toHaveBeenCalled();
    const exact = fake();
    const other = new WriteHandle(exact, 'first');
    other.line(filling('first', 65_536), 0);
    expect(exact.chunks.map((chunk) => Buffer.byteLength(chunk))).toEqual([65_536]);
  });

  it('counts the bytes of UTF-8, not the characters', () => {
    const write = fake();
    const handle = new WriteHandle(write, 'first');
    handle.line('あ'.repeat(21_844), 0);
    expect(write.send).toHaveBeenCalledOnce();
  });

  it('sends nothing once the engine has stopped the session, the save line included', () => {
    const write = fake(WRITE_ENDED);
    const handle = new WriteHandle(write, 'first');
    handle.line('a', 0);
    expect(handle.stopped).toBe(true);
    handle.line('b', 1);
    handle.finish('save');
    expect(write.chunks).toEqual(['first\na\n']);
    expect(write.finish).toHaveBeenCalledOnce();
  });
});

describe('WriteHandle#stopped', () => {
  it('sends the lines held before it answers, and sends nothing when none is held', () => {
    const write = fake();
    const handle = new WriteHandle(write, 'first');
    handle.line('a', 0);
    expect([handle.stopped, handle.stopped]).toEqual([false, false]);
    expect(write.chunks).toEqual(['first\na\n']);
  });
});

describe('WriteHandle#finish', () => {
  it('sends the save line with the lines held, and returns what the addon returned', () => {
    const write = fake();
    const handle = new WriteHandle(write, 'first');
    const finished = handle.finish('save');
    expect(write.chunks).toEqual(['first\nsave\n']);
    expect([finished.status, finished.result]).toEqual([0, '{}']);
    expect([finished.callAt(1), finished.firstItemAt(1)]).toEqual([null, null]);
  });

  it('gives the call of a line of the chunk the engine stopped in, and of no other line', () => {
    const write = fake(0, WRITE_ENDED);
    const handle = new WriteHandle(write, 'first');
    handle.line('a', 0);
    expect(handle.stopped).toBe(false);
    handle.line('b', 1);
    handle.line('c', 2);
    handle.line('d', 3);
    const { callAt } = handle.finish('save');
    expect(write.chunks).toEqual(['first\na\n', 'b\nc\nd\nsave\n']);
    // Lines 3 to 6 are the chunk the engine stopped the session in; line 6 is
    // the `save` line, which no call wrote.
    expect([2, 3, 4, 5, 6].map(callAt)).toEqual([null, 1, 2, 3, null]);
  });

  it('gives the first item of a line of the chunk the engine stopped in, and of no other line', () => {
    const write = fake(0, WRITE_ENDED);
    const handle = new WriteHandle(write, 'first');
    handle.line('a', 0, 5);
    expect(handle.stopped).toBe(false);
    handle.line('b', 1, 0);
    handle.line('c', 2);
    handle.line('d', 3, 30);
    const { firstItemAt } = handle.finish('save');
    // Lines 3 to 6 are the chunk the engine stopped the session in; line 4 was
    // written by a call that writes no rows, and line 6 is the `save` line.
    expect([2, 3, 4, 5, 6].map(firstItemAt)).toEqual([null, 0, null, 30, null]);
  });

  it('gives no call for the first line and the save line', () => {
    const write = fake(WRITE_ENDED);
    const { callAt, firstItemAt } = new WriteHandle(write, 'first').finish('save');
    expect([1, 2].map(callAt)).toEqual([null, null]);
    expect([1, 2].map(firstItemAt)).toEqual([null, null]);
  });

  it('counts the lines of every chunk the engine took before the one it stopped in', () => {
    const handle = new WriteHandle(fake(0, 0, WRITE_ENDED), 'first');
    handle.line('a', 0);
    expect(handle.stopped).toBe(false);
    handle.line('b', 1);
    expect(handle.stopped).toBe(false);
    handle.line('c', 2, 20);
    const { callAt, firstItemAt } = handle.finish('save');
    expect([1, 2, 3, 4, 5].map(callAt)).toEqual([null, null, null, 2, null]);
    expect([1, 2, 3, 4, 5].map(firstItemAt)).toEqual([null, null, null, 20, null]);
  });
});

describe('WriteHandle#nextNumber', () => {
  it('counts the calls from 0', () => {
    const handle = new WriteHandle(fake(), 'first');
    expect([handle.nextNumber(), handle.nextNumber()]).toEqual([0, 1]);
  });
});

describe('a WriteHandle that has ended', () => {
  it.each(['close', 'finish'] as const)('throws a ClosedError with no cause after %s', (end) => {
    const handle = new WriteHandle(fake(), 'first');
    end === 'close' ? handle.close() : handle.finish('save');
    for (const use of [
      () => handle.nextNumber(),
      () => handle.line('a', 0),
      () => handle.stopped,
      () => handle.finish('save'),
    ]) {
      const thrown = thrownBy(use) as ClosedError;
      expect([thrown.constructor, thrown.cause]).toEqual([ClosedError, undefined]);
    }
  });

  it('closes the addon session once, and throws nothing when the close of the addon throws', () => {
    const write = fake();
    write.close.mockImplementation(() => {
      throw new Error('close failed');
    });
    const handle = new WriteHandle(write, 'first');
    handle.close();
    handle.close();
    expect(write.close).toHaveBeenCalledOnce();
  });

  it('throws a ClosedError with no cause after the finish of the addon threw', () => {
    const write = fake();
    const failed = new Error('finish failed');
    write.finish.mockImplementation(() => {
      throw failed;
    });
    const handle = new WriteHandle(write, 'first');
    expect(thrownBy(() => handle.finish('save'))).toBe(failed);
    for (const use of [() => handle.nextNumber(), () => handle.stopped]) {
      const thrown = thrownBy(use) as ClosedError;
      expect([thrown.constructor, thrown.cause]).toEqual([ClosedError, undefined]);
    }
  });
});

describe('an interrupted WriteHandle', () => {
  it("never sends the lines again, does not call the addon's finish and throws a ClosedError with the cause", () => {
    const overflow = new RangeError('Maximum call stack size exceeded');
    const write = fake();
    write.send.mockImplementationOnce(() => {
      throw overflow;
    });
    const handle = new WriteHandle(write, 'first');
    expect(thrownBy(() => handle.stopped)).toBe(overflow);
    for (const use of [
      () => handle.nextNumber(),
      () => handle.line('a', 0),
      () => handle.finish('save'),
    ]) {
      const thrown = thrownBy(use) as ClosedError;
      expect([thrown.constructor, thrown.cause]).toEqual([ClosedError, overflow]);
    }
    expect(handle.stopped).toBe(true);
    expect(write.send).toHaveBeenCalledOnce();
    expect(write.finish).not.toHaveBeenCalled();
  });

  it('is interrupted also when what was thrown is undefined', () => {
    const write = fake();
    write.send.mockImplementationOnce(() => {
      throw undefined;
    });
    const handle = new WriteHandle(write, 'first');
    expect(() => handle.line('x'.repeat(65_536), 0)).toThrow();
    expect(() => handle.finish('save')).toThrow(ClosedError);
  });
});
