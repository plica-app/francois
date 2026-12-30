// contract/remote-origin.ts — PLIC-29 (MI-9, epic PLIC-19 « Missions »).
//
// A session of remote origin was started from a mission request (a team server, through Hameau's
// `mission.offer`), not by the person at the machine. The core stamps the marker at creation;
// no IPC input or pipe verb can set or clear it. Such a session runs under the read-only ceiling:
// a permission mode above its tool's ceiling, or `allowGit`, is refused with
// REMOTE_ORIGIN_REFUSED (detail: RemoteOriginRefusedDetail).

/** `SessionMeta.remoteOrigin`. `markedAt` is when the core stamped it. */
export interface RemoteOrigin {
  markedAt: number; // epoch ms
  /**
   * PLIC-31 (M3): the program the launch pinned — every claude spawn of the session runs this
   * path only while the file is still this one. Absent on a session from before PLIC-31.
   */
  program?: { path: string; size: number; modifiedMs: number; fileId: string };
}

/** Why REMOTE_ORIGIN_REFUSED was returned. */
export type RemoteOriginRefusal =
  | 'branchExists' // mission/<KEY> already exists (spec: branch_exists)
  | 'head' // the repository's HEAD is not the commit the card showed (spec: head)
  | 'unsupported' // the tool, its account or this OS/runtime has no proven neutralisation
  | 'ticketKey' // the ticket key does not match the missions pattern
  | 'mode' // a permission mode above the tool's remote ceiling
  | 'allowGit' // allowGit on a remote session
  | 'git' // the neutralised git sequence failed (spec: failed)
  | 'changed' // PLIC-28: the plan resolved before launch differs from the card's (spec: failed changed)
  | 'consent'; // PLIC-30: folder trust or an MCP approval recorded for a remote session (MI-6)

export interface RemoteOriginRefusedDetail {
  reason: RemoteOriginRefusal;
}
