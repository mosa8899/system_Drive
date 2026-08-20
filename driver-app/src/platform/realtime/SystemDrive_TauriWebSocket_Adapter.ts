// Uses the native socket plugin to satisfy the backend Authorization-header contract.

import TauriWebSocket from '@tauri-apps/plugin-websocket';
import type {
  SystemDriveRealtimeSocket,
  SystemDriveRealtimeSocketFactory,
} from '@system-drive/shared';

/** Bridges the Tauri native WebSocket plugin into the shared realtime client. */
export class SystemDriveTauriWebSocketAdapter implements SystemDriveRealtimeSocketFactory {
  public async connect(url: string, authorizationHeader: string): Promise<SystemDriveRealtimeSocket> {
    const socket = await TauriWebSocket.connect(url, { headers: { Authorization: authorizationHeader } });
    return {
      send: (message) => socket.send(message),
      disconnect: () => socket.disconnect(),
      addListener: (listener) => socket.addListener((message) => {
        if (message.type === 'Text') listener(message.data);
      }),
    };
  }
}
