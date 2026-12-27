<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { ReleaseBatchStatus, Software, SoftwareVersion } from "../api/types";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import FilterSelect from "../components/FilterSelect.vue";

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
  openRelease: [batchId: string];
}>();

const deletingId = ref<number | null>(null);
const deletingTarget = ref<SoftwareVersion | null>(null);
const downloadingId = ref<number | null>(null);
const actionError = ref("");
const scriptViewing = ref<SoftwareVersion | null>(null);
const openActions = ref<SoftwareVersion | null>(null);
const actionsMenuStyle = ref<Record<string, string>>({});
const ACTIONS_MENU_HEIGHT = 176;

const deleteMessage = computed(() => {
  const version = deletingTarget.value;
  if (!version) return "";
  const artifactNote = version.artifact_name ? "其构建产物将一并删除，且不可恢复。" : "删除后不可恢复。";
  return `确认删除「${softwareName(version.software_id)}」的版本「${version.version}」？${artifactNote}`;
});

const ARTIFACT_TYPE_LABELS: Record<string, string> = {
  binary: "二进制",
  archive: "压缩包",
  other: "其他",
};

const RELEASE_STATUS_LABELS: Record<ReleaseBatchStatus, string> = {
  running: "进行中",
  success: "成功",
  failed: "失败",
  partial: "部分成功",
};

function releaseStatusLabel(status: string | null): string {
  return RELEASE_STATUS_LABELS[status as ReleaseBatchStatus] ?? status ?? "";
}

function artifactTypeLabel(version: SoftwareVersion): string {
  const label =
    (version.artifact_type ? ARTIFACT_TYPE_LABELS[version.artifact_type] : undefined) ?? "其他";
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
  get: () => props.softwareFilterId,
  set: (value: number | null) => emit("filterChange", value),
});

const softwareOptions = computed<{ label: string; value: number | null }[]>(() => [
  { label: "全部软件", value: null },
  ...props.softwares.map((software) => ({
    label: `${software.name}（${software.software_key}）`,
    value: software.id,
  })),
]);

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

function closeActions() {
  openActions.value = null;
}

function toggleActions(version: SoftwareVersion, event: MouseEvent) {
  if (openActions.value?.id === version.id) {
    closeActions();
    return;
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  const menuWidth = 112;
  const left = Math.max(8, Math.min(rect.right - menuWidth, window.innerWidth - menuWidth - 8));
  const below = rect.bottom + 4;
  const openUp = below + ACTIONS_MENU_HEIGHT > window.innerHeight;
  actionsMenuStyle.value = {
    left: `${left}px`,
    top: openUp ? `${Math.max(8, rect.top - ACTIONS_MENU_HEIGHT - 4)}px` : `${below}px`,
  };
  openActions.value = version;
}

function startReleaseFromMenu() {
  const version = openActions.value;
  if (!version) return;
  closeActions();
  emit("release", version);
}

function openReleasesFromMenu() {
  const version = openActions.value;
  if (!version) return;
  closeActions();
  emit("releases", version);
}

function downloadFromMenu() {
  const version = openActions.value;
  if (!version) return;
  closeActions();
  void download(version);
}

function viewScriptFromMenu() {
  const version = openActions.value;
  if (!version) return;
  closeActions();
  scriptViewing.value = version;
}

function removeFromMenu() {
  const version = openActions.value;
  if (!version) return;
  closeActions();
  remove(version);
}

function onDocumentClick() {
  closeActions();
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") closeActions();
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onDocumentKeydown);
  window.addEventListener("scroll", closeActions, true);
  window.addEventListener("resize", closeActions);
});

onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onDocumentKeydown);
  window.removeEventListener("scroll", closeActions, true);
  window.removeEventListener("resize", closeActions);
});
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
        <FilterSelect v-model="selectedFilter" :options="softwareOptions" placeholder="全部软件" />
      </div>
      <span class="filter-summary">显示 {{ filteredVersions.length }} / {{ versions.length }} 个版本</span>
    </div>

    <p v-if="error || actionError" class="error banner" role="alert">{{ actionError || error }}</p>

    <div v-if="loading" class="empty-state">正在加载版本…</div>
    <div v-else-if="versions.length === 0" class="empty-state">
      <b>暂无版本</b>
      <p>从新建版本开始，上传产物或填写后执行脚本。</p>
      <button class="btn primary" type="button" @click="createForCurrentFilter">＋ 新建版本</button>
    </div>
    <div v-else-if="filteredVersions.length === 0" class="empty-state">
      <b>当前筛选的软件暂无版本</b>
      <p>切换筛选查看其他软件，或为该软件创建第一个版本。</p>
      <button class="btn primary" type="button" @click="createForCurrentFilter">＋ 新建版本</button>
    </div>
    <div v-else class="version-table-wrap">
      <table class="version-table">
        <thead>
          <tr>
            <th class="col-version">版本</th>
            <th>说明</th>
            <th class="col-artifact">产物</th>
            <th class="col-release">最近发布</th>
            <th class="col-created">创建时间</th>
            <th class="col-actions">操作</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="version in filteredVersions" :key="version.id">
            <td>
              <div class="version-name">
                <div class="version-title">
                  <b>{{ version.version }}</b>
                  <span v-if="isLatest(version)" class="badge ok">最新</span>
                </div>
                <small class="version-software">{{ softwareName(version.software_id) }}</small>
              </div>
            </td>
            <td class="version-notes">{{ version.notes || "暂无说明" }}</td>
            <td>
              <div class="version-artifact">
                <template v-if="version.artifact_name">
                  <div class="artifact-title">
                    <b :title="version.artifact_name">{{ version.artifact_name }}</b>
                    <span class="badge artifact-type">{{ artifactTypeLabel(version) }}</span>
                    <span v-if="version.post_script" class="badge">含脚本</span>
                  </div>
                  <small :title="version.artifact_sha256 ?? ''">
                    {{ formatSize(version.artifact_size ?? 0) }} ·
                    {{ version.artifact_storage }} · SHA-256
                    {{ shortHash(version.artifact_sha256 ?? "") }}
                  </small>
                </template>
                <template v-else>
                  <div class="artifact-title">
                    <b>仅执行脚本</b>
                    <span class="badge artifact-type">无产物</span>
                  </div>
                  <small>发布时跳过上传与安装，直接执行脚本</small>
                </template>
              </div>
            </td>
            <td>
              <div class="version-release">
                <button
                  v-if="version.latest_release_batch_id"
                  class="release-link"
                  type="button"
                  title="查看发布详情"
                  @click="emit('openRelease', version.latest_release_batch_id)"
                >
                  <span class="badge" :class="`status-${version.latest_release_status ?? 'unknown'}`">
                    {{ releaseStatusLabel(version.latest_release_status) }}
                  </span>
                  <small>{{ formatTime(version.latest_release_created_at ?? "") }}</small>
                </button>
                <span v-else class="release-empty">未发布</span>
              </div>
            </td>
            <td class="version-time">{{ formatTime(version.created_at) }}</td>
            <td>
              <button
                class="btn actions-more"
                type="button"
                aria-haspopup="menu"
                :aria-expanded="openActions?.id === version.id"
                @click.stop="toggleActions(version, $event)"
              >
                更多 ▾
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <Teleport to="body">
      <div
        v-if="openActions"
        class="actions-menu"
        role="menu"
        :style="actionsMenuStyle"
        @click.stop
      >
        <button class="actions-menu-item primary" type="button" role="menuitem" @click="startReleaseFromMenu">
          发布
        </button>
        <button class="actions-menu-item" type="button" role="menuitem" @click="openReleasesFromMenu">
          发布记录
        </button>
        <button
          class="actions-menu-item"
          type="button"
          role="menuitem"
          :disabled="downloadingId === openActions.id || !openActions.artifact_name"
          :title="openActions.artifact_name ? '下载构建产物' : '该版本没有构建产物'"
          @click="downloadFromMenu"
        >
          {{ downloadingId === openActions.id ? "下载中…" : "下载" }}
        </button>
        <button
          class="actions-menu-item"
          type="button"
          role="menuitem"
          :disabled="!openActions.post_script"
          :title="openActions.post_script ? '查看后执行脚本' : '未填写后执行脚本'"
          @click="viewScriptFromMenu"
        >
          查看脚本
        </button>
        <button
          class="actions-menu-item danger"
          type="button"
          role="menuitem"
          :disabled="deletingId === openActions.id"
          @click="removeFromMenu"
        >
          {{ deletingId === openActions.id ? "删除中…" : "删除" }}
        </button>
      </div>
    </Teleport>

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
