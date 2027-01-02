import type { Auth } from './index';
import { del, get, post } from './client';

/** A screen that can show the stage. Only the server defines these types (docs/CONTRACTS.md). */
export type Tv = {
  id: string;
  /** Empty when the browser does not say what it runs on */
  name: string;
  /** `cast`: a device found on the network; `page`: a browser that waits at /tv with a code */
  kind: 'cast' | 'page';
  code: string | null;
  on: boolean;
};
export type TvTicket = { id: string; secret: string; code: string };
export const tvs = {
  list: () => get<Tv[]>('/tvs'),
  /** Answers once a cast device has opened the stage, which can take half a minute. */
  start: (id: string) => post<void>(`/tvs/${encodeURIComponent(id)}`),
  stop: (id: string) => del(`/tvs/${encodeURIComponent(id)}`),
  wait: () => post<TvTicket>('/tvs/pages'),
  /** Null until someone chose this screen. Works once. */
  claim: async (x: Pick<TvTicket, 'id' | 'secret'>) => {
    const a = await post<Partial<Auth>>(`/tvs/pages/${x.id}`, { secret: x.secret });
    return a.token && a.me ? (a as Auth) : null;
  },
};
