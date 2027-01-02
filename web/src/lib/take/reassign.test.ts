import { describe, expect, it } from 'vitest';
import type { Chart, Part } from '@/lib/api/types';
import { reassign } from './plan';

const chart = (lines: Part[], notes: [number, Part][]) =>
  ({
    lines: lines.map((part) => ({ part })),
    notes: notes.map(([line, part]) => ({ line, part })),
  }) as unknown as Chart;
const of = (c: Chart) => [
  c.lines.map((l) => l.part).join(' '),
  c.notes.map((n) => `${n.line}${n.part}`).join(' '),
];

describe('correcting who sings a line', () => {
  it('moves the notes with the line and leaves the others alone', () =>
    expect(
      of(
        reassign(
          chart(
            ['a', 'all', 'b'],
            [
              [0, 'a'],
              [1, 'a'],
              [1, 'b'],
              [2, 'b'],
            ],
          ),
          '**b',
        ),
      ),
    ).toEqual(['all all b', '0all 1a 1b 2b']));
  it('keeps the melody of the one who sings it now', () =>
    expect(
      of(
        reassign(
          chart(
            ['all'],
            [
              [0, 'a'],
              [0, 'b'],
            ],
          ),
          'b',
        ),
      ),
    ).toEqual(['b', '0b']));
  it('ignores a plan for other lyrics', () => {
    const c = chart(['a', 'b'], []);
    expect(reassign(c, 'a')).toBe(c);
    expect(reassign(c, 'ab')).toBe(c);
  });
});
