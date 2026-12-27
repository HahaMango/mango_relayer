<script setup lang="ts">
import type { Software } from "../api/types";
import PageCrumb from "../components/PageCrumb.vue";

defineProps<{
  softwares: Software[];
  loading: boolean;
  error: string;
}>();

const emit = defineEmits<{
  refresh: [];
  create: [];
  edit: [software: Software];
  versions: [software: Software];
}>();

function modeLabel(mode: Software["deploy_mode"]): string {
  return mode === "auto" ? "自动部署" : "手动部署";
}

function versionLabel(software: Software): string {
  return software.version_count > 0 && software.latest_version
    ? software.latest_version
    : "暂无版本";
}

function formatTime(value: string): string {
  const normalized = value.includes("T") ? value : value.replace(" ", "T");
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", { hour12: false });
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <PageCrumb />
      <div class="actions">
        <button class="btn" type="button" :disabled="loading" @click="emit('refresh')">刷新</button>
        <button class="btn primary" type="button" @click="emit('create')">＋ 新建软件</button>
      </div>
    </div>

    <div class="title-row">
      <div>
        <h1>软件库</h1>
      </div>
      <span class="badge ok">云端 API</span>
    </div>

    <p v-if="error" class="error banner" role="alert">{{ error }}</p>

    <div v-if="loading" class="empty-state">正在加载软件库…</div>
    <div v-else class="software-grid">
      <article
        v-for="software in softwares"
        :key="software.id"
        class="software-card"
        role="button"
        tabindex="0"
        @click="emit('versions', software)"
        @keydown.enter="emit('versions', software)"
        @keydown.space.prevent="emit('versions', software)"
      >
        <div class="software-top">
          <span class="software-icon">{{ software.name.slice(0, 1).toUpperCase() }}</span>
          <span class="software-info">
            <b>{{ software.name }}</b>
            <small>{{ software.software_key }}</small>
          </span>
          <span class="software-actions">
            <span class="badge ok">已创建</span>
            <button
              class="btn card-edit"
              type="button"
              @click.stop="emit('edit', software)"
              @keydown.enter.stop
              @keydown.space.stop
            >
              编辑
            </button>
          </span>
        </div>
        <p>{{ software.description || "暂无说明" }}</p>
        <div class="software-stats">
          <span><b>{{ software.version_count }}</b> 个版本</span>
          <span>最新版本 <b>{{ versionLabel(software) }}</b></span>
          <span>部署模式 <b>{{ modeLabel(software.deploy_mode) }}</b></span>
          <span>服务器 <b>{{ software.server_count }}</b> 台</span>
        </div>
        <div class="time-row">
          <span>创建于 <b>{{ formatTime(software.created_at) }}</b></span>
          <span>更新于 <b>{{ formatTime(software.updated_at) }}</b></span>
        </div>
      </article>

      <button class="software-card add" type="button" @click="emit('create')">
        <span>
          <b>＋ 新建软件</b>
          <small>新建软件后即可添加版本</small>
        </span>
      </button>
    </div>

    <div class="footnote">
      <span>已加载 {{ softwares.length }} 个软件</span>
      <span>点击软件卡片管理版本</span>
    </div>
  </section>
</template>
