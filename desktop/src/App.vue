<script setup lang="ts">
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

const message = ref("桌面端骨架已就绪");
const error = ref("");

async function checkBridge() {
  error.value = "";

  try {
    message.value = await invoke<string>("greet", { name: "Mango Relayer" });
  } catch (cause) {
    error.value = String(cause);
  }
}
</script>

<template>
  <main class="shell">
    <section class="panel">
      <div class="eyebrow">TAURI 2 · VUE · TYPESCRIPT</div>
      <h1>Mango Relayer</h1>
      <p class="description">桌面端项目骨架已启动。</p>
      <div class="status" role="status">{{ message }}</div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <button type="button" @click="checkBridge">检查 Rust 通信</button>
    </section>
    <footer>Desktop application starter</footer>
  </main>
</template>
