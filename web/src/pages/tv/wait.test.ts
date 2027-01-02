import { afterEach, expect, test, vi } from 'vitest';
import { ApiFail } from '@/lib/api';
import { given, keepOpen, wait } from './wait';

const api = vi.hoisted(() => ({ wait: vi.fn(), claim: vi.fn() }));
vi.mock('@/lib/api', async (orig) => ({ ...(await orig<object>()), tvs: api }));
afterEach(() => {
  vi.resetAllMocks();
  vi.unstubAllGlobals();
});
const fail = (status: number) =>
  new ApiFail({ code: 'internal', message: '', retryable: false }, status);
const show = () => ({ code: vi.fn(), offline: vi.fn() });

test('reads the ticket that a cast device gets', () => {
  const secret = 'a1'.repeat(32);
  expect(given(`#x-1_y.${secret}`)).toEqual({ id: 'x-1_y', secret });
  for (const x of ['', '#', '#n=Me', `#../x.${secret}`, `#a.${secret}0`])
    expect(given(x)).toBeNull();
});
test('shows a code until the screen is chosen', async () => {
  api.wait.mockResolvedValue({ id: 'a', secret: 's', code: '042' });
  api.claim.mockResolvedValueOnce(null).mockResolvedValueOnce({ token: 't' });
  const s = show();
  expect(await wait(s, new AbortController().signal, 0)).toEqual({ token: 't' });
  expect(s.code.mock.calls).toEqual([['042']]);
  expect(api.claim).toHaveBeenCalledWith({ id: 'a', secret: 's', code: '042' });
});
test('asks for a new code after sleeping, and keeps the code while the host is away', async () => {
  api.wait
    .mockResolvedValueOnce({ id: 'a', secret: 's', code: '001' })
    .mockResolvedValueOnce({ id: 'b', secret: 's', code: '002' });
  api.claim
    .mockRejectedValueOnce(new TypeError('network'))
    .mockRejectedValueOnce(fail(404))
    .mockResolvedValueOnce({ token: 't' });
  const s = show();
  await wait(s, new AbortController().signal, 0);
  expect(s.code.mock.calls).toEqual([['001'], ['002']]);
  expect(s.offline.mock.calls).toEqual([[true], [false]]);
});
test('ends when the page is left', async () => {
  const c = new AbortController();
  api.wait.mockResolvedValue({ id: 'a', secret: 's', code: '1' });
  api.claim.mockImplementation(async () => (c.abort(), null));
  expect(await wait(show(), c.signal, 0)).toBeNull();
});
test('only a cast device loads the script of Google', () => {
  const append = vi.fn();
  vi.stubGlobal('document', { createElement: () => ({}), head: { append } });
  keepOpen('Mozilla/5.0 (Web0S; Linux/SmartTV)');
  expect(append).not.toHaveBeenCalled();
  keepOpen('Mozilla/5.0 (X11; Linux armv7l) CrKey/1.56');
  expect(append).toHaveBeenCalledOnce();
});
