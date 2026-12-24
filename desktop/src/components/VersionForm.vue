<script setup lang="ts">
import { computed, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Software } from "../api/types";

const MAX_ARTIFACT_SIZE = 1024 * 1024 * 1024;
const MAX_NOTES_LENGTH = 1024;

const props = defineProps<{
  softwares: Software[];
  initialSoftwareId: number | null;
}>();

const emit = defineEmits<{
  cancel: [];
  saved: [softwareId: number];
}>();

const softwareId = ref<number | null>(
  props.initialSoftwareId !== null &&
    props.softwares.some((software) => software.id === props.initialSoftwareId)
    ? props.initialSoftwareId
    : null,
);
const selectedSoftware = computed(
  () => props.softwares.find((software) => software.id === softwareId.value) ?? null,
);
const selectedSoftwareValue = computed({
  get: () => (softwareId.value === null ? "" : String(softwareId.value)),
  set: (value: string) => {
    softwareId.value = value === "" ? null : Number(value);
  },
});
const version = ref("");
const notes = ref("");
const selectedFile = ref<File | null>(null);
const saving = ref(false);
const error = ref("");

const fileLabel = computed(() => {
  if (!selectedFile.value) return "尚未选择构建产物";
  return `${selectedFile.value.name}（${formatSize(selectedFile.value.size)}）`;
});

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(2)} ${units[unitIndex]}`;
}

function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0] ?? null;
  error.value = "";
  if (file && file.size > MAX_ARTIFACT_SIZE) {
    error.value = "构建产物不能超过 1 GiB";
    selectedFile.value = null;
    input.value = "";
    return;
  }
  selectedFile.value = file;
}

function isValidVersion(value: string): boolean {
  if (!/^(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,2})$/.test(value)) {
    return false;
  }
  return value.split(".").every((part) => Number(part) <= 999);
}

async function save() {
  error.value = "";
  const trimmedVersion = version.value.trim();
  const trimmedNotes = notes.value.trim();

  if (!selectedSoftware.value) {
    error.value = "请选择所属软件";
    return;
  }
  if (!trimmedVersion) {
    error.value = "请填写版本号";
    return;
  }
  if (!isValidVersion(trimmedVersion)) {
    error.value = "版本号格式应为 x.x.x，每段 0–999，且不允许前导零";
    return;
  }
  if (trimmedNotes.length > MAX_NOTES_LENGTH) {
    error.value = `版本说明最长 ${MAX_NOTES_LENGTH} 字符`;
    return;
  }
  const file = selectedFile.value;
  if (!file) {
    error.value = "请选择构建产物";
    return;
  }
  if (file.size > MAX_ARTIFACT_SIZE) {
    error.value = "构建产物不能超过 1 GiB";
    return;
  }

  saving.value = true;
  try {
    const software = selectedSoftware.value;
    await api.createVersion(software.id, {
      version: trimmedVersion,
      notes: trimmedNotes || undefined,
      file,
    });
    emit("saved", software.id);
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">工作区 / 新建版本</div>
    </div>

    <div class="wizard-head">
      <button class="back" type="button" :disabled="saving" aria-label="返回" @click="emit('cancel')">
        <svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M10 3.5 5.5 8l4.5 4.5" />
        </svg>
      </button>
      <div>
        <h1>新建版本</h1>
      </div>
    </div>

    <div class="form-card version-form">
      <h2 class="form-title">版本信息</h2>

      <div class="field">
        <span class="label">所属软件 <i class="req">*</i></span>
        <select
          v-model="selectedSoftwareValue"
          class="input software-select"
          :disabled="saving || softwares.length === 0"
        >
          <option value="">请选择软件</option>
          <option v-for="software in softwares" :key="software.id" :value="String(software.id)">
            {{ software.name }}（{{ software.software_key }}）
          </option>
        </select>
        <p v-if="softwares.length === 0" class="hint">暂无软件，请先新建软件。</p>
      </div>

      <div class="field">
        <span class="label">版本号 <i class="req">*</i></span>
        <input
          v-model="version"
          class="input version-input"
          placeholder="例如 1.0.0"
          :disabled="saving"
        />
        <p class="hint">格式 x.x.x，每段取值 0–999，不允许前导零（0 除外），不得带 v 前缀。</p>
      </div>

      <div class="field">
        <span class="label">版本说明</span>
        <textarea
          v-model="notes"
          class="input textarea"
          placeholder="描述本次更新内容…"
          :disabled="saving"
        ></textarea>
        <p class="hint">可选，最长 {{ MAX_NOTES_LENGTH }} 字符。</p>
      </div>

      <div class="field">
        <span class="label">编译产物 <i class="req">*</i></span>
        <label class="upload-box" :class="{ 'has-file': selectedFile }">
          <input
            class="file-input"
            type="file"
            :disabled="saving"
            @change="onFileChange"
          />
          <span class="file-picker-text">{{ fileLabel }}</span>
          <span class="browse">{{ selectedFile ? "重新选择" : "浏览文件" }}</span>
        </label>
        <p class="hint">仅支持单个产物，最大 1 GiB。</p>
      </div>

      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>

    <div class="form-footer version-form">
      <span class="autosave">版本创建后不可编辑；如需修正请删除后重建</span>
      <button class="btn primary submit-btn" type="button" :disabled="saving || softwares.length === 0" @click="save">
        {{ saving ? "上传中…" : "创建版本" }}
      </button>
    </div>
  </section>
</template>
