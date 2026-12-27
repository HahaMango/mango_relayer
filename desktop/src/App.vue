<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, provide, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, ApiError, loadStoredToken, setUnauthorizedHandler } from "./api/client";
import type { Server, Software, SoftwareVersion } from "./api/types";
import { breadcrumbKey, type CrumbItem } from "./breadcrumb";
import LoginView from "./views/LoginView.vue";
import ReleaseDetail from "./views/ReleaseDetail.vue";
import ReleaseForm from "./views/ReleaseForm.vue";
import ReleaseList from "./views/ReleaseList.vue";
import ServerForm from "./views/ServerForm.vue";
import ServerLibrary from "./views/ServerLibrary.vue";
import SoftwareForm from "./views/SoftwareForm.vue";
import SoftwareLibrary from "./views/SoftwareLibrary.vue";
import VersionForm from "./views/VersionForm.vue";
import VersionList from "./views/VersionList.vue";

type View =
  | { name: "library" }
  | { name: "create" }
  | { name: "edit"; software: Software }
  | { name: "versions" }
  | { name: "version-create"; softwareId: number | null }
  | { name: "release-create"; software: Software; version: SoftwareVersion }
  | { name: "release-detail"; batchId: string }
  | { name: "releases"; softwareId: number | null; versionId: number | null }
  | { name: "servers" }
  | { name: "server-create" }
  | { name: "server-edit"; server: Server };

