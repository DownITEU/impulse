import { TwDot } from '@tweak/ui';
import { mount } from '@vue/test-utils';
import { beforeEach, expect, it, vi } from 'vitest';

import type { Run, State } from '@/session/state';
import { send } from '@/session/store';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';

import EngineTabs from './EngineTabs.vue';
import RunButton from './RunButton.vue';

vi.mock('@/session/store', () => ({ send: vi.fn() }));

beforeEach(() => vi.clearAllMocks());

const game = {
    game: 3,
    name: 'Game',
    favorite: false,
    hidden: false,
    open: true,
    live: true,
    blocked: null,
    art: false,
};
const join: Run = {
    type: 'run',
    sheet: 5,
    game: game.game,
    state: 'idle',
    run: null,
    since: 100,
    why: null,
    conflict: { title: 'Use both?', body: 'Mods may conflict.', confirm: 'Attach' },
};

it('marks both live trainers and switches without sending a run command', async () => {
    const engines: NonNullable<State['engines']> = {
        type: 'engines',
        game: game.game,
        sheet: 5,
        chosen: 0,
        tabs: [
            { engine: 8, name: 'A', badge: '7 mods', live: true },
            { engine: 9, name: 'B', badge: '8 mods', live: true },
        ],
    };
    const view = mount(EngineTabs, { props: { engines, online: true } });
    expect(view.findAllComponents(TwDot)).toHaveLength(2);
    await view.get('[aria-pressed="false"]').trigger('click');
    expect(send).toHaveBeenCalledExactlyOnceWith({ type: 'engine', sheet: 5, engine: 9 });
    view.unmount();
});

it('confirms a join on its sheet and stops only the selected attempt', async () => {
    const view = mount(RunButton, {
        props: { game, run: join, online: true },
        global: { stubs: { ConfirmDialog: true } },
    });
    await view.get('button').trigger('click');
    expect(send).not.toHaveBeenCalled();
    view.getComponent(ConfirmDialog).vm.$emit('confirm');
    expect(send).toHaveBeenCalledExactlyOnceWith({ type: 'start', sheet: 5, acknowledged: true });
    await view.setProps({ run: { ...join, sheet: 6, run: 12, state: 'live', conflict: null } });
    await view.get('button').trigger('click');
    expect(send).toHaveBeenLastCalledWith({ type: 'stop', run: 12 });
    view.unmount();
});

it('drops a pending confirmation when another tab replaces the sheet', async () => {
    const view = mount(RunButton, {
        props: { game, run: join, online: true },
        global: { stubs: { ConfirmDialog: true } },
    });
    await view.get('button').trigger('click');
    const old = view.getComponent(ConfirmDialog);
    await view.setProps({ run: { ...join, sheet: 7 } });
    expect(view.findComponent(ConfirmDialog).exists()).toBe(false);
    old.vm.$emit('confirm');
    expect(send).not.toHaveBeenCalled();
    view.unmount();
});
