# @lobby/client

TypeScript session SDK: WebSocket protocol, Yjs docs, presence, terminals.

```ts
import { LobbyClient } from "@lobby/client";

const client = await LobbyClient.connect({
  url: "ws://127.0.0.1:7420/v0/ws",
  displayName: "Ash",
});

await client.createSession({ hostRootPath: "/path/to/project" });
// or: await client.joinSession({ joinCode: "AB12CD" });

const buf = client.bindBuffer("src/main.ts", {
  onChange: (text) => console.log(text),
});
buf.setText("console.log('hi')\n");

client.updatePresence({ activePath: "src/main.ts" });

const term = client.openTerminal({ cols: 80, rows: 24 });
term.onData((u8) => process.stdout.write(u8));
term.write("ls\n");
```

## Test

Needs a Rust `lobby-server` binary (builds on first run if missing):

```bash
bun install
bun run --filter @lobby/client test
```
