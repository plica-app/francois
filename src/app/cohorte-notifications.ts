// notify-me-when-a-cohorte-ticket-starts-waiting-f — feeds every cohorte snapshot to the
// notification/audio trigger source. It watches the store the cohorte feed already writes, so no
// second listener is opened on francois://cohorte/event.
//
// Lives in src/app because it joins a src/lib store with a feature (notifications) — a lib module
// importing a feature is a pinned boundary violation (src/lib/frontend-boundaries.test.ts).

import { consumeCohorteSnapshot } from '../features/notifications/trigger';
import { useCohorteStore } from '../lib/cohorteStore';

let installed = false;

/** Idempotent. Install after the sinks and before initCohorteFeed(), so the first read is seen. */
export function initCohorteNotifications(): void {
  if (installed) return;
  installed = true;
  useCohorteStore.subscribe((state, previous) => {
    if (state.snapshot && state.snapshot !== previous.snapshot) consumeCohorteSnapshot(state.snapshot);
  });
}
