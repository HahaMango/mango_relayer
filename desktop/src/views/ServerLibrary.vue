<script setup lang="ts">
import { computed, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Server } from "../api/types";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import PageCrumb from "../components/PageCrumb.vue";

defineProps<{
  servers: Server[];
  loading: boolean;
  error: string;
}>();

const emit = defineEmits<{
  refresh: [];
  create: [];
  edit: [server: Server];
  deleted: [];
}>();

const deletingId = ref<number | null>(null);
const deletingTarget = ref<Server | null>(null);
const actionError = ref("");

const deleteMessage = computed(() =>
  deletingTarget.value
    ? `确认删除服务器「${deletingTarget.value.name}」？删除后凭据将一并清除。`
    : "",
);

function authLabel(authType: Server["auth_type"]): string {
  return authType === "key" ? "密钥认证" : "密码认证";
}

function credentialLabel(server: Server): string {
  return server.has_credential ? "已配置凭据" : "未配置凭据";
}

function formatTime(value: string): string {
  const normalized = value.includes("T") ? value : value.replace(" ", "T");
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", { hour12: false });
}

function remove(server: Server) {
  deletingTarget.value = server;
}

async function confirmRemove() {
  const server = deletingTarget.value;
  if (!server) return;
  deletingTarget.value = null;
  actionError.value = "";
  deletingId.value = server.id;
  try {
    await api.deleteServer(server.id);
    emit("deleted");
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    actionError.value =
      cause instanceof ApiError && cause.status === 409
        ? "仍被软件引用，请先解除关联"
        : cause instanceof Error
          ? cause.message
          : String(cause);
  } finally {
    deletingId.value = null;
  }
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <PageCrumb />
      <div class="actions">
        <button class="btn" type="button" :disabled="loading" @click="emit('refresh')">刷新</button>
        <button class="btn primary" type="button" @click="emit('create')">＋ 新建服务器</button>
      </div>
    </div>

    <div class="title-row">
      <div>
        <h1>服务器</h1>
      </div>
      <span class="badge ok">云端 API</span>
    </div>

    <p v-if="error || actionError" class="error banner" role="alert">{{ actionError || error }}</p>

    <div v-if="loading" class="empty-state">正在加载服务器…</div>
    <div v-else-if="servers.length === 0" class="empty-state">
      暂无服务器，点击「新建服务器」添加第一台。
    </div>
    <div v-else class="server-list">
      <article
        v-for="server in servers"
        :key="server.id"
        class="server-row"
        role="button"
        tabindex="0"
        @click="emit('edit', server)"
        @keydown.enter.prevent="emit('edit', server)"
        @keydown.space.prevent="emit('edit', server)"
      >
        <span class="software-icon">
          <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
            <rect x="2" y="2.5" width="12" height="4.5" rx="1" />
            <rect x="2" y="9" width="12" height="4.5" rx="1" />
            <path d="M4.5 4.75h.01M4.5 11.25h.01" />
          </svg>
        </span>
        <button class="server-info" type="button" @click.stop="emit('edit', server)">
          <b>{{ server.name }}</b>
          <small>{{ server.login_user }}@{{ server.host }}:{{ server.port }}</small>
        </button>
        <span class="server-side">
          <span class="server-meta">
            <span class="badge" :class="server.has_credential ? 'ok' : ''">{{ credentialLabel(server) }}</span>
            <span>认证方式 <b>{{ authLabel(server.auth_type) }}</b></span>
            <span>环境 <b>{{ server.environment }}</b></span>
          </span>
          <span class="time-row">
            <span>创建于 <b>{{ formatTime(server.created_at) }}</b></span>
            <span>更新于 <b>{{ formatTime(server.updated_at) }}</b></span>
          </span>
        </span>
        <span class="server-actions">
          <button
            class="btn card-edit danger"
            type="button"
            :disabled="deletingId === server.id"
            @click.stop="remove(server)"
          >
            删除
          </button>
        </span>
      </article>
    </div>

    <div class="footnote">
      <span>已加载 {{ servers.length }} 台服务器</span>
      <span>凭据仅保存在云端，界面不回显</span>
    </div>

    <ConfirmDialog
      v-if="deletingTarget"
      title="删除服务器"
      :message="deleteMessage"
      confirm-text="删除"
      danger
      @confirm="confirmRemove"
      @cancel="deletingTarget = null"
    />
  </section>
</template>
