import assert from 'node:assert/strict';
import test from 'node:test';
import { validateConfig } from '../../wallet-runtime/gpu/bridge.js';
import { compileMatcher } from '../../wallet-runtime/src/matching.js';
import { checksumEth } from '../../wallet-runtime/src/wallet.js';

test('each full Ethereum address in a custom list matches all 40 digits', () => {
  const targets = [
    '0x0000000000000000000000000000000000001234',
    '0x0000000000000000000000000000000000005678',
    '0xfb6916095ca1df60bb79ce92ce3ea74c37c5d359',
  ];
  const config = validateConfig({
    chain: 'eth', generationMode: 'private-key', scope: 'any', words: targets,
    exactText: true, continuous: true, directSearch: true, onlyMatches: true,
    leet: false, prefix: '', suffix: '', target: 1, minLength: 2, minRank: 0,
  });
  const match = compileMatcher('eth', config);
  for (const target of targets) {
    const body = target.slice(2);
    const result = match(checksumEth(body));
    assert.equal(result.keep, true);
    assert.deepEqual(result.hits, [checksumEth(body).slice(2)]);
    for (let i = 0; i < body.length; i++) {
      const nearMiss = body.slice(0, i) + (body[i] === '0' ? '1' : '0') + body.slice(i + 1);
      assert.equal(match(checksumEth(nearMiss)).keep, false);
    }
  }
});
