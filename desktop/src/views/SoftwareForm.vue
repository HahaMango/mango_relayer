<script setup lang="ts">
import { ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Server, Software, SoftwareInput } from "../api/types";
import PageCrumb from "../components/PageCrumb.vue";

const props = defineProps<{
  software?: Software;
  servers: Server[];
}>();

const emit = defineEmits<{
  cancel: [];
  saved: [];
}>();

const name = ref(props.software?.name ?? "");
const softwareKey = ref(props.software?.software_key ?? "");
const description = ref(props.software?.description ?? "");
const deployPath = ref(props.software?.deploy_path ?? "");
const deployMode = ref<"auto" | "manual">(props.software?.deploy_mode ?? "auto");
const selectedServerIds = ref<number[]>([...(props.software?.server_ids ?? [])]);
const saving = ref(false);
const error = ref("");

function toggleServer(id: number) {
  if (selectedServerIds.value.includes(id)) {
    selectedServerIds.value = selectedServerIds.value.filter((item) => item !== id);
  } else {
    selectedServerIds.value = [...selectedServerIds.value, id];
  }
}

function modeTip(): string {
  return deployMode.value === "auto"
    ? "自动部署：发布时逐台上传并部署，失败时暂停并保留日志。"
    : "手动部署：逐台确认后上传并部署。";
}

async function save() {
  error.value = "";
  const trimmedName = name.value.trim();
  const trimmedKey = softwareKey.value.trim();

  if (!trimmedName) {
    error.value = "请填写软件名称";
    return;
  }
  if (!trimmedKey) {
    error.value = "请填写软件标识";
    return;
  }
  const input: SoftwareInput = {
    name: trimmedName,
    software_key: trimmedKey,
    description: description.value,
    deploy_path: deployPath.value.trim(),
    deploy_mode: deployMode.value,
    server_ids: [...selectedServerIds.value].sort((left, right) => left - right),
  };

  saving.value = true;
  try {
    if (props.software) {
      await api.updateSoftware(props.software.id, input);
    } else {
      await api.createSoftware(input);
    }
    emit("saved");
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
      <PageCrumb />
    </div>

    <div class="wizard-head">
      <button class="back" type="button" :disabled="saving" aria-label="返回" @click="emit('cancel')">
        <svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M10 3.5 5.5 8l4.5 4.5" />
        </svg>
      </button>
      <div>
        <h1>{{ software ? "编辑软件" : "新建软件" }}</h1>
      </div>
    </div>

    <div class="form-card software-form">
      <h2 class="form-title">软件信息</h2>

      <div class="field">
        <span class="label">软件名称 <i class="req">*</i></span>
        <input v-model="name" class="input" placeholder="例如 Mango Relayer" :disabled="saving" />
      </div>

      <div class="field">
        <span class="label">软件标识 <i class="req">*</i></span>
        <input
          v-model="softwareKey"
          class="input software-key"
          placeholder="例如 mango-relayer"
          :disabled="saving"
        />
      </div>

      <div class="field">
        <span class="label">软件说明</span>
        <textarea
          v-model="description"
          class="input textarea"
          placeholder="简要说明软件用途…"
          :disabled="saving"
        ></textarea>
      </div>

      <div class="field">
        <span class="label">部署路径</span>
        <input
          v-model="deployPath"
          class="input"
          placeholder="例如 /opt/mango-relayer"
          :disabled="saving"
        />
        <p class="hint">目标服务器上的部署目录，可留空。</p>
      </div>

      <div class="field">
        <span class="label">部署模式</span>
        <div class="mode-row">
          <button
            type="button"
            :class="{ active: deployMode === 'auto' }"
            :disabled="saving"
            @click="deployMode = 'auto'"
          >
            ⚡ 自动部署
          </button>
          <button
            type="button"
            :class="{ active: deployMode === 'manual' }"
            :disabled="saving"
            @click="deployMode = 'manual'"
          >
            ☝ 手动部署
          </button>
        </div>
        <p class="hint">{{ modeTip() }}</p>
      </div>

      <div class="field">
        <span class="label">部署服务器</span>
        <p v-if="servers.length === 0" class="hint">暂无可选服务器，请先通过部署配置添加服务器记录。</p>
        <div v-else class="targets-grid server-picks">
          <button
            v-for="server in servers"
            :key="server.id"
            type="button"
            class="host"
            :class="{ on: selectedServerIds.includes(server.id) }"
            :disabled="saving"
            @click="toggleServer(server.id)"
          >
            <span class="check">{{ selectedServerIds.includes(server.id) ? "✓" : "" }}</span>
            <span class="hostmeta">
              <b>{{ server.name }}</b>
              <small>{{ server.login_user }}@{{ server.host }}:{{ server.port }}</small>
            </span>
            <i class="env">{{ server.environment }}</i>
          </button>
        </div>
        <p class="hint">可多选；仅加载服务器元数据，不会读取或展示任何凭据。</p>
      </div>

      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>

    <div class="form-footer software-form">
      <span class="autosave">{{ software ? "保存后立即更新云端记录" : "保存后将写入云端数据库" }}</span>
      <button class="btn primary submit-btn" type="button" :disabled="saving" @click="save">
        {{ saving ? "提交中…" : "提交" }}
      </button>
    </div>
  </section>
</template>
