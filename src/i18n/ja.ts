import type { State } from '../types';
export const ja = {
  states: {confirmed:'PQC通信を確認',supported:'対応を確認',recommended:'設定の確認を推奨',unsupported:'非対応',unknown:'確認できません',untested:'まだ確認していません',notApplicable:'対象外',error:'確認に失敗',classical:'従来の方式で通信'} satisfies Record<State,string>,
  axes:{support:'対応の根拠',configuration:'設定の調査（有効な方式・優先順位）',connection:'今回の通信の詳細'},
};
