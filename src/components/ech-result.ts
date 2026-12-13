import type { Diagnostic } from '../types';
import { echSummary } from '../services/result.js';
import { escape } from '../services/html.js';

export function echResult(d: Diagnostic, compact = false): string {
  const summary = echSummary(d);
  const icon = summary.state === 'untested' ? '−' : summary.state === 'confirmed' ? '✓' : summary.state === 'classical' ? '!' : '?';
  return `<span class="ech-status ${summary.state}" title="${escape(summary.description)}"><span class="ech-status-icon" aria-hidden="true">${icon}</span><strong>${escape(summary.label)}</strong>${compact ? '' : `<span class="ech-status-description">${escape(summary.description)}</span>`}</span>`;
}
