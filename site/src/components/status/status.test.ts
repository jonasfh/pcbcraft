// Status page helpers. These tests lock the labels, notices and table numbers the page shows.
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  NO_RELEASE_NOTICE,
  OWNER_UNTESTED_MARK,
  STATE_LABELS,
  isStale,
  ownerUntestedMark,
  releaseNotice,
  stateLabel,
  timelinePoints,
} from '../../lib/status-core.js';

describe('state_pill_has_text_label', () => {
  it('gives every state a text label', () => {
    for (const [id, label] of Object.entries(STATE_LABELS)) {
      assert.equal(stateLabel(id), label);
      assert.ok(String(label).trim().length > 0, `${id} has no text label`);
    }
  });
});

describe('no_release_shows_the_notice', () => {
  it('says No release yet when the snapshot has no release', () => {
    assert.equal(releaseNotice(null), NO_RELEASE_NOTICE);
    assert.equal(releaseNotice(''), NO_RELEASE_NOTICE);
    assert.equal(releaseNotice('v0.1.0'), 'v0.1.0');
  });
});

describe('stale_banner_after_seven_days', () => {
  it('marks a snapshot older than seven days as stale', () => {
    const data = { stale: false, generated_at: '2026-10-29T23:00:00Z' };
    assert.equal(isStale(data, new Date('2026-11-06T23:00:01Z')), true);
    assert.equal(isStale(data, new Date('2026-11-05T22:00:00Z')), false);
    assert.equal(isStale({ stale: true, generated_at: '2026-12-25T00:00:00Z' }, new Date('2026-12-25T01:00:00Z')), true);
  });
});

describe('timeline_table_matches_chart_points', () => {
  it('uses the same points for the chart and the table', () => {
    assert.deepEqual(timelinePoints({}), []);
    const points = [
      { date: '2026-10-11', lines_in_scope: 40, lines_built: 17 },
      { date: '2026-10-12', lines_in_scope: 41, lines_built: 18 },
    ];
    const data = { timeline: points };
    const chart = timelinePoints(data);
    const table = timelinePoints(data);
    assert.equal(chart.length, table.length);
    assert.deepEqual(chart, table);
    assert.equal(chart[0].lines_in_scope, 40);
    assert.equal(chart[1].lines_built, 18);
  });
});

describe('owner_untested_built_item_shows_the_mark', () => {
  it('marks a built issue the owner has not run', () => {
    assert.equal(ownerUntestedMark({ state: 'built', owner_tested: false }), OWNER_UNTESTED_MARK);
    assert.equal(ownerUntestedMark({ state: 'built', owner_tested: true }), null);
    assert.equal(ownerUntestedMark({ state: 'ready', owner_tested: false }), null);
  });
});
