import type { Diagnostic, Finding, State } from '../types';

export function setDiagnosticConnection(d: Diagnostic, finding: Finding): void {
  d.connection = finding;
  if (finding.state === 'confirmed') {
    d.support = {
      state: 'supported',
      detail: d.id === 'tls'
        ? `${d.name}の実通信で、耐量子暗号の鍵交換を確認しました`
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

export function setEchConnection(d: Diagnostic, finding: Finding): void {
  if (!d.ech) return;
  d.ech.connection = finding;
  if (finding.state === 'confirmed') d.ech.support = {
    state: 'supported', detail: 'このブラウザのチェック結果からECH対応を確認しました。一時環境と普段の設定は区別してください', algorithms: [],
  };
}

export function echSummary(d: Diagnostic): {state: State; label: string} {
  const state = d.ech?.connection.state ?? 'untested';
  if (state === 'confirmed') return { state, label: 'ECHでの通信を確認済' };
  if (state === 'classical') return { state, label: '今回の接続先名は平文' };
  if (state === 'untested') return { state, label: 'ECH：未確認' };
  return { state, label: 'ECHを確認できませんでした' };
}
