<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { ReleaseBatchDetail, ReleaseRecord } from "../api/types";

const props = defineProps<{
  batchId: string;
}>();

const emit = defineEmits<{
  back: [];
}>();

const POLL_INTERVAL_MS = 1000;

const STEP_ORDER = [
  "connecting",
  "preparing",
  "uploading",
  "verifying",
  "installing",
  "running_script",
  "success",
];

const STEP_LABELS: Record<string, string> = {
  pending: "待执行",
  connecting: "连接",
  preparing: "准备目录",
  uploading: "上传",
  verifying: "校验",
  installing: "安装",
  running_script: "执行脚本",
  success: "完成",
  failed: "失败",
};

const STATUS_LABELS: Record<string, string> = {
  running: "进行中",
  success: "成功",
  failed: "失败",
  partial: "部分成功",
};

const detail = ref<ReleaseBatchDetail | null>(null);
const error = ref("");
let timer: number | undefined;

const finished = computed(() => detail.value !== null && detail.value.status !== "running");

function stopPolling() {
  window.clearInterval(timer);
  timer = undefined;
}

async function load() {
  try {
    detail.value = await api.getRelease(props.batchId);
    error.value = "";
    if (finished.value) {
      stopPolling();
    }
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      stopPolling();
      return;
    }
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}

function stepState(record: ReleaseRecord, step: string): "done" | "current" | "todo" | "failed" {
  if (record.status === "success") return "done";
  if (record.status === "failed" && record.current_step === "failed") {
    return "todo";
  }
  const current = STEP_ORDER.indexOf(record.current_step ?? "");
  const index = STEP_ORDER.indexOf(step);
  if (current < 0) return "todo";
  if (index < current) return "done";
  if (index === current) return record.status === "failed" ? "failed" : "current";
  return "todo";
}

function percent(record: ReleaseRecord): number {
  if (record.total_bytes <= 0) return 0;
  return Math.min(100, Math.round((record.uploaded_bytes / record.total_bytes) * 100));
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : value >= 10 ? 1 : 2)} ${units[unitIndex]}`;
}

function formatTime(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value.includes("T") ? value : value.replace(" ", "T"));
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", { hour12: false });
}

onMounted(() => {
  void load();
  timer = window.setInterval(() => {
    void load();
  }, POLL_INTERVAL_MS);
});

onBeforeUnmount(() => {
  stopPolling();
});
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">发布 / 发布详情</div>
      <div class="actions">
        <button class="btn" type="button" @click="emit('back')">返回发布记录</button>
      </div>
    </div>

    <p v-if="error" class="error banner" role="alert">{{ error }}</p>
    <div v-if="!detail && !error" class="empty-state">正在加载发布详情…</div>

    <template v-if="detail">
      <div class="title-row">
        <div>
          <h1>{{ detail.software_name }} · {{ detail.version }}</h1>
          <p>
            {{ detail.trigger === "auto" ? "自动发布" : "手动发布" }} · {{ formatTime(detail.created_at) }}
          </p>
        </div>
        <span class="badge" :class="detail.status === 'success' ? 'ok' : detail.status === 'failed' ? 'danger' : ''">
          {{ STATUS_LABELS[detail.status] ?? detail.status }}
        </span>
      </div>

      <div v-for="record in detail.records" :key="record.id" class="form-card">
        <div class="title-row">
          <h2 class="form-title">{{ record.server_name }}（{{ record.host }}:{{ record.port }}）</h2>
          <span class="badge">{{ STEP_LABELS[record.status] ?? record.status }}</span>
        </div>

        <ol class="steps">
          <li
            v-for="step in STEP_ORDER"
            :key="step"
            :class="stepState(record, step)"
          >
            {{ STEP_LABELS[step] }}
          </li>
        </ol>

        <div v-if="record.uploaded_bytes > 0 || record.current_step === 'uploading'" class="progress">
          <div class="progress-bar"><span :style="{ width: `${percent(record)}%` }"></span></div>
          <small>
            {{ percent(record) }}% · {{ formatSize(record.uploaded_bytes) }} / {{ formatSize(record.total_bytes) }}
            · {{ record.completed_files }} / {{ record.total_files }} 个文件
          </small>
        </div>

        <p v-if="record.error_message" class="error" role="alert">{{ record.error_message }}</p>
        <pre v-if="record.log_tail" class="script-preview">{{ record.log_tail }}</pre>
        <small>开始 {{ formatTime(record.started_at) }} · 结束 {{ formatTime(record.finished_at) }}</small>
      </div>

      <p v-if="finished" class="hint">发布已结束，已停止刷新。</p>
    </template>
  </section>
</template>
