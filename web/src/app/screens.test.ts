import { afterEach, expect, test, vi } from 'vitest';
import { ApiFail, type Tv } from '@/lib/api';
import { isLoopback } from '@/pages/room/invite';
import { screens, tvAddress } from './screens.svelte';

const api = vi.hoisted(() => ({ list: vi.fn(), start: vi.fn(), stop: vi.fn() }));
vi.mock('@/lib/api', async (orig) => ({ ...(await orig<object>()), tvs: api }));
const said = vi.hoisted(() => vi.fn());
vi.mock('@/lib/state/toast.svelte', () => ({ toast: said }));
afterEach(() => vi.resetAllMocks());
const cast: Tv = { id: 'c', name: 'Living room', kind: 'cast', code: null, on: false },
  page: Tv = { id: 'p', name: '', kind: 'page', code: '123', on: false };

test('the address to type in on the TV', () => {
  const urls = ['http://localhost:7800', 'https://a.example', 'http://192.168.1.20:7800'],
    at = (u: string) => tvAddress(urls, new URL(u), isLoopback);
  expect(at('http://localhost:7800/')).toBe('192.168.1.20:7800/tv');
  // Already known to work
  expect(at('http://karaoke.local:7800/')).toBe('karaoke.local:7800/tv');
  // The certificate of the host is not trusted by a TV
  expect(at('https://192.168.1.20:7843/')).toBe('192.168.1.20:7800/tv');
  expect(tvAddress([urls[0]], new URL(urls[0]), isLoopback)).toBeNull();
});
test('starts and stops a TV', async () => {
  screens.list = [page, cast];
  expect(await screens.pick(cast)).toBe(true);
  expect(screens.list?.[1].on).toBe(true);
  await screens.pick(screens.list![1]);
  expect(api.stop).toHaveBeenCalledWith('c');
  expect(screens.list?.[1].on).toBe(false);
  // A browser that was let in no longer waits
  await screens.pick(page);
  expect(screens.list).toEqual([cast]);
});
test('a TV that does not open the stage can be tried again', async () => {
  screens.list = [cast];
  api.start.mockRejectedValue(
    new ApiFail({ code: 'source_unavailable', message: '', retryable: false }, 502),
  );
  expect(await screens.pick(cast)).toBe(false);
  expect(said.mock.calls[0][1]).toBe('bad');
  expect([screens.busy, screens.list?.[0].on]).toEqual([null, false]);
});
