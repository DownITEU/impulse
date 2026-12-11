<script setup lang="ts">
import { TwCollapsible } from '@tweak/ui';

import { useT } from '@/i18n/texts';
import type { Ready, Values } from '@/session/state';

import type { GroupNode, Node, UnsupportedNode } from '../model/sections';
import CheatItem from './CheatItem.vue';

/** The lines of a section or a group, in order: rows, deeper groups and unsupported folds, each fold by its key. */
const props = defineProps<{
    nodes: Node[];
    ready: Ready;
    sheet: number;
    values: Values | null;
    query: string;
    online: boolean;
    live: boolean;
    /** The folds the user toggled, by key; a search keeps every one open. */
    folds: Record<string, boolean>;
}>();
const emit = defineEmits<{ fold: [key: string, open: boolean] }>();

const t = useT();
const isOpen = (node: GroupNode | UnsupportedNode) =>
    props.query !== '' || (props.folds[node.key] ?? node.kind === 'group');
const title = (node: GroupNode | UnsupportedNode) =>
    node.kind === 'group'
        ? node.name
        : props.query !== ''
          ? t('panel-section-unsupported-found', { count: node.nodes.length })
          : t('panel-section-unsupported', { count: node.nodes.length, kinds: node.kinds });
</script>

<template>
    <ul class="flex flex-col divide-y divide-stroke-1">
        <template v-for="node in nodes" :key="node.kind === 'row' ? node.cheat : node.key">
            <CheatItem
                v-if="node.kind === 'row'"
                :cheats="ready.cheats"
                :cheat="node.cheat"
                :sheet
                :level="node.level"
                :values
                :query
                :online
                :live />
            <li v-else>
                <TwCollapsible
                    :inline="node.kind === 'unsupported'"
                    :open="isOpen(node)"
                    :disabled="query !== ''"
                    :title="title(node)"
                    :level="node.level"
                    @update:open="emit('fold', node.key, $event)">
                    <CheatLines v-bind="{ ready, sheet, values, query, online, live, folds }" :nodes="node.nodes" @fold="(key, open) => emit('fold', key, open)" />
                </TwCollapsible>
            </li>
        </template>
    </ul>
</template>
