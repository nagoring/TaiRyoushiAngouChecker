import type { Diagnostic } from '../types';
import { resultSummary } from '../services/result.js';
import { echResult } from './ech-result.js';
import { windowsSettingsGuide } from './windows-guide.js';
import { escape } from '../services/html.js';
export { escape } from '../services/html.js';

function result(d: Diagnostic, ech = false): string {
  if (ech) return echResult(d, true);
  const summary = resultSummary(d);
  const symbol = summary.state === 'confirmed' ? '✓' : summary.state === 'unsupported' ? '×' : ['unknown', 'error', 'classical'].includes(summary.state) ? '?' : '−';
  return `<span class="result ${summary.state}"><span class="result-symbol" aria-hidden="true">${symbol}</span><span>${escape(summary.label)}</span></span>`;
}

function diagnosticDetails(d: Diagnostic, browser = false): string {
  const pending = d.connection.state === 'untested' && (!browser || !d.ech || d.ech.connection.state === 'untested');
  if (pending) return `<p>${browser ? '耐量子暗号とECHをまとめて確認します。' : 'OS標準通信の鍵交換方式を確認します。'}</p>`;
  const description = d.connection.state === 'confirmed' ? '耐量子暗号に対応した鍵交換を確認しました。'
    : d.connection.state === 'classical' ? '今回の通信では耐量子暗号を使用していません。'
    : d.connection.detail;
  return `<p><strong>確認結果</strong>：${escape(description)}</p>
    ${d.connection.algorithms.map(a => `<code>${escape(a)}</code> `).join('')}
    ${d.ech ? `<div class="ech-detail-summary">${echResult(d)}</div>` : ''}
    <details class="connection-evidence"><summary>取得した通信の詳細</summary>
      <p><strong>鍵交換</strong>：${escape(d.connection.detail)}</p>
      ${d.ech ? `<p><strong>ECH</strong>：${escape(d.ech.connection.detail)}</p>` : ''}
    </details>`;
}

function windowsDetails(d: Diagnostic): string {
  return `<details class="windows-guide"><summary>Windowsの設定情報・手動設定ガイド</summary>
    <p>${escape(d.configuration.detail)}</p>
    ${d.configuration.algorithms.map(a => `<code>${escape(a)}</code> `).join('')}
    <button data-action="individual" data-id="${escape(d.id)}">設定情報を再取得する</button>
    <details><summary>暗号設定を変更する方法（手動）</summary><div class="guide-content">${windowsSettingsGuide(d)}</div></details>
  </details>`;
}

export function browserTable(browsers: Diagnostic[]): string {
  return `<div class="browser-list"><table class="browser-table" aria-label="ブラウザごとの耐量子暗号・ECHチェック結果">
    <thead><tr><th scope="col">ブラウザ</th><th scope="col">バージョン</th><th scope="col">耐量子暗号</th><th scope="col">ECH</th><th scope="col">操作</th></tr></thead>
    <tbody>${browsers.map(d => `<tr id="card-${escape(d.id)}"><th scope="row">${escape(d.name)}</th><td class="browser-version">${escape(d.version || '未取得')}</td><td>${result(d)}</td><td>${result(d, true)}</td><td class="browser-actions"><button data-action="browser" data-id="${escape(d.id)}">耐量子暗号・ECHをチェック</button><button data-action="browser-details" data-id="${escape(d.id)}" aria-expanded="false" aria-controls="browser-details-${escape(d.id)}" aria-label="${escape(d.name)}の詳細">▸ 詳細</button></td></tr>
      <tr id="browser-details-${escape(d.id)}" class="browser-detail-row" hidden><td colspan="5"><div class="browser-detail-content">${diagnosticDetails(d, true)}</div></td></tr>`).join('')}
    </tbody></table></div>`;
}

export function card(d: Diagnostic, kind: 'tls' | 'browser', canCheck = false): string {
  const action = kind === 'browser' ? 'browser' : kind === 'tls' && canCheck ? 'tls' : undefined;
  return `<article class="card" id="card-${escape(d.id)}">
    <div class="card-heading"><div class="card-name"><h3>${escape(d.name)}</h3><span>${escape(d.version || (kind === 'tls' ? 'OSの標準通信' : 'ブラウザ'))}</span></div>
    ${result(d)}
    ${action ? `<button data-action="${action}" data-id="${escape(d.id)}">チェックする</button>` : ''}</div>
    <details><summary>詳細</summary>${diagnosticDetails(d, kind === 'browser')}
    ${kind === 'tls' && d.name.includes('Schannel') ? windowsDetails(d) : ''}
</details>
  </article>`;
}
