// Network adapter using @kit.NetworkKit (`http` + `connection`).
//
// `watch` registers `netAvailable`, `netLost` and `netUnavailable` BEFORE `register()`, per
// adapters/README.md. Requires `ohos.permission.INTERNET` and `ohos.permission.GET_NETWORK_INFO`.
import { connection, http } from '@kit.NetworkKit';
import { Answer, Call, Network } from '../ports/Ports';

export class HttpNetwork implements Network {
  private netConn: connection.NetConnection | null = null;

  send(call: Call, done: (answer: Answer) => void): void {
    const req = http.createHttp();
    let method = http.RequestMethod.GET;
    if (call.method === 'POST') {
      method = http.RequestMethod.POST;
    } else if (call.method === 'PUT') {
      method = http.RequestMethod.PUT;
    } else if (call.method === 'DELETE') {
      method = http.RequestMethod.DELETE;
    } else if (call.method === 'HEAD') {
      method = http.RequestMethod.HEAD;
    }
    const timeout = call.deadlineMs > 0 ? call.deadlineMs : 15000;
    const options: http.HttpRequestOptions = {
      method: method,
      header: call.headers,
      extraData: call.body,
      connectTimeout: timeout,
      readTimeout: timeout,
      expectDataType: http.HttpDataType.ARRAY_BUFFER,
    };
    req.request(call.url, options, (err, data) => {
      try {
        req.destroy();
      } catch (_ignored) {
      }
      if (err) {
        done({ kind: 'no_reply', reason: 'offline' });
        return;
      }
      const body = data.result instanceof ArrayBuffer ? data.result : new ArrayBuffer(0);
      let etag: string | undefined = undefined;
      if (data.header !== undefined && typeof data.header === 'object') {
        const headerObj = data.header as Record<string, Object>;
        const raw = headerObj['etag'] ?? headerObj['ETag'];
        if (typeof raw === 'string') {
          etag = raw;
        }
      }
      done({
        kind: 'reply',
        status: data.responseCode,
        body: body,
        etag: etag,
      });
    });
  }

  watch(changed: (online: boolean) => void): void {
    try {
      const conn = connection.createNetConnection();
      this.netConn = conn;
      conn.on('netAvailable', () => changed(true));
      conn.on('netLost', () => changed(false));
      conn.on('netUnavailable', () => changed(false));
      conn.register(() => {});
    } catch (_err) {
      // If connection monitoring is unavailable on a given target, leave network state undisturbed.
    }
  }
}
