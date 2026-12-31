// The *Decide* tab, worded and ordered (decide-tab spec FR-5 to FR-12). Pure. What Cohorte does not
// say is never read as a result: it is "not known", and an unpublished figure is absent.

import type {
  CohorteChanges,
  CohorteDecide,
  CohorteProof,
  CohorteRedChecks,
  CohorteRepair,
  CohorteTicketDetail,
} from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import { askTitle, costText, durationText, noReasonText, sameAsTitle } from './cohorte-flow';

export const DECIDE_WORDS = {
  reading: 'Reading what there is to decide…',
  unreadable: 'Could not read what there is to decide.',
  unread: 'Cohorte could not read everything',
  noNeed: 'Cohorte does not say what it needs.',
  needs: 'Needs from you:',
  unknownProof: 'What is proven is not known',
  unknownItem: 'Cohorte says neither proven nor not proven',
  confirms: 'shipping confirms them',
  changesFailed: 'The changes could not be read.',
  shortened: 'Shortened. The rest is in Cohorte.',
  errorsUnread: 'Cohorte could not read its errors.',
  provenBy: 'Proven by',
  deferred: 'you deferred it',
} as const;

/** FR-11: two texts read on one line only when each is one line. */
export const isOneLine = (text: string): boolean => !text.trim().includes('\n');

export type DecideGlyph = 'approval' | 'pending' | 'done' | 'unknown';

/** Each Markdown text is its own field: none is joined to other words (FR-11). */
export interface DecideItem {
  glyph: DecideGlyph;
  text: string;
  /** A choice's answer, after its question in `text`. */
  chosen?: string;
  why?: string;
  /** A point's place, drawn plain. */
  where?: string;
  deferred?: true;
  /** `undefined`: no such line here; `null`: Cohorte does not say. */
  needs?: string | null;
}

export interface DecideSection {
  key: 'points' | 'items' | 'notProven' | 'unknown' | 'decided' | 'proven';
  label: string;
  figure?: string;
  tone?: 'attention' | 'success';
  /** Who proved it, drawn after *Proven by* under the heading. */
  provenBy?: string[];
  items: DecideItem[];
  /** The last line: what is only counted. */
  more?: string;
}

export interface DecideChanges {
  figure: string | null;
  parts: { name: string; files: string; additions: number; deletions: number }[];
  /** The files the list leaves out. */
  more?: string;
  error: string | null;
}

export interface DecideView {
  heading: { title: string; reason: string | null; missing: string[] } | null;
  /** In place of everything `decide` says, while it is about another ask (FR-5). */
  status: string | null;
  unread: string | null;
  sections: DecideSection[];
  changes: DecideChanges | null;
  leftAside: { figure: string | null; first: string | null } | null;
  costs: { label: string; value: string }[];
  cut: boolean;
}

export interface DecideInput {
  detail: CohorteTicketDetail;
  decide: CohorteDecide | undefined;
  red: CohorteRedChecks | undefined;
  changes: CohorteChanges | null;
  /** A detailed read is running or queued. */
  reading: boolean;
}

const counted = (n: number, one: string, many = `${one}s`): string => `${n} ${n === 1 ? one : many}`;
const ofCriteria = (n: number, total: number) => `${n} of ${counted(total, 'criterion', 'criteria')}`;
const andMore = (n: number): string | undefined => (n > 0 ? `and ${n} more` : undefined);

function headingOf(detail: CohorteTicketDetail, more: Pick<DecideInput, 'decide' | 'red'>): DecideView['heading'] {
  const { ask } = detail;
  if (!ask || askTab(ask, more) !== 'decide') return null;
  const title = askTitle(ask);
  return { title, reason: ask.reason && !sameAsTitle(ask.reason, title) ? ask.reason : null, missing: noReasonText(ask) };
}

function proofSections(proof: CohorteProof, unsure: boolean): { notProven?: DecideSection; unknown?: DecideSection; proven?: DecideSection } {
  const { total, notProven, proven, unknown, open, provenIds, provenBy } = proof;
  const out: ReturnType<typeof proofSections> = {};
  if (notProven > 0) {
    out.notProven = {
      key: 'notProven',
      label: 'Not proven',
      figure: ofCriteria(notProven, total),
      tone: 'attention',
      items: open.map((o) => ({
        glyph: 'pending',
        text: o.text,
        why: o.why,
        ...(o.deferred ? { deferred: true as const } : {}),
      })),
      more: andMore(notProven - open.length),
    };
  }
  if (unknown > 0 || (total === 0 && unsure)) {
    out.unknown = {
      key: 'unknown',
      label: 'Not known',
      figure: unknown > 0 ? ofCriteria(unknown, total) : undefined,
      items: [{ glyph: 'unknown', text: unknown > 0 ? DECIDE_WORDS.unknownItem : DECIDE_WORDS.unknownProof }],
    };
  }
  if (proven > 0) {
    out.proven = {
      key: 'proven',
      label: 'Proven',
      figure: ofCriteria(proven, total),
      tone: 'success',
      provenBy: provenBy.length > 0 ? provenBy : undefined,
      items: provenIds.map((p) => ({ glyph: 'done', text: p.text ?? p.id })),
      more: andMore(proven - provenIds.length),
    };
  }
  return out;
}

