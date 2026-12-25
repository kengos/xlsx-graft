/** The class and the whole message of what `call` throws. */
export function thrown(call: () => unknown): [string, string] {
  try {
    call();
  } catch (error) {
    return [(error as Error).constructor.name, (error as Error).message];
  }
  throw new Error('nothing was thrown');
}
