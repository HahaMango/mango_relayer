<script setup lang="ts">
import { ref } from "vue";
import { api, ApiError } from "../api/client";

defineProps<{
  notice?: string;
}>();

const emit = defineEmits<{
  authenticated: [];
}>();

const username = ref("");
const password = ref("");
const submitting = ref(false);
const error = ref("");

async function submit() {
  error.value = "";

  if (!username.value.trim() || !password.value) {
    error.value = "请输入账号和密码";
    return;
  }

  submitting.value = true;
  try {
    await api.login(username.value.trim(), password.value);
    password.value = "";
    emit("authenticated");
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      error.value = "账号或密码错误";
    } else {
      error.value = cause instanceof Error ? cause.message : String(cause);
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
      <span class="brand-name">Mango Relayer</span>
    </div>
    <h1>登录云端工作区</h1>
    <p class="muted">使用单账号凭据登录，访问令牌有效期为 2 小时。</p>
    <p v-if="notice" class="notice" role="status">{{ notice }}</p>
    <form class="login-form" @submit.prevent="submit">
      <label class="field">
        <span>账号</span>
        <input v-model="username" class="input" autocomplete="username" placeholder="输入账号" :disabled="submitting" />
      </label>
      <label class="field">
        <span>密码</span>
        <input
          v-model="password"
          class="input"
          type="password"
          autocomplete="current-password"
          placeholder="输入密码"
          :disabled="submitting"
        />
      </label>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <button class="btn primary login-submit" type="submit" :disabled="submitting">
        {{ submitting ? "登录中…" : "登录" }}
      </button>
    </form>
  </section>
</template>
