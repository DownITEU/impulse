<script setup lang="ts">
import { TwButton, TwCallout, TwChipRow, TwEmpty, TwIconTile, TwInput, TwSpinner } from '@tweak/ui';
import { computed, reactive, ref, watch } from 'vue';

import { useT } from '@/i18n/texts';
import { countMods, type Trainer, type Values } from '@/session/state';
import { send } from '@/session/store';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';
import { useDialogs } from '@/shared/dialogs';
import { useTwoColumns, useWide } from '@/shared/wide';

import { glyphOf } from '../model/collections';
import { countRefused } from '../model/refused';
import { columns, countShown, enabled, outline, shownSections } from '../model/sections';
import CheatLines from './CheatLines.vue';
import CollectDialog from './CollectDialog.vue';
import CollectionsDialog from './CollectionsDialog.vue';

/** The open game's trainer: collections, search and Reset over its sections. */
const props = defineProps<{
    trainer: Trainer;
    values: Values | null;
    online: boolean;
    live: boolean;
}>();

const t = useT();
const query = ref('');
// Device-local: what the user opened or closed, by fold key; lost with the page.
const folds = reactive<Record<string, boolean>>({});
// A search holds every fold open: its updates are not the user's.
function fold(key: string, open: boolean): void {
    if (query.value.trim() === '') folds[key] = open;
}
// The sheet Reset was asked over: if it changed since, the app refuses it.
const asked = ref(props.trainer.sheet);
function askReset(): void {
    asked.value = props.trainer.sheet;
    dialog.value = 'reset';
}
const { open: dialog, model } = useDialogs<'collections' | 'collect' | 'reset'>();
const [collections, collect, reset] = [model('collections'), model('collect'), model('reset')];
// Reset off a live run forgets the kept values instead: the question goes with the run.
watch(
    () => props.live,
    (live) => {
        if (!live && dialog.value === 'reset') dialog.value = null;
    },
);

const ready = computed(() => (props.trainer.trainer.state === 'ready' ? props.trainer.trainer : null));
const mods = computed(() => (ready.value ? countMods(ready.value) : 0));
const drafts = reactive(new Map<number, number | string>());
function stage(cheat: number, value: number | string | null | undefined) {
    if (value == null) drafts.delete(cheat);
    else drafts.set(cheat, value);
}
// A staged value may be offscreen when the run stops or the original value changes.
watch([() => props.trainer.sheet, () => props.values, () => props.live], ([sheet, values, live], [old, previous]) => {
    if (sheet !== old || !live) return drafts.clear();
    for (const cheat of drafts.keys()) {
        const row = ready.value?.cheats[cheat];
        const control = row?.control;
        const kept =
            control?.kind === 'number'
                ? control.once || control.add || values?.values[cheat] === drafts.get(cheat) || values?.values[cheat] === previous?.values[cheat]
                : control?.kind === 'text' || (control?.kind === 'selection' && control.apply);
        if (!row || !kept || !enabled(row, cheat, live, values)) drafts.delete(cheat);
    }
});
const outlined = computed(() => (ready.value ? outline(ready.value) : []));
const shown = computed(() => (ready.value ? shownSections(outlined.value, ready.value, query.value.trim()) : []));
const matches = computed(() => countShown(shown.value));
const refused = computed(() => (ready.value ? countRefused(ready.value, props.values) : 0));
const wide = useWide();
const two = useTwoColumns();
// Stack the same two lists on narrow screens so resizing never moves a focused editor between parents.
const sides = computed(() => columns(shown.value).filter((side) => side.length > 0));
// Search leads a wide sheet, the collections a phone's; the DOM order follows, so focus does too.
const rows = computed(() => (wide.value ? (['search', 'actions'] as const) : (['actions', 'search'] as const)));
// Stays put on a wide sheet; scrolls with the collections on a phone's, where the row is short.
const collectButton = computed(() => ({
    variant: 'outline' as const,
    icon: 'icon-[lucide--plus]',
    label: t('panel-actions-collect'),
    disabled: !props.online || !props.live || !props.values?.can_collect,
    'aria-haspopup': 'dialog' as const,
}));
</script>

