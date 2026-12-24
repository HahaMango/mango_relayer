<script setup lang="ts">
import { computed, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Software, SoftwareVersion } from "../api/types";
import ConfirmDialog from "./ConfirmDialog.vue";

const props = defineProps<{
  softwares: Software[];
  softwareFilterId: number | null;
  contextSoftwareId: number | null;
  versions: SoftwareVersion[];
  loading: boolean;
  error: string;
}>();

const emit = defineEmits<{
  back: [];
  refresh: [];
  create: [softwareId: number | null];
  deleted: [];
  filterChange: [softwareId: number | null];
  release: [version: SoftwareVersion];
  releases: [version: SoftwareVersion];
}>();

const deletingId = ref<number | null>(null);
const deletingTarget = ref<SoftwareVersion | null>(null);
const downloadingId = ref<number | null>(null);
const actionError = ref("");
const scriptViewing = ref<SoftwareVersion | null>(null);

const deleteMessage = computed(() => {
  const version = deletingTarget.value;
  if (!version) return "";
  return `确认删除「${softwareName(version.software_id)}」的版本「${version.version}」？其构建产物将一并删除，且不可恢复。`;
});

const ARTIFACT_TYPE_LABELS: Record<string, string> = {
  binary: "二进制",
  archive: "压缩包",
  other: "其他",
};

function artifactTypeLabel(version: SoftwareVersion): string {
  const label = ARTIFACT_TYPE_LABELS[version.artifact_type] ?? "其他";
  const ext = version.artifact_ext ? `.${version.artifact_ext}` : "无扩展名";
  return `${label} · ${ext}`;
}

const activeSoftware = computed(
  () => props.softwares.find((software) => software.id === props.softwareFilterId) ?? null,
);

const contextSoftware = computed(
  () => props.softwares.find((software) => software.id === props.contextSoftwareId) ?? null,
);

const selectedFilter = computed({
  get: () => (props.softwareFilterId === null ? "" : String(props.softwareFilterId)),
  set: (value: string) => {
    emit("filterChange", value === "" ? null : Number(value));
  },
});

const filteredVersions = computed(() => {
  const matched =
    props.softwareFilterId === null
      ? [...props.versions]
      : props.versions.filter((version) => version.software_id === props.softwareFilterId);
  if (props.softwareFilterId === null) {
    matched.sort((left, right) => {
      const rightTime = Date.parse(right.created_at.replace(" ", "T")) || 0;
      const leftTime = Date.parse(left.created_at.replace(" ", "T")) || 0;
      return rightTime - leftTime || right.id - left.id;
    });
  }
  return matched;
});

const latestBySoftware = computed(() => {
  const latest = new Map<number, SoftwareVersion>();
  for (const version of props.versions) {
    const current = latest.get(version.software_id);
    if (!current || compareVersion(version.version, current.version) > 0) {
      latest.set(version.software_id, version);
    }
  }
  return latest;
});

