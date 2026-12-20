<script setup lang="ts">
import { TwButton, TwEmpty, TwIcon, TwListRow } from '@tweak/ui';
import { useT } from '@/i18n/texts';
import WindowList from '@/shared/WindowList.vue';
import GroupIcon from '../renderer/GroupIcon.vue';
import type { IconReader } from '../renderer/symbols';
import { checkbox } from './checkbox';
import { type Category, type Listing, tally } from './listing';

const props = defineProps<{ list: Listing; read?: IconReader; selected?: number }>();
defineEmits<{ choose: [id: number] }>();
const { current, rows, folded, hidden, send, scene, found } = props.list;
const t = useT();
const canFocus = () => true;
function title(category: Category, name: string) {
    if (category === 'mine') return t('panel-map-my-pins');
    return category === 'packs' ? t('panel-map-pack-pins') : name;
}
function fold(category: Category) {
    if (!folded.delete(category)) folded.add(category);
}
function show(category: Category, shown: boolean) {
    if (category === 'mine') send({type:'pins', shown});
    else if (typeof category === 'number') send({type:'category', category, shown});
}
</script>

<template>
    <WindowList v-if="rows.length" v-slot="{item}" :items="rows" :estimate="44" :can-focus="canFocus" recycle>
        <div v-if="'category' in item" class="flex items-center px-u-1">
            <TwButton v-if="item.category !== 'packs'" v-bind="checkbox(item.checked)" variant="ghost" square size="lg" class="min-h-11 min-w-11"
                :aria-label="title(item.category, item.name)"
                @click="show(item.category, item.checked !== true)" />
            <TwButton text="name" variant="ghost" class="min-h-11 min-w-0 flex-1 ps-0!" :aria-expanded="!folded.has(item.category)"
                :icon-end="folded.has(item.category) ? 'icon-[lucide--chevron-right]' : 'icon-[lucide--chevron-down]'" @click="fold(item.category)">
                <span class="flex-1 truncate text-start">{{ title(item.category, item.name) }}</span>
                <span class="type-meta text-fg-3 tabular-nums">{{ item.count }}</span>
            </TwButton>
        </div>
        <TwListRow v-else-if="'pin' in item" as="button" dense :selected="selected === item.pin" :title="scene.pins[item.pin]!.name" @click="$emit('choose',item.pin)">
            <template #leading><TwIcon v-if="found.has(item.pin)" name="icon-[lucide--circle-check]" class="text-accent-ink" /></template>
        </TwListRow>
        <div v-else class="grid grid-cols-2 gap-x-u-1 px-u-2">
            <TwButton v-for="cell in item.pair" :key="cell.index" variant="ghost" text="name" wrap class="min-h-11 min-w-0 gap-u-1.5! px-u-1.5!"
                :class="hidden.has(cell.index) && 'opacity-60'" :aria-label="cell.name" @click="send({type:'scope', group:cell.at})">
                <GroupIcon :read :icon="cell.icon" :color="cell.color" />
                <span class="min-w-0 flex-1 text-start">
                    <span class="line-clamp-2 whitespace-normal [overflow-wrap:anywhere]">{{ cell.name }}</span>
                    <span class="type-meta block text-fg-3 tabular-nums">{{ tally(current.groups[cell.index]!) }}</span>
                </span>
                <TwIcon v-if="hidden.has(cell.index)" name="icon-[lucide--eye-off]" class="shrink-0 text-fg-3" />
            </TwButton>
        </div>
    </WindowList>
    <TwEmpty v-else :title="t('panel-map-empty')" />
</template>
