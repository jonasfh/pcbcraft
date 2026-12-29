// Release download file names for the /download page and the link gate.
// Context: the release draft job copies tagged packages to version-less names so
// `releases/latest/download/<name>` keeps working (see .github/workflows/release.yml).
// Rules: every `name` here must match a file the draft job attaches; use `latestDownloadUrl` for hrefs.
// Do not: list tagged-only names (source archives, standalone exe) or paths the workflow skips.
const REPO_URL = 'https://github.com/wdunn001/pcbcraft';

const LINUX_ARCHES = ['x86_64', 'aarch64'];

/** Suffixes the release workflow copies to version-less names for each Linux arch. */
const LINUX_SUFFIXES = [
  '.tar.gz',
  '.AppImage',
  '.AppImage.zsync',
  '.deb',
  '.rpm',
  '.flatpak',
  '.snap',
];

/**
 * @typedef {{ label: string, name: string }} DownloadItem
 * @typedef {{ title: string, items: DownloadItem[] }} DownloadGroup
 */

/** @type {DownloadGroup[]} */
export const DOWNLOAD_GROUPS = [
  ...LINUX_ARCHES.map((arch) => ({
    title: arch === 'x86_64' ? 'Linux (x86_64)' : 'Linux (aarch64)',
    items: LINUX_SUFFIXES.map((suffix) => ({
      label: linuxLabel(suffix),
      name: `pcbcraft-linux-${arch}${suffix}`,
    })),
  })),
  {
    title: 'Windows (x86_64)',
    items: [
      { label: 'MSI installer', name: 'pcbcraft-windows-x86_64.msi' },
      { label: 'Portable zip', name: 'pcbcraft-windows-x86_64-portable.zip' },
      { label: 'Zip (loose executables)', name: 'pcbcraft-windows-x86_64.zip' },
    ],
  },
  {
    title: 'macOS (Apple silicon and Intel)',
    items: [
      { label: 'Tarball', name: 'pcbcraft-macos-universal.tar.gz' },
      { label: 'Disk image', name: 'pcbcraft-macos-universal.dmg' },
    ],
  },
  {
    title: 'Web build',
    items: [{ label: 'Static site zip', name: 'pcbcraft-web.zip' }],
  },
];

export const CHECKSUMS_ASSET = 'SHA256SUMS.txt';

/** Every file name linked from /download/ (including checksums). */
export function downloadAssetNames() {
  const names = DOWNLOAD_GROUPS.flatMap((g) => g.items.map((i) => i.name));
  names.push(CHECKSUMS_ASSET);
  return names;
}

/** GitHub URL for a permanent latest-release asset link. */
export function latestDownloadUrl(name, repoUrl = REPO_URL) {
  return `${repoUrl}/releases/latest/download/${encodeURIComponent(name)}`;
}

/**
 * Names the release draft job requires as version-less copies (parsed from release.yml).
 * @param {string} releaseWorkflowYaml
 */
export function requiredVersionlessFromReleaseWorkflow(releaseWorkflowYaml) {
  const lines = releaseWorkflowYaml.split(/\r?\n/);
  const start = lines.findIndex((line) => line.includes('for f in pcbcraft-linux-x86_64.tar.gz'));
  if (start < 0) {
    throw new Error('release.yml: missing required version-less asset list');
  }
  const chunk = lines.slice(start, start + 6).join('\n');
  const names = [...chunk.matchAll(/pcbcraft-[a-z0-9._-]+/g)].map((m) => m[0]);
  if (names.length === 0) throw new Error('release.yml: could not parse version-less asset names');
  return names;
}

/** Every package file name the release workflow requires as version-less copies. */
export function assertDownloadCatalogMatchesReleaseWorkflow(releaseWorkflowYaml) {
  const required = requiredVersionlessFromReleaseWorkflow(releaseWorkflowYaml);
  const listed = downloadAssetNames().filter((name) => name !== CHECKSUMS_ASSET);
  const missing = required.filter((name) => !listed.includes(name));
  if (missing.length) {
    throw new Error(`download catalog missing release.yml assets: ${missing.join(', ')}`);
  }
}

/**
 * Parses `releases/latest/download/<name>` from page source or built HTML.
 * @param {string} text
 */
export function parseLatestDownloadNames(text) {
  const names = new Set();
  const re = /releases\/latest\/download\/([^"'?#\s]+)/g;
  for (const match of text.matchAll(re)) {
    names.add(decodeURIComponent(match[1]));
  }
  return [...names];
}

function linuxLabel(suffix) {
  switch (suffix) {
    case '.tar.gz':
      return 'Tarball (FHS tree)';
    case '.AppImage':
      return 'AppImage';
    case '.AppImage.zsync':
      return 'AppImage zsync metadata';
    case '.deb':
      return 'Debian package';
    case '.rpm':
      return 'RPM package';
    case '.flatpak':
      return 'Flatpak bundle';
    case '.snap':
      return 'Snap package';
    default:
      return suffix;
  }
}