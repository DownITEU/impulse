<script setup lang="ts">
import { TwBadge, TwButton, TwEmpty, TwEyebrow, TwIcon, TwInput, TwListRow, TwSwitch } from '@tweak/ui';
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue';
import type { MapPick } from '@/api';
import { useT } from '@/i18n/texts';
import WindowList from '@/shared/WindowList.vue';
import type { IconReader } from '../renderer/symbols';
import { checkbox } from './checkbox';
import Groups from './Groups.vue';
import type { Listing } from './listing';
import PinList from './PinList.vue';
import { caption, choices } from './views';

const props = defineProps<{ list: Listing; dock: boolean; selected?: number; read?: IconReader }>();
defineEmits<{ close: []; choose: [id: number] }>();
const { scene, current, query, results, manage, scope, hidden, handles, scroll, send } = props.list;
const t = useT();
const picking = ref(false);
const options = computed(() => choices(t, current.value));
const name = computed(() => caption(t, current.value, handles.value.length));
const search = computed(() => scope.value ? t('panel-map-search-in') : t('panel-map-search'));
const percent = computed(() => {
    const [done, total] = current.value.tally;
    return total ? 100 * done / total : 0;
});
const body = useTemplateRef('body');
function restore() {
    if (body.value) body.value.scrollTop = scroll.value.y;
}
onMounted(restore);
watch([picking, scroll], restore, { flush: 'post' });
function choose(view: MapPick) {
    picking.value = false;
    send({type:'view',view});
}
function toggle(shown: boolean) {
    if (!scope.value) return;
    const [category, group] = scope.value.at;
    send({ type:'group', category, group, shown });
}
function only() {
    if (!scope.value) return;
    const [category, group] = scope.value.at;
    send({ type:'show_only', category, group });
}
</script>

<template>
    <div class="flex min-h-0 flex-1 flex-col">
        <div class="flex min-h-11 shrink-0 items-center gap-u-2 px-u-3 pt-u-1">
            <TwButton v-if="picking" variant="ghost" text="name" icon="icon-[lucide--arrow-left]" class="min-h-11 flex-1 justify-start!" :label="t('panel-map-view')" @click="picking = false" />
            <TwButton v-else-if="scope" variant="ghost" text="name" icon="icon-[lucide--chevron-left]" class="min-h-11 flex-1 justify-start! px-u-1!" wrap @click="send({type:'scope',group:null})">
                <span class="min-w-0 text-fg-2">{{ scene.categories[scope.at[0]]!.name }} / <span class="text-fg-1">{{ scope.name }}</span></span>
            </TwButton>
            <slot v-else name="title"><h2 class="type-lead min-w-0 flex-1 truncate text-fg-1">{{ scene.name }}</h2></slot>
            <TwButton v-if="!dock" size="lg" variant="ghost" square class="min-h-11 min-w-11" icon="icon-[lucide--x]" :aria-label="t('panel-drawer-close')" @click="$emit('close')" />
        </div>
        <div v-if="picking" class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-u-2 pb-u-3">
            <WindowList v-slot="{item}" :items="options" :estimate="48" :can-focus="item => !!item.pick" recycle>
                <TwListRow v-if="item.pick" as="button" :selected="item.selected" :title="item.name" flush dense class="min-h-11" @click="choose(item.pick)">
                    <template #actions><TwIcon v-if="item.selected" class="shrink-0 text-accent-ink" name="icon-[lucide--check]" /></template>
                </TwListRow>
                <TwEyebrow v-else class="block px-u-4 pt-u-4 pb-u-1.5 break-words">{{ item.name }}</TwEyebrow>
            </WindowList>
        </div>
        <template v-else>
            <div class="shrink-0 px-u-3 py-u-2">
                <TwInput v-model="query" size="lg" type="search" maxlength="80" clear :placeholder="search" :aria-label="search">
                    <template #leading><TwIcon name="icon-[lucide--search]" class="text-fg-3" /></template>
                </TwInput>
            </div>
            <div ref="body" class="min-h-0 flex-1 overflow-y-auto overscroll-contain pb-u-3" @scroll.passive="scroll.y = body!.scrollTop">
                <div class="flex flex-col gap-u-1 border-b border-stroke-1 px-u-3 pb-u-2">
                    <div v-if="scope" class="flex items-center justify-between gap-u-2">
                        <TwSwitch class="min-h-11 w-auto! gap-u-2!" :label="t('panel-map-on-map')" :model-value="!hidden.has(scope.index)" @update:model-value="toggle" />
                        <TwButton class="min-h-11" variant="ghost" tone="accent" wrap :label="t('panel-map-show-only')" @click="only" />
                    </div>
                    <div class="flex items-center gap-u-2">
                        <TwEyebrow>{{ t('panel-map-view') }}</TwEyebrow>
                        <TwButton variant="outline" text="name" class="min-h-11 min-w-0 flex-1" icon-end="icon-[lucide--chevron-down]" @click="picking = true">
                            <span class="flex-1 truncate text-start">{{ name }}</span>
                            <TwBadge v-if="current.changed" tone="accent" :label="t('panel-map-changed')" />
                        </TwButton>
                    </div>
                    <div class="type-meta mt-u-2 flex items-center justify-between gap-u-2 text-fg-3">
                        <span class="truncate">{{ scope ? t('panel-map-found-in', {group:scope.name}) : t('panel-map-found') }}</span>
                        <span class="shrink-0 tabular-nums" :class="current.tally[0] > 0 && 'text-accent-ink'">{{ t('panel-map-progress', {done:current.tally[0],total:current.tally[1],percent:Math.round(percent)}) }}</span>
                    </div>
                    <div class="mb-u-2 h-1 overflow-hidden rounded-full bg-stroke-1">
                        <div class="h-full bg-accent" :style="{width:`${percent}%`}" />
                    </div>
                    <div v-if="!scope" class="flex gap-u-1">
                        <TwButton v-for="flat in [false,true]" :key="Number(flat)" class="min-h-11 min-w-0 flex-1" wrap
                            :tone="results === flat ? 'accent' : 'neutral'" :variant="results === flat ? 'soft' : 'ghost'" :aria-pressed="results === flat"
                            :label="flat ? t('panel-map-browse') : t('panel-map-groups')" @click="results = flat; manage = false" />
                        <TwButton v-if="!results" variant="ghost" square size="lg" class="min-h-11 min-w-11" :pressed="manage"
                            :aria-label="manage ? t('panel-map-matches') : t('panel-map-manage')" :icon="manage ? 'icon-[lucide--eye]' : 'icon-[lucide--eye-off]'" @click="manage = !manage" />
                    </div>
                    <TwEyebrow v-else>{{ t('panel-map-browse') }} · {{ handles.length }}</TwEyebrow>
                    <TwButton v-if="current.teleports" v-bind="checkbox(current.teleport_only)" variant="ghost" wrap class="min-h-11 justify-start! px-0!"
                        :label="t('panel-map-teleportable')" @click="send({type:'teleport_only',on:!current.teleport_only})" />
                </div>
                <Groups v-if="!results && !scope" :list :selected :read @choose="$emit('choose',$event)" />
                <PinList v-else-if="handles.length" :ids="handles" :scene :list :selected @choose="$emit('choose',$event)" />
                <TwEmpty v-else :title="t('panel-map-empty')" />
            </div>
        </template>
    </div>
</template>
