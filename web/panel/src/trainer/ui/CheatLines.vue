<script setup lang="ts">
import { TwCollapsible } from '@tweak/ui';
import { computed } from 'vue';

import { useT } from '@/i18n/texts';
import type { Ready, Values } from '@/session/state';
import WindowList from '@/shared/WindowList.vue';

import { countToggles, displayed, enabled, interactive, type LineItem, type Shown } from '../model/sections';
import CheatItem from './CheatItem.vue';
import CheatSection from './CheatSection.vue';

const props = defineProps<{
    column: Shown[];
    ready: Ready;
    sheet: number;
    values: Values | null;
    query: string;
    online: boolean;
    live: boolean;
    folds: Record<string, boolean>;
    drafts: ReadonlyMap<number, number | string>;
}>();
const emit = defineEmits<{
    fold: [key: string, open: boolean];
    stage: [cheat: number, value: number | string | null | undefined];
}>();
const t = useT();
const items = computed(() => displayed(props.column, props.folds, !!props.query));
const reports = computed(() => ({
    sent: new Map(props.values?.sent),
    refused: new Map(props.values?.refused),
    reported: new Map(props.values?.reported),
}));
const totals = computed(() => new Map(props.column.map((one) => [one.section.key, countToggles(props.ready, props.values, one.cheats, reports.value.reported)])));

function canFocus(item: LineItem) {
    if (item.kind !== 'row') return !props.query;
    const row = props.ready.cheats[item.cheat]!;
    if (row.pinnable && props.online) return true;
    if (!enabled(row, item.cheat, props.live, props.values)) return false;
    return row.actions.length > 0 || interactive(row.control);
}
</script>

<template>
    <WindowList v-slot="{ item, index }" :items :can-focus="canFocus" :estimate="64">
        <CheatSection
            v-if="item.kind === 'section'"
            :class="index && 'border-t border-panel-stroke'"
            :shown="item.shown"
            :on="totals.get(item.shown.section.key)!"
            :open="item.open"
            :disabled="query !== ''"
            @update:open="emit('fold', item.shown.section.key, $event)" />
        <TwCollapsible
            v-else-if="item.kind === 'fold'"
            :inline="item.node.kind === 'unsupported'"
            :open="item.open"
            :disabled="query !== ''"
            :title="item.node.kind === 'group' ? item.node.name : query ? t('panel-section-unsupported-found', { count: item.node.nodes.length }) : t('panel-section-unsupported', { count: item.node.nodes.length, kinds: item.node.kinds })"
            :level="item.node.level"
            @update:open="emit('fold', item.node.key, $event)" />
        <CheatItem
            v-else
            :key="sheet"
            :class="items[index + 1]?.kind !== 'section' && index + 1 < items.length && 'border-b border-stroke-1'"
            :cheats="ready.cheats"
            :cheat="item.cheat"
            :sheet
            :level="item.level"
            :values
            :reports
            :query
            :online
            :live
            :draft="drafts.get(item.cheat) ?? null"
            @update:draft="emit('stage', item.cheat, $event)" />
    </WindowList>
</template>
