<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { api, ApiError } from "../api/client";
import type {
  ReleaseBatchStatus,
  ReleaseBatchSummary,
  Software,
  SoftwareVersion,
} from "../api/types";

const props = defineProps<{
  softwares: Software[];
  initialSoftwareId: number | null;
  initialVersionId: number | null;
}>();

const emit = defineEmits<{
  back: [];
  open: [batchId: string];
}>();

const STATUS_LABELS: Record<ReleaseBatchStatus, string> = {
  running: "进行中",
  success: "成功",
  failed: "失败",
  partial: "部分成功",
};

const softwareId = ref<number | null>(props.initialSoftwareId);
const versionId = ref<number | null>(props.initialVersionId);
const status = ref<ReleaseBatchStatus | "">("");
const versions = ref<SoftwareVersion[]>([]);
const batches = ref<ReleaseBatchSummary[]>([]);
const loading = ref(false);
const error = ref("");

async function loadVersions() {
  if (softwareId.value === null) {
    versions.value = [];
    versionId.value = null;
    return;
  }
  try {
    versions.value = await api.listVersions(softwareId.value);
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) return;
    versions.value = [];
  }
}

async function load() {
  loading.value = true;
  error.value = "";
  try {
    batches.value = await api.listReleases({
      software_id: softwareId.value,
      version_id: versionId.value,
      status: status.value || null,
    });
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) return;
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    loading.value = false;
  }
}

function formatTime(value: string): string {
  const date = new Date(value.includes("T") ? value : value.replace(" ", "T"));
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", { hour12: false });
}

watch(softwareId, async () => {
  versionId.value = null;
  await loadVersions();
  await load();
});

watch([versionId, status], () => {
  void load();
});

onMounted(async () => {
  await loadVersions();
  await load();
});
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">发布 / 发布记录</div>
      <div class="actions">
        <button class="btn" type="button" @click="emit('back')">返回</button>
        <button class="btn" type="button" :disabled="loading" @click="load">刷新</button>
      </div>
    </div>

    <div class="title-row">
      <h1>发布记录</h1>
      <span class="badge ok">{{ batches.length }} 次发布</span>
    </div>

    <div class="version-filterbar">
      <div class="version-filter">
        <span>软件</span>
        <select v-model="softwareId" class="software-filter">
          <option :value="null">全部软件</option>
          <option v-for="software in softwares" :key="software.id" :value="software.id">
            {{ software.name }}
          </option>
        </select>
      </div>
      <div class="version-filter">
        <span>版本</span>
        <select v-model="versionId" class="software-filter" :disabled="softwareId === null">
          <option :value="null">全部版本</option>
          <option v-for="version in versions" :key="version.id" :value="version.id">
            {{ version.version }}
          </option>
        </select>
      </div>
      <div class="version-filter">
        <span>状态</span>
        <select v-model="status" class="software-filter">
          <option value="">全部状态</option>
          <option v-for="(label, value) in STATUS_LABELS" :key="value" :value="value">
            {{ label }}
          </option>
        </select>
      </div>
    </div>

    <p v-if="error" class="error banner" role="alert">{{ error }}</p>
    <div v-if="loading" class="empty-state">正在加载发布记录…</div>
    <div v-else-if="batches.length === 0" class="empty-state">
      <b>暂无发布记录</b>
      <p>在版本列表中点击“发布”即可开始发布。</p>
    </div>
    <div v-else class="version-list">
      <article v-for="batch in batches" :key="batch.batch_id" class="version-row">
        <div class="version-name">
          <div class="version-title">
            <b>{{ batch.software_name }}</b>
            <span class="badge">{{ batch.version }}</span>
          </div>
          <small>{{ batch.trigger === "auto" ? "自动发布" : "手动发布" }}</small>
        </div>
        <div class="version-notes">
          {{ batch.server_names.join("、") }}：成功 {{ batch.success_count }} / 失败 {{ batch.failed_count }} / 共 {{ batch.server_count }}
        </div>
        <div class="version-artifact">
          <span class="badge">{{ STATUS_LABELS[batch.status] }}</span>
        </div>
        <div class="version-time">{{ formatTime(batch.created_at) }}</div>
        <div class="version-actions">
          <button class="btn" type="button" @click="emit('open', batch.batch_id)">详情</button>
        </div>
      </article>
    </div>
  </section>
</template>