<template>
    <TwEmpty
        v-if="trainer.trainer.state === 'none'"
        icon="icon-[lucide--package-open]"
        :title="t('panel-sheet-none')"
        :description="t('panel-sheet-none-body')" />
    <TwEmpty v-else-if="trainer.trainer.state === 'pending'" :title="t('panel-sheet-pending')">
        <template #leading>
            <TwIconTile size="lg"><TwSpinner /></TwIconTile>
        </template>
    </TwEmpty>
    <TwEmpty
        v-else-if="trainer.trainer.state === 'failed'"
        icon="icon-[lucide--cloud-off]"
        :title="t('panel-sheet-failed')"
        :description="trainer.trainer.why" />
    <div v-else-if="ready" class="flex flex-col pb-u-6">
        <div v-if="refused > 0" :class="wide ? 'px-u-6 pt-u-4' : 'px-u-4 pt-u-3'">
            <TwCallout
                tone="warning"
                icon="icon-[lucide--triangle-alert]"
                :title="t('panel-sheet-refused', { count: refused })"
                :description="t('panel-sheet-refused-body')" />
        </div>
        <div class="flex flex-col gap-u-3" :class="wide ? 'pb-u-4' : 'py-u-3'">
            <!-- The layers button stays put, the collections scroll. -->
            <div
                v-for="row in rows"
                :key="row"
                class="flex items-center gap-u-2"
                :class="row === 'search' ? (wide ? 'px-u-6' : 'px-u-4') : wide ? 'pl-u-6 pr-u-2' : 'pl-u-4'">
                <template v-if="row === 'search'">
                    <TwInput
                        v-model="query"
                        type="search"
                        :placeholder="t('panel-sheet-search')"
                        :aria-label="t('panel-sheet-search')"
                        clear
                        size="lg"
                        class="flex-1">
                        <template #leading><span class="font-bold text-accent-ink" aria-hidden="true">/</span></template>
                        <template #trailing>
                            <span class="type-meta whitespace-nowrap tabular-nums" aria-live="polite">
                                {{ query.trim() ? t('panel-sheet-matches', { count: matches }) : t('panel-section-mods', { count: mods }) }}
                            </span>
                        </template>
                    </TwInput>
                    <TwButton
                        variant="outline"
                        tone="danger"
                        size="lg"
                        icon="icon-[lucide--rotate-ccw]"
                        :label="t('panel-actions-reset')"
                        :disabled="!online || !live || !values?.can_reset"
                        aria-haspopup="dialog"
                        @click="askReset" />
                </template>
                <template v-else>
                    <TwButton
                        variant="outline"
                        square
                        icon="icon-[lucide--layers]"
                        :aria-label="t('panel-collections-title')"
                        aria-haspopup="dialog"
                        @click="dialog = 'collections'" />
                    <TwButton v-if="wide" v-bind="collectButton" @click="dialog = 'collect'" />
                    <TwChipRow v-if="!wide || ready.collections.length" class="min-w-0 flex-1">
                        <TwButton v-if="!wide" v-bind="collectButton" @click="dialog = 'collect'" />
                        <TwButton
                            v-for="(collection, index) in ready.collections"
                            :key="index"
                            variant="soft"
                            :icon="glyphOf(collection.icon)"
                            :label="collection.name"
                            truncate
                            class="max-w-42"
                            :disabled="!live"
                            @click="send({ type: 'apply', sheet: trainer.sheet, collection: index })" />
                    </TwChipRow>
                </template>
            </div>
        </div>
        <div v-if="!live" :class="wide ? 'px-u-6 pb-u-4' : 'px-u-4 pb-u-3'">
            <TwCallout icon="icon-[lucide--lock]" :description="t('panel-sheet-start-first')" />
        </div>
        <TwEmpty v-if="shown.length === 0 && query.trim()" :title="t('panel-sheet-no-match', { query: query.trim() })" />
        <div :class="two ? 'grid grid-cols-2 items-start gap-u-4 px-u-6' : wide ? 'tw-panel mx-u-6 overflow-hidden rounded-lg' : 'border-t border-panel-stroke'">
            <div
                v-for="(column, index) in sides"
                :key="index"
                :class="two ? 'tw-panel overflow-hidden rounded-lg' : index > 0 && 'border-t border-panel-stroke'">
                <CheatLines
                    :column
                    :drafts
                    :ready
                    :sheet="trainer.sheet"
                    :values
                    :query="query.trim()"
                    :online
                    :live
                    :folds
                    @stage="stage"
                    @fold="fold" />
            </div>
        </div>
        <CollectionsDialog
            v-model:open="collections"
            :collections="ready.collections"
            :sheet="trainer.sheet"
            :online
            :live
            :can-collect="!collectButton.disabled"
            @collect="dialog = 'collect'" />
        <CollectDialog v-model:open="collect" :sheet="trainer.sheet" :online="!collectButton.disabled" />
        <ConfirmDialog
            v-model:open="reset"
            :title="t('panel-reset-title')"
            :description="t('panel-reset-body')"
            :confirm="t('panel-actions-reset')"
            @confirm="send({ type: 'reset', sheet: asked })" />
    </div>
</template>
