// Runs the examples of the installed README's § Writing a workbook and checks
// what they return, print and write. The ```js blocks run as one ES module, in
// the README's order, so a later example uses what an earlier one imported and
// declared. check.mjs calls it, in the project the package is installed into.

import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { format, inspect, isDeepStrictEqual } from 'node:util';
import { CalendarDate, XlsxReader } from 'xlsx-graft';

const SECTION = '## Writing a workbook';

function check(ok, message) {
  if (!ok) {
    throw new Error(`README ${SECTION}: ${message}`);
  }
}

function equal(actual, expected, what) {
  check(
    isDeepStrictEqual(actual, expected),
    `${what} is ${inspect(actual, { depth: null })}, not ${inspect(expected, { depth: null })}`,
  );
}

// The README as a module: only the lines inside its ```js blocks are kept, each
// at its line number in the README, so that a stack trace names the README's
// lines. The other lines are empty, and a line that exports the results is added
// at the end. A ```text block holds no code to run and is skipped. A code block
// that starts any other way (```ts, ~~~, an indented ```js) fails the check: it
// may hold an example, which would not be run.
function examplesModule(readme) {
  const lines = readme.split('\n');
  const heading = lines.indexOf(SECTION);
  check(heading !== -1, 'the README has no such section');
  const code = lines.map(() => '');
  let blocks = 0;
  // The open block: whether its lines are run, and the line that ends it.
  let open = null;
  for (let at = heading + 1; at < lines.length; at++) {
    const line = lines[at];
    if (open === null && line.startsWith('## ')) {
      break;
    }
    if (!/^\s*(```|~~~)/.test(line)) {
      if (open?.run) {
        code[at] = line;
      }
    } else if (open !== null) {
      check(line === open.end, `line ${at + 1} does not end the code block: ${line}`);
      open = null;
    } else if (line === '```js') {
      open = { run: true, end: '```' };
      blocks += 1;
    } else {
      check(line.trim() === '```text', `line ${at + 1} starts a block that is not run: ${line}`);
      open = { run: false, end: line.replace('text', '') };
    }
  }
  check(open === null, 'a code block does not end');
  check(blocks === 5, `it has ${blocks} \`\`\`js blocks, not 5`);
  return `${code.join('\n')}\nexport { result, edited, imported, linked, refused };\n`;
}

// Imports the module at `path`, and returns what it exports and the lines it
// printed with console.log and console.error.
async function run(path) {
  const { log, error } = console;
  const printed = [];
  console.log = (...args) => printed.push(['log', format(...args)]);
  console.error = (...args) => printed.push(['error', format(...args)]);
  try {
    return { exported: await import(pathToFileURL(path).href), printed };
  } finally {
    Object.assign(console, { log, error });
  }
}

// Each sheet of the workbook at `path` as its name and, for each of its rows,
// the row's number and values.
function contents(path) {
  const read = XlsxReader.open(path, (book) =>
    book
      .sheets()
      .map(({ name }) => [
        name,
        [...book.sheet(name).rows()].map((row) => [row.number, [...row.values]]),
      ]),
  );
  check(read.success, `${path} cannot be read: ${inspect([read.error, read.diagnostics])}`);
  return read.value;
}

export async function checkReadmeWriting(project) {
  const readme = join(project, 'node_modules', 'xlsx-graft', 'README.md');
  // In the project, where `xlsx-graft` resolves to the installed package.
  const module = join(project, 'readme-writing.mjs');
  writeFileSync(module, examplesModule(readFileSync(readme, 'utf8')));

  const before = process.cwd();
  const directory = mkdtempSync(join(tmpdir(), 'readme-writing-'));
  process.chdir(directory);
  try {
    writeFileSync('items.csv', 'a,1\nb,2\n');
    const { exported, printed } = await run(module);
    checkSaved(exported);
    checkWorkbooks();
    checkRefused(exported.refused);
    equal(
      printed,
      [
        ['log', 'saved'],
        ['error', `error op_invalid: ${exported.refused.diagnostics[0].message}`],
        ['error', 'stopped at call 1'],
        ['error', 'the row of 2026/01/16'],
      ],
      'what the examples print',
    );
  } finally {
    process.chdir(before);
    rmSync(directory, { recursive: true, force: true });
  }
}

function checkSaved({ result, edited, imported, linked }) {
  for (const [name, saved] of Object.entries({ result, edited, imported, linked })) {
    equal(
      { success: saved.success, error: saved.error, diagnostics: saved.diagnostics },
      { success: true, error: null, diagnostics: [] },
      `\`${name}\``,
    );
  }
}

function checkWorkbooks() {
  const header = [1, ['Item', 'Day', 'Total']];
  const first = new CalendarDate(2026, 1, 15);
  const second = new CalendarDate(2026, 1, 16);
  equal(
    contents('out.xlsx'),
    [['Report', [header, [2, ['a', first, 1]], [3, ['b', second, 2]], [4, [null, null, 3]]]]],
    'out.xlsx',
  );
  // The edit gives C4 a style alone, so C4 keeps its formula and the result
  // the first example gave it, also after C2 changed.
  equal(
    contents('edited.xlsx'),
    [['Report', [header, [2, ['a', first, 4200]], [3, ['b', second, 2]], [4, [null, null, 3]]]]],
    'edited.xlsx',
  );
  equal(
    contents('imported.xlsx'),
    [
      [
        'Items',
        [
          [1, ['a', 1]],
          [2, ['b', 2]],
        ],
      ],
    ],
    'imported.xlsx',
  );
  equal(
    contents('linked.xlsx'),
    [
      [
        'Sales',
        [
          [1, ['Item', 'Amount']],
          [2, ['tea', 3]],
          [3, ['coffee', 5]],
        ],
      ],
    ],
    'linked.xlsx',
  );
}

function checkRefused(refused) {
  equal(
    {
      success: refused.success,
      error: refused.error,
      diagnostics: refused.diagnostics.map(({ severity, code }) => ({ severity, code })),
      stop: { call: refused.value?.stop?.call, item: refused.value?.stop?.item },
    },
    {
      success: false,
      error: null,
      diagnostics: [{ severity: 'error', code: 'op_invalid' }],
      stop: { call: 1, item: 1 },
    },
    '`refused`',
  );
  check(!existsSync('refused.xlsx'), 'the refused example wrote refused.xlsx');
}
