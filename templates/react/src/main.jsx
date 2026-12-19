import { useState } from 'react';
import { mount } from '@furzzteam/lumio/react';
import { setTitle } from '@furzzteam/lumio/window';
import './style.css';

function App() {
  const [count, setCount] = useState(0);

  function increment() {
    setCount(count + 1);
    setTitle(`Lumio · ${count + 1}`);
  }

  return (
    <main className="panel">
      <h1>Lumio + React</h1>
      <button onClick={increment}>Clicked {count} times</button>
    </main>
  );
}

mount(<App />);
