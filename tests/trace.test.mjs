import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseTrace } from '../.test-dist/services/trace.js';
test('PQC, classical, unknown and malformed trace remain distinct',()=>{
  assert.equal(parseTrace('kex=X25519MLKEM768').state,'confirmed');
  assert.equal(parseTrace('kex=X25519').state,'classical');
  for(const v of ['tls=TLSv1.3','kex=NEW_KEX','kex=X25519\nkex=X25519MLKEM768','x'.repeat(65537)])assert.equal(parseTrace(v).state,'unknown');
});
test('trace stores only algorithm and drops unrelated private fields',()=>{
  const result=parseTrace('ip=192.0.2.1\nloc=XX\nkex=X25519MLKEM768');
  assert.ok(!JSON.stringify(result).includes('192.0.2.1'));
  assert.deepEqual(result.algorithms,['X25519MLKEM768']);
});
