<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, ApiError, loadStoredToken, setUnauthorizedHandler } from "./api/client";
import type { Server, Software } from "./api/types";
import LoginView from "./components/LoginView.vue";
import ServerForm from "./components/ServerForm.vue";
import ServerLibrary from "./components/ServerLibrary.vue";
import SoftwareForm from "./components/SoftwareForm.vue";
import SoftwareLibrary from "./components/SoftwareLibrary.vue";

type View =
  | { name: "library" }
  | { name: "create" }
  | { name: "edit"; software: Software }
  | { name: "servers" }
  | { name: "server-create" }
  | { name: "server-edit"; server: Server };

const booting = ref(true);
const authenticated = ref(false);
const view = ref<View>({ name: "library" });
const softwares = ref<Software[]>([]);
const servers = ref<Server[]>([]);
const loading = ref(false);
const error = ref("");
const notice = ref("");
const openMenu = ref<string | null>(null);
const maximized = ref(false);
let noticeTimer: number | undefined;
let unlistenResized: (() => void) | undefined;

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function syncMaximized() {
  if (!inTauri) return;
  try {
    maximized.value = await getCurrentWindow().isMaximized();
  } catch {
    // ignore
  }
}

async function minimizeWindow() {
  if (!inTauri) return;
  try {
    await getCurrentWindow().minimize();
  } catch {
    // ignore
  }
}

async function toggleMaximizeWindow() {
  if (!inTauri) return;
  try {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    maximized.value = await win.isMaximized();
  } catch {
    // ignore
  }
}

async function closeWindow() {
  if (!inTauri) return;
  try {
    await getCurrentWindow().close();
  } catch {
    // ignore
  }
}

function onTitlebarMouseDown(event: MouseEvent) {
  if (!inTauri || event.button !== 0) return;
  const target = event.target as HTMLElement | null;
  if (!target || target.closest("button, a, input, textarea, select, .menu-bar, .window-controls")) return;
  event.preventDefault();
  if (event.detail === 2) {
    void toggleMaximizeWindow();
  } else if (event.detail === 1) {
    void getCurrentWindow().startDragging().catch(() => {});
  }
}

watch(notice, (value) => {
  window.clearTimeout(noticeTimer);
  if (value && authenticated.value) {
    noticeTimer = window.setTimeout(() => {
      notice.value = "";
    }, 2500);
  }
});

interface MenuItem {
  label: string;
  action: () => void;
  hint?: () => string;
  separatorBefore?: boolean;
}

const menus: { label: string; items: MenuItem[] }[] = [
  {
    label: "软件",
    items: [
      { label: "软件列表", action: () => { view.value = { name: "library" }; } },
      { label: "新建软件", action: () => { view.value = { name: "create" }; } },
    ],
  },
  {
    label: "版本",
    items: [
      { label: "版本列表", action: () => { notice.value = "版本管理功能暂未开放。"; } },
      { label: "新建版本", action: () => { notice.value = "版本管理功能暂未开放。"; } },
      { label: "查看最新版本", separatorBefore: true, action: () => { notice.value = "版本管理功能暂未开放。"; } },
    ],
  },
  {
    label: "发布",
    items: [{ label: "发布记录", action: () => { notice.value = "发布功能暂未开放。"; } }],
  },
  {
    label: "服务器",
    items: [
      { label: "服务器列表", hint: () => `${servers.value.length} 台`, action: () => { view.value = { name: "servers" }; } },
      { label: "检查 SSH 连接", action: () => { notice.value = "SSH 检查暂未开放。"; } },
      { label: "添加服务器", action: () => { view.value = { name: "server-create" }; } },
    ],
  },
];

function toggleMenu(label: string) {
  openMenu.value = openMenu.value === label ? null : label;
}

function runMenuItem(item: MenuItem) {
  openMenu.value = null;
  item.action();
}

function closeMenus() {
  openMenu.value = null;
}

function onDocumentClick(event: MouseEvent) {
  if (!(event.target as HTMLElement | null)?.closest(".menubar")) {
    closeMenus();
  }
}

setUnauthorizedHandler(() => {
  authenticated.value = false;
  view.value = { name: "library" };
  softwares.value = [];
  servers.value = [];
  error.value = "";
  notice.value = "登录已过期或被拒绝，请重新登录。";
});

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

async function loadData() {
  loading.value = true;
  error.value = "";
  try {
    const [softwareList, serverList] = await Promise.all([api.listSoftware(), api.listServers()]);
    softwares.value = softwareList;
    servers.value = serverList;
  } catch (cause) {
    if (!(cause instanceof ApiError && cause.status === 401)) {
      error.value = messageOf(cause);
    }
  } finally {
    loading.value = false;
  }
}

async function onAuthenticated() {
  authenticated.value = true;
  notice.value = "";
  await loadData();
}

async function logout() {
  await api.logout();
  authenticated.value = false;
  softwares.value = [];
  servers.value = [];
  view.value = { name: "library" };
  notice.value = "已退出登录。";
}

function openCreate() {
  view.value = { name: "create" };
}

