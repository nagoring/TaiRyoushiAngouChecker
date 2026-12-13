export type State = 'confirmed'|'supported'|'recommended'|'unsupported'|'unknown'|'untested'|'notApplicable'|'error'|'classical';
export interface Finding {state:State; detail:string; algorithms:string[]}
export interface Assessment {support:Finding;configuration:Finding;connection:Finding}
export interface Diagnostic {ech?:Assessment;id:string;name:string;version:string;support:Finding;configuration:Finding;connection:Finding;notes:string[]}
export interface Report {system:{os:string;version:string;build:string;arch:string;administrator:string};tls:Diagnostic;browsers:Diagnostic[]}
export interface UpdateInfo {version:string;currentVersion:string;notes:string}
export interface BrowserCheck {pqc:Finding;ech:Finding}
