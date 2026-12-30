import { describe, expect, it } from 'vitest';
import type { ShellEvent } from '../../contract/shell-terminal';
import { cohorteDemoDecide, cohorteDemoShell, cohorteDemoTerminal } from './cohorte-terminal-demo';
import { cohorteDetail, cohorteSnapshot } from './cohorte-fixtures';

const events: ShellEvent[] = [];
const output = () => events.flatMap((e) => (e.type === 'shell.data' ? [e.data] : [])).join('');

describe('the demo decisions', () => {
  it('has a permission ticket, and decisions on the sample tickets', () => {
    const rows = cohorteSnapshot().tickets;
    expect(rows.filter((t) => t.ask === 'permission')).toHaveLength(1);
    const ship = cohorteDetail(rows.find((t) => t.id === 'public-api-limit')!.projectId, 'public-api-limit');
    expect(ship.ok && ship.data.decisions).toEqual(['ship', 'correct', 'abandon']);
  });

  it('refuses a decision the ticket does not offer', () => {
    expect(cohorteDemoDecide('p', 'public-api-limit', 'merge')).toMatchObject({ ok: false, error: { code: 'INVALID_INPUT' } });
  });

  it('asks in its terminal and waits for typing: Enter alone confirms nothing, yes does', () => {
    const project = cohorteSnapshot().tickets.find((t) => t.id === 'public-api-limit')!.projectId;
    const type = (shellId: string, data: string) => cohorteDemoShell('shell_write', { shellId, data }, (e) => events.push(e));
    for (const [typed, said] of [['\r', 'Nothing was confirmed'], ['yes\r', 'Confirmed']]) {
      events.length = 0;
      const r = cohorteDemoDecide(project, 'public-api-limit', 'ship');
      if (!r.ok) throw new Error(r.error.message);
      const { shellId } = r.data;
      const ensured = cohorteDemoShell('shell_ensure', { shellId, owner: { kind: 'cohorte', projectId: project, ticketId: 'public-api-limit' } }, () => {});
      expect(ensured).toMatchObject({ ok: true, data: { scrollbackReplay: expect.stringContaining('CP3 — ship public-api-limit (opens the PR) — type yes to confirm: ') } });
      expect(events).toHaveLength(0);
      type(shellId, typed);
      expect(output()).toContain(said);
      expect(events[events.length - 1]).toMatchObject({ type: 'shell.exit' });
      cohorteDemoShell('shell_dispose', { shellId }, () => {});
      expect(cohorteDemoTerminal(project, 'public-api-limit')).toBeUndefined();
    }
  });

  it('starts nothing for a cohorte owner without a shell id', () => {
    const r = cohorteDemoShell('shell_ensure', { owner: { kind: 'cohorte', projectId: 'p', ticketId: 't' } }, () => {});
    expect(r).toMatchObject({ ok: false, error: { code: 'SHELL_NOT_FOUND' } });
  });
});
