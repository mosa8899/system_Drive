// Authenticated WebSocket lifecycle over an injected Tauri-native adapter.

import type { WsEventEnvelopeDTO } from '../contracts';

export interface SystemDriveRealtimeSocket {
  send(message: string): Promise<void>;
  disconnect(): Promise<void>;
  addListener(listener: (message: string) => void): () => void;
}

export interface SystemDriveRealtimeSocketFactory {
  connect(url: string, authorizationHeader: string): Promise<SystemDriveRealtimeSocket>;
}

export type SystemDriveRealtimeConnectionState = 'disconnected' | 'connecting' | 'connected';
type SystemDriveRealtimeListener = (event: WsEventEnvelopeDTO) => void;

/** Maintains one authenticated realtime connection and exposes parsed event subscriptions. */
export class SystemDriveRealtimeConnectionManager {
  private socket?: SystemDriveRealtimeSocket;
  private unsubscribeSocket?: () => void;
  private readonly listeners = new Set<SystemDriveRealtimeListener>();
  private state: SystemDriveRealtimeConnectionState = 'disconnected';

  public constructor(
    private readonly socketFactory: SystemDriveRealtimeSocketFactory,
    private readonly websocketUrl: string,
  ) {}

  public connectionState(): SystemDriveRealtimeConnectionState {
    return this.state;
  }

  public subscribe(listener: SystemDriveRealtimeListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  public async connect(accessToken: string): Promise<void> {
    await this.disconnect();
    this.state = 'connecting';
    const url = `${this.websocketUrl.replace(/\/$/, '')}/api/v1/ws?protocol_version=1`;
    const socket = await this.socketFactory.connect(url, `Bearer ${accessToken}`);
    this.socket = socket;
    this.unsubscribeSocket = socket.addListener((message) => this.publishParsedEvent(message));
    this.state = 'connected';
  }

  public async send(event: WsEventEnvelopeDTO): Promise<void> {
    if (!this.socket || this.state !== 'connected') throw new Error('realtime socket is disconnected');
    await this.socket.send(JSON.stringify(event));
  }

  public async disconnect(): Promise<void> {
    this.unsubscribeSocket?.();
    this.unsubscribeSocket = undefined;
    const socket = this.socket;
    this.socket = undefined;
    this.state = 'disconnected';
    if (socket) await socket.disconnect();
  }

  private publishParsedEvent(message: string): void {
    try {
      const event = JSON.parse(message) as WsEventEnvelopeDTO;
      if (!event.type || !event.event_id || !event.sent_at) return;
      this.listeners.forEach((listener) => listener(event));
    } catch {
      // Invalid events never cross into application state.
    }
  }
}