function sectionsOf(d: CohorteDecide): DecideSection[] {
  const points: DecideSection | undefined = d.points.length
    ? {
        key: 'points',
        label: 'Open points',
        items: d.points.map((p) => ({ glyph: 'approval', text: p.what, where: p.where, needs: p.needs ?? null })),
      }
    : undefined;
  const items: DecideSection | undefined = d.items.length
    ? {
        key: 'items',
        label: 'No stage can do this',
        items: d.items.map((i) => ({ glyph: 'approval', text: i.item, why: i.why, needs: i.needs ?? null })),
      }
    : undefined;
  const small = d.smallChoices ?? 0;
  const decided: DecideSection | undefined =
    d.choices.length || small > 0
      ? {
          key: 'decided',
          label: 'Decided for you',
          figure: d.ready ? DECIDE_WORDS.confirms : undefined,
          items: d.choices.map((c) => ({ glyph: 'done', text: c.question, chosen: c.chosen, why: c.why })),
          more: small > 0 ? `and ${counted(small, 'small choice')} made without a question` : undefined,
        }
      : undefined;
  const proof = proofSections(d.criteria, d.unread !== undefined || !!d.ready);
  return [points, items, proof.notProven, proof.unknown, decided, proof.proven].filter((s): s is DecideSection => s !== undefined);
}

function changesOf(changes: CohorteChanges | null): DecideChanges | null {
  if (!changes) return null;
  if (changes.error !== undefined) return { figure: null, parts: [], error: DECIDE_WORDS.changesFailed };
  if (changes.files === 0) return null;
  return {
    figure: counted(changes.files, 'file'),
    parts: changes.groups.map((g) => ({ name: g.name, files: counted(g.files.length, 'file'), additions: g.additions, deletions: g.deletions })),
    more: changes.more > 0 ? `and ${counted(changes.more, 'more file')}` : undefined,
    error: null,
  };
}

function leftAsideOf(left: CohorteDecide['leftAside']): DecideView['leftAside'] {
  if (!left) return null;
  const figure = left.counts.map((c) => `${c.n} ${c.severity}`).join(' · ') || null;
  return figure === null && !left.first ? null : { figure, first: left.first ?? null };
}

/** `under 1 min`, `23 min`, `1 h 05 min`. */
export function workText(ms: number): string {
  if (ms < 60_000) return 'under 1 min';
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')} min`;
}

function costsOf(d: CohorteDecide): DecideView['costs'] {
  const out: DecideView['costs'] = [];
  if (d.costUsd !== undefined) out.push({ label: 'Cost', value: costText(d.costUsd) });
  if (d.workMs !== undefined) out.push({ label: 'Work', value: workText(d.workMs) });
  if (d.waitedMs !== undefined) out.push({ label: 'Waiting for you', value: workText(d.waitedMs) });
  return out;
}

export function decideView({ detail, decide, red, changes, reading }: DecideInput): DecideView {
  const heading = headingOf(detail, { decide, red });
  const nothing: DecideView = { heading, status: null, unread: null, sections: [], changes: null, leftAside: null, costs: [], cut: false };
  // FR-5: never an old account. The whole read is then about another moment of the ticket.
  if (decide && decide.since !== detail.ask?.since) {
    // A `lost` or `permission` ask is dated apart from `decide` and may never match: only a running
    // read is said to be reading, and an ask the tab does not hold gets no status.
    if (reading || heading) return { ...nothing, status: reading ? DECIDE_WORDS.reading : DECIDE_WORDS.unreadable };
    // The tab stays (FR-1), so it is never empty: the changes are not part of the old account.
    const kept = changesOf(changes);
    return { ...nothing, changes: kept, status: kept || red ? null : DECIDE_WORDS.unreadable };
  }
  return {
    ...nothing,
    changes: changesOf(changes),
    ...(decide
      ? {
          unread: decide.unread ?? null,
          sections: sectionsOf(decide),
          leftAside: leftAsideOf(decide.leftAside),
          costs: costsOf(decide),
          cut: !!decide.cut,
        }
      : {}),
  };
}

// ---------- red checks (FR-12, FR-13) ----------

const REPAIR_SENTENCES: Record<CohorteRepair, string> = {
  start: 'Cohorte can repair it.',
  ask: 'Continue lets Cohorte repair it.',
  off: 'Cohorte cannot repair it: automatic repair is turned off in its settings.',
  other: 'Nothing to repair: no job failed.',
  gone: 'Cohorte cannot repair it: the ticket’s worktree is gone.',
  unpushed: 'Cohorte cannot repair it: the worktree holds commits that are not pushed.',
  late: 'GitHub still shows the commit before the last push. The new checks will appear by themselves.',
  elsewhere: 'The checks are of a commit this worktree does not have.',
  unknown: 'Cohorte cannot repair it from here.',
};

export interface RedView {
  title: string;
  figure: string | null;
  jobs: { name: string; took: string | null; errors: string | null; why: string | null }[];
  other: { name: string; conclusion: string }[];
  sentence: string;
  note: string | null;
  cut: boolean;
}

export function redView(red: CohorteRedChecks): RedView {
  const { pr, failed, other, passed, note, cut } = red;
  const sentence = REPAIR_SENTENCES[red.repair];
  return {
    title: failed.length > 0 ? `#${pr}: ${counted(failed.length, 'job')} failed` : `#${pr}: the checks did not pass`,
    figure: passed === undefined ? null : `${passed} passed`,
    jobs: failed.map((job) => ({
      name: job.name,
      took: job.tookMs === undefined ? null : durationText(job.tookMs),
      errors: job.errors.length > 0 ? job.errors.join('\n') : null,
      why: job.errors.length > 0 ? null : (job.why ?? DECIDE_WORDS.errorsUnread),
    })),
    other,
    sentence,
    note: note && !sameAsTitle(note, sentence) ? note : null,
    cut: !!cut,
  };
}
