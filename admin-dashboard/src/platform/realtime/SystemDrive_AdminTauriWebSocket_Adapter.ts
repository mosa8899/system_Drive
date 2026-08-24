import TauriWebSocket from '@tauri-apps/plugin-websocket';
import type { SystemDriveRealtimeSocket, SystemDriveRealtimeSocketFactory } from '@system-drive/shared';

/** Adapts the native Tauri socket so the admin handshake carries Authorization. */
export class SystemDriveAdminTauriWebSocketAdapter implements SystemDriveRealtimeSocketFactory {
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
