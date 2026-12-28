import { describe, expect, it, vi } from 'vitest';
import { requestProjectSettings, takeProjectSettingsRequest } from './project-settings-request';

describe('project settings request', () => {
  it('parks the project and opens Settings; it is taken once', () => {
    const open = vi.fn();
    requestProjectSettings('p2', open);
    expect(open).toHaveBeenCalledOnce();
    expect(takeProjectSettingsRequest()).toBe('p2');
    expect(takeProjectSettingsRequest()).toBeNull();
  });
});
