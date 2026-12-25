/**
 * The lines of a write session that the options of the call make: the `create`
 * or `open` line that starts it and the `save` line that ends it. Each is one
 * line of JSON with no line break. Not exported from the package.
 */

import * as opJson from './opJson.js';
import * as verifyRules from './verifyRules.js';
import * as writeDate from './writeDate.js';
import type { WriteCreateOptions, WriteOpenOptions } from './writeOptions.js';

/**
 * The `create` line. `default` is left out when it is `null` or `undefined`
 * (`{}` is written), and `rules` when no rule is given.
 *
 * Throws as {@link opJson.omitting} does for `default`, and as
 * {@link verifyRules.json} does for `rules`.
 */
export function create({ default: defaults, rules }: WriteCreateOptions): string {
  const written =
    defaults === null || defaults === undefined
      ? ''
      : `,"default":${opJson.omitting(defaults, '/default')}`;
  return `{"op":"create"${written}${ruled(rules)}}`;
}

/** The `open` line, with `rules` as for {@link create}. */
export function open({ rules }: WriteOpenOptions): string {
  return `{"op":"open"${ruled(rules)}}`;
}

/**
 * The `save` line, with no `properties` when neither date is given.
 *
 * Throws as {@link writeDate.text} does.
 */
export function save({ created, modified }: WriteCreateOptions): string {
  const dates = {
    created: writeDate.text(created, 'created'),
    modified: writeDate.text(modified, 'modified'),
  };
  const given = Object.entries(dates).filter(([, date]) => date !== null);
  const properties =
    given.length === 0 ? '' : `,"properties":${JSON.stringify(Object.fromEntries(given))}`;
  return `{"op":"save"${properties}}`;
}

function ruled(rules: WriteOpenOptions['rules']): string {
  const json = rules === null || rules === undefined ? '{}' : verifyRules.json(rules);
  return json === '{}' ? '' : `,"rules":${json}`;
}
