<script setup lang="ts">
import { ref } from "vue";
import { api, ApiError } from "../api/client";

const emit = defineEmits<{
  authenticated: [];
  notify: [message: string];
}>();
const username = ref("");
const password = ref("");
const submitting = ref(false);

async function submit() {
  if (!username.value.trim() || !password.value) {
    emit("notify", "请输入账号和密码");
    return;
  }

  submitting.value = true;
  try {
    await api.login(username.value.trim(), password.value);
    password.value = "";
    emit("authenticated");
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      emit("notify", "账号或密码错误");
    } else {
      emit("notify", cause instanceof Error ? cause.message : String(cause));
    }
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <section class="login-card">
    <div class="brand-row">
      <span class="app-icon">M</span>
    </div>
    <h1>欢迎登录Relayer</h1>
    <form class="login-form" @submit.prevent="submit">
      <div class="field">
        <span class="label">账号</span>
        <input v-model="username" class="input" autocomplete="username" placeholder="输入账号" :disabled="submitting" />
      </div>
      <div class="field">
        <span class="label">密码</span>
        <input
          v-model="password"
          class="input"
          type="password"
          autocomplete="current-password"
          placeholder="输入密码"
          :disabled="submitting"
        />
      </div>
      <button class="btn primary login-submit" type="submit" :disabled="submitting">
        {{ submitting ? "登录中…" : "登录" }}
      </button>
    </form>
  </section>
</template>
