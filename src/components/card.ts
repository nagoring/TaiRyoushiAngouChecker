import type { Diagnostic, Finding } from '../types';
import { ja } from '../i18n/ja';
export const escape = (s:string):string=>s.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!));
const symbol=(s:Finding['state'])=>s==='confirmed'||s==='supported'?'✓':s==='error'?'!':s==='recommended'||s==='classical'?'△':'−';
export function axis(label:string,f:Finding):string {
  const stateLabel=f.state==='supported'&&label===ja.axes.support?'PQC対応':ja.states[f.state];
  return `<div class="axis"><span class="axis-label">${label}</span><span class="badge ${f.state}">${symbol(f.state)} ${stateLabel}</span><p>${escape(f.detail)}</p>${f.algorithms.length?`<div class="algorithms">${f.algorithms.map(a=>`<code>${escape(a)}</code>`).join('')}</div>`:''}</div>`;
}
export function card(d:Diagnostic,kind:'tls'|'ssh'|'browser'):string {
  return `<article class="card" id="card-${escape(d.id)}"><div class="card-heading"><div class="app-icon ${kind}">${kind==='tls'?'◈':kind==='ssh'?'>_':d.name.slice(0,1)}</div><div class="card-name"><h3>${escape(d.name)}</h3><span>${escape(d.version|| (kind==='tls'?'OSの標準通信':kind==='ssh'?'リモート接続の鍵交換':'ブラウザの通信'))}</span></div><button class="subtle" data-action="${kind==='browser'?'browser':'individual'}" data-id="${escape(d.id)}">${kind==='browser'?'実通信を確認':'個別に診断'}</button></div><div class="axes">${axis(ja.axes.support,d.support)}${axis(ja.axes.configuration,d.configuration)}${axis(ja.axes.connection,d.connection)}</div><details><summary>詳細情報を表示する</summary>${d.notes.map(n=>`<p>${escape(n)}</p>`).join('')}${Object.entries(ja.axes).map(([key,label])=>{const f=d[key as 'support'|'configuration'|'connection'];return `<p><strong>${label}</strong>：${escape(f.detail)}</p>${f.algorithms.map(a=>`<code>${escape(a)}</code> `).join('')}`;}).join('')}</details></article>`;
}
