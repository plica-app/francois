// notify-me-when-a-cohorte-ticket-starts-waiting-f — the whole path, from the cohorte store to
// the banner and the tone. The feed is a call-once singleton, so each test re-imports fresh.

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketRow } from '../../contract/cohorte-tickets';
import { NOTIFICATION_TITLE } from '../../contract/notifications';

const { listenMock, isPermissionGrantedMock, requestPermissionMock, sendNotificationMock } = vi.hoisted(() => ({
  listenMock: vi.fn(),
  isPermissionGrantedMock: vi.fn(),
  requestPermissionMock: vi.fn(),
  sendNotificationMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async () => ({ ok: true, data: { dnd: false, supported: true } })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: listenMock }));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    isFocused: async () => true,
    onFocusChanged: async () => vi.fn(),
    unminimize: async () => {},
    setFocus: async () => {},
  }),
}));
vi.mock('@tauri-apps/plugin-notification', () => ({
  isPermissionGranted: isPermissionGrantedMock,
  requestPermission: requestPermissionMock,
  sendNotification: sendNotificationMock,
  onAction: async () => ({ unregister: vi.fn() }),
}));

const tick = () => new Promise((r) => setTimeout(r, 0));

const row = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `title ${id}`,
  lane: 'needsYou',
  ask: 'checkpoint',
  checkpoint: 1,
  state: 'x',
  ...over,
});

const snap = (tickets: CohorteTicketRow[]): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision: 1, source: 1 }],
  tickets,
  talks: [],
  epics: [],
});

async function setup() {
  const { initNotifications } = await import('../features/notifications/notifications');
  const { initAudioCues } = await import('../features/notifications/sound');
  const { initCohorteNotifications } = await import('./cohorte-notifications');
  const { useCohorteStore } = await import('../lib/cohorteStore');
  const { useNotificationsStore } = await import('../lib/notificationsStore');
  const play = vi.fn();
  initNotifications();
  initAudioCues({ play });
  initCohorteNotifications();
  initCohorteNotifications();
  const push = async (tickets: CohorteTicketRow[]) => {
    useCohorteStore.setState({ snapshot: snap(tickets) });
    await tick();
  };
  await push([]);
  return { push, play, notif: () => useNotificationsStore.getState() };
}

beforeEach(() => {
  vi.resetModules();
  listenMock.mockReset().mockResolvedValue(vi.fn());
  isPermissionGrantedMock.mockReset().mockResolvedValue(true);
  requestPermissionMock.mockReset().mockResolvedValue('granted');
  sendNotificationMock.mockReset();
});

describe('initCohorteNotifications', () => {
  it('shows one banner with the title, the reason and the ticket ids, and one tone', async () => {
    const { push, play } = await setup();
    await push([row('a')]);
    expect(sendNotificationMock).toHaveBeenCalledTimes(1);
    expect(sendNotificationMock.mock.calls[0]?.[0]).toMatchObject({
      title: NOTIFICATION_TITLE,
      body: 'title a · checkpoint 1, the plan is ready',
      extra: { projectId: 'p1', ticketId: 'a' },
    });
    expect(Object.keys(sendNotificationMock.mock.calls[0]?.[0].extra)).toEqual(['projectId', 'ticketId']);
    expect(play).toHaveBeenCalledTimes(1);
  });

  it('FR-6: a burst gives one banner each and one tone', async () => {
    const { push, play } = await setup();
    await push([row('a'), row('b'), row('c')]);
    expect(sendNotificationMock).toHaveBeenCalledTimes(3);
    expect(play).toHaveBeenCalledTimes(1);
  });

  it('asks for the OS permission once, even for a burst', async () => {
    isPermissionGrantedMock.mockResolvedValue(false);
    const { push } = await setup();
    await push([row('a'), row('b')]);
    expect(requestPermissionMock).toHaveBeenCalledTimes(1);
    expect(sendNotificationMock).toHaveBeenCalledTimes(2);
  });

  it('FR-5: a muted ticket is remembered and not replayed when unmuted', async () => {
    const { push, notif } = await setup();
    notif().setNotifyEnabled('attention', false);
    await push([row('a')]);
    notif().setNotifyEnabled('attention', true);
    await push([row('a', { title: 'again' })]);
    expect(sendNotificationMock).not.toHaveBeenCalled();
    await push([row('a'), row('b')]);
    expect(sendNotificationMock).toHaveBeenCalledTimes(1);
  });

  it('plays no tone with sounds off, and still shows the banner', async () => {
    const { push, play, notif } = await setup();
    notif().setSoundEnabled(false);
    await push([row('a')]);
    expect(play).not.toHaveBeenCalled();
    expect(sendNotificationMock).toHaveBeenCalledTimes(1);
    notif().setSoundEnabled(true);
  });

  it('opens no listener on the cohorte stream', async () => {
    await setup();
    expect(listenMock.mock.calls.map((c) => c[0])).not.toContain('francois://cohorte/event');
  });
});
