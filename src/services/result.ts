import type { Diagnostic, Finding, State } from '../types';

export function setDiagnosticConnection(d: Diagnostic, finding: Finding): void {
  d.connection = finding;
  if (finding.state === 'confirmed') {
    d.support = {
      state: 'supported',
      detail: d.id === 'tls'
        ? 'Windows標準通信（Schannel）の実通信で、耐量子暗号の鍵交換を確認しました'
        : 'このブラウザの通信結果から、耐量子暗号の鍵交換への対応を確認しました',
      algorithms: [...finding.algorithms],
    };
  }
}

export function resultSummary(d: Diagnostic): { state: State; label: string } {
  if (d.connection.state === 'confirmed') {
    return { state: 'confirmed', label: '耐量子暗号での通信を確認済' };
  }
  // A classical connection does not prove that this application lacks PQC.
  if (d.connection.state === 'classical') {
    return { state: 'classical', label: '今回の通信では耐量子暗号を使用せず' };
  }
  if (d.connection.state === 'notApplicable') {
    return { state: 'notApplicable', label: 'この項目はチェック対象外' };
  }
  if (d.connection.state === 'untested') {
    if (d.configuration.state === 'supported' || d.configuration.state === 'confirmed') {
      return { state: 'supported', label: '耐量子暗号が有効・通信は未確認' };
    }
    if (d.support.state === 'unsupported') {
      return { state: 'unsupported', label: '耐量子暗号未対応' };
    }
    return { state: 'untested', label: '耐量子暗号の対応：未確認' };
  }
  if (d.connection.state === 'error') {
    return { state: 'error', label: '確認できませんでした' };
  }
  return { state: 'unknown', label: '確認できませんでした' };
}