function compareVersion(left: string, right: string): number {
  const leftParts = left.split(".").map(Number);
  const rightParts = right.split(".").map(Number);
  for (let index = 0; index < 3; index += 1) {
    const diff = (leftParts[index] ?? 0) - (rightParts[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

function softwareName(softwareId: number): string {
  return props.softwares.find((software) => software.id === softwareId)?.name ?? `软件 #${softwareId}`;
}

function isLatest(version: SoftwareVersion): boolean {
  return latestBySoftware.value.get(version.software_id)?.id === version.id;
}

function createForCurrentFilter() {
  emit("create", activeSoftware.value?.id ?? null);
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

function formatTime(value: string): string {
  const normalized = value.includes("T") ? value : value.replace(" ", "T");
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", { hour12: false });
}

function shortHash(value: string): string {
  return value.length > 16 ? `${value.slice(0, 16)}…` : value;
}

function saveBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}

async function download(version: SoftwareVersion) {
  actionError.value = "";
  downloadingId.value = version.id;
  try {
    const { blob, filename } = await api.downloadVersionArtifact(
      version.software_id,
      version.id,
    );
    saveBlob(blob, filename);
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    actionError.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    downloadingId.value = null;
  }
}

function remove(version: SoftwareVersion) {
  deletingTarget.value = version;
}

async function confirmRemove() {
  const version = deletingTarget.value;
  if (!version) return;
  deletingTarget.value = null;
  actionError.value = "";
  deletingId.value = version.id;
  try {
    await api.deleteVersion(version.software_id, version.id);
    emit("deleted");
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    actionError.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    deletingId.value = null;
  }
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">
        工作区 / {{ contextSoftware ? `${contextSoftware.name} / ` : "" }}版本
      </div>
      <div class="actions">
        <button class="btn" type="button" @click="emit('back')">← 软件库</button>
        <button class="btn" type="button" :disabled="loading" @click="emit('refresh')">刷新</button>
        <button class="btn primary" type="button" @click="createForCurrentFilter">＋ 新建版本</button>
      </div>
    </div>

    <div class="title-row">
      <div>
        <h1>{{ contextSoftware ? `${contextSoftware.name} · 版本` : "版本列表" }}</h1>
        <p v-if="contextSoftware">
          {{ contextSoftware.software_key }} · 最新版本
          <b>{{ contextSoftware.latest_version ?? "暂无" }}</b>
        </p>
      </div>
      <span class="badge ok">{{ filteredVersions.length }} 个版本</span>
    </div>

    <div class="version-filterbar">
      <div class="version-filter">
        <span>软件筛选</span>
        <select v-model="selectedFilter" class="software-filter">
          <option value="">全部软件</option>
          <option v-for="software in softwares" :key="software.id" :value="String(software.id)">
            {{ software.name }}（{{ software.software_key }}）
          </option>
        </select>
      </div>
      <span class="filter-summary">显示 {{ filteredVersions.length }} / {{ versions.length }} 个版本</span>
    </div>

    <p v-if="error || actionError" class="error banner" role="alert">{{ actionError || error }}</p>

    <div v-if="loading" class="empty-state">正在加载版本…</div>
    <div v-else-if="versions.length === 0" class="empty-state">
      <b>暂无版本</b>
      <p>从新建版本开始，上传第一个构建产物。</p>
      <button class="btn primary" type="button" @click="createForCurrentFilter">＋ 新建版本</button>
    </div>
    <div v-else-if="filteredVersions.length === 0" class="empty-state">
      <b>当前筛选的软件暂无版本</b>
      <p>切换筛选查看其他软件，或为该软件创建第一个版本。</p>
      <button class="btn primary" type="button" @click="createForCurrentFilter">＋ 新建版本</button>
    </div>
    <div v-else class="version-list">
      <article v-for="version in filteredVersions" :key="version.id" class="version-row">
        <div class="version-name">
          <div class="version-title">
            <b>{{ version.version }}</b>
            <span v-if="isLatest(version)" class="badge ok">最新</span>
          </div>
          <small class="version-software">{{ softwareName(version.software_id) }}</small>
        </div>
        <div class="version-notes">{{ version.notes || "暂无说明" }}</div>
        <div class="version-artifact">
          <div class="artifact-title">
            <b :title="version.artifact_name">{{ version.artifact_name }}</b>
            <span class="badge artifact-type">{{ artifactTypeLabel(version) }}</span>
          </div>
          <small :title="version.artifact_sha256">
            {{ formatSize(version.artifact_size) }} · {{ version.artifact_storage }} · SHA-256
            {{ shortHash(version.artifact_sha256) }}
          </small>
        </div>
        <div class="version-time">{{ formatTime(version.created_at) }}</div>
        <div class="version-actions">
          <button class="btn primary" type="button" @click="emit('release', version)">发布</button>
          <button class="btn" type="button" @click="emit('releases', version)">发布记录</button>
          <button
            class="btn"
            type="button"
            :disabled="downloadingId === version.id"
            @click="download(version)"
          >
            {{ downloadingId === version.id ? "下载中…" : "下载" }}
          </button>
          <button
            class="btn"
            type="button"
            :disabled="!version.post_script"
            :title="version.post_script ? '查看后执行脚本' : '未填写后执行脚本'"
            @click="scriptViewing = version"
          >
            查看脚本
          </button>
          <button
            class="btn danger"
            type="button"
            :disabled="deletingId === version.id"
            @click="remove(version)"
          >
            {{ deletingId === version.id ? "删除中…" : "删除" }}
          </button>
        </div>
      </article>
    </div>

    <div class="footnote">
      <span>已显示 {{ filteredVersions.length }} 个版本（共 {{ versions.length }} 个）</span>
    </div>

    <div v-if="scriptViewing" class="modal-mask" @click.self="scriptViewing = null">
      <div class="modal-card" role="dialog" aria-modal="true" aria-label="后执行脚本">
        <div class="modal-head">
          <h3>
            {{ softwareName(scriptViewing.software_id) }} · {{ scriptViewing.version }} · 后执行脚本
          </h3>
          <button class="modal-close" type="button" aria-label="关闭" @click="scriptViewing = null">×</button>
        </div>
        <pre class="script-preview">{{ scriptViewing.post_script }}</pre>
        <div class="modal-actions">
          <span class="modal-spacer"></span>
          <button class="btn primary" type="button" @click="scriptViewing = null">关闭</button>
        </div>
      </div>
    </div>

    <ConfirmDialog
      v-if="deletingTarget"
      title="删除版本"
      :message="deleteMessage"
      confirm-text="删除"
      danger
      @confirm="confirmRemove"
      @cancel="deletingTarget = null"
    />
  </section>
</template>
