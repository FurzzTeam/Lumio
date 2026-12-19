let nextTaskId = 1;

export function makeTask(label, done = false) {
  return { id: nextTaskId++, label, done };
}

export function initial() {
  return [
    makeTask('创建原生窗口', true),
    makeTask('试试用中文输入任务'),
    makeTask('滚动列表并测量内存'),
  ];
}

export function sampleTasks() {
  return Array.from({ length: 1000 }, (_, index) => makeTask(`待办事项 ${index + 1}`, index % 5 === 0));
}
