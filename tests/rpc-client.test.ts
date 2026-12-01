import { describe, expect, it } from 'vitest';
import { loadConfig } from '../src/config.js';
import { DiscordRpcManager } from '../src/discord/rpc-client.js';
import { Logger } from '../src/logger.js';

describe('DiscordRpcManager', () => {
  it('throttles updates within rpcMinUpdateIntervalMs in dry-run mode', async () => {
    const config = loadConfig(['--dry-run'], {
      RPC_MIN_UPDATE_INTERVAL_MS: '15000',
    });
    const logger = new Logger('error');
    const rpc = new DiscordRpcManager(config, logger);
    await rpc.start();

    const payloadA = { details: 'Thinking', state: 'Hermes Agent' };
    const payloadB = { details: 'Reading', state: 'Hermes Agent' };

    expect(await rpc.updatePresence(payloadA, 100_000)).toBe(true);
    // Within 15s -> throttled
    expect(await rpc.updatePresence(payloadB, 105_000)).toBe(false);
    // After 15s -> allowed
    expect(await rpc.updatePresence(payloadB, 116_000)).toBe(true);

    await rpc.stop();
  });
});
