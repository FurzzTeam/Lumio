<script setup>
import { ref, computed } from '@vue/runtime-core';
import { initial, makeTask, sampleTasks } from './tasks.js';

const title = ref('');
const tasks = ref(initial());
const complete = computed(() => tasks.value.filter(task => task.done).length);

function add() {
  const label = title.value.trim();
  if (!label) return;
  tasks.value.push(makeTask(label));
  title.value = '';
}

function onKeyDown(event) {
  if (event.key === 'Enter' && !event.isComposing) add();
}

function remove(id) {
  tasks.value = tasks.value.filter(task => task.id !== id);
}
</script>

<template>
  <main class="panel">
    <h1>待办清单</h1>
    <div class="toolbar">
      <input id="new-task" aria-label="待办内容" placeholder="输入一条待办" :value="title"
        @input="title = $event.target.value" @keydown="onKeyDown" />
      <button id="add-task" class="primary" @click="add">添加</button>
    </div>
    <div class="summary">
      <span>{{ complete }} / {{ tasks.length }} 已完成</span>
      <button id="load-sample" @click="tasks = sampleTasks()">加载 1,000 条</button>
    </div>
    <ul class="tasks" id="tasks">
      <li v-for="task in tasks" :key="task.id" class="task">
        <button :class="task.done ? 'label done' : 'label'" :aria-pressed="task.done"
          @click="task.done = !task.done">{{ task.label }}</button>
        <button class="remove" :aria-label="'删除 ' + task.label" @click="remove(task.id)">删除</button>
      </li>
    </ul>
  </main>
</template>
