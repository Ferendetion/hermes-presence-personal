import { describe, expect, it } from 'vitest';
import { loadConfig, validateConfig } from '../src/config.js';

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

  it('rejects missing DISCORD_CLIENT_ID when not in dry-run', () => {
    const config = loadConfig([], { DISCORD_CLIENT_ID: '' });
    const errors = validateConfig(config);
    expect(errors.length).toBeGreaterThan(0);
  });

  it('rejects non-numeric DISCORD_CLIENT_ID', () => {
    const config = loadConfig([], { DISCORD_CLIENT_ID: 'not-a-snowflake' });
    const errors = validateConfig(config);
    expect(errors).toContain('DISCORD_CLIENT_ID must be a numeric Discord Application ID (17-21 digits).');
  });

  it('allows missing DISCORD_CLIENT_ID in dry-run mode', () => {
    const config = loadConfig(['--dry-run', '--stealth', '--profile', 'coding'], {});
    expect(config.dryRun).toBe(true);
    expect(config.privacy.stealthMode).toBe(true);
    expect(config.includeProfiles).toEqual(['coding']);
    expect(validateConfig(config)).toEqual([]);
  });

  it('accepts valid numeric DISCORD_CLIENT_ID', () => {
    const config = loadConfig([], { DISCORD_CLIENT_ID: '123456789012345678' });
    expect(validateConfig(config)).toEqual([]);
  });
});
