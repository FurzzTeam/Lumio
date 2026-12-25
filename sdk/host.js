// Detached nodes exist only in JavaScript until a renderer inserts them.
let nextId = 1;
let mutations = [];
function makeNode(tag, text) {
  return { id: nextId++, tag, text, children: [], parent: null, props: new Map(), handlers: new Map() };
}

export const root = makeNode(null, '');
root.id = 0;

const connected = new Map([[0, root]]);

export function element(tag) { return makeNode(tag, ''); }
export function text(value) { return makeNode(null, String(value)); }
export function comment(value) { return makeNode('#comment', value); }

function mount(node, parent, before) {
  if (!connected.has(node.id)) {
    connected.set(node.id, node);
    mutations.push({ op: 'create', id: node.id, tag: node.tag, text: node.text });
    for (const [name, value] of node.props) mutations.push({ op: 'attr', id: node.id, name, value });
  }
  mutations.push({ op: 'insert', id: node.id, parent: parent.id, before: before?.id });
  for (const child of node.children) {
    if (!connected.has(child.id)) mount(child, node, null);
  }
}

function unlink(node) {
  if (!node.parent) return;
  const siblings = node.parent.children;
  siblings.splice(siblings.indexOf(node), 1);
  node.parent = null;
}

function disconnect(node) {
  connected.delete(node.id);
  for (const child of node.children) disconnect(child);
}

export function insert(node, parent, before = null) {
  if (node === before) return;
  unlink(node);
  const index = before ? parent.children.indexOf(before) : parent.children.length;
  if (index < 0) throw new Error('Invalid insertion anchor');
  parent.children.splice(index, 0, node);
  node.parent = parent;
  if (connected.has(parent.id)) {
    mount(node, parent, before);
  } else if (connected.has(node.id)) {
    disconnect(node);
    mutations.push({ op: 'remove', id: node.id });
  }
}

export function remove(node) {
  unlink(node);
  if (connected.has(node.id)) {
    disconnect(node);
    mutations.push({ op: 'remove', id: node.id });
  }
}

export function clear(node) {
  for (const child of [...node.children]) remove(child);
}

export function setText(node, value) {
  node.text = String(value);
  if (connected.has(node.id)) mutations.push({ op: 'text', id: node.id, text: node.text });
}

export function setElementText(node, value) {
  clear(node);
  if (value !== '') insert(text(value), node);
}

export function patchProp(node, key, value) {
  if (/^on[A-Z]/.test(key)) {
    const name = key === 'onDoubleClick' ? 'dblclick' : key.slice(2).toLowerCase();
    if (value == null) node.handlers.delete(name);
    else node.handlers.set(name, value);
    return;
  }

  const name = ({ className: 'class', htmlFor: 'for' })[key] ?? key;
  if (key === 'style' && value && typeof value === 'object') {
    value = Object.entries(value)
      .map(([key, val]) => key.replace(/[A-Z]/g, match => '-' + match.toLowerCase()) + ':' + val)
      .join(';');
  }
  const attr = value == null || (value === false && !/^(aria|data)-/.test(name))
    ? null : value === true && !/^(aria|data)-/.test(name) ? '' : String(value);
  if (attr === null) node.props.delete(name);
  else node.props.set(name, attr);
  if (connected.has(node.id)) mutations.push({ op: 'attr', id: node.id, name, value: attr });
}

export function nextSibling(node) {
  const siblings = node.parent?.children;
  return siblings?.[siblings.indexOf(node) + 1] ?? null;
}

globalThis.__lumioMutations = () => {
  if (!mutations.length) return '';
  const batch = mutations;
  mutations = [];
  return JSON.stringify(batch);
};

export let currentEvent = null;
globalThis.__lumioDispatch = (payload) => {
  const { name, ids, value, key, composing, cancelable } = JSON.parse(payload);
  if (ids.length === 0) return false;
  const target = { value };
  let stopped = false;
  let prevented = false;
  const event = {
    type: name, target, currentTarget: target, key, isComposing: composing,
    preventDefault() { if (cancelable) prevented = true; },
    stopPropagation() { stopped = true; },
  };
  const previous = currentEvent;
  currentEvent = name;
  try {
    for (const id of ids) {
      const handler = connected.get(id)?.handlers.get(name);
      for (const callback of Array.isArray(handler) ? handler : [handler]) callback?.(event);
      if (stopped) break;
    }
    return prevented;
  } finally {
    currentEvent = previous;
  }
};
