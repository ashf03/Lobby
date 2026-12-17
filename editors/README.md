# editors/

One folder per editor adapter. Each adapter depends on `@lobby/client` and stays thin.

| Adapter | Priority |
| --- | --- |
| [`vscode`](./vscode/) | First — prove the product |
| [`neovim`](./neovim/) | Second — prove editor-agnostic |
| [`jetbrains`](./jetbrains/) | Later |
