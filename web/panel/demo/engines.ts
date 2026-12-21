import type { Command, RunState } from '@/api';
import { receive } from '@/session/store';

export function engines(refresh: () => void) {
    let selected = 0;
    let since: number | null = null;
    let serial = 0;
    let warned = false;
    const tabs = ['Trainer', 'Table'].map((name, engine) => ({
        name,
        engine,
        run: null as number | null,
        state: 'idle' as RunState,
    }));
    return {
        get selected() {
            return selected;
        },
        get live() {
            return tabs.some((tab) => tab.state === 'live');
        },
        switch(engine: number) {
            selected = engine;
            refresh();
        },
        start(instant: boolean) {
            const tab = tabs[selected]!;
            const id = ++serial;
            tab.run = id;
            tab.state = 'starting';
            warned ||= this.live;
            const attach = () => {
                if (tab.run !== id || tab.state !== 'starting') return;
                tab.state = 'live';
                since ??= Math.floor(Date.now() / 1000);
                refresh();
            };
            if (instant) attach();
            else {
                refresh();
                setTimeout(attach, 1200);
            }
        },
        stop(command: Extract<Command, { type: 'stop' }>) {
            const tab = tabs[selected]!;
            if (tab.run !== command.run) return;
            tab.state = 'stopping';
            if (!this.live) since = null;
            refresh();
            setTimeout(() => {
                tab.state = 'idle';
                tab.run = null;
                refresh();
            }, 800);
        },
        publish(game: number | null, sheet: number, badge: string) {
            const tab = game === 0 ? tabs[selected] : null;
            const conflict =
                tab && this.live && !warned && !tab.run
                    ? {
                          title: 'Use both trainers?',
                          body: 'Mods that change the same thing can conflict.',
                          confirm: 'Attach',
                      }
                    : null;
            receive({
                type: 'run',
                sheet,
                state: tab?.state ?? 'idle',
                game,
                run: tab?.run ?? null,
                since: tab ? since : null,
                why: null,
                conflict,
            });
            receive({
                type: 'engines',
                game,
                sheet,
                chosen: selected,
                tabs: tab
                    ? tabs.map(({ engine, name, state }) => ({
                          engine,
                          name,
                          badge,
                          live: state === 'live',
                      }))
                    : [],
            });
        },
    };
}
