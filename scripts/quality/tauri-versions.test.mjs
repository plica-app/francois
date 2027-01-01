// Tauri ships in two halves: the crates (src-tauri/Cargo.lock) and the npm packages
// (package-lock.json). `tauri build` refuses to start when a pair is not on the same
// major.minor, but only the release runs it, and Dependabot updates each half in a pull
// request of its own. This says it on the pull request, before the merge.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');

/** `{ tauri: '2.11.5', … }` — the Tauri crates of a Cargo.lock that have an npm twin. */
function cratesOf(cargoLock) {
  const found = cargoLock.matchAll(/^name = "(tauri|tauri-plugin-[a-z-]+)"\r?\nversion = "([^"]+)"/gm);
  return Object.fromEntries([...found].map(([, name, version]) => [name, version]));
}

/** The pairs `tauri build` would refuse, in its own words. */
function mismatches(cargoLock, packageLock) {
  const packages = JSON.parse(packageLock).packages;
  const minor = (version) => version.split('.').slice(0, 2).join('.');
  return Object.entries(cratesOf(cargoLock)).flatMap(([crate, version]) => {
    const twin = crate === 'tauri' ? '@tauri-apps/api' : crate.replace('tauri-', '@tauri-apps/');
    const npm = packages[`node_modules/${twin}`]?.version;
    return npm && minor(npm) !== minor(version) ? [`${crate} (v${version}) : ${twin} (v${npm})`] : [];
  });
}

describe('the two halves of Tauri', () => {
  it('are on the same minor version — update the crate and the npm package in the same pull request', () => {
    const cargoLock = read('src-tauri/Cargo.lock');
    expect(cratesOf(cargoLock)).toHaveProperty('tauri'); // the lock was understood
    expect(mismatches(cargoLock, read('package-lock.json'))).toEqual([]);
  });

  it('a half updated alone is named; a patch apart or a crate with no npm twin is not', () => {
    const crate = (name, version) => `[[package]]\nname = "${name}"\nversion = "${version}"\n`;
    const cargoLock = [
      crate('tauri', '2.13.1'),
      crate('tauri-build', '2.8.1'),
      crate('tauri-plugin-dialog', '2.9.0'),
      crate('tauri-plugin-notification', '2.8.1'),
    ].join('\n');
    const packageLock = (api, notification) =>
      JSON.stringify({
        packages: {
          'node_modules/@tauri-apps/api': { version: api },
          'node_modules/@tauri-apps/plugin-notification': { version: notification },
        },
      });
    expect(mismatches(cargoLock, packageLock('2.11.1', '2.8.0'))).toEqual(['tauri (v2.13.1) : @tauri-apps/api (v2.11.1)']);
    expect(mismatches(cargoLock, packageLock('2.13.0', '2.8.1'))).toEqual([]);
  });
});
