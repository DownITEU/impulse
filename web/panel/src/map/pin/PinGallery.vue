<script setup lang="ts">
import { TwButton } from '@tweak/ui';
import { ref } from 'vue';
import { useT } from '@/i18n/texts';
import type { MapResources } from '@/session/map';
import PinPhoto from './PinPhoto.vue';

defineProps<{ pin: number; pictures: number; resources: MapResources }>();
const item = ref(0);
const t = useT();
</script>

<template>
    <div class="tw-panel overflow-hidden rounded-lg">
        <div :key="item" class="relative flex aspect-video max-h-[40dvh] w-full items-center justify-center bg-page">
            <PinPhoto :pin :item :resources />
        </div>
        <div v-if="pictures > 1" class="flex items-center justify-between px-u-1">
            <TwButton size="lg" variant="ghost" square class="min-h-11 min-w-11" icon="icon-[lucide--chevron-left]" :aria-label="t('panel-map-previous')" :disabled="item === 0" @click="item--" />
            <span class="type-meta text-fg-2 tabular-nums">{{ item + 1 }} / {{ pictures }}</span>
            <TwButton size="lg" variant="ghost" square class="min-h-11 min-w-11" icon="icon-[lucide--chevron-right]" :aria-label="t('panel-map-next')" :disabled="item + 1 === pictures" @click="item++" />
        </div>
    </div>
</template>
