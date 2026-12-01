import { describe, expect, it } from 'vitest';
import { DEFAULT_DISCORD_CLIENT_ID, loadConfig, validateConfig } from '../src/config.js';

describe('config', () => {
  it('enables privacy-first defaults', () => {
    const config = loadConfig([], {});
    expect(config.privacy.stealthMode).toBe(false);
    expect(config.privacy.hideSessionTitle).toBe(true);
    expect(config.privacy.hideGitBranch).toBe(true);
    expect(config.privacy.hideTokens).toBe(true);
    expect(config.privacy.hideRepo).toBe(true);
    expect(config.excludedProfiles).toEqual(['routing-agent', 'hermes-admin']);
  });

  it('falls back to the shared default client id when none is configured', () => {
    const config = loadConfig([], {});
    expect(config.discordClientId).toBe(DEFAULT_DISCORD_CLIENT_ID);
    expect(validateConfig(config)).toEqual([]);
  });

  it('lets users override the shared default with their own app id', () => {
    const config = loadConfig([], { DISCORD_CLIENT_ID: '123456789012345678' });
    expect(config.discordClientId).toBe('123456789012345678');
    expect(validateConfig(config)).toEqual([]);
  });

  it('rejects a non-numeric DISCORD_CLIENT_ID', () => {
    const config = loadConfig([], { DISCORD_CLIENT_ID: 'not-a-snowflake' });
    const errors = validateConfig(config);
    expect(errors).toContain('DISCORD_CLIENT_ID must be a numeric Discord Application ID (17-21 digits).');
  });

  it('allows dry-run mode without any client id', () => {
    const config = loadConfig(['--dry-run', '--stealth', '--profile', 'coding'], {});
    expect(config.dryRun).toBe(true);
    expect(config.privacy.stealthMode).toBe(true);
    expect(config.includeProfiles).toEqual(['coding']);
    expect(validateConfig(config)).toEqual([]);
  });
});
