import { test } from 'node:test';
import assert from 'node:assert/strict';
import { resultSummary, setDiagnosticConnection } from '../.test-dist/services/result.js';

const diagnostic = (connection, support = 'unknown', configuration = 'unknown') => ({
  connection: { state: connection }, support: { state: support }, configuration: { state: configuration },
});

test('enabled settings and actual communication have distinct labels and states', () => {
  assert.deepEqual(resultSummary(diagnostic('confirmed')), { state: 'confirmed', label: '耐量子暗号での通信を確認済' });
  assert.deepEqual(resultSummary(diagnostic('untested', 'supported', 'supported')), { state: 'supported', label: '耐量子暗号が有効・通信は未確認' });
  assert.equal(resultSummary(diagnostic('untested', 'supported')).label, '未チェック');
  assert.equal(resultSummary(diagnostic('classical', 'supported', 'supported')).label, '今回の通信では耐量子暗号を使用せず');
});

test('classical and unavailable results do not imply unsupported capability', () => {
  assert.equal(resultSummary(diagnostic('classical')).label, '今回の通信では耐量子暗号を使用せず');
  for (const state of ['unknown', 'error', 'untested', 'notApplicable']) {
    assert.notEqual(resultSummary(diagnostic(state)).label, '耐量子暗号未対応');
  }
  assert.equal(resultSummary(diagnostic('classical', 'unsupported')).label, '今回の通信では耐量子暗号を使用せず');
  assert.equal(resultSummary(diagnostic('untested', 'unsupported')).label, '耐量子暗号未対応');
});

test('a failed check is described as a check failure', () => {
  for (const state of ['error', 'unknown']) {
    assert.equal(resultSummary(diagnostic(state)).label, '確認できませんでした');
    assert.equal(resultSummary(diagnostic(state, 'supported', 'supported')).label, '確認できませんでした');
  }
});

test('successful Schannel connection updates support evidence without inventing configuration evidence', () => {
  const configuration = { state: 'unknown', detail: '設定情報の取得失敗', algorithms: [] };
  const report = {
    id: 'tls', name: 'Windows標準TLS / Schannel', ...diagnostic('untested'), configuration,
  };
  const finding = { state: 'confirmed', detail: 'PQCハイブリッド通信確認済み', algorithms: ['X25519MLKEM768'] };
  setDiagnosticConnection(report, finding);
  assert.equal(resultSummary(report).label, '耐量子暗号での通信を確認済');
  assert.equal(report.support.state, 'supported');
  assert.match(report.support.detail, /Schannel.*実通信/);
  assert.deepEqual(report.support.algorithms, ['X25519MLKEM768']);
  assert.equal(report.configuration, configuration);
  assert.equal(report.configuration.state, 'unknown');
});

test('an unsuccessful connection does not manufacture PQC support', () => {
  for (const state of ['classical', 'unknown', 'error']) {
    const report = { id: 'tls', ...diagnostic('untested') };
    setDiagnosticConnection(report, { state, detail: '', algorithms: [] });
    assert.equal(report.support.state, 'unknown');
    assert.notEqual(resultSummary(report).label, '耐量子暗号での通信を確認済');
  }
});

test('a new failed or classical check is not masked by earlier success', () => {
  for (const state of ['error', 'unknown', 'classical']) {
    const report = { id: 'tls', ...diagnostic('untested', 'supported', 'supported') };
    setDiagnosticConnection(report, { state: 'confirmed', detail: '', algorithms: ['X25519MLKEM768'] });
    setDiagnosticConnection(report, { state, detail: 'latest result', algorithms: [] });
    assert.equal(resultSummary(report).state, state);
    assert.notEqual(resultSummary(report).label, '耐量子暗号での通信を確認済');
  }
});

test('URLSession evidence remains separate from Schannel and OS-wide configuration', () => {
  const report = { id: 'tls', name: 'macOS標準TLS / URLSession', ...diagnostic('untested') };
  const configuration = report.configuration;
  setDiagnosticConnection(report, { state: 'confirmed', detail: '', algorithms: ['X25519MLKEM768'] });
  assert.match(report.support.detail, /URLSession.*実通信/);
  assert.doesNotMatch(report.support.detail, /Windows|Schannel/);
  assert.equal(report.configuration, configuration);
});

test('ECH evidence and failures stay separate from PQC and configuration', async () => {
  const { echSummary, setEchConnection } = await import('../.test-dist/services/result.js');
  const report = { ...diagnostic('classical'), ech: diagnostic('untested') };
  const configuration = report.ech.configuration;
  const pqc = structuredClone({ support: report.support, connection: report.connection });
  assert.equal(echSummary(report).state, 'untested');
  setEchConnection(report, { state: 'confirmed', detail: 'sni encrypted', algorithms: [] });
  assert.equal(echSummary(report).label, 'ECH：有効');
  assert.equal(report.ech.support.state, 'supported');
  assert.equal(report.ech.configuration, configuration);
  for (const state of ['classical', 'unknown', 'error']) {
    setEchConnection(report, { state, detail: 'latest observation', algorithms: [] });
    assert.equal(echSummary(report).state, state);
    assert.notEqual(echSummary(report).label, 'ECH：有効');
    assert.equal(report.ech.support.state, 'unknown');
    assert.doesNotMatch(report.ech.support.detail, /未確認|バージョン/);
  }
  assert.deepEqual({ support: report.support, connection: report.connection }, pqc);
  const unconfirmed = { ...diagnostic('confirmed'), ech: diagnostic('untested') };
  for (const state of ['classical', 'unknown', 'error']) {
    setEchConnection(unconfirmed, { state, detail: '', algorithms: [] });
    assert.equal(unconfirmed.ech.support.state, 'unknown');
  }
  setDiagnosticConnection(unconfirmed, {state: 'confirmed', detail: '', algorithms: ['X25519MLKEM768']});
  assert.equal(unconfirmed.ech.connection.state, 'error');
});
