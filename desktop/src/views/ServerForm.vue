<script setup lang="ts">
import { computed, ref } from "vue";
import { api, ApiError } from "../api/client";
import type { Server, ServerInput } from "../api/types";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import PageCrumb from "../components/PageCrumb.vue";

const props = defineProps<{
  server?: Server;
}>();

const emit = defineEmits<{
  cancel: [];
  saved: [];
}>();

const name = ref(props.server?.name ?? "");
const host = ref(props.server?.host ?? "");
const port = ref<number>(props.server?.port ?? 22);
const loginUser = ref(props.server?.login_user ?? "");
const environment = ref(props.server?.environment ?? "");
const authType = ref<"key" | "password">(props.server?.auth_type ?? "password");
const password = ref("");
const privateKey = ref("");
const passphrase = ref("");
const saving = ref(false);
const error = ref("");
const fingerprint = ref<string | null>(props.server?.host_key_fingerprint ?? null);
const resetting = ref(false);
const confirmingReset = ref(false);

const authChanged = computed(() => props.server !== undefined && authType.value !== props.server.auth_type);

const credentialHint = computed(() => {
  if (authChanged.value) return "切换认证方式需填写新的凭据";
  if (props.server?.has_credential) return "已配置，留空保持不变";
  return props.server ? "未配置" : "保存后不再回显";
});

const hasExistingCredential = computed(() => !!props.server?.has_credential && !authChanged.value);

function switchAuth(type: "key" | "password") {
  authType.value = type;
  password.value = "";
  privateKey.value = "";
  passphrase.value = "";
}

function credentialPayload(): Pick<ServerInput, "password" | "private_key" | "passphrase"> {
  if (authType.value === "password") {
    return password.value ? { password: password.value } : {};
  }
  return {
    ...(privateKey.value ? { private_key: privateKey.value } : {}),
    ...(privateKey.value && passphrase.value ? { passphrase: passphrase.value } : {}),
  };
}

async function resetFingerprint() {
  if (!props.server) return;
  confirmingReset.value = false;
  error.value = "";
  resetting.value = true;
  try {
    const updated = await api.resetServerHostKey(props.server.id);
    fingerprint.value = updated.host_key_fingerprint;
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    resetting.value = false;
  }
}

async function save() {
  error.value = "";
  const trimmed = {
    name: name.value.trim(),
    host: host.value.trim(),
    loginUser: loginUser.value.trim(),
    environment: environment.value.trim(),
  };
  if (!trimmed.name) {
    error.value = "请填写服务器名称";
    return;
  }
  if (!trimmed.host) {
    error.value = "请填写服务器地址";
    return;
  }
  if (!trimmed.loginUser) {
    error.value = "请填写登录用户";
    return;
  }
  if (!trimmed.environment) {
    error.value = "请填写环境";
    return;
  }

  const credential = credentialPayload();
  if (!props.server && !("password" in credential) && !("private_key" in credential)) {
    error.value = authType.value === "password" ? "请填写登录密码" : "请填写私钥";
    return;
  }

  const input: ServerInput = {
    name: trimmed.name,
    host: trimmed.host,
    port: port.value,
    login_user: trimmed.loginUser,
    environment: trimmed.environment,
    auth_type: authType.value,
    ...credential,
  };

  saving.value = true;
  try {
    if (props.server) {
      const latest = await api.getServer(props.server.id);
      if (latest.auth_type !== authType.value && !("password" in credential) && !("private_key" in credential)) {
        error.value = "切换认证方式需填写新的凭据";
        return;
      }
      await api.updateServer(props.server.id, input);
    } else {
      await api.createServer(input);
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
        <h1>{{ server ? "编辑服务器" : "新建服务器" }}</h1>
      </div>
    </div>

    <div class="form-card">
      <h2 class="form-title">服务器信息</h2>

      <div class="form-grid">
        <div class="field span-2">
          <span class="label">服务器名称 <i class="req">*</i></span>
          <input v-model="name" class="input" placeholder="例如 prod-web-01" :disabled="saving" />
        </div>

        <div class="field">
          <span class="label">地址 <i class="req">*</i></span>
          <input v-model="host" class="input" placeholder="例如 10.0.0.12" :disabled="saving" />
        </div>

        <div class="field">
          <span class="label">端口 <i class="req">*</i></span>
          <input v-model.number="port" class="input" type="number" min="1" max="65535" :disabled="saving" />
        </div>

        <div class="field">
          <span class="label">登录用户 <i class="req">*</i></span>
          <input v-model="loginUser" class="input" placeholder="例如 deploy" :disabled="saving" />
        </div>

        <div class="field">
          <span class="label">环境 <i class="req">*</i></span>
          <input v-model="environment" class="input" placeholder="例如 production" :disabled="saving" />
        </div>

        <div class="field span-2">
          <span>认证方式 <i class="req">*</i></span>
          <div class="mode-row">
            <button
              type="button"
              :class="{ active: authType === 'password' }"
              :disabled="saving"
              @click="switchAuth('password')"
            >
              🔑 密码
            </button>
            <button
              type="button"
              :class="{ active: authType === 'key' }"
              :disabled="saving"
              @click="switchAuth('key')"
            >
              🗝 私钥
            </button>
          </div>
        </div>

        <div v-if="authType === 'password'" class="field span-2">
          <span class="label">登录密码 <i class="req">*</i></span>
          <input
            v-model="password"
            class="input"
            type="password"
            autocomplete="new-password"
            :placeholder="hasExistingCredential ? '••••••••' : '请输入登录密码'"
            :disabled="saving"
          />
          <p class="hint">{{ credentialHint }}</p>
        </div>

        <template v-else>
          <div class="field span-2">
            <span class="label">私钥内容 <i class="req">*</i></span>
            <textarea
              v-model="privateKey"
              class="input textarea"
              spellcheck="false"
              :placeholder="hasExistingCredential ? '••••••••••••••••' : '粘贴私钥内容（PEM）'"
              :disabled="saving"
            ></textarea>
            <p class="hint">{{ credentialHint }}</p>
          </div>

          <div class="field span-2">
            <span class="label">私钥口令（可选）</span>
            <input
              v-model="passphrase"
              class="input"
              type="password"
              autocomplete="new-password"
              :disabled="saving"
            />
            <p class="hint">口令随私钥整体替换；仅在填写私钥时生效。</p>
          </div>
        </template>
      </div>

      <div v-if="server" class="field span-2">
        <span class="label">主机指纹</span>
        <span>{{ fingerprint ?? "未记录（首次发布时自动信任）" }}</span>
        <div class="actions">
          <button
            class="btn"
            type="button"
            :disabled="saving || resetting || !fingerprint"
            @click="confirmingReset = true"
          >
            {{ resetting ? "重置中…" : "重置主机指纹" }}
          </button>
        </div>
      </div>

      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>

    <ConfirmDialog
      v-if="confirmingReset"
      title="重置主机指纹"
      message="重置后下次发布将重新信任该服务器的主机指纹，请确认服务器身份可信。"
      confirm-text="重置"
      danger
      @confirm="resetFingerprint"
      @cancel="confirmingReset = false"
    />

    <div class="form-footer">
      <span class="autosave">凭据加密保存在云端，保存后不再回显</span>
      <button class="btn primary submit-btn" type="button" :disabled="saving" @click="save">
        {{ saving ? "提交中…" : "提交" }}
      </button>
    </div>
  </section>
</template>
