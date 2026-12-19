import { createRenderer } from '@vue/runtime-core';
import * as host from './host.js';

const renderer = createRenderer({
  createElement: host.element,
  createText: host.text,
  createComment: host.comment,
  insert: host.insert,
  remove: host.remove,
  setText: host.setText,
  setScopeId: (node, id) => host.patchProp(node, id, ''),
  setElementText: host.setElementText,
  parentNode: node => node.parent,
  nextSibling: host.nextSibling,
  patchProp: (node, key, _old, value) => host.patchProp(node, key, value),
});

export function mount(App, props) {
  return renderer.createApp(App, props).mount(host.root);
}
