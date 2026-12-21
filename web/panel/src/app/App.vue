<script setup lang="ts">
import { applyTheme, TwBar, TwButton, TwCallout, TwToaster, useToast } from '@tweak/ui';
import { computed, watch, watchEffect } from 'vue';

import { scripted } from '@/i18n/fonts';
import { provideTexts, texts } from '@/i18n/texts';
import EngineTabs from '@/library/ui/EngineTabs.vue';
import GameHeader from '@/library/ui/GameHeader.vue';
import LibraryDrawer from '@/library/ui/LibraryDrawer.vue';
import LibrarySidebar from '@/library/ui/LibrarySidebar.vue';
import MapScreen from '@/map/MapScreen.vue';
import { enginesOf, isLive, isOnline, runOf, valuesOf } from '@/session/state';
import { useSession } from '@/session/store';
import { useDialogs } from '@/shared/dialogs';
import { keepAwake, paintBars } from '@/shared/shell';
import { useWide } from '@/shared/wide';
import TrainerSheet from '@/trainer/ui/TrainerSheet.vue';
import { mapNavigation } from './mapNavigation';

import BottomBar from './ui/BottomBar.vue';
import ConnectionDialog from './ui/ConnectionDialog.vue';
import Placeholder from './ui/Placeholder.vue';
import SessionStatus from './ui/SessionStatus.vue';
import TopBar from './ui/TopBar.vue';
import { why } from './why';

const state = useSession();
const words = computed(() => texts(state.locale?.tag ?? 'en', state.locale?.layers));
provideTexts(words);
const t = (id: string) => words.value.t(id);

// The page's language picks the phone's own fonts for what the theme's lack, and its numbers.
watchEffect(() => {
    document.documentElement.lang = words.value.tag;
});
watchEffect(() => {
    if (state.theme) applyTheme(scripted(state.theme.vars, state.locale?.script ?? 'default'));
    // The phone's system bars take the bar face: the kit's own until the theme comes.
    paintBars(getComputedStyle(document.documentElement).getPropertyValue('--bar-fill').trim());
});
// The phone stays on while the game runs, as a screen on a desk should.
watchEffect(() => keepAwake(isOnline(state) && state.games.some((game) => game.live)));
const run = computed(() => runOf(state));
const engines = computed(() => enginesOf(state));
const { add } = useToast();
watch(
    () => state.note,
    (note) => note && add({ title: note.text }),
);

const { open: dialog, model } = useDialogs<'connection' | 'library'>();
const connection = model('connection');
const library = model('library');

const game = computed(() => state.games.find((one) => one.game === state.trainer?.game) ?? null);
const blocked = computed(() => why(state, game.value));
const values = computed(() => valuesOf(state));
const online = computed(() => isOnline(state));
// A link the page had and lost: the mods wait for it, the page keeps what it showed.
const lost = computed(() => state.hello !== null && state.link !== 'open');
const wide = useWide();
// The library stands beside the trainer once the app has spoken.
const sidebar = computed(() => wide.value && (!blocked.value || blocked.value === 'pick'));
const reload = () => location.reload();
const { active, kept, detail, confirming, close, drop } = mapNavigation();
watch([game, blocked], () => {
    if (kept.value !== null && (blocked.value || game.value?.game !== kept.value)) drop();
});
</script>

<template>
    <!-- Notes stand above the bottom bar. -->
    <div class="flex h-dvh flex-col" :inert="active !== null" :class="active !== null && 'invisible'" :style="!wide && '--toast-offset-bottom: calc(var(--control-h-lg) + var(--unit) * 5 + 1px)'">
        <TopBar :link="state.link" @connection="dialog = 'connection'" />
        <div class="flex min-h-0 flex-1">
            <LibrarySidebar v-if="sidebar" :games="state.games" :run :online />
            <!-- The top padding clears the pulse's dip, in this scroll and the sidebar's. -->
            <main class="min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain pt-u-2">
                <div v-if="lost" :class="wide ? 'px-u-6 pt-u-4' : 'px-u-4 pt-u-3'">
                    <TwCallout tone="danger" icon="icon-[lucide--wifi-off]" :description="t('panel-link-lost-body')" />
                </div>
                <Placeholder v-if="blocked" :why="blocked" />
                <template v-else-if="game && state.trainer">
                    <GameHeader :game :run :trainer="state.trainer" :online @library="dialog = 'library'">
                        <template #actions>
                            <TwButton v-if="online && state.maps?.game === game.game" variant="soft" tone="accent" icon="icon-[lucide--map]" :label="t('panel-map')" @click="active = game.game" />
                        </template>
                        <template #session>
                            <SessionStatus
                                :game
                                :run
                                :trainer="state.trainer"
                                :values
                                class="max-w-72 items-center self-stretch border-r border-stroke-1 pr-u-6 text-center" />
                        </template>
                    </GameHeader>
                    <EngineTabs v-if="engines && engines.tabs.length > 1" :engines :online />
                    <TrainerSheet
                        :key="state.trainer.sheet"
                        :trainer="state.trainer"
                        :values
                        :online
                        :live="isLive(state)" />
                </template>
            </main>
        </div>
        <BottomBar
            v-if="!blocked && game && !wide"
            :game
            :run
            :trainer="state.trainer"
            :values
            :online
            @library="dialog = 'library'" />
        <TwBar v-else-if="blocked === 'outdated' || (blocked === 'pick' && !wide)" edge="bottom" as="footer">
            <TwButton
                v-if="blocked === 'outdated'"
                block
                size="lg"
                tone="accent"
                icon="icon-[lucide--refresh-cw]"
                :label="t('panel-placeholder-reload')"
                @click="reload" />
            <TwButton
                v-else
                block
                size="lg"
                tone="accent"
                icon="icon-[lucide--library]"
                :label="t('panel-placeholder-browse')"
                aria-haspopup="dialog"
                @click="dialog = 'library'" />
        </TwBar>
        <ConnectionDialog v-model:open="connection" :link="state.link" :since="state.opened" />
        <LibraryDrawer v-if="!wide" v-model:open="library" :games="state.games" :run :online />
        <TwToaster :aria-label="t('panel-notes')" :close-label="t('panel-note-dismiss')" />
    </div>
    <MapScreen v-if="kept !== null" :game="kept" :active="active !== null" :inert="active === null" :class="active === null && 'invisible'" v-model:detail="detail" v-model:confirming="confirming" @close="close" @gone="drop" />
</template>

