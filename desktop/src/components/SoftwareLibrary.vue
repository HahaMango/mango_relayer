<script setup lang="ts">
import type { Software } from "../api/types";

defineProps<{
  softwares: Software[];
  loading: boolean;
  error: string;
}>();

const emit = defineEmits<{
  refresh: [];
  create: [];
  edit: [software: Software];
}>();

function modeLabel(mode: Software["deploy_mode"]): string {
  return mode === "auto" ? "自动部署" : "手动部署";
}

function versionLabel(software: Software): string {
  return software.version_count > 0 && software.latest_version
    ? software.latest_version
    : "暂无版本";
}
</script>

<template>
  <section class="page">
    <div class="toolbar">
      <div class="crumb">工作区 / 软件库</div>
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
        @click="emit('edit', software)"
        @keydown.enter="emit('edit', software)"
        @keydown.space.prevent="emit('edit', software)"
      >
        <div class="software-top">
          <span class="software-icon">{{ software.name.slice(0, 1).toUpperCase() }}</span>
          <span class="software-info">
            <b>{{ software.name }}</b>
            <small>{{ software.software_key }}</small>
          </span>
          <span class="software-actions">
            <span class="badge ok">已创建</span>
          </span>
        </div>
        <p>{{ software.description || "暂无说明" }}</p>
        <div class="software-stats">
          <span><b>{{ software.version_count }}</b> 个版本</span>
          <span>最新版本 <b>{{ versionLabel(software) }}</b></span>
          <span>部署模式 <b>{{ modeLabel(software.deploy_mode) }}</b></span>
          <span>服务器 <b>{{ software.server_count }}</b> 台</span>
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
      <span>版本管理功能暂未开放</span>
    </div>
  </section>
</template>
