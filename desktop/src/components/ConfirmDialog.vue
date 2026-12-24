<script setup lang="ts">
defineProps<{
  title: string;
  message: string;
  confirmText?: string;
  cancelText?: string;
  danger?: boolean;
}>();

const emit = defineEmits<{
  confirm: [];
  cancel: [];
}>();
</script>

<template>
  <div class="modal-mask" @click.self="emit('cancel')">
    <div class="modal-card confirm-card" role="dialog" aria-modal="true" :aria-label="title">
      <div class="modal-head">
        <h3>{{ title }}</h3>
        <button class="modal-close" type="button" aria-label="关闭" @click="emit('cancel')">×</button>
      </div>
      <p class="confirm-message">{{ message }}</p>
      <div class="modal-actions">
        <span class="modal-spacer"></span>
        <button class="btn" type="button" @click="emit('cancel')">{{ cancelText ?? "取消" }}</button>
        <button
          class="btn"
          :class="danger ? 'danger' : 'primary'"
          type="button"
          @click="emit('confirm')"
        >
          {{ confirmText ?? "确定" }}
        </button>
      </div>
    </div>
  </div>
</template>
