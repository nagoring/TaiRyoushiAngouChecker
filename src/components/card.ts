import type { Diagnostic } from '../types';
import { ja } from '../i18n/ja';
import { resultSummary, echSummary } from '../services/result';
import { windowsSettingsGuide } from './windows-guide';
export const escape = (s: string): string => s.replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]!));

function result(d: Diagnostic, ech = false): string {
  const summary = ech ? echSummary(d) : resultSummary(d);
  const symbol = summary.state === 'confirmed' ? '✓' : summary.state === 'unsupported' ? '×' : ['unknown', 'error', 'classical'].includes(summary.state) ? '?' : '−';
  return `<span class="result ${summary.state}"><span class="result-symbol" aria-hidden="true">${symbol}</span><span>${escape(summary.label)}</span></span>`;
}

function diagnosticDetails(d: Diagnostic): string {
  return `<p>対応は鍵交換方式についての判定です。PC全体や電子署名・証明書の安全性を保証するものではありません。</p>
    ${Object.entries(ja.axes).map(([key, label]) => {
      const finding = d[key as 'support' | 'configuration' | 'connection'];
      return `<p><strong>${label}</strong>：${escape(finding.detail)}</p>${finding.algorithms.map(a => `<code>${escape(a)}</code> `).join('')}`;
    }).join('')}
    ${d.ech ? `<h4>ECH（接続先名の暗号化）</h4>${Object.entries(ja.axes).map(([key, label]) => `<p><strong>${label}</strong>：${escape(d.ech![key as 'support' | 'configuration' | 'connection'].detail)}</p>`).join('')}` : ''}
    ${d.notes.map(n => `<p>${escape(n)}</p>`).join('')}`;
}

export function browserTable(browsers: Diagnostic[]): string {
  return `<div class="browser-list"><table class="browser-table" aria-label="ブラウザごとの耐量子暗号・ECHチェック結果">
    <thead><tr><th scope="col">ブラウザ</th><th scope="col">バージョン</th><th scope="col">耐量子暗号</th><th scope="col">ECH</th><th scope="col">操作</th></tr></thead>
    <tbody>${browsers.map(d => `<tr id="card-${escape(d.id)}"><th scope="row">${escape(d.name)}</th><td class="browser-version">${escape(d.version || '未取得')}</td><td>${result(d)}</td><td>${result(d, true)}</td><td class="browser-actions"><button data-action="browser" data-id="${escape(d.id)}">耐量子暗号をチェック</button><button data-action="ech" data-id="${escape(d.id)}">ECHをチェック</button><button data-action="browser-details" data-id="${escape(d.id)}" aria-expanded="false" aria-controls="browser-details-${escape(d.id)}" aria-label="${escape(d.name)}の詳細">▸ 詳細</button></td></tr>
      <tr id="browser-details-${escape(d.id)}" class="browser-detail-row" hidden><td colspan="5"><div class="browser-detail-content">${diagnosticDetails(d)}</div></td></tr>`).join('')}
    </tbody></table></div>`;
}

export function card(d: Diagnostic, kind: 'tls' | 'browser', canCheck = false): string {
  const action = kind === 'browser' ? 'browser' : kind === 'tls' && canCheck ? 'tls' : undefined;
  return `<article class="card" id="card-${escape(d.id)}">
    <div class="card-heading"><div class="card-name"><h3>${escape(d.name)}</h3><span>${escape(d.version || (kind === 'tls' ? 'OSの標準通信' : 'ブラウザ'))}</span></div>
    ${result(d)}
    ${action ? `<button data-action="${action}" data-id="${escape(d.id)}">チェックする</button>` : ''}</div>
    <details><summary>詳細</summary>${diagnosticDetails(d)}
    ${kind === 'tls' && d.name.includes('Schannel') ? `<details class="windows-guide" open><summary>Windowsの暗号設定を変更する方法（手動）</summary><div class="guide-content">${windowsSettingsGuide(d)}</div></details>` : ''}
    ${kind !== 'browser' ? `<p>設定情報の再取得では、外部通信のチェックは行いません。</p><button data-action="individual" data-id="${escape(d.id)}">設定情報を再取得する</button>` : ''}</details>
  </article>`;
}
