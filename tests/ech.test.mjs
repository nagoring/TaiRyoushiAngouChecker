import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { parseEchTrace, parseTrace } from '../.test-dist/services/trace.js';
import { setEchConnection, setDiagnosticConnection, echSummary } from '../.test-dist/services/result.js';
import { echResult } from '../.test-dist/components/ech-result.js';
const cases = JSON.parse(readFileSync(new URL('./fixtures/ech-cases.json', import.meta.url), 'utf8'));
const finding = () => ({ state:'untested', detail:'', algorithms:[] });
const diagnostic = () => ({ id:'chrome', name:'Chrome', version:'', support:finding(), configuration:finding(), connection:finding(), notes:[], ech:{support:finding(), configuration:finding(), connection:finding()} });

for (const item of cases) test(`SNI input to rendered ECH result: ${item.name}`, () => {
  const report = diagnostic();
  // A prior positive result and PQC success must not override this observation.
  setEchConnection(report, parseEchTrace('sni=encrypted'));
  setDiagnosticConnection(report, parseTrace('kex=X25519MLKEM768'));
  const result = parseEchTrace(item.trace);
  setEchConnection(report, result);
  assert.equal(result.state, item.state);
  assert.equal(echSummary(report).label, item.label);
  for (const compact of [true, false]) {
    const html = echResult(report, compact);
    assert.ok(html.includes(item.label));
    if (item.state !== 'confirmed') {
      assert.ok(!html.includes('ECH：有効'));
      assert.ok(!html.includes('ech-status confirmed'));
    }
    assert.ok(!html.includes('192.0.2.1'));
  }
  if (item.state === 'classical') assert.match(report.ech.connection.detail, /sni=plaintext/);
});

test('one pasted response updates PQC and ECH independently, including partial and failed results', async () => {
  const { parseBrowserTrace } = await import('../.test-dist/services/trace.js');
  const { setBrowserCheck, resultSummary } = await import('../.test-dist/services/result.js');
  const report = diagnostic();
  for (const [trace, pqc, ech] of [
    ['kex=X25519MLKEM768\nsni=plaintext', 'confirmed', 'classical'],
    ['kex=X25519\nsni=encrypted', 'classical', 'confirmed'],
    ['kex=X25519MLKEM768', 'confirmed', 'unknown'],
    ['sni=encrypted', 'unknown', 'confirmed'],
    ['kex=X25519MLKEM768\nsni=encrypted\nsni=plaintext', 'confirmed', 'unknown'],
    ['kex=X25519MLKEM768\nkex=X25519\nsni=encrypted', 'unknown', 'confirmed'],
    ['', 'unknown', 'unknown'],
  ]) {
    setBrowserCheck(report, parseBrowserTrace('kex=X25519MLKEM768\nsni=encrypted'));
    setBrowserCheck(report, parseBrowserTrace('ip=192.0.2.1\n'+trace));
    assert.equal(resultSummary(report).state, pqc);
    assert.equal(report.support.state, pqc === 'confirmed' ? 'supported' : 'unknown');
    assert.equal(echSummary(report).state, ech);
    assert.ok(!JSON.stringify(report).includes('192.0.2.1'));
  }
});
