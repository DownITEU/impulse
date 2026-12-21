import { mount } from '@vue/test-utils';
import { afterEach, expect, it } from 'vitest';
import { nextTick } from 'vue';
import EngineTabs from '@/library/ui/EngineTabs.vue';
import { receive, useSession } from '@/session/store';
import { play } from '../../demo';

import App from './App.vue';

afterEach(() => {
    document.body.innerHTML = '';
});

it('shows the open game and its mods as the app sends them', async () => {
    const app = mount(App, { attachTo: document.body });
    play();
    await nextTick();
    expect(app.text()).toContain('Ashfall Frontier');
    expect(app.text()).toContain('Unlimited Health');
    expect(app.find('[aria-label="Unlimited Health"]').exists()).toBe(true);
    app.unmount();
});

it('keeps the engine tabs and their focus while a new sheet comes', async () => {
    const app = mount(App, { attachTo: document.body });
    play();
    await nextTick();
    const { trainer } = useSession();
    const tab = app.getComponent(EngineTabs).get('button').element;
    tab.focus();
    receive({ ...trainer!, sheet: trainer!.sheet + 1 });
    await nextTick();
    expect(document.activeElement).toBe(tab);
    app.unmount();
});

it('speaks the language the app names, over its own layer', async () => {
    const app = mount(App, { attachTo: document.body });
    receive({ type: 'locale', tag: 'ja', layers: ['panel-run-start = 開始！\n'], script: 'ja' });
    await nextTick();
    expect(document.documentElement.lang).toBe('ja');
    expect(app.text()).toContain('開始！');
    app.unmount();
});
