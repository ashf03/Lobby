# editors/

One folder per editor adapter. Each adapter depends on `@lobby/client` and stays thin.

| Adapter | Priority |
| --- | --- |
| [`vscode`](./vscode/) | First — prove the product |
| [`neovim`](./neovim/) | Second — Lua UI + TS bridge (prove cross-editor) |
| [`jetbrains`](./jetbrains/) | Later |
