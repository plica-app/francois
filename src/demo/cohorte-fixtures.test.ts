import { describe, expect, it } from 'vitest';
import { cohorteDetail, cohorteSnapshot } from './cohorte-fixtures';

const STEPS = ['ticket', 'plan', 'build', 'review', 'verify', 'ship', 'merge'];
/** The one ticket whose read fails in the demo. */
const UNREADABLE = 'newer-cohorte';

describe('demo ticket details', () => {
  it('has one per ticket of the list, with the seven steps in order and an ask where one is listed', () => {
    for (const row of cohorteSnapshot().tickets.filter((t) => t.id !== UNREADABLE)) {
      const r = cohorteDetail(row.projectId, row.id);
      if (!r.ok) throw new Error(`no detail for ${row.id}`);
      expect(r.data.flow.map((l) => l.id).filter((id) => !id.startsWith('checkpoint'))).toEqual(STEPS);
      expect(r.data.ask?.kind).toBe(row.ask);
    }
  });

  it('has one failing project beside healthy ones, and one lost ticket', () => {
    const snapshot = cohorteSnapshot();
    expect(snapshot.projects.filter((p) => p.problem)).toHaveLength(1);
    expect(snapshot.projects.filter((p) => p.read === 'ready').length).toBeGreaterThan(1);
    expect(snapshot.tickets.filter((t) => t.ask === 'lost')).toHaveLength(1);
  });

  it('fails the read of one, and refuses an unknown ticket', () => {
    expect(cohorteDetail('nope', UNREADABLE)).toMatchObject({ ok: false, error: { code: 'INVALID_INPUT' } });
    const row = cohorteSnapshot().tickets.find((t) => t.id === UNREADABLE);
    expect(cohorteDetail(row?.projectId ?? '', UNREADABLE)).toMatchObject({ ok: false, error: { code: 'COHORTE_READ_FAILED' } });
  });
});
