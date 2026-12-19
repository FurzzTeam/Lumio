/** Queue a window title change in the native desktop host. */
export function setTitle(title) {
  globalThis.__lumioWindowCommand('set_title', String(title));
}

/** Queue a text write to the system clipboard. */
export function copyText(text) {
  globalThis.__lumioWindowCommand('copy_text', String(text));
}
