import type { BrowserCheck, Diagnostic, Finding, State } from '../types';

export function setDiagnosticConnection(d: Diagnostic, finding: Finding): void {
  d.connection = finding;
  if (finding.state === 'confirmed') {
    d.support = {
      state: 'supported',
      detail: d.id === 'tls'
        ? `${d.name}の実通信で、耐量子暗号の鍵交換を確認しました`
        : '耐量子暗号に対応した鍵交換を確認しました。',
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
    return { state: 'untested', label: '未チェック' };
  }
  if (d.connection.state === 'error') {
    return { state: 'error', label: '確認できませんでした' };
  }
  return { state: 'unknown', label: '確認できませんでした' };
}

export function setEchConnection(d: Diagnostic, finding: Finding): void {
  if (!d.ech) return;
  d.ech.connection = finding;
  const summary = echSummary(d);
  d.ech.support = {
    state: finding.state === 'confirmed' ? 'supported' : 'unknown',
    detail: `${summary.label}：${summary.description}`,
    algorithms: [],
  };
}

export function echSummary(d: Diagnostic): {state: State; label: string; description: string} {
  const state = d.ech?.connection.state ?? 'untested';
  if (state === 'confirmed') return { state, label: 'ECH：有効', description: '接続先名の暗号化を確認しました' };
  if (state === 'classical') return { state, label: 'ECH：未使用', description: '接続先名が暗号化されていません' };
  if (state === 'untested') return {state, label: 'ECH：未チェック', description: 'チェックすると確認できます'};
  return {state, label: 'ECH：判定不能', description: '暗号化の状態を確認できませんでした'};
}

export function setBrowserCheck(d: Diagnostic, checks: BrowserCheck): void {
  if (checks.pqc.state !== 'confirmed') {
    d.support = {state: 'unknown', detail: checks.pqc.detail, algorithms: []};
  }
  setDiagnosticConnection(d, checks.pqc);
  setEchConnection(d, checks.ech);
}
