export type State = 'confirmed'|'supported'|'recommended'|'unsupported'|'unknown'|'untested'|'notApplicable'|'error'|'classical';
export interface Finding {state:State; detail:string; algorithms:string[]}
export interface Diagnostic {id:string;name:string;version:string;support:Finding;configuration:Finding;connection:Finding;notes:string[]}
export interface Report {system:{os:string;version:string;build:string;arch:string;administrator:string};tls:Diagnostic;ssh:Diagnostic;browsers:Diagnostic[]}
