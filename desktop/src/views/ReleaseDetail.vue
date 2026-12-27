<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { ReleaseBatchDetail, ReleaseRecord } from "../api/types";
import PageCrumb from "../components/PageCrumb.vue";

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

const STATUS_ICONS: Record<string, string> = {
  running: "↻",
  success: "✓",
  failed: "✕",
  partial: "!",
};

const detail = ref<ReleaseBatchDetail | null>(null);
const error = ref("");
let timer: number | undefined;

const finished = computed(() => detail.value !== null && detail.value.status !== "running");

const visibleSteps = computed(() =>
  detail.value?.artifact_name
    ? STEP_ORDER
    : STEP_ORDER.filter(
        (step) => step !== "uploading" && step !== "verifying" && step !== "installing",
      ),
);

const counts = computed(() => {
  const records = detail.value?.records ?? [];
  return {
    total: records.length,
    success: records.filter((record) => record.status === "success").length,
    failed: records.filter((record) => record.status === "failed").length,
  };
});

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
  const current = visibleSteps.value.indexOf(record.current_step ?? "");
  if (current < 0) return "todo";
  const index = visibleSteps.value.indexOf(step);
  if (index < current) return "done";
  if (index === current) return record.status === "failed" ? "failed" : "current";
  return "todo";
}

function stepMark(record: ReleaseRecord, step: string, index: number): string {
  const state = stepState(record, step);
  if (state === "done") return "✓";
  if (state === "failed") return "✕";
  return String(index + 1);
}

function showFailedNode(record: ReleaseRecord): boolean {
  return record.status === "failed" && !STEP_ORDER.includes(record.current_step ?? "");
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
  <section class="page release-detail">
    <div class="toolbar">
      <PageCrumb />
    </div>

    <p v-if="error" class="error banner" role="alert">{{ error }}</p>
    <div v-if="!detail && !error" class="empty-state">正在加载发布详情…</div>

    <template v-if="detail">
      <div class="wizard-head">
        <button class="back" type="button" aria-label="返回" @click="emit('back')">
          <svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M10 3.5 5.5 8l4.5 4.5" />
          </svg>
        </button>
        <div>
          <h1>{{ detail.software_name }} · {{ detail.version }}</h1>
          <p>
            {{ detail.trigger === "auto" ? "自动发布" : "手动发布" }} · {{ formatTime(detail.created_at) }} ·
            发布 ID <code class="release-id">{{ detail.batch_id }}</code>
          </p>
        </div>
      </div>

      <div class="release-status-hero" :class="`status-${detail.status}`" role="status">
        <span class="release-status-icon" aria-hidden="true">{{ STATUS_ICONS[detail.status] ?? "•" }}</span>
        <div class="release-status-body">
          <b>{{ STATUS_LABELS[detail.status] ?? detail.status }}</b>
          <small>共 {{ counts.total }} 台服务器 · 成功 {{ counts.success }} · 失败 {{ counts.failed }}</small>
        </div>
      </div>

      <div v-for="record in detail.records" :key="record.id" class="form-card release-card">
        <div class="release-card-head">
          <div>
            <h2 class="form-title">{{ record.server_name }}</h2>
            <p class="release-host">{{ record.login_user }}@{{ record.host }}:{{ record.port }} · {{ record.deploy_path }}</p>
          </div>
        </div>

        <ol class="timeline">
          <li
            v-for="(step, index) in visibleSteps"
            :key="step"
            class="timeline-item"
            :class="stepState(record, step)"
          >
            <span class="timeline-dot" aria-hidden="true">{{ stepMark(record, step, index) }}</span>
            <div class="timeline-body">
              <span class="timeline-label">{{ STEP_LABELS[step] }}</span>
              <div v-if="step === 'uploading' && (record.uploaded_bytes > 0 || record.current_step === 'uploading')" class="progress">
                <div class="progress-bar"><span :style="{ width: `${percent(record)}%` }"></span></div>
                <small>
                  {{ percent(record) }}% · {{ formatSize(record.uploaded_bytes) }} / {{ formatSize(record.total_bytes) }}
                  · {{ record.completed_files }} / {{ record.total_files }} 个文件
                </small>
              </div>
            </div>
          </li>
          <li v-if="showFailedNode(record)" class="timeline-item failed">
            <span class="timeline-dot" aria-hidden="true">✕</span>
            <div class="timeline-body">
              <span class="timeline-label">发布失败</span>
            </div>
          </li>
        </ol>

        <p v-if="record.error_message" class="error release-error" role="alert">{{ record.error_message }}</p>
        <pre v-if="record.log_tail" class="script-preview release-log">{{ record.log_tail }}</pre>
        <div class="release-times">
          <span>开始 {{ formatTime(record.started_at) }}</span>
          <span>结束 {{ formatTime(record.finished_at) }}</span>
        </div>
      </div>

      <p v-if="finished" class="hint release-hint">发布已结束，已停止刷新。</p>
    </template>
  </section>
</template>
