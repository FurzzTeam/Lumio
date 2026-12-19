import Reconciler from 'react-reconciler';
import { DefaultEventPriority, DiscreteEventPriority, NoEventPriority } from 'react-reconciler/constants';
import * as host from './host.js';

function applyProps(node, oldProps, newProps) {
  for (const key of new Set([...Object.keys(oldProps), ...Object.keys(newProps)])) {
    if (key !== 'children' && oldProps[key] !== newProps[key]) {
      host.patchProp(node, key, newProps[key]);
    }
  }
}

let priority = NoEventPriority;
const renderer = Reconciler({
  supportsMutation: true,
  isPrimaryRenderer: true,
  getRootHostContext: () => ({}),
  getChildHostContext: context => context,
  createInstance(tag, props) {
    const node = host.element(tag);
    applyProps(node, {}, props);
    return node;
  },
  createTextInstance: host.text,
  appendInitialChild: (parent, child) => host.insert(child, parent),
  appendChild: (parent, child) => host.insert(child, parent),
  appendChildToContainer: (parent, child) => host.insert(child, parent),
  insertBefore: (parent, child, before) => host.insert(child, parent, before),
  insertInContainerBefore: (parent, child, before) => host.insert(child, parent, before),
  removeChild: (_parent, child) => host.remove(child),
  removeChildFromContainer: (_parent, child) => host.remove(child),
  clearContainer: host.clear,
  commitUpdate: (node, _type, oldProps, newProps) => applyProps(node, oldProps, newProps),
  commitTextUpdate: (node, _oldText, value) => host.setText(node, value),
  finalizeInitialChildren: () => false,
  shouldSetTextContent: () => false,
  getPublicInstance: node => node,
  prepareForCommit: () => null,
  resetAfterCommit() {},
  detachDeletedInstance() {},
  maySuspendCommit: () => false,
  supportsMicrotasks: true,
  scheduleMicrotask: queueMicrotask,
  scheduleTimeout: setTimeout,
  cancelTimeout: clearTimeout,
  noTimeout: -1,
  setCurrentUpdatePriority: value => { priority = value; },
  getCurrentUpdatePriority: () => priority,
  resolveUpdatePriority: () => priority || (host.currentEvent ? DiscreteEventPriority : DefaultEventPriority),
});

const reportError = error => console.error(error.stack ?? String(error));
const container = renderer.createContainer(host.root, 1, null, false, null, '', reportError, reportError, reportError, null);

export function mount(element) {
  renderer.updateContainerSync(element, container, null, null);
  renderer.flushSyncWork();
}