const booting = ref(true);
const authenticated = ref(false);
const view = ref<View>({ name: "library" });
const history = ref<View[]>([]);
const softwares = ref<Software[]>([]);
const servers = ref<Server[]>([]);
const selectedSoftware = ref<Software | null>(null);
const versionFilterId = ref<number | null>(null);
const versions = ref<SoftwareVersion[]>([]);
const versionsLoading = ref(false);
const versionsError = ref("");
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
  if (value) {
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
      { label: "软件列表", action: () => { resetTo({ name: "library" }); } },
      { label: "新建软件", action: () => { resetTo({ name: "create" }); } },
    ],
  },
  {
    label: "版本",
    items: [
      { label: "版本列表", action: () => { selectedSoftware.value = null; versionFilterId.value = null; resetTo({ name: "versions" }); void loadAllVersions(); } },
      { label: "新建版本", action: () => { resetTo({ name: "version-create", softwareId: null }); } },
    ],
  },
  {
    label: "发布",
    items: [{ label: "发布记录", action: () => { resetTo({ name: "releases", softwareId: null, versionId: null }); } }],
  },
  {
    label: "服务器",
    items: [
      { label: "服务器列表", hint: () => `${servers.value.length} 台`, action: () => { resetTo({ name: "servers" }); } },
      { label: "添加服务器", action: () => { resetTo({ name: "server-create" }); } },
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

function onMouseBackDown(event: MouseEvent) {
  if (event.button !== 3) return;
  event.preventDefault();
}

function onMouseBackUp(event: MouseEvent) {
  if (event.button !== 3) return;
  event.preventDefault();
  if (booting.value || !authenticated.value) return;
  if (document.querySelector(".modal-mask")) return;
  back();
}

function onDocumentClick(event: MouseEvent) {
  if (!(event.target as HTMLElement | null)?.closest(".menubar")) {
    closeMenus();
  }
}

setUnauthorizedHandler(() => {
  authenticated.value = false;
  history.value = [];
  view.value = { name: "library" };
  softwares.value = [];
  servers.value = [];
  selectedSoftware.value = null;
  versionFilterId.value = null;
  versions.value = [];
  versionsLoading.value = false;
  versionsError.value = "";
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
    if (selectedSoftware.value) {
      const updated = softwareList.find((item) => item.id === selectedSoftware.value?.id);
      if (updated) {
        selectedSoftware.value = updated;
      }
    }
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
  history.value = [];
  softwares.value = [];
  servers.value = [];
  selectedSoftware.value = null;
  versionFilterId.value = null;
  versions.value = [];
  versionsLoading.value = false;
  versionsError.value = "";
  view.value = { name: "library" };
  notice.value = "已退出登录。";
}

function navigate(next: View) {
  history.value.push(view.value);
  view.value = next;
}

function resetTo(next: View) {
  history.value = [];
  view.value = next;
}

function back(fallback: View = { name: "library" }) {
  view.value = history.value.pop() ?? fallback;
}

function viewTitle(target: View): string {
  switch (target.name) {
    case "library":
      return "软件库";
    case "create":
      return "新建软件";
    case "edit":
      return "编辑软件";
    case "versions":
      return "版本列表";
    case "version-create":
      return "新建版本";
    case "release-create":
      return "新建发布";
    case "release-detail":
      return "发布详情";
    case "releases":
      return "发布记录";
    case "servers":
      return "服务器";
    case "server-create":
      return "新建服务器";
    case "server-edit":
      return "编辑服务器";
  }
}

function jumpTo(index: number) {
  const path = [...history.value, view.value];
  history.value = path.slice(0, index);
  view.value = path[index];
}

const breadcrumbs = computed<CrumbItem[]>(() => {
  const path = [...history.value, view.value];
  const current = path.length - 1;
  const items: CrumbItem[] = path.map((entry, index) => ({
    label: viewTitle(entry),
    go: index < current ? () => jumpTo(index) : undefined,
  }));
  if (items.length <= 4) return items;
  return [{ label: "…" }, ...items.slice(-4)];
});

provide(breadcrumbKey, breadcrumbs);

function openCreate() {
  navigate({ name: "create" });
}

function openEdit(software: Software) {
  navigate({ name: "edit", software });
}

async function loadAllVersions() {
  versionsLoading.value = true;
  versionsError.value = "";
  try {
    const lists = await Promise.all(
      softwares.value.map((software) => api.listVersions(software.id)),
    );
    versions.value = lists.flat();
  } catch (cause) {
    if (cause instanceof ApiError && cause.status === 401) {
      return;
    }
    versions.value = [];
    versionsError.value = messageOf(cause);
  } finally {
    versionsLoading.value = false;
  }
}

function openVersions(software: Software) {
  selectedSoftware.value = software;
  versionFilterId.value = software.id;
  navigate({ name: "versions" });
  void loadAllVersions();
}

function onVersionFilterChange(softwareId: number | null) {
  versionFilterId.value = softwareId;
}

function showVersionCreate(softwareId: number | null) {
  navigate({ name: "version-create", softwareId });
}

async function refreshVersions() {
  await Promise.all([loadAllVersions(), loadData()]);
}

function onVersionCancel() {
  back(selectedSoftware.value ? { name: "versions" } : { name: "library" });
}

async function onVersionSaved(softwareId: number) {
  notice.value = "版本已创建。";
  versionFilterId.value = softwareId;
  resetTo({ name: "versions" });
  await Promise.all([loadAllVersions(), loadData()]);
}

function openReleaseCreate(version: SoftwareVersion) {
  const software = softwares.value.find((item) => item.id === version.software_id);
  if (!software) {
    notice.value = "未找到版本所属的软件，请刷新后重试。";
    return;
  }
  navigate({ name: "release-create", software, version });
}

function onReleaseSubmitted(batchId: string) {
  notice.value = "发布已开始。";
  view.value = { name: "release-detail", batchId };
}

function openReleaseDetail(batchId: string) {
  navigate({ name: "release-detail", batchId });
}

function openReleasesForVersion(version: SoftwareVersion) {
  navigate({ name: "releases", softwareId: version.software_id, versionId: version.id });
}

async function onVersionDeleted() {
  notice.value = "版本已删除。";
  await Promise.all([loadAllVersions(), loadData()]);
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
  notice.value = "软件已保存。";
  resetTo({ name: "library" });
}

function openServerCreate() {
  navigate({ name: "server-create" });
}

function openServerEdit(server: Server) {
  navigate({ name: "server-edit", server });
}

async function onServerSaved() {
  notice.value = "服务器已保存。";
  resetTo({ name: "servers" });
}

async function onServerDeleted() {
  notice.value = "服务器已删除。";
  await loadData();
}

onMounted(async () => {
  document.addEventListener("click", onDocumentClick);
  window.addEventListener("mousedown", onMouseBackDown);
  window.addEventListener("mouseup", onMouseBackUp);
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
  window.removeEventListener("mousedown", onMouseBackDown);
  window.removeEventListener("mouseup", onMouseBackUp);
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
      <p v-if="notice" class="toast" role="status">{{ notice }}</p>
    </Transition>

    <main class="content">
      <div v-if="booting" class="empty-state">正在启动…</div>
      <LoginView v-else-if="!authenticated" @authenticated="onAuthenticated" @notify="notice = $event" />
      <Transition v-else name="page" mode="out-in">
        <SoftwareForm
          v-if="view.name === 'create' || view.name === 'edit'"
          :key="view.name === 'edit' ? `edit-${view.software.id}` : 'create'"
          :software="view.name === 'edit' ? view.software : undefined"
          :servers="servers"
          @cancel="back()"
          @saved="onSaved"
        />
        <VersionForm
          v-else-if="view.name === 'version-create'"
          key="version-create"
          :softwares="softwares"
          :initial-software-id="view.softwareId"
          @cancel="onVersionCancel"
          @saved="onVersionSaved"
        />
        <ServerForm
          v-else-if="view.name === 'server-create' || view.name === 'server-edit'"
          :key="view.name === 'server-edit' ? `server-edit-${view.server.id}` : 'server-create'"
          :server="view.name === 'server-edit' ? view.server : undefined"
          @cancel="back()"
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
        <VersionList
          v-else-if="view.name === 'versions'"
          key="versions"
          :softwares="softwares"
          :software-filter-id="versionFilterId"
          :context-software-id="selectedSoftware?.id ?? null"
          :versions="versions"
          :loading="versionsLoading"
          :error="versionsError"
          @back="back()"
          @refresh="refreshVersions"
          @create="showVersionCreate"
          @deleted="onVersionDeleted"
          @filter-change="onVersionFilterChange"
          @release="openReleaseCreate"
          @releases="openReleasesForVersion"
          @open-release="openReleaseDetail"
        />
        <ReleaseForm
          v-else-if="view.name === 'release-create'"
          key="release-create"
          :software="view.software"
          :version="view.version"
          :servers="servers"
          @cancel="back()"
          @submitted="onReleaseSubmitted"
        />
        <ReleaseDetail
          v-else-if="view.name === 'release-detail'"
          :key="`release-${view.batchId}`"
          :batch-id="view.batchId"
          @back="back()"
        />
        <ReleaseList
          v-else-if="view.name === 'releases'"
          :key="`releases-${view.softwareId}-${view.versionId}`"
          :softwares="softwares"
          :initial-software-id="view.softwareId"
          :initial-version-id="view.versionId"
          @back="back()"
          @open="openReleaseDetail"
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
          @versions="openVersions"
        />
      </Transition>
    </main>
  </div>
</template>
