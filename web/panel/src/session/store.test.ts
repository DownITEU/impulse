import { expect, it, vi } from 'vitest';

import { VERSION, type View } from '@/api';

import { openMap } from './map';
import { connect, send, useSession } from './store';

class FakeSocket {
    static readonly OPEN = 1;
    static made: FakeSocket[] = [];
    readyState = 0;
    sent: string[] = [];
    onopen: (() => void) | null = null;
    onmessage: ((event: { data: string }) => void) | null = null;
    onclose: (() => void) | null = null;

    constructor() {
        FakeSocket.made.push(this);
    }

    send(data: string): void {
        this.sent.push(data);
    }

    close(): void {
        this.onclose?.();
    }

    up(): void {
        this.readyState = FakeSocket.OPEN;
        this.onopen?.();
    }

    publish(view: View): void {
        this.onmessage?.({ data: JSON.stringify(view) });
    }
}

it('drops map access before pairing, and waits for a fresh hello and offer after socket loss', async () => {
    vi.stubGlobal('WebSocket', FakeSocket);
    const hello = { type: 'hello', version: VERSION } as const;
    const offer: View = { type: 'maps', game: 0, maps: [], chosen: 0 };
    const failure = { type: 'map_state', game: 0, map: { status: 'failed', why: 'gone' } } as const;
    const watch = JSON.stringify({ type: 'watch_map', game: 0 });
    let paired!: (answer: { ok: boolean }) => void;
    const pending = new Promise((resolve) => {
        paired = resolve;
    });
    vi.stubGlobal('fetch', () => pending);
    await connect();
    const first = FakeSocket.made[0]!;
    first.up();
    first.publish(hello);
    first.publish(offer);
    const map = openMap(0);
    expect(first.sent).toEqual([watch]);
    first.publish(failure);
    expect(map.view.value).toEqual(failure.map);
    first.close();
    expect(map.view.value.status).toBe('idle');
    expect(useSession().maps).toBeNull();
    window.dispatchEvent(new Event('online'));
    const second = FakeSocket.made[1]!;
    second.up();
    second.publish(offer);
    expect(second.sent).toEqual([]);
    second.publish(hello);
    expect(second.sent).toEqual([]);
    second.publish(offer);
    expect(second.sent).toEqual([watch]);
    first.publish(failure);
    second.publish({ ...failure, game: 2 });
    expect(map.view.value.status).toBe('loading');
    second.publish(failure);
    expect(map.view.value).toEqual(failure.map);

    location.hash = '#c0de';
    await vi.waitFor(() => expect(map.view.value.status).toBe('closed'));
    second.publish(offer);
    window.dispatchEvent(new Event('online'));
    expect(useSession().maps).toBeNull();
    expect(FakeSocket.made).toHaveLength(2);
    paired({ ok: true });
    await vi.waitFor(() => expect(FakeSocket.made).toHaveLength(3));
    const third = FakeSocket.made[2]!;
    third.up();
    second.publish(hello);
    send({ type: 'stop', game: 1 });
    expect([useSession().link, third.sent]).toEqual(['connecting', []]);
    third.publish(hello);
    third.publish(offer);
    send({ type: 'stop', game: 1 });
    expect(third.sent).toEqual([JSON.stringify({ type: 'stop', game: 1 })]);
});
