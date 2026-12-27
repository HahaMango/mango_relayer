<script setup lang="ts">
import { computed, inject } from "vue";
import { breadcrumbKey } from "../breadcrumb";

const crumbs = inject(breadcrumbKey, computed(() => []));
</script>

<template>
  <nav class="crumb" aria-label="面包屑">
    <template v-for="(item, index) in crumbs" :key="index">
      <span v-if="index > 0" class="crumb-sep">/</span>
      <button v-if="item.go" class="crumb-link" type="button" @click="item.go">{{ item.label }}</button>
      <span v-else :class="{ current: index === crumbs.length - 1 }">{{ item.label }}</span>
    </template>
  </nav>
</template>
