<script setup>
import { ref } from 'vue';
import { setTitle } from '@furzzteam/lumio/window';

const count = ref(0);
function increment() {
  count.value++;
  setTitle(`Lumio · ${count.value}`);
}
</script>

<template>
  <main class="panel">
    <h1>Lumio + Vue</h1>
    <button @click="increment">Clicked {{ count }} times</button>
  </main>
</template>

<style scoped>
h1 { letter-spacing: -0.02em; }
</style>
