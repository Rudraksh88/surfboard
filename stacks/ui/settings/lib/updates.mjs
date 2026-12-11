// The Updates page's text, from the host's UpdatesStatus probe (version,
// build stamp, source tree git state; null until the first probe lands).
// Ported from UpdatesSection.svelte.
import { stamp } from './dates.mjs';

export const REPO_URL = 'https://github.com/Rudraksh88/surfboard';
export const DEV_URL = 'https://github.com/Rudraksh88';
export const ISSUES_URL = `${REPO_URL}/issues/new`;

// Picked by the host's install probe. The source flow must never be shown for
// a pacman install: install-desktop.sh's dev grants shadow the packaged ones
// and quietly break it, hence the pacman default while status is loading.
const UPDATE_COMMANDS = {
  pacman: 'git pull && cd packaging && makepkg -fi',
  source: 'git pull && cargo build --release && scripts/install-desktop.sh release',
  script: 'git pull && scripts/install.sh',
};

// A shell word as typed: plain paths bare, anything else single-quoted.
function shellWord(text) {
  return /^[\w@%+=:,./-]+$/.test(text) ? text : `'${text.replace(/'/g, `'\\''`)}'`;
}

export function updateCommand(status) {
  if (status && status.install === 'aur') {
    // yay rebuilds the package from the AUR (surfboard-git: the latest commit)
    return `yay -S ${shellWord(status.package || 'surfboard')}`;
  }
  if (status && status.install === 'script') {
    const prefix = status.prefix && status.prefix !== '/usr/local' ? ` --prefix ${shellWord(status.prefix)}` : '';
    return UPDATE_COMMANDS.script + prefix;
  }
  return (status && UPDATE_COMMANDS[status.install]) || UPDATE_COMMANDS.pacman;
}

function dirtyNote(source) {
  return source && source.dirty ? ' · uncommitted changes' : '';
}

export function statusTitle(status) {
  const source = status ? status.source || null : null;
  if (!status) return 'Checking build status…';
  if (status.install === 'aur') return 'Installed from the AUR';
  if (source && source.build_behind) return 'Update available from source';
  return source ? "You're up to date" : 'Built from source';
}

export function statusHint(status) {
  const source = status ? status.source || null : null;
  if (!status) return 'Comparing the running build with the source tree';
  if (status.install === 'aur') return `Surfboard ${status.version} · ${status.package || 'surfboard'}`;
  if (source && source.build_behind) return `Source is at ${source.head_hash} · ${source.head_subject}${dirtyNote(source)}`;
  return source
    ? `Surfboard ${status.version} · source at ${source.head_hash}${dirtyNote(source)}`
    : 'No source tree on this machine — update manually';
}

/// "release · built 3 Nov, 09:05".
export function buildLine(status, words) {
  return status ? `${status.profile} · built ${stamp(status.built_ms, words)}` : '…';
}

export function versionText(status) {
  return `Version ${status && status.version ? status.version : '…'}`;
}

export function buildTag(status) {
  return status && status.profile === 'debug' ? 'Dev build' : 'Stable';
}

export function updateFootnote(status) {
  if (status && status.install === 'aur') {
    return 'The dock never checks the AUR or runs privileged steps itself. '
      + 'The command above rebuilds the latest package with yay; paru and other AUR helpers take the same arguments.';
  }
  return 'Checks compare the running build with the local source tree — nothing touches the network, '
    + 'and the dock never runs privileged steps itself. '
    + (status && status.install === 'source'
      ? 'The command above rebuilds the checkout and re-wires its desktop entries from your terminal.'
      : status && status.install === 'script'
        ? 'The command above rebuilds the checkout and installs it from your terminal.'
        : 'The command above rebuilds the package and installs it from your terminal.');
}
