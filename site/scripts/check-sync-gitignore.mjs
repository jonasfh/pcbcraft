// Gate: synced website doc pages that are not committed must be ignored by git.
// Test names: every_untracked_synced_doc_page_is_gitignored.
// Run: `npm run test:docs-map`. Same check runs in CI before the site build.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pageSlug } from './docs-map-core.mjs';
import { loadMap } from './sync-docs.mjs';

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

function isTracked(rel) {
  try {
    execSync(`git -C "${repoRoot}" ls-files --error-unmatch -- "${rel}"`, { stdio: 'pipe' });
    return true;
  } catch {
    return false;
  }
}

function isIgnored(rel) {
  try {
    execSync(`git -C "${repoRoot}" check-ignore -q -- "${rel}"`, { stdio: 'pipe' });
    return true;
  } catch {
    return false;
  }
}

test('every_untracked_synced_doc_page_is_gitignored', () => {
  const map = loadMap();
  const problems = [];
  for (const [file, entry] of Object.entries(map.pages)) {
    const rel = `site/src/content/docs/docs/${entry.section}/${pageSlug(file, entry)}.md`;
    if (isTracked(rel) || isIgnored(rel)) continue;
    problems.push(
      `${rel} is written by sync:docs but is neither tracked nor listed in .gitignore`,
    );
  }
  assert.deepEqual(problems, []);
});
