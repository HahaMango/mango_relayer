<script setup lang="ts" generic="T extends string | number | null">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

const props = withDefaults(
  defineProps<{
    modelValue: T;
    options: { label: string; value: T }[];
    placeholder?: string;
    disabled?: boolean;
  }>(),
  { placeholder: "", disabled: false },
);

const emit = defineEmits<{
  "update:modelValue": [value: T];
}>();

const open = ref(false);
const root = ref<HTMLElement | null>(null);

const selected = computed(
  () => props.options.find((option) => option.value === props.modelValue) ?? null,
);

function choose(value: T) {
  emit("update:modelValue", value);
  open.value = false;
}

function toggle() {
  if (props.disabled) return;
  open.value = !open.value;
}

function onDocumentClick(event: MouseEvent) {
  if (!root.value?.contains(event.target as Node)) {
    open.value = false;
  }
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") open.value = false;
}

onMounted(() => {
  document.addEventListener("mousedown", onDocumentClick);
  document.addEventListener("keydown", onDocumentKeydown);
});

onBeforeUnmount(() => {
  document.removeEventListener("mousedown", onDocumentClick);
  document.removeEventListener("keydown", onDocumentKeydown);
});
</script>

<template>
  <div ref="root" class="select-menu filter-select" :class="{ open }">
    <button
      type="button"
      class="input software-select"
      :disabled="disabled"
      aria-haspopup="listbox"
      :aria-expanded="open"
      @click="toggle"
    >
      <span class="select-value" :class="{ placeholder: !selected }">
        {{ selected ? selected.label : placeholder }}
      </span>
      <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
        <path d="m4 6 4 4 4-4" />
      </svg>
    </button>
    <Transition name="menu-pop">
      <div v-if="open" class="select-pop" role="listbox">
        <button
          v-for="option in options"
          :key="String(option.value)"
          type="button"
          class="select-option"
          :class="{ active: option.value === modelValue }"
          role="option"
          :aria-selected="option.value === modelValue"
          @click="choose(option.value)"
        >
          {{ option.label }}
        </button>
      </div>
    </Transition>
  </div>
</template>
