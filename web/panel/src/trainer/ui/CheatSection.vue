<script setup lang="ts">
import { TwCollapsible, TwIcon } from '@tweak/ui';
import { computed } from 'vue';

import { useT } from '@/i18n/texts';
import type { Ready, Values } from '@/session/state';

import { countToggles, type Shown } from '../model/sections';
import CheatLines from './CheatLines.vue';

/** A section as the app named it; a search keeps every section and fold open. */
const props = defineProps<{
    shown: Shown;
    ready: Ready;
    sheet: number;
    values: Values | null;
    query: string;
    online: boolean;
    live: boolean;
    /** The folds the user toggled, by key; kept by the sheet, so a search does not lose them. */
    folds: Record<string, boolean>;
}>();
const emit = defineEmits<{ fold: [key: string, open: boolean] }>();

const t = useT();
const open = computed({
    get: () => props.query !== '' || (props.folds[props.shown.section.key] ?? true),
    set: (next: boolean) => emit('fold', props.shown.section.key, next),
});
const count = computed(() => String(props.shown.cheats.length).padStart(2, '0'));
const on = computed(() => countToggles(props.ready, props.values, props.shown.cheats));
</script>

<template>
    <TwCollapsible v-model:open="open" :disabled="query !== ''" :title="shown.section.name" :count as="section">
        <template v-if="shown.section.pinned" #leading>
            <TwIcon name="icon-[lucide--pin]" class="shrink-0 text-accent-ink" />
        </template>
        <template v-if="on.toggles" #aside>{{ t('panel-session-on', on) }}</template>
        <CheatLines
            v-bind="{ ready, sheet, values, query, online, live, folds }"
            :nodes="shown.nodes"
            @fold="(key, next) => emit('fold', key, next)" />
    </TwCollapsible>
</template>
