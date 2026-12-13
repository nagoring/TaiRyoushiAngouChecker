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

test('ECH is independent of PQC and returns only a sanitized observation', async () => {
  const { parseEchTrace } = await import('../.test-dist/services/trace.js');
  const encrypted = parseEchTrace('ip=192.0.2.1\nkex=X25519\nsni=encrypted');
  assert.equal(encrypted.state, 'confirmed');
  assert.match(encrypted.detail, /ユーザー入力/);
  assert.deepEqual(encrypted.algorithms, []);
  assert.ok(!JSON.stringify(encrypted).includes('192.0.2.1'));
  assert.equal(parseEchTrace('kex=X25519MLKEM768\nsni=plaintext').state, 'classical');
  assert.equal(parseTrace('sni=encrypted\nkex=X25519').state, 'classical');
  assert.equal(parseEchTrace('sni=encrypted\r\n').state, 'confirmed');
  for (const text of ['', 'kex=X25519MLKEM768', 'sni=unknown', 'sni=', 'sni=off', 'sni=ENCRYPTED', 'sni=encrypted\nsni=encrypted', 'sni=encrypted\nsni=plaintext', 'sni=192.0.2.1', 'sni=encrypted\n' + 'x'.repeat(65536)]) {
    const result = parseEchTrace(text);
    assert.equal(result.state, 'unknown');
    assert.ok(!JSON.stringify(result).includes('192.0.2.1'));
  }
});
