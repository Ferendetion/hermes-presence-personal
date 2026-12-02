import { Client } from '@xhayper/discord-rpc';
import type { Logger } from '../logger.js';
import type { AppConfig, DiscordPresencePayload } from '../types.js';

export class DiscordRpcManager {
  private readonly config: AppConfig;
  private readonly logger: Logger;
  private client: Client | null = null;
  private connected = false;
  private connecting = false;
  private stopped = false;
  private reconnectTimer: NodeJS.Timeout | null = null;
  private reconnectAttempt = 0;
  private lastSentJson = '';
  private lastSentAtMs = 0;

  constructor(config: AppConfig, logger: Logger) {
    this.config = config;
    this.logger = logger;
  }

  isConnected(): boolean {
    return this.connected;
  }

  async start(): Promise<void> {
    if (this.config.dryRun) {
      this.logger.info('Dry-run mode enabled: Discord RPC connection skipped');
      return;
    }
    await this.connect();
  }

  async connect(): Promise<void> {
    if (this.stopped || this.connected || this.connecting || this.config.dryRun) {
      return;
    }
    this.connecting = true;

    try {
      const client = new Client({
        clientId: this.config.discordClientId,
      });

      client.on('ready', () => {
        this.connected = true;
        this.connecting = false;
        this.reconnectAttempt = 0;
        this.logger.info('Connected to Discord Desktop RPC', {
          user: client.user?.username ?? 'unknown',
        });
      });

      client.on('disconnected', () => {
        if (this.connected) {
          this.logger.warn('Disconnected from Discord Desktop RPC');
        }
        this.connected = false;
        this.connecting = false;
        this.client = null;
        this.scheduleReconnect();
      });

      this.client = client;
      await client.login();
    } catch (err) {
      this.connected = false;
      this.connecting = false;
      this.client = null;
      this.logger.warn('Discord RPC connection failed; will retry', {
        error: err instanceof Error ? err.message : String(err),
      });
      this.scheduleReconnect();
    }
  }

  private scheduleReconnect(): void {
    if (this.stopped || this.reconnectTimer || this.config.dryRun) {
      return;
    }
    const baseMs = 5000;
    const maxMs = 60000;
    const delayMs = Math.min(maxMs, baseMs * Math.pow(2, Math.min(this.reconnectAttempt, 4)));
    this.reconnectAttempt += 1;

    this.logger.debug('Scheduling Discord RPC reconnect', { delayMs, attempt: this.reconnectAttempt });
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      void this.connect();
    }, delayMs);
  }

  async updatePresence(payload: DiscordPresencePayload, nowMs: number = Date.now()): Promise<boolean> {
    const serialized = JSON.stringify(payload);
    const changed = serialized !== this.lastSentJson;
    const elapsedSinceLast = nowMs - this.lastSentAtMs;

    if (!changed && elapsedSinceLast < 60_000) {
      return false;
    }
    if (this.lastSentAtMs > 0 && elapsedSinceLast < this.config.rpcMinUpdateIntervalMs) {
      return false;
    }

    if (this.config.dryRun) {
      this.lastSentJson = serialized;
      this.lastSentAtMs = nowMs;
      this.logger.info('Dry-run presence payload', { ...payload });
      return true;
    }

    if (!this.connected || !this.client?.user) {
      return false;
    }

    try {
      await this.client.user.setActivity({
        details: payload.details,
        state: payload.state,
        startTimestamp: payload.startTimestamp,
        largeImageKey: payload.largeImageKey,
        largeImageText: payload.largeImageText,
        smallImageKey: payload.smallImageKey,
        smallImageText: payload.smallImageText,
        buttons: payload.buttons,
      });
      this.lastSentJson = serialized;
      this.lastSentAtMs = nowMs;
      this.logger.debug('Updated Discord presence', { details: payload.details, state: payload.state });
      return true;
    } catch (err) {
      this.logger.warn('Failed to set Discord activity', {
        error: err instanceof Error ? err.message : String(err),
      });
      return false;
    }
  }

  /** Removes the activity card from the profile (used when presence is paused). */
  async clearPresence(): Promise<void> {
    this.lastSentJson = '';
    this.lastSentAtMs = 0;
    if (this.config.dryRun) return;
    if (!this.connected || !this.client?.user) return;
    try {
      await this.client.user.clearActivity();
      this.logger.debug('Cleared Discord presence');
    } catch (err) {
      this.logger.warn('Failed to clear Discord activity', {
        error: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async stop(): Promise<void> {
    this.stopped = true;
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.client) {
      try {
        await this.client.user?.clearActivity();
      } catch {
        // Ignore clearActivity errors during shutdown
      }
      try {
        await this.client.destroy();
      } catch {
        // Ignore destroy errors during shutdown
      }
      this.client = null;
    }
    this.connected = false;
    this.connecting = false;
  }
}
