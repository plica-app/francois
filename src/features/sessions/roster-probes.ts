import { createLimiter } from '../../lib/limiter';

/** How many git / gh commands the roster keeps in flight, whatever the number of sessions. */
export const ROSTER_PROBE_LIMIT = 4;

/**
 * FRAN-177: the ONE queue every roster-wide probe goes through — repo briefs, PR lists, diff
 * summaries. Module-level on purpose: a limiter per load would let an overlapping reload double it.
 */
export const rosterProbe = createLimiter(ROSTER_PROBE_LIMIT);
