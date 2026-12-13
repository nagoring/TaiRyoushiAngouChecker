import { test } from 'node:test';
import assert from 'node:assert/strict';
import { updatePanel } from '../.test-dist/components/updates-panel.js';

test('remote release notes and versions are text, never executable markup', () => {
  const html = updatePanel({ currentVersion: '0.1.5', version: '0.1.6', notes: '<img src=x onerror=alert(1)>\n<script>alert(1)</script>' }, '', false);
  assert.ok(!html.includes('<img'));
  assert.ok(!html.includes('<script'));
  assert.match(html, /&lt;img/);
  assert.match(html, /&lt;script/);
  const injectedVersion = updatePanel({ currentVersion: '<svg onload=alert(1)>', version: '"><img src=x>', notes: '' }, '', false);
  assert.ok(!injectedVersion.includes('<svg'));
  assert.ok(!injectedVersion.includes('<img'));
  assert.match(injectedVersion, /変更内容は公開されていません/);
});
