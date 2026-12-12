import type { State } from '../types';
export const ja = {
  states: {confirmed:'PQCハイブリッド通信確認済み',supported:'PQC対応・設定済み',recommended:'PQC対応・設定推奨',unsupported:'PQC非対応',unknown:'判定不能',untested:'未診断',notApplicable:'対象外',error:'処理エラー',classical:'従来型通信'} satisfies Record<State,string>,
  axes:{support:'対応状況',configuration:'設定状況',connection:'実通信状況'},
};