function openEdit(software: Software) {
  view.value = { name: "edit", software };
}

function backToLibrary() {
  view.value = { name: "library" };
}

watch(
  () => view.value.name,
  (name) => {
    if (name === "library" || name === "servers") {
      void loadData();
    }
  },
);

async function onSaved() {
  view.value = { name: "library" };
  notice.value = "软件已保存。";
}

function openServers() {
  view.value = { name: "servers" };
}

function openServerCreate() {
  view.value = { name: "server-create" };
}

function openServerEdit(server: Server) {
  view.value = { name: "server-edit", server };
}

async function onServerSaved() {
  view.value = { name: "servers" };
  notice.value = "服务器已保存。";
}

async function onServerDeleted() {
  notice.value = "服务器已删除。";
  await loadData();
}

onMounted(async () => {
  document.addEventListener("click", onDocumentClick);
  if (inTauri) {
    await syncMaximized();
    unlistenResized = await getCurrentWindow().onResized(() => {
      void syncMaximized();
    });
  }
  try {
    const token = await loadStoredToken();
    if (token) {
      authenticated.value = true;
      await loadData();
    }
  } catch (cause) {
    error.value = messageOf(cause);
  } finally {
    booting.value = false;
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  window.clearTimeout(noticeTimer);
  unlistenResized?.();
});
</script>

<template>
  <div class="app-shell">
    <header class="menubar" @mousedown="onTitlebarMouseDown">
      <span class="app-icon small">M</span>
      <span class="brand-name">Mango Relayer</span>
      <template v-if="authenticated">
        <nav class="menu-bar">
          <div v-for="menu in menus" :key="menu.label" class="menu" :class="{ open: openMenu === menu.label }">
            <button
              class="menu-btn"
              type="button"
              aria-haspopup="true"
              :aria-expanded="openMenu === menu.label"
              @click.stop="toggleMenu(menu.label)"
            >
              {{ menu.label }}
            </button>
            <Transition name="menu-pop">
              <div v-if="openMenu === menu.label" class="menu-pop" role="menu">
                <template v-for="item in menu.items" :key="item.label">
                  <div v-if="item.separatorBefore" class="menu-sep"></div>
                  <button class="menu-item" type="button" role="menuitem" @click="runMenuItem(item)">
                    {{ item.label }}
                    <small v-if="item.hint">{{ item.hint() }}</small>
                  </button>
                </template>
              </div>
            </Transition>
          </div>
        </nav>
        <span class="spacer"></span>
        <span class="connection"><i class="dot"></i>云端已连接</span>
        <button class="btn" type="button" @click="logout">退出登录</button>
      </template>
      <span v-else class="spacer"></span>
      <div class="window-controls">
        <button class="win-btn" type="button" aria-label="最小化" @click="minimizeWindow">
          <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round">
            <path d="M2 6h8" />
          </svg>
        </button>
        <button class="win-btn" type="button" :aria-label="maximized ? '还原' : '最大化'" @click="toggleMaximizeWindow">
          <svg v-if="maximized" viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round">
            <rect x="1.5" y="3.5" width="7" height="7" rx="1" />
            <path d="M3.5 3.5V2.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" />
          </svg>
          <svg v-else viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round">
            <rect x="1.5" y="1.5" width="9" height="9" rx="1" />
          </svg>
        </button>
        <button class="win-btn close" type="button" aria-label="关闭" @click="closeWindow">
          <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round">
            <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
          </svg>
        </button>
      </div>
    </header>

    <Transition name="toast">
      <p v-if="notice && authenticated" class="toast" role="status">{{ notice }}</p>
    </Transition>

    <main class="content">
      <div v-if="booting" class="empty-state">正在启动…</div>
      <LoginView v-else-if="!authenticated" :notice="notice" @authenticated="onAuthenticated" />
      <Transition v-else name="page" mode="out-in">
        <SoftwareForm
          v-if="view.name === 'create' || view.name === 'edit'"
          :key="view.name === 'edit' ? `edit-${view.software.id}` : 'create'"
          :software="view.name === 'edit' ? view.software : undefined"
          :servers="servers"
          @cancel="backToLibrary"
          @saved="onSaved"
        />
        <ServerForm
          v-else-if="view.name === 'server-create' || view.name === 'server-edit'"
          :key="view.name === 'server-edit' ? `server-edit-${view.server.id}` : 'server-create'"
          :server="view.name === 'server-edit' ? view.server : undefined"
          @cancel="openServers"
          @saved="onServerSaved"
        />
        <ServerLibrary
          v-else-if="view.name === 'servers'"
          key="servers"
          :servers="servers"
          :loading="loading"
          :error="error"
          @refresh="loadData"
          @create="openServerCreate"
          @edit="openServerEdit"
          @deleted="onServerDeleted"
        />
        <SoftwareLibrary
          v-else
          key="library"
          :softwares="softwares"
          :loading="loading"
          :error="error"
          @refresh="loadData"
          @create="openCreate"
          @edit="openEdit"
        />
      </Transition>
    </main>
  </div>
</template>
