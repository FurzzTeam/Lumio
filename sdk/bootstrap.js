(() => {
  let nextId = 1;
  const timers = new Map();
  globalThis.setTimeout = (callback, delay = 0, ...args) => {
    const id = nextId++;
    const ms = Math.min(2147483647, Math.max(0, Number(delay) || 0));
    timers.set(id, { callback, args, due: Date.now() + ms });
    return id;
  };
  globalThis.clearTimeout = (id) => timers.delete(id);
  globalThis.__lumioRunTimers = () => {
    const now = Date.now();
    for (const [id, timer] of [...timers]) {
      if (timer.due <= now && timers.delete(id)) timer.callback(...timer.args);
    }
  };
  globalThis.__lumioNextTimer = () => {
    let due = Infinity;
    for (const timer of timers.values()) due = Math.min(due, timer.due);
    return due === Infinity ? -1 : Math.max(0, due - Date.now());
  };
  let windowCommands = [];
  globalThis.__lumioWindowCommand = (command, value) => windowCommands.push({ command, value });
  globalThis.__lumioTakeWindowCommands = () => {
    const commands = windowCommands;
    windowCommands = [];
    return JSON.stringify(commands);
  };
  globalThis.queueMicrotask = (callback) => Promise.resolve().then(callback);
  globalThis.console = { log: __lumioLog, warn: __lumioLog, error: __lumioLog };
})();
