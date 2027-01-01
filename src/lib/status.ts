import type { Statement } from './core';
import type { Measurement } from './measurement.svelte';
import { t } from './text.svelte';

/** The class that colors a dot. */
export const CONDITION = { wait: '', note: '', good: 'is-good', warn: 'is-warn', bad: 'is-bad' };
/** From nothing to worry about to the worst. */
const WORSE: Statement['level'][] = ['good', 'wait', 'note', 'warn', 'bad'];

const say = (level: Statement['level'], [title, text]: string[]): Statement => ({ level, title, text });

/** What a measurement says right now, also if it did not even start. */
export function statementOf({ problem, statement, running, looking }: Measurement): Statement {
  if (problem) return say(problem === 'input' ? 'warn' : 'bad', t.troubles[problem]);
  if (!statement) return say('wait', looking && running ? t.looking : t.waiting);
  return !running && statement.level === 'wait' ? say('note', t.tooShort) : statement;
}

const active = ({ running, problem }: Measurement) => running || !!problem;

export const condition = (measurement: Measurement) => (active(measurement) ? CONDITION[statementOf(measurement).level] : '');

/** One sentence about several targets: the worst of them decides. */
export function overall(measurements: Measurement[]): Statement {
  if (measurements.length === 1) return statementOf(measurements[0]);
  const all = measurements.filter(active).map((measurement) => ({ host: measurement.host, statement: statementOf(measurement) }));
  if (!all.length) return say('note', [t.stopped, '']);
  const level = all.reduce<Statement['level']>((worst, { statement }) => (WORSE.indexOf(statement.level) > WORSE.indexOf(worst) ? statement.level : worst), 'good');
  const affected = all.filter(({ statement }) => statement.level === level);
  const { title, text } = affected[0].statement;
  if (level === 'good') return say(level, [title, t.allFine(all.length)]);
  // The last one added takes longest.
  if (level === 'wait') return affected.at(-1)!.statement;
  // The explanation only fits if all of them have the same trouble.
  const same = affected.every(({ statement }) => statement.title === title);
  return say(level, [title, [t.affected(affected.map(({ host }) => host).join(', ')), same && text].filter(Boolean).join(' ')]);
}
