import React, { useState } from 'react';
import { mount } from '@furzzteam/lumio/react';
import { initial, makeTask, sampleTasks } from './tasks.js';

function App() {
  const [title, setTitle] = useState('');
  const [tasks, setTasks] = useState(initial);

  function add() {
    const label = title.trim();
    if (!label) return;
    setTasks(tasks => [...tasks, makeTask(label)]);
    setTitle('');
  }

  function toggle(id) {
    setTasks(tasks => tasks.map(task => task.id === id ? { ...task, done: !task.done } : task));
  }

  return <main className="panel">
    <h1>待办清单</h1>
    <div className="toolbar">
      <input id="new-task" aria-label="待办内容" placeholder="输入一条待办" value={title}
        onInput={event => setTitle(event.target.value)}
        onKeyDown={event => { if (event.key === 'Enter' && !event.isComposing) add(); }} />
      <button id="add-task" className="primary" onClick={add}>添加</button>
    </div>
    <div className="summary">
      <span>{tasks.filter(task => task.done).length} / {tasks.length} 已完成</span>
      <button id="load-sample" onClick={() => setTasks(sampleTasks())}>加载 1,000 条</button>
    </div>
    <ul className="tasks" id="tasks">
      {tasks.map(task => <li className="task" key={task.id}>
        <button className={task.done ? 'label done' : 'label'} aria-pressed={task.done}
          onClick={() => toggle(task.id)}>{task.label}</button>
        <button className="remove" aria-label={`删除 ${task.label}`}
          onClick={() => setTasks(tasks => tasks.filter(row => row.id !== task.id))}>删除</button>
      </li>)}
    </ul>
  </main>;
}

mount(<App />);
