<script setup lang="ts">
import { TwButton, TwChipRow } from '@tweak/ui';
import { useTemplateRef, watch } from 'vue';

const props = defineProps<{ tabs: { maps: string[]; chosen: number } }>();
defineEmits<{ choose: [map: number] }>();

const row = useTemplateRef('row');
watch([row, () => props.tabs], ([strip], _, cleanup) => {
    if (!strip) return;
    const el: HTMLElement = strip.$el;
    const observer = new ResizeObserver(() => {
        el.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    });
    observer.observe(el);
    cleanup(() => observer.disconnect());
}, { flush: 'post' });
</script>

<template>
    <TwChipRow ref="row" class="min-w-0 flex-1 px-0!">
        <TwButton v-for="(name, i) in tabs.maps" :key="i" size="sm" :tone="i === tabs.chosen ? 'accent' : 'neutral'" :variant="i === tabs.chosen ? 'soft' : 'outline'"
            :aria-pressed="i === tabs.chosen" :label="name" @click="$emit('choose', i)" />
    </TwChipRow>
</template>
