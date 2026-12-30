// *Repair* as drawn (FR-14): unavailable while what it was offered for is being read again.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';

const stores = vi.hoisted(() => ({ changes: {} as Record<string, unknown>, ticket: {} as Record<string, unknown> }));
vi.mock('../../lib/cohorteChangesStore', () => ({
  useCohorteChangesStore: (select: (s: unknown) => unknown) => select(stores.changes),
}));
vi.mock('../../lib/cohorteStore', () => ({
  useCohorteStore: (select: (s: unknown) => unknown) => select(stores.ticket),
  ticketKey: () => 'k',
  askRepair: () => {},
  cancelRepair: () => {},
  repairTicket: () => Promise.resolve(),
}));

import { useRepairButton } from './CohorteRepair';

const detail = { id: 't', projectId: 'p' } as CohorteTicketDetail;

function Bar() {
  return createElement('div', null, useRepairButton(detail, { main: false, answers: false }));
}

const draw = (reading: boolean, asked: number | null = null) => {
  stores.changes = { more: { red: { pr: 7, failed: [], other: [], repair: 'start' } }, reading };
  stores.ticket = { repairAsked: asked, acting: {}, answers: {} };
  return renderToStaticMarkup(createElement(Bar));
};
const repair = (out: string) => out.match(/<button[^>]*>(?:(?!<\/button>).)*Repair(?:(?!<\/button>).)*<\/button>/)?.[0] ?? '';

describe('Repair while the detailed read runs', () => {
  it('is unavailable, and available again once it lands', () => {
    expect(repair(draw(true))).toContain('disabled=""');
    expect(repair(draw(false))).not.toBe('');
    expect(repair(draw(false))).not.toContain('disabled=""');
  });

  it('cannot be confirmed either', () => {
    expect(repair(draw(true, 7))).toContain('disabled=""');
    expect(repair(draw(false, 7))).not.toContain('disabled=""');
  });
});
