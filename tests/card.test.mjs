import { test } from 'node:test';
import assert from 'node:assert/strict';
import { card, browserTable } from '../.test-dist/components/card.js';
const finding = (state, detail) => ({state, detail, algorithms:[]});
const diagnostic = () => ({id:'tls', name:'macOS標準TLS / URLSession', version:'', support:finding('unknown','公開されたOS全体のグループ列挙機能を利用できないため、実機のPQC対応を断定できません'), configuration:finding('unknown','設定の自動判定は行いません'), connection:finding('untested','未診断'), notes:['AppleはmacOS 26の推奨APIでPQC TLSを案内していますが、本アプリはバージョンのみで対応判定しません']});

test('before checking, generic unsupported-enumeration explanations are not presented as results', () => {
  const report = diagnostic();
  const html = card(report, 'tls', true);
  assert.match(html, /未チェック/);
  assert.match(html, /OS標準通信の鍵交換方式を確認します/);
  for (const text of ['公開されたOS全体', '設定の自動判定', 'AppleはmacOS 26', '通信の詳細', '設定情報を再取得']) assert.ok(!html.includes(text), text);
  const browser = {...report, id:'chrome', name:'Google Chrome', ech:{support:report.support, configuration:report.configuration, connection:report.connection}};
  const table = browserTable([browser]);
  assert.match(table, /ECH：未チェック/);
  assert.match(table, /耐量子暗号とECHをまとめて確認します/);
  assert.ok(!table.includes('判定不能'));
});

test('after a failed check, the actual failure reason stays visible instead of an earlier success', () => {
  const report = diagnostic();
  report.support = finding('supported','以前の成功結果');
  report.connection = finding('error','診断用ブラウザを起動できませんでした');
  const html = card(report, 'tls', true);
  assert.match(html, /診断用ブラウザを起動できませんでした/);
  assert.ok(!html.includes('以前の成功結果'));
  assert.ok(!html.includes('公開されたOS全体'));
  assert.ok(html.indexOf('診断用ブラウザを起動できませんでした') < html.indexOf('取得した通信の詳細'));
});

test('Windows setting evidence remains accessible separately from the unchecked connection', () => {
  const report = diagnostic();
  report.name = 'Windows標準TLS / Schannel';
  report.configuration = finding('supported','PQC対応・設定済み：最優先');
  const html = card(report, 'tls', true);
  assert.match(html, /耐量子暗号が有効・通信は未確認/);
  assert.match(html, /PQC対応・設定済み：最優先/);
  assert.match(html, /設定情報を再取得する/);
  assert.ok(!html.includes('class="windows-guide" open'));
});
