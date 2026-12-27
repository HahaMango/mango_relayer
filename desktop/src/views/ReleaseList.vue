<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { api, ApiError } from "../api/client";
import type {
  ReleaseBatchStatus,
  ReleaseBatchSummary,
  Software,
  SoftwareVersion,
} from "../api/types";
import FilterSelect from "../components/FilterSelect.vue";
import PageCrumb from "../components/PageCrumb.vue";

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

const softwareOptions = computed<{ label: string; value: number | null }[]>(() => [
  { label: "全部软件", value: null },
  ...props.softwares.map((software) => ({ label: software.name, value: software.id })),
]);

const versionOptions = computed<{ label: string; value: number | null }[]>(() => [
  { label: "全部版本", value: null },
  ...versions.value.map((version) => ({ label: version.version, value: version.id })),
]);

const statusOptions: { label: string; value: ReleaseBatchStatus | "" }[] = [
  { label: "全部状态", value: "" },
  ...(Object.entries(STATUS_LABELS) as [ReleaseBatchStatus, string][]).map(([value, label]) => ({
    label,
    value,
  })),
];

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

function failureReason(batch: ReleaseBatchSummary): string {
  return batch.error_messages.join("；");
}

function shortReason(text: string): string {
  return text.length > 10 ? `${text.slice(0, 10)}…` : text;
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
      <PageCrumb />
      <div class="actions">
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
        <FilterSelect v-model="softwareId" :options="softwareOptions" placeholder="全部软件" />
      </div>
      <div class="version-filter">
        <span>版本</span>
        <FilterSelect
          v-model="versionId"
          :options="versionOptions"
          placeholder="全部版本"
          :disabled="softwareId === null"
        />
      </div>
      <div class="version-filter">
        <span>状态</span>
        <FilterSelect v-model="status" :options="statusOptions" placeholder="全部状态" />
      </div>
    </div>

    <p v-if="error" class="error banner" role="alert">{{ error }}</p>
    <div v-if="loading" class="empty-state">正在加载发布记录…</div>
    <div v-else-if="batches.length === 0" class="empty-state">
      <b>暂无发布记录</b>
      <p>在版本列表中点击“发布”即可开始发布。</p>
    </div>
    <div v-else class="version-table-wrap">
      <table class="version-table">
        <thead>
          <tr>
            <th class="col-software">软件 / 版本</th>
            <th class="col-batch">发布 ID</th>
            <th>服务器</th>
            <th class="col-status">状态</th>
            <th class="col-created">发布时间</th>
            <th class="col-actions">操作</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="batch in batches" :key="batch.batch_id">
            <td>
              <div class="version-name">
                <div class="version-title">
                  <b>{{ batch.software_name }}</b>
                  <b class="release-version">{{ batch.version }}</b>
                </div>
                <small>{{ batch.trigger === "auto" ? "自动发布" : "手动发布" }}</small>
              </div>
            </td>
            <td>
              <code class="release-id" :title="batch.batch_id">{{ batch.batch_id }}</code>
            </td>
            <td class="version-notes">
              {{ batch.server_names.join("、") }}：成功 {{ batch.success_count }} / 失败 {{ batch.failed_count }} / 共 {{ batch.server_count }}
            </td>
            <td>
              <span class="badge" :class="`status-${batch.status}`">{{ STATUS_LABELS[batch.status] }}</span>
              <span
                v-if="failureReason(batch)"
                class="release-reason"
                :title="failureReason(batch)"
              >{{ shortReason(failureReason(batch)) }}</span>
            </td>
            <td class="version-time">{{ formatTime(batch.created_at) }}</td>
            <td>
              <button class="btn" type="button" @click="emit('open', batch.batch_id)">详情</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <div class="footnote">
      <span>已显示 {{ batches.length }} 次发布</span>
    </div>
  </section>
</template>
