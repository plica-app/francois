// Demo activity: a running ticket whose log grows, a stopped one, a finished one with findings left
// aside, and one with no run yet. Imported only by cohorte-demo.ts, with the fake fleet.

import type {
  CohorteActivity,
  CohorteEvent,
  CohorteFollowLogRequest,
  CohorteFollowLogResponse,
  CohorteLog,
  CohorteLogLine,
  CohorteRun,
  CohorteUnfollowLogRequest,
  CohorteUnfollowLogResponse,
} from '../../contract/cohorte-tickets';
import { T0 } from './fixtures';

const MINUTE = 60_000;

type Emit = (channel: string, event: CohorteEvent) => void;

const run = (id: string, stage: string, over: Partial<CohorteRun> = {}): CohorteRun => ({ id, stage, state: 'done', ...over });

/** A run that ended `ago` minutes before the demo's now, after `minutes`. */
const ended = (ago: number, minutes: number): Pick<CohorteRun, 'startedAt' | 'endedAt'> => ({
  startedAt: T0 - (ago + minutes) * MINUTE,
  endedAt: T0 - ago * MINUTE,
});

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
function activities(): Record<string, CohorteActivity> {
  return {
    'virtual-roster': {
      runs: [
        run('vr-plan', 'plan', { model: 'opus', costUsd: 0.48, ...ended(25, 4) }),
        run('vr-build', 'build', { model: 'sonnet', costUsd: 1.42, ...ended(8, 11) }),
        run('vr-review', 'review', { state: 'running', model: 'sonnet', startedAt: T0 - 6 * MINUTE }),
      ],
      findings: [{ severity: 'MEDIUM', where: 'src/roster/window.ts:41', problem: 'Rows outside the window keep their timers running' }],
      leftAside: [],
    },
    'retry-webhooks': {
      runs: [
        run('rw-build', 'build', { model: 'sonnet', costUsd: 1.6, ...ended(1600, 12) }),
        run('rw-review', 'review', { model: 'sonnet', costUsd: 1.1, verdict: 'BLOCK', ...ended(1580, 9) }),
        run('rw-fix', 'fix', { state: 'stopped', note: 'Stopped from the view', ...ended(1570, 2) }),
        run('rw-verify', 'verify', { state: 'failed', costUsd: 0.4, note: 'The gate failed three times on the same test', noteParts: [{ text: 'The gate failed ' }, { text: 'three times', strong: true }, { text: ' on the same test' }], ...ended(1560, 3) }),
      ],
      findings: [
        { severity: 'HIGH', where: 'core/src/webhooks/retry.rs:88', problem: 'A delivery is retried **after** the endpoint was removed: `retry()` never reads `removed_at`' },
        { severity: 'LOW', problem: 'The backoff is not written in the documentation' },
      ],
      leftAside: [],
    },
    'manual-entry-audit': {
      runs: [
        run('ma-build', 'build', { model: 'sonnet', costUsd: 1.42, ...ended(60, 11) }),
        run('ma-review', 'review', { model: 'sonnet', costUsd: 1.21, verdict: 'SHIP', ...ended(48, 9) }),
        run('ma-ship', 'ship', { costUsd: 0.09, ...ended(40, 1) }),
      ],
      findings: [],
      leftAside: [
        { severity: 'MEDIUM', where: 'core/src/audit/mod.rs:12', problem: 'The author is read twice for one entry' },
        { severity: 'LOW', problem: 'No index on the audit date' },
      ],
    },
    'freeze-contract': { runs: [], findings: [], leftAside: [] },
  };
}

export const demoActivity = (id: string): CohorteActivity | undefined => activities()[id];

const line = (kind: CohorteLogLine['kind'], text: string): CohorteLogLine => ({ kind, text });

const script = (): CohorteLogLine[] => [
  line('info', 'review started'),
  line('text', 'Reading the frozen spec, 9 requirements'),
  line('tool', 'Read src/roster/window.ts'),
  line('text', 'core · the window is computed once per scroll event'),
  line('you', 'Look at the timers too'),
  line('tool', 'Bash npm test -- roster'),
  line('error', 'window.test.ts > unmounts a row: expected 0 timers, got 3'),
  line('text', 'Checking that a row that leaves the window stops its timer,\nand that it starts again when it returns'),
];

const SHOWN_AT_FIRST = 4;

function logOf(id: string, shown: number): CohorteLog {
  const runs = demoActivity(id)?.runs ?? [];
  const about = runs[runs.length - 1];
  if (!about) return { lines: [] };
  const running = about.state === 'running';
  return { run: { id: about.id, stage: about.stage, running }, lines: running ? script().slice(0, shown) : script() };
}

/** The one follow of the demo, as the core holds one. */
let following: { followId: string; timer: ReturnType<typeof setTimeout> } | null = null;

function stop(): void {
  if (following) clearTimeout(following.timer);
  following = null;
}

export function demoFollowLog({ id, followId }: CohorteFollowLogRequest, emit: Emit): CohorteFollowLogResponse {
  stop();
  const send = (shown: number, delay: number) => {
    following = {
      followId,
      timer: setTimeout(() => {
        const log = logOf(id, shown);
        emit('francois://cohorte/event', { type: 'cohorte.log', followId, log });
        if (log.run?.running && shown < script().length) send(shown + 1, 1500);
      }, delay),
    };
  };
  send(SHOWN_AT_FIRST, 0);
  return { ok: true, data: null };
}

export function demoUnfollowLog({ followId }: CohorteUnfollowLogRequest): CohorteUnfollowLogResponse {
  if (following?.followId === followId) stop();
  return { ok: true, data: null };
}
