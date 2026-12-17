import type * as Y from "yjs";

import type { DocManager } from "./sync.js";
import type { BufferBinding } from "./types.js";

export type BufferHandle = {
  path: string;
  getText: () => string;
  setText: (text: string) => void;
  /** Y.Text for fine-grained editor bindings. */
  ytext: Y.Text;
  dispose: () => void;
};

/**
 * Bind a workspace path to string get/set + change notifications.
 * Editors can also use `ytext` directly with y-protocols / monaco bindings.
 */
export function bindBuffer(
  docs: DocManager,
  path: string,
  binding: BufferBinding,
): BufferHandle {
  const ytext = docs.getText(path);
  const doc = docs.getDoc(path);

  const emit = () => binding.onChange(ytext.toString());
  emit();

  const observer = () => emit();
  ytext.observe(observer);

  // Also refresh on any doc update (catch-up).
  const onDoc = (_update: Uint8Array, origin: unknown) => {
    if (origin === "remote") emit();
  };
  doc.on("update", onDoc);

  return {
    path,
    getText: () => ytext.toString(),
    setText: (text) => docs.setString(path, text),
    ytext,
    dispose: () => {
      ytext.unobserve(observer);
      doc.off("update", onDoc);
    },
  };
}
