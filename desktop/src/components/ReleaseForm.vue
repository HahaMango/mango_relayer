<script setup lang="ts">
import { computed, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Server, Software, SoftwareVersion } from "../api/types";

const props = defineProps<{
  software: Software;
  version: SoftwareVersion;
  servers: Server[];
}>();

const emit = defineEmits<{
  cancel: [];
  submitted: [batchId: string];
}>();

const candidates = computed(() =>
  props.servers.filter((server) => props.software.server_ids.includes(server.id)),
);
const selected = ref<number[]>(candidates.value.map((server) => server.id));
const submitting = ref(false);
const error = ref("");

function toggle(id: number) {
  selected.value = selected.value.includes(id)
    ? selected.value.filter((item) => item !== id)
    : [...selected.value, id];
}

async function submit() {
  error.value = "";
  if (selected.value.length === 0) {
    error.value = "请至少选择一台服务器";
    return;
  }
  submitting.value = true;
  try {
    const detail = await api.createRelease(props.software.id, props.version.id, selected.value);
    emit("submitted", detail.batch_id);
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">发布 / {{ software.name }} / {{ version.version }}</div>
    </div>

    <div class="wizard-head">
      <button class="back" type="button" :disabled="submitting" aria-label="返回" @click="emit('cancel')">
        <svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M10 3.5 5.5 8l4.5 4.5" />
        </svg>
      </button>
      <div>
        <h1>发布 {{ software.name }} {{ version.version }}</h1>
      </div>
    </div>

    <div class="form-card">
      <h2 class="form-title">版本信息</h2>
      <div class="form-grid">
        <div class="field">
          <span class="label">产物</span>
          <span>{{ version.artifact_name || "无（仅执行脚本）" }}</span>
        </div>
        <div class="field">
          <span class="label">部署路径</span>
          <span>{{ software.deploy_path || "未配置" }}</span>
        </div>
      </div>

      <div class="field">
        <span class="label">目标服务器</span>
        <p v-if="candidates.length === 0" class="hint">该软件暂未关联服务器，请先在软件中关联服务器。</p>
        <div v-else class="targets-grid server-picks">
          <button
            v-for="server in candidates"
            :key="server.id"
            type="button"
            class="host"
            :class="{ on: selected.includes(server.id) }"
            :disabled="submitting"
            @click="toggle(server.id)"
          >
            <span class="check">{{ selected.includes(server.id) ? "✓" : "" }}</span>
            <span class="hostmeta">
              <b>{{ server.name }}</b>
              <small>{{ server.login_user }}@{{ server.host }}:{{ server.port }}</small>
            </span>
            <i class="env">{{ server.environment }}</i>
          </button>
        </div>
      </div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>

    <div class="form-footer">
      <span class="autosave">发布在云端执行，可在发布详情中查看进度</span>
      <button
        class="btn primary submit-btn"
        type="button"
        :disabled="submitting || candidates.length === 0"
        @click="submit"
      >
        {{ submitting ? "提交中…" : "开始发布" }}
      </button>
    </div>
  </section>
</template>
