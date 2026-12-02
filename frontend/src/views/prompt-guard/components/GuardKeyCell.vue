<script setup lang="ts">
// Key 名称是当前名称，仅用于辨认；Key 已删除或未命名时只显示 ID。
defineProps<{ id: string, name?: string | null }>()
</script>

<template>
  <span class="block min-w-0">
    <span v-if="name" class="block truncate" :title="name">{{ name }}</span>
    <span class="block truncate font-mono" :class="name ? 'text-z-xs text-z-text-tertiary' : ''" :title="id">{{ id }}</span>
  </span>
</template>
